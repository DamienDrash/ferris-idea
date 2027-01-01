//! The driver's engine: calls wait on presented frames, never on a timer (`SPEC-0319` behaviours
//! 12-15). The window calls [`Engine::frame`] with the tree of each frame it presents; the engine
//! resolves locators again, runs the actionability checks, checks rights, and answers with the
//! input to deliver and the calls that are done. It never sleeps and has no thread.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::action::{
    Action, Button, Check, Input, KeyPress, Level, Point, parse_keys, pointer_inputs, primary,
};
use crate::error::{ErrorCode, UiError};
use crate::expect::{Matcher, Outcome, evaluate};
use crate::locator::Locator;
use crate::security::{
    self, Actor, Driving, Grants, HIGHLIGHT, StopSource, Supervisor, acts_only_in_an_editor,
    acts_only_in_its_view, authorize, authorize_receivers, effects_of_action, reserved_action,
};
use crate::trace::{AuditFacts, CheckWait, Trace, TraceEntry};
use crate::tree::{
    Effect, ElementId, ElementInfo, KeyDoes, KeysAt, Rect, Reserved, Tree, UiNode, View,
    is_text_input,
};
use accesskit::Action as AxAction;

/// Id of a call.
pub type OpId = u64;

/// How long a call waits unless it says otherwise (behaviour 14).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// The longest wait a call may ask for (the self-test's long steps).
pub const MAX_TIMEOUT: Duration = Duration::from_secs(180);

/// Default limit of a snapshot (behaviour 24).
pub const DEFAULT_MAX_NODES: usize = 2000;

/// Cancels one call (behaviour 15).
#[derive(Debug, Clone, Default)]
pub struct CancelHandle(Arc<AtomicBool>);

impl CancelHandle {
    /// A fresh handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Cancels the call; it answers `cancelled` at the next frame.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether it was cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// What an action acts on.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// The element a locator resolves to, resolved again on every frame.
    Locator(Locator),
    /// A node by id; `stale` once it is gone.
    Element(ElementId),
    /// The window (`press` without an element).
    Window,
}

/// One call.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// The tree, or the subtree of a locator.
    Snapshot {
        /// Subtree root.
        locator: Option<Locator>,
        /// Levels.
        depth: usize,
        /// Node limit.
        max_nodes: usize,
        /// The indented text outline instead of JSON.
        text: bool,
    },
    /// The current matches.
    Find {
        /// What to find.
        locator: Locator,
        /// Wait for the first match.
        wait: bool,
    },
    /// An action.
    Act {
        /// On what.
        target: Target,
        /// What.
        action: Action,
        /// Delivery level (default: the action's).
        level: Option<Level>,
        /// Skip the checks except `attached`.
        force: bool,
    },
    /// An assertion.
    Expect {
        /// Of what.
        locator: Locator,
        /// What it expects.
        matcher: Matcher,
        /// Inverted.
        not: bool,
    },
}

impl Op {
    /// The tool name in traces.
    pub fn tool(&self) -> &'static str {
        match self {
            Self::Snapshot { .. } => "snapshot",
            Self::Find { .. } => "find",
            Self::Act { .. } => "act",
            Self::Expect { .. } => "expect",
        }
    }

    /// The locator in the text form, if any.
    pub fn locator_text(&self) -> Option<String> {
        match self {
            Self::Snapshot { locator, .. } => locator.as_ref().map(Locator::to_text),
            Self::Find { locator, .. } | Self::Expect { locator, .. } => Some(locator.to_text()),
            Self::Act { target, .. } => match target {
                Target::Locator(l) => Some(l.to_text()),
                Target::Element(id) => Some(format!("element={id}")),
                Target::Window => None,
            },
        }
    }
}

/// A call with who makes it and what it may do.
#[derive(Debug, Clone)]
pub struct Request {
    /// The call.
    pub op: Op,
    /// Who.
    pub actor: Actor,
    /// The rights of the call (external clients).
    pub grants: Grants,
    /// How long it may wait.
    pub timeout: Duration,
    /// Its cancellation handle.
    pub cancel: Option<CancelHandle>,
}

impl Request {
    /// A call of the in-process self-test.
    pub fn selftest(op: Op) -> Self {
        Self {
            op,
            actor: Actor::SelfTest,
            grants: Grants::default(),
            timeout: DEFAULT_TIMEOUT,
            cancel: None,
        }
    }

    /// The same call with `timeout` (at most [`MAX_TIMEOUT`]).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout.min(MAX_TIMEOUT);
        self
    }

    fn view(&self) -> View {
        if self.actor.is_external() {
            View {
                external: true,
                terminal_read: self.grants.has("terminal-read"),
            }
        } else {
            View::in_process()
        }
    }
}

/// What the keymap binds a key to.
pub trait Keys {
    /// The action ids bound to `key` in the keymap in use.
    fn actions_for(&self, key: &KeyPress) -> Vec<String>;
}

/// A keymap without bindings (tests).
pub struct NoKeys;

impl Keys for NoKeys {
    fn actions_for(&self, _: &KeyPress) -> Vec<String> {
        Vec::new()
    }
}

/// Something the window does for the engine.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Deliver `inputs` on `level` into `window`, marked with `origin`.
    Deliver {
        /// The call.
        op: OpId,
        /// The window.
        window: u64,
        /// The events.
        inputs: Vec<Input>,
        /// The level.
        level: Level,
        /// `selftest` or `driver:<client>`.
        origin: String,
    },
    /// Highlight the target until `until` before its input arrives (behaviour 36).
    Highlight {
        /// The window.
        window: u64,
        /// The target's bounds.
        bounds: Option<Rect>,
        /// The pointer's action point.
        point: Option<(f32, f32)>,
        /// Until when.
        until: Instant,
    },
}

/// The answer to a call.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    /// The result.
    pub result: Result<Value, UiError>,
    /// What the audit log records.
    pub facts: AuditFacts,
}

/// A call that is done.
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    /// The call.
    pub op: OpId,
    /// Its answer.
    pub reply: Reply,
}

/// What one frame produced.
#[derive(Debug, Default)]
pub struct FrameOutput {
    /// Things to do, in order.
    pub commands: Vec<Command>,
    /// Calls answered.
    pub done: Vec<Done>,
}

impl FrameOutput {
    /// Whether input of an external client goes to the window in this frame.
    fn delivers_for_a_client(&self) -> bool {
        let own = Actor::SelfTest.origin();
        (self.commands.iter())
            .any(|c| matches!(c, Command::Deliver { origin, .. } if *origin != own))
    }
}

enum Phase {
    Waiting,
    Highlight {
        until: Instant,
        inputs: Vec<Input>,
        level: Level,
        /// The element of the action.
        element: Option<ElementId>,
        /// The element the pointer goes to, and the point in the window.
        lands: Option<(ElementId, (f32, f32))>,
    },
    /// The keys and the text of a client's `press` or `type`, one per frame: each is judged by the
    /// window it reaches, not by the one the first found (`SPEC-0319` v15 behaviour 56h).
    Steps {
        left: Vec<Input>,
        level: Level,
        /// The frame the input before was delivered in; `None` before the first.
        after: Option<u64>,
    },
    Delivered {
        frame: u64,
    },
}

struct Pending {
    id: OpId,
    window: u64,
    request: Request,
    started: Instant,
    deadline: Instant,
    last_eval: Option<Instant>,
    waits: BTreeMap<Check, Duration>,
    seen: Option<(u64, ElementId, Rect)>,
    phase: Phase,
    before: Option<Tree>,
    element: Option<ElementInfo>,
    effects: Vec<Effect>,
    inputs: Vec<Input>,
    /// What went to the window so far, in words that never hold typed text.
    sent: Vec<String>,
}

impl Pending {
    /// Whether the next frame of its window may deliver input of an external client.
    fn due(&self, now: Instant) -> bool {
        self.request.actor.is_external()
            && match &self.phase {
                Phase::Highlight { until, .. } => now >= *until,
                Phase::Steps { .. } => true,
                Phase::Waiting | Phase::Delivered { .. } => false,
            }
    }

    /// The input that would go next, in words.
    fn next_step(&self) -> Option<String> {
        match &self.phase {
            Phase::Steps { left, .. } => left.first().map(step_name),
            _ => None,
        }
    }

    /// `e` as the answer to a call that ends before `next` went to the window (`None`: all of it
    /// did): it says what was delivered and what was not (`SPEC-0319` v23 behaviour 56h).
    fn ends_early(&self, mut e: UiError, next: Option<String>) -> UiError {
        if self.sent.is_empty() {
            return e;
        }
        // No question about the right: a yes would send the whole call once more.
        e.right = None;
        let before = match self.sent.len() {
            n @ 9.. => format!("the first {n} inputs"),
            _ => self.sent.join(", "),
        };
        let why = e.hint.trim_end_matches("nothing was delivered");
        let why = why.trim_end_matches([';', ' ']);
        let gap = if why.is_empty() { "" } else { "; " };
        e.hint = match next {
            Some(next) => {
                format!("{why}{gap}{next} was not delivered, what came before it was: {before}")
            }
            None => format!("{why}{gap}delivered before that: {before}"),
        };
        e
    }
}

/// One input of a sequence in words, without the text it types.
fn step_name(input: &Input) -> String {
    match input {
        Input::Key(k) => format!("`{}`", k.to_text()),
        Input::Text { .. } => "the text".to_owned(),
        _ => "the click that moves the focus".to_owned(),
    }
}

enum Progress {
    Wait,
    Done(Result<Value, UiError>),
}

/// The engine of one window process.
pub struct Engine {
    next: OpId,
    pending: Vec<Pending>,
    /// External driving: sessions, the user's input, the emergency stop.
    pub supervisor: Supervisor,
    trace: Option<Trace>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// An engine with nothing to do.
    pub fn new() -> Self {
        Self {
            next: 1,
            pending: Vec::new(),
            supervisor: Supervisor::new(),
            trace: None,
        }
    }

    /// Accepts a call for `window`; it is answered from a later [`Engine::frame`].
    pub fn submit(&mut self, window: u64, request: Request, now: Instant) -> Result<OpId, UiError> {
        match &request.op {
            Op::Act {
                target,
                action,
                level,
                ..
            } => {
                action.validate()?;
                if action.needs_element() && *target == Target::Window {
                    return Err(UiError::invalid(format!(
                        "invalid: `{}` needs a locator or an element",
                        action.verb()
                    )));
                }
                let level = level.unwrap_or_else(|| action.default_level());
                if level == Level::Native && request.actor.is_external() {
                    return Err(UiError::new(
                        ErrorCode::Unsupported,
                        "unsupported: the native level is only for the in-process self-test",
                        "native events cannot be told from the user's own, so the user could not take over; use the window level",
                    ));
                }
            }
            Op::Expect { matcher, .. } => matcher.validate()?,
            _ => {}
        }
        let id = self.next;
        self.next += 1;
        self.supervisor.driving(&request.actor, window, now);
        let timeout = request.timeout.min(MAX_TIMEOUT);
        self.pending.push(Pending {
            id,
            window,
            started: now,
            deadline: now + timeout,
            last_eval: None,
            waits: BTreeMap::new(),
            seen: None,
            phase: Phase::Waiting,
            before: None,
            element: None,
            effects: Vec::new(),
            inputs: Vec::new(),
            sent: Vec::new(),
            request,
        });
        Ok(id)
    }

    /// Notes a window command or screenshot of `actor` on `window` (`SPEC-0319` v7 behaviours
    /// 46-53): the client counts as driving the window, and while the user's own input pauses
    /// external clients the command answers `interrupted` and does nothing (behaviour 37).
    pub fn command(&mut self, actor: &Actor, window: u64, now: Instant) -> Result<(), UiError> {
        if actor.is_external() && self.supervisor.paused(now) {
            return Err(security::interrupted());
        }
        self.supervisor.driving(actor, window, now);
        Ok(())
    }

    /// Calls not answered yet.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Whether calls for `window` wait (the window then asks for another frame).
    pub fn pending_for(&self, window: u64) -> bool {
        self.pending.iter().any(|p| p.window == window)
    }

    /// The windows with waiting calls.
    pub fn waiting_windows(&self) -> Vec<u64> {
        let mut w: Vec<u64> = self.pending.iter().map(|p| p.window).collect();
        w.sort_unstable();
        w.dedup();
        w
    }

    /// The calls of external clients whose next input is due in `window`: the host looks once more
    /// whether they may still act, on a frame drawn for that, before it calls [`Engine::frame`]
    /// (`SPEC-0319` v23 behaviour 56h).
    pub fn due(&self, window: u64, now: Instant) -> Vec<OpId> {
        (self.pending.iter())
            .filter(|p| p.window == window && p.due(now))
            .map(|p| p.id)
            .collect()
    }

    /// The actions of external clients in `window` whose input is not all delivered, due or not: the
    /// host ends those that may not act any more, before anything else is said about them.
    pub fn acting(&self, window: u64) -> Vec<OpId> {
        (self.pending.iter())
            .filter(|p| p.window == window && p.request.actor.is_external())
            .filter(|p| matches!(p.request.op, Op::Act { .. }))
            .filter(|p| !matches!(p.phase, Phase::Delivered { .. }))
            .map(|p| p.id)
            .collect()
    }

    /// The rights a waiting call has.
    pub fn grants(&self, op: OpId) -> Option<&Grants> {
        let p = self.pending.iter().find(|p| p.id == op)?;
        Some(&p.request.grants)
    }

    /// Sets the rights a waiting call has from now on.
    pub fn set_grants(&mut self, op: OpId, grants: Grants) {
        if let Some(p) = self.pending.iter_mut().find(|p| p.id == op) {
            p.request.grants = grants;
        }
    }

    /// Answers a call whose last [`Command::Deliver`] the window did not carry out.
    pub fn fail(&mut self, op: OpId, error: UiError) -> Option<Done> {
        let p = self.pending.iter_mut().find(|p| p.id == op)?;
        let undone = p.sent.pop();
        self.end(op, error, undone)
    }

    /// Answers a call that may not go on, before its next input is planned.
    pub fn refuse(&mut self, op: OpId, error: UiError) -> Option<Done> {
        let p = self.pending.iter().find(|p| p.id == op)?;
        let next = p.next_step();
        self.end(op, error, next)
    }

    fn end(&mut self, op: OpId, error: UiError, next: Option<String>) -> Option<Done> {
        let i = self.pending.iter().position(|p| p.id == op)?;
        let p = self.pending.remove(i);
        Some(Done {
            op,
            reply: Reply {
                result: Err(p.ends_early(error, next)),
                facts: AuditFacts {
                    element: p.element,
                    effects: p.effects,
                },
            },
        })
    }

    /// Notes the user's own input: pending external calls answer `interrupted` (behaviour 37).
    pub fn user_input(&mut self, now: Instant) {
        self.supervisor.user_input(now);
    }

    /// The emergency stop (behaviour 37): every pending external call answers `cancelled` now and
    /// every external session ends. Self-test calls go on.
    pub fn stop(&mut self, source: StopSource) -> (Vec<Done>, Vec<Driving>) {
        let ended = self.supervisor.stop(source);
        let mut done = Vec::new();
        let mut keep = Vec::new();
        for p in std::mem::take(&mut self.pending) {
            if p.request.actor.is_external() {
                done.push(Done {
                    op: p.id,
                    reply: Reply {
                        result: Err(p.ends_early(security::stopped(), p.next_step())),
                        facts: AuditFacts {
                            element: p.element.clone(),
                            effects: p.effects.clone(),
                        },
                    },
                });
            } else {
                keep.push(p);
            }
        }
        self.pending = keep;
        (done, ended)
    }

    /// Ends the sessions of clients that went away (behaviour 37b) and returns them.
    pub fn expire_idle(&mut self, now: Instant) -> Vec<Driving> {
        let busy = self
            .pending
            .iter()
            .filter_map(|p| match &p.request.actor {
                Actor::External { session, .. } => Some(session.clone()),
                Actor::SelfTest => None,
            })
            .collect();
        self.supervisor.expire(now, &busy)
    }

    /// Starts a trace; `false` when one runs already.
    pub fn trace_start(&mut self, now: Instant) -> bool {
        if self.trace.is_some() {
            return false;
        }
        self.trace = Some(Trace::start(now));
        true
    }

    /// Stops the trace and hands it over.
    pub fn trace_stop(&mut self) -> Option<Trace> {
        self.trace.take()
    }

    /// Entries of the running trace.
    pub fn trace_entries(&self) -> Option<usize> {
        self.trace.as_ref().map(|t| t.entries().len())
    }

    /// The state for `ui_driver_status` (the window adds whether the setting is on).
    pub fn status(&self, now: Instant) -> Value {
        json!({
            "drivers": self.supervisor.drivers(),
            "paused": self.supervisor.paused(now),
            "pending": self.pending.iter().filter(|p| p.request.actor.is_external()).count(),
            "trace": self.trace.is_some(),
            "last_stop": self.supervisor.last_stop(),
        })
    }

    /// Advances the calls of `window` with the tree of the frame it just presented.
    pub fn frame(
        &mut self,
        window: u64,
        tree: &Tree,
        now: Instant,
        keys: &dyn Keys,
    ) -> FrameOutput {
        let mut out = FrameOutput::default();
        let paused = self.supervisor.paused(now);
        let mut keep = Vec::new();
        for mut p in std::mem::take(&mut self.pending) {
            if p.window != window {
                keep.push(p);
                continue;
            }
            let progress = if p
                .request
                .cancel
                .as_ref()
                .is_some_and(CancelHandle::is_cancelled)
            {
                Progress::Done(Err(UiError::new(
                    ErrorCode::Cancelled,
                    "cancelled: the call was cancelled",
                    "",
                )))
            } else if p.request.actor.is_external() && !p.request.grants.has(security::UI_RIGHT) {
                // Reading the tree needs `ui` as much as acting does (behaviour 34).
                Progress::Done(Err(UiError::not_granted(
                    security::UI_RIGHT,
                    security::UI_MEANING,
                )))
            } else if paused
                && p.request.actor.is_external()
                && !matches!(p.phase, Phase::Delivered { .. })
            {
                Progress::Done(Err(security::interrupted()))
            } else if p.due(now) && out.delivers_for_a_client() {
                // One input of external clients per frame: the next is judged by the window as
                // this one left it (`SPEC-0319` v23 behaviour 56h).
                Progress::Wait
            } else {
                advance(&mut p, tree, now, keys, &mut out.commands)
            };
            p.last_eval = Some(now);
            let progress = match progress {
                Progress::Done(Err(e)) => Progress::Done(Err(p.ends_early(e, p.next_step()))),
                other => other,
            };
            match progress {
                Progress::Wait => keep.push(p),
                Progress::Done(result) => {
                    if let Some(trace) = &mut self.trace {
                        trace.record(entry(&p, &result, tree, trace.elapsed_ms(now)));
                    }
                    out.done.push(Done {
                        op: p.id,
                        reply: Reply {
                            result,
                            facts: AuditFacts {
                                element: p.element.clone(),
                                effects: p.effects.clone(),
                            },
                        },
                    });
                }
            }
        }
        // Calls submitted for other windows meanwhile stay.
        keep.append(&mut self.pending);
        self.pending = keep;
        out
    }
}

fn entry(p: &Pending, result: &Result<Value, UiError>, tree: &Tree, time_ms: u64) -> TraceEntry {
    let view = p.request.view();
    let action = match &p.request.op {
        Op::Act { action, .. } => Some(action.summary()),
        Op::Expect { matcher, not, .. } => Some(format!(
            "expect {}{}",
            if *not { "not " } else { "" },
            matcher.name()
        )),
        _ => None,
    };
    TraceEntry {
        time_ms,
        actor: p.request.actor.origin(),
        tool: p.request.op.tool().into(),
        locator: p.request.op.locator_text(),
        action,
        element: p.element.clone(),
        checks: p
            .waits
            .iter()
            .map(|(c, d)| CheckWait {
                check: c.name().into(),
                waited_ms: ms(*d),
            })
            .collect(),
        inputs: p.inputs.iter().map(Input::summary).collect(),
        diff: p.before.as_ref().map(|b| tree.diff(b, &view)),
        outcome: match result {
            Ok(_) => "ok".into(),
            Err(e) => e.code.as_str().into(),
        },
        message: result.as_ref().err().map(|e| e.message.clone()),
        stderr: Vec::new(),
    }
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

fn waits_json(p: &Pending) -> Value {
    Value::Object(
        p.waits
            .iter()
            .map(|(c, d)| (c.name().to_owned(), json!(ms(*d))))
            .collect(),
    )
}

fn advance(
    p: &mut Pending,
    tree: &Tree,
    now: Instant,
    keys: &dyn Keys,
    commands: &mut Vec<Command>,
) -> Progress {
    let view = p.request.view();
    match p.request.op.clone() {
        Op::Snapshot {
            locator,
            depth,
            max_nodes,
            text,
        } => {
            let from = match &locator {
                None => None,
                Some(l) => match one_now(l, tree, &view) {
                    Ok(id) => Some(id),
                    Err(e) => return Progress::Done(Err(e)),
                },
            };
            let depth = depth.max(1);
            let max_nodes = max_nodes.max(1);
            let result = if text {
                let (outline, left) = tree.outline(from, depth, max_nodes, &view);
                json!({"frame": tree.frame, "outline": outline, "truncated": left})
            } else {
                let (nodes, left) = tree.to_json(from, depth, max_nodes, &view);
                json!({"frame": tree.frame, "nodes": nodes, "truncated": left})
            };
            Progress::Done(Ok(result))
        }
        Op::Find { locator, wait } => match locator.resolve(tree, &view) {
            Err(e) => Progress::Done(Err(e)),
            Ok(ids) if ids.is_empty() && wait && now < p.deadline => Progress::Wait,
            Ok(ids) => {
                let matches: Vec<ElementInfo> = ids
                    .iter()
                    .filter_map(|id| tree.get(*id))
                    .take(50)
                    .map(|n| ElementInfo::of(tree, n, &view))
                    .collect();
                Progress::Done(Ok(
                    json!({"count": ids.len(), "matches": matches, "frame": tree.frame}),
                ))
            }
        },
        Op::Expect {
            locator,
            matcher,
            not,
        } => {
            let ids = match locator.resolve(tree, &view) {
                Ok(ids) => ids,
                Err(e) => return Progress::Done(Err(e)),
            };
            if let [one] = ids.as_slice()
                && let Some(n) = tree.get(*one)
            {
                p.element = Some(ElementInfo::of(tree, n, &view));
            }
            match evaluate(&matcher, not, tree, &ids, &view) {
                Outcome::Pass => Progress::Done(Ok(json!({
                    "matcher": matcher.name(), "not": not, "passed": true,
                    "waited_ms": ms(now.saturating_duration_since(p.started)),
                }))),
                Outcome::Error(e) => Progress::Done(Err(e)),
                Outcome::Fail(_) if now < p.deadline => Progress::Wait,
                Outcome::Fail(shows) => {
                    // The expected text of a value matcher is not repeated: it may be a secret.
                    let expected = match &matcher {
                        Matcher::Name { text, .. } | Matcher::Text { text, .. } => {
                            format!(" {text:?}")
                        }
                        _ => String::new(),
                    };
                    Progress::Done(Err(UiError::new(
                        ErrorCode::DeadlineExceeded,
                        format!(
                            "deadline_exceeded: expected {}{}{} of `{}` within {} ms; at the deadline: {shows}",
                            if not { "not " } else { "" },
                            matcher.name(),
                            expected,
                            locator.to_text(),
                            ms(p.deadline.saturating_duration_since(p.started)),
                        ),
                        "the window may still be busy: allow more time with timeout_ms, or check the locator with ui_find",
                    )))
                }
            }
        }
        Op::Act {
            target,
            action,
            level,
            force,
        } => act(p, tree, now, keys, commands, &target, &action, level, force),
    }
}

fn one_now(l: &Locator, tree: &Tree, view: &View) -> Result<ElementId, UiError> {
    let ids = l.resolve(tree, view)?;
    match ids.as_slice() {
        [one] => Ok(*one),
        [] => Err(UiError::new(
            ErrorCode::NotFound,
            format!("not_found: nothing matches `{}`", l.to_text()),
            "see the closest elements, or take a snapshot",
        )
        .with_elements(l.closest(tree, view))),
        many => Err(ambiguous(l, many, tree, view)),
    }
}

fn ambiguous(l: &Locator, ids: &[ElementId], tree: &Tree, view: &View) -> UiError {
    UiError::new(
        ErrorCode::Ambiguous,
        format!(
            "ambiguous: `{}` matches {} elements; an action needs one",
            l.to_text(),
            ids.len()
        ),
        "make the locator more precise (exact name, test id, within) or add nth",
    )
    .with_elements(
        ids.iter()
            .filter_map(|id| tree.get(*id))
            .map(|n| ElementInfo::of(tree, n, view))
            .collect(),
    )
}

/// The effects and reservations of each key of a `press` (behaviour 35).
pub(crate) type KeyFacts = Vec<security::KeyFact>;

pub(crate) fn key_facts(
    keys_text: &str,
    keys: &dyn Keys,
    tree: &Tree,
    target: Option<&UiNode>,
) -> Result<KeyFacts, UiError> {
    // The keys reach the target once it has the focus (the plan moves it there first), else the
    // element or the dialog with the focus.
    let receiver = target.or_else(|| tree.key_receiver());
    // A view that handles keys itself — the letters of the Containers list, Enter in the Remote
    // Host field, ⌘⌫ in its list — declares their effects on its element or an element around it
    // (`SPEC-0319` v7 behaviour 56): every key that reaches it may have them, besides its keymap
    // action's own.
    let own = receiver.and_then(|r| declared_around(tree, r));
    // A view that says nothing about itself has the keyboard, and it is no editor.
    let unnamed = own.is_none() && tree.keys_at() == KeysAt::Elsewhere;
    let mut out = Vec::new();
    for k in parse_keys(keys_text)? {
        if let Some((effects, reserved)) =
            receiver.and_then(|r| dialog_key(tree, r, &k, &keys.actions_for(&k)))
        {
            out.push((k, effects, reserved));
            continue;
        }
        // An action that only its view carries out (Enter's `Console.Execute`) is not the key's
        // elsewhere; that view declares the key itself (`SPEC-0319` v11 behaviour 56d).
        let actions: Vec<String> = keys
            .actions_for(&k)
            .into_iter()
            .filter(|a| !acts_only_in_its_view(a))
            .collect();
        let handled_by_view = receiver.is_some_and(|r| handles_key(tree, r, &k));
        // Views act on these with and without modifiers: ⌥Enter chooses as Enter does.
        let acts = matches!(k.key.as_str(), "enter" | "space" | "delete" | "backspace");
        let unnamed_acts = unnamed && !handled_by_view && acts;
        let (effects, reserved) = if handled_by_view {
            // Its view takes the key before the keymap: the view's effects, not the action's.
            match &own {
                Some((effects, reserved)) => (Some(effects.clone()), *reserved),
                None => (None, None),
            }
        } else if actions.is_empty() {
            // An unbound key types into the focused element, or its view takes it.
            match (receiver, &own) {
                (Some(f), _) if f.secret => (None, Some(Reserved::Secret)),
                (_, Some((effects, reserved))) => (Some(effects.clone()), *reserved),
                _ => (None, None),
            }
        } else {
            let reserved = actions.iter().find_map(|a| reserved_action(a));
            let mut all: Option<Vec<Effect>> = (!unnamed_acts).then(Vec::new);
            for a in &actions {
                match (effects_of_action(a), &mut all) {
                    // The key does that view's own thing, which nobody declared.
                    _ if unnamed && acts_only_in_an_editor(a) => all = None,
                    (Some(e), Some(list)) => list.extend(e),
                    _ => all = None,
                }
            }
            if let (Some(list), Some((effects, _))) = (&mut all, &own) {
                list.extend(effects.iter().copied());
            }
            let reserved = reserved.or_else(|| own.as_ref().and_then(|(_, r)| *r));
            (all, reserved)
        };
        out.push((k, effects, reserved));
    }
    Ok(out)
}

/// What `key` does in the dialog or popup around `node` (`SPEC-0319` v15 behaviour 56f): what the
/// dialog says of it, with the effects of the keymap actions on the same key that run before the
/// dialog sees it; of a key it does not name, everything one of its keys may do. `None` when no
/// dialog is around it or an element in the dialog handles the key itself.
fn dialog_key(
    tree: &Tree,
    node: &UiNode,
    key: &KeyPress,
    actions: &[String],
) -> Option<(Option<Vec<Effect>>, Option<Reserved>)> {
    let dialog = tree.dialog_around(node)?;
    let mut effects = Some(Vec::new());
    let mut reserved = actions.iter().find_map(|a| reserved_action(a));
    let mut at = Some(node);
    while let Some(n) = at.filter(|n| n.id != dialog.id) {
        // Enter and Space on a button with the focus press it.
        if matches!(key.key.as_str(), "enter" | "space")
            && n.node.supports_action(AxAction::Click)
            && !is_text_input(n.role())
        {
            reserved = reserved.or(n.reserved);
            match (&n.effects, &mut effects) {
                (Some(more), Some(list)) => list.extend(more.iter().copied()),
                _ => effects = None,
            }
        }
        // Typing a secret stays reserved.
        if n.secret && actions.is_empty() || n.own_keys.iter().any(|k| same_key(k, key)) {
            return None;
        }
        at = n.parent.and_then(|p| tree.get(p));
    }
    let named: Vec<&KeyDoes> = (dialog.takes.iter())
        .filter(|(k, _)| same_key(k, key))
        .map(|(_, does)| does)
        .collect();
    // The dialog takes a plain key it names before any keymap action could.
    let first = !named.is_empty() && key.modifiers.is_empty();
    let does = match named.is_empty() {
        false => named,
        true => dialog.takes.iter().map(|(_, does)| does).collect(),
    };
    for one in does {
        match (one, &mut effects) {
            (KeyDoes::Effects(more), Some(list)) => list.extend(more.iter().copied()),
            (KeyDoes::Reserved(why), _) => reserved = reserved.or(Some(*why)),
            (KeyDoes::Unknown, _) => effects = None,
            (_, None) => {}
        }
    }
    for a in actions
        .iter()
        .filter(|a| !first && !acts_only_in_an_editor(a) && !acts_only_in_its_view(a))
    {
        match (effects_of_action(a), &mut effects) {
            (Some(more), Some(list)) => list.extend(more),
            _ => effects = None,
        }
    }
    Some((effects, reserved))
}

/// Whether `text`, as a view writes a key, is `key`.
pub(crate) fn same_key(text: &str, key: &KeyPress) -> bool {
    parse_keys(text).ok().is_some_and(|parsed| {
        parsed.len() == 1 && {
            let mut a = parsed[0].modifiers.clone();
            let mut b = key.modifiers.clone();
            a.sort();
            b.sort();
            a == b && parsed[0].key == key.key
        }
    })
}

/// Whether `node` or an element around it handles `key` itself before the keymap: the nearest
/// one that names keys decides (a field names the keys it takes from the window around it).
pub(crate) fn handles_key(tree: &Tree, node: &UiNode, key: &KeyPress) -> bool {
    let mut at = Some(node);
    while let Some(n) = at {
        if !n.own_keys.is_empty() {
            return n.own_keys.iter().any(|k| same_key(k, key));
        }
        at = n.parent.and_then(|p| tree.get(p));
    }
    false
}

/// The effects declared on `node` and the elements around it, which see its keys as they bubble
/// up, and the first reservation among them; `None` when none of them declares any.
fn declared_around(tree: &Tree, node: &UiNode) -> Option<(Vec<Effect>, Option<Reserved>)> {
    let mut effects: Vec<Effect> = Vec::new();
    let mut declared = false;
    let mut reserved = None;
    let mut at = Some(node);
    while let Some(n) = at {
        if let Some(list) = &n.effects {
            declared = true;
            effects.extend(list.iter().copied());
        }
        reserved = reserved.or(n.reserved);
        at = n.parent.and_then(|p| tree.get(p));
    }
    effects.sort();
    effects.dedup();
    declared.then_some((effects, reserved))
}

/// What a drop on `node` does: on it and each element around it, the effects it declares for a
/// drop, else those of its actions; `None` when none of them declares anything.
fn drops_around(tree: &Tree, node: &UiNode) -> Option<(Vec<Effect>, Option<Reserved>)> {
    let mut effects: Vec<Effect> = Vec::new();
    let mut declared = false;
    let mut reserved = None;
    let mut at = Some(node);
    while let Some(n) = at {
        if let Some(list) = n.drops.as_ref().or(n.effects.as_ref()) {
            declared = true;
            effects.extend(list.iter().copied());
        }
        reserved = reserved.or(n.reserved);
        at = n.parent.and_then(|p| tree.get(p));
    }
    effects.sort();
    effects.dedup();
    declared.then_some((effects, reserved))
}

/// The effects of the element a drag of an external client ends on: the `to` element, or the
/// topmost element under the end point of an `offset` drag, with the elements around it
/// (`SPEC-0319` v8 behaviour 16c). Refused when nothing there declares an effect, or when it is
/// reserved for the user.
fn drop_effects(
    action: &Action,
    tree: &Tree,
    view: &View,
    x: f32,
    y: f32,
    grants: &Grants,
) -> Result<Vec<Effect>, UiError> {
    let Action::Drag { to, offset } = action else {
        return Ok(Vec::new());
    };
    let target = match (to, offset) {
        (Some(l), _) => {
            let l = Locator::from_json(l)?;
            Some(one_now(&l, tree, view)?)
        }
        (None, Some(o)) => tree.topmost_at(x + o.x, y + o.y).map(|n| n.id),
        (None, None) => None,
    };
    let Some(n) = target.and_then(|id| tree.get(id)) else {
        return Err(UiError::new(
            ErrorCode::Undeclared,
            "undeclared: nothing at the end of the drag declares what a drop there does",
            "drag onto an element that takes drops",
        ));
    };
    match drops_around(tree, n) {
        Some((_, Some(why))) => Err(UiError::new(
            ErrorCode::Reserved,
            format!(
                "reserved: a drop on {} is reserved for the user ({})",
                describe(n),
                why.name()
            ),
            "the user does this in the window; nothing was delivered",
        )),
        Some((effects, None)) => {
            if effects.contains(&Effect::Trust) {
                return Err(UiError::new(
                    ErrorCode::Reserved,
                    "reserved: trusting the project is reserved for the user (trust)",
                    "the user does this in the window; nothing was delivered",
                ));
            }
            for effect in &effects {
                if let Some(right) = effect.right()
                    && !grants.has(right)
                {
                    return Err(UiError::not_granted(right, effect.meaning()));
                }
            }
            Ok(effects)
        }
        None => Err(UiError::new(
            ErrorCode::Undeclared,
            format!(
                "undeclared: {} declares no effect for a drop, so external clients may not drop on it",
                describe(n)
            ),
            "the view must annotate the element with its effects (SPEC-0319 behaviour 35)",
        )),
    }
}

/// Delivers the next key or text of a client's `press` or `type` once the frame after the last input
/// is there, if the client may send it to the window as it is now (`SPEC-0319` v15 behaviour 56h).
fn next_step(
    p: &mut Pending,
    tree: &Tree,
    keys: &dyn Keys,
    commands: &mut Vec<Command>,
    target: &Target,
    action: &Action,
) -> Progress {
    let Phase::Steps { left, level, after } = &p.phase else {
        unreachable!("called for the steps of a press or a type");
    };
    if after.is_some_and(|f| tree.frame <= f) {
        return Progress::Wait;
    }
    let (level, input) = (*level, left[0].clone());
    let view = p.request.view();
    let target = match target {
        Target::Window => None,
        Target::Element(id) => tree.get(*id),
        Target::Locator(l) => (l.resolve(tree, &view).ok())
            .and_then(|ids| ids.first().copied())
            .and_then(|id| tree.get(id)),
    };
    let focus = tree.around_focus();
    // The target counts while the focus is on it, in it or around it.
    let aimed = target.filter(|n| match focus {
        Some(a) => tree.is_ancestor_or_self(a.id, n.id) || tree.is_ancestor_or_self(n.id, a.id),
        None => tree.keys_at() == KeysAt::Unknown,
    });
    let (actor, grants) = (&p.request.actor, &p.request.grants);
    let judged = security::refuse_while_reserved_modal(actor, tree).and_then(|()| match action {
        Action::Press { .. } => {
            let Input::Key(key) = &input else {
                unreachable!("a press has keys only");
            };
            key_facts(&key.to_text(), keys, tree, aimed)
                .and_then(|facts| authorize(actor, action, aimed, &facts, grants))
        }
        // The text goes to what has the focus: the field, or what took it from the field.
        _ => match (target, aimed, focus) {
            (None, ..) => Err(UiError::new(
                ErrorCode::Stale,
                "stale: the field went before the text was typed",
                "take a snapshot; nothing was delivered",
            )),
            (Some(_), None, Some(other)) => {
                let text = KeyPress {
                    modifiers: Vec::new(),
                    key: "text".into(),
                };
                let around = declared_around(tree, other);
                let facts: Vec<_> = (around.into_iter())
                    .map(|(effects, reserved)| (text.clone(), Some(effects), reserved))
                    .collect();
                authorize(actor, action, Some(other), &facts, grants)
            }
            (Some(n), ..) => authorize(actor, action, Some(n), &[], grants),
        },
    });
    match judged {
        Ok(more) => {
            p.effects.extend(more);
            p.effects.sort();
            p.effects.dedup();
        }
        Err(e) => return Progress::Done(Err(e)),
    }
    p.sent.push(step_name(&input));
    if let Phase::Steps { left, after, .. } = &mut p.phase {
        left.remove(0);
        *after = Some(tree.frame);
        if left.is_empty() {
            p.phase = Phase::Delivered { frame: tree.frame };
        }
    }
    commands.push(Command::Deliver {
        op: p.id,
        window: p.window,
        inputs: vec![input],
        level,
        origin: p.request.actor.origin(),
    });
    Progress::Wait
}

/// Judges the action of an external client once more at the end of its highlight, by the window as
/// it is now: what refuses it when it is planned refuses it here too (`SPEC-0319` v23 behaviour
/// 56h).
fn still_allowed(p: &Pending, tree: &Tree, action: &Action, force: bool) -> Result<(), UiError> {
    let Phase::Highlight {
        inputs,
        element,
        lands,
        ..
    } = &p.phase
    else {
        return Ok(());
    };
    let (actor, grants) = (&p.request.actor, &p.request.grants);
    security::refuse_while_reserved_modal(actor, tree)?;
    let node = element.and_then(|id| tree.get(id));
    let gone = |what: &str| {
        UiError::new(
            ErrorCode::Stale,
            format!("stale: {what} before the input was delivered"),
            "take a snapshot; nothing was delivered",
        )
    };
    // The keys of a press without a click are judged one by one, by what has the focus.
    let clicks = !inputs.iter().all(|i| matches!(i, Input::Key(_)));
    if element.is_some() && node.is_none() && clicks {
        return Err(gone("the element went"));
    }
    if clicks {
        authorize(actor, action, node, &[], grants)?;
    }
    let (Some(n), Some((_, at))) = (node, *lands) else {
        return Ok(());
    };
    let chosen = force || chosen_point(action).is_some();
    authorize_receivers(actor, &pressed(action), tree, n, at, chosen, grants)?;
    if let Action::Drag { to, .. } = action {
        let view = p.request.view();
        drop_effects(action, tree, &view, at.0, at.1, grants)?;
        let end = inputs.iter().rev().find_map(|i| match i {
            Input::PointerUp { x, y, .. } => Some((*x, *y)),
            _ => None,
        });
        if let (Some(l), Some((x, y))) = (to, end) {
            let id = one_now(&Locator::from_json(l)?, tree, &view)?;
            let there = tree.get(id).and_then(|n| n.visible_bounds);
            if !there.is_some_and(|b| b.contains(x, y)) {
                return Err(gone("the element to drop on moved"));
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn act(
    p: &mut Pending,
    tree: &Tree,
    now: Instant,
    keys: &dyn Keys,
    commands: &mut Vec<Command>,
    target: &Target,
    action: &Action,
    level: Option<Level>,
    force: bool,
) -> Progress {
    let view = p.request.view();
    match p.phase {
        Phase::Delivered { frame } => {
            if tree.frame <= frame {
                return Progress::Wait;
            }
            let mut result = json!({
                "element": p.element,
                "level": level.unwrap_or_else(|| action.default_level()),
                "inputs": p.inputs.len(),
                "waited_ms": waits_json(p),
                "effects": p.effects,
                "focused": tree.focused().map(|n| ElementInfo::of(tree, n, &view)),
            });
            if p.element.is_none() {
                result.as_object_mut().map(|o| o.remove("element"));
            }
            return Progress::Done(Ok(result));
        }
        Phase::Highlight { until, .. } => {
            if now < until {
                return Progress::Wait;
            }
            if let Err(e) = still_allowed(p, tree, action, force) {
                return Progress::Done(Err(e));
            }
            let Phase::Highlight { inputs, level, .. } =
                std::mem::replace(&mut p.phase, Phase::Delivered { frame: tree.frame })
            else {
                unreachable!("checked above");
            };
            p.before = Some(tree.clone());
            let mut inputs = inputs;
            if matches!(action, Action::Press { .. } | Action::Type { .. }) {
                // The click that moves the focus goes first, alone.
                let (left, click): (Vec<Input>, Vec<Input>) = (inputs.into_iter())
                    .partition(|i| matches!(i, Input::Key(_) | Input::Text { .. }));
                inputs = click;
                if left.is_empty() {
                    return Progress::Wait;
                }
                let after = (!inputs.is_empty()).then_some(tree.frame);
                p.phase = Phase::Steps { left, level, after };
                if inputs.is_empty() {
                    return next_step(p, tree, keys, commands, target, action);
                }
                p.sent.push(step_name(&inputs[0]));
            } else {
                p.sent.push(format!("`{}`", action.verb()));
            }
            commands.push(Command::Deliver {
                op: p.id,
                window: p.window,
                inputs,
                level,
                origin: p.request.actor.origin(),
            });
            return Progress::Wait;
        }
        Phase::Steps { .. } => return next_step(p, tree, keys, commands, target, action),
        Phase::Waiting => {}
    }
    let dt = p
        .last_eval
        .map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
    let fail = |p: &mut Pending, check: Check, err: UiError| -> Progress {
        *p.waits.entry(check).or_default() += dt;
        if now >= p.deadline {
            let waited: Vec<String> = p
                .waits
                .iter()
                .map(|(c, d)| format!("{} {} ms", c.name(), ms(*d)))
                .collect();
            let mut err = err;
            err.message = format!(
                "{} (deadline of {} ms passed; waited: {})",
                err.message,
                ms(p.deadline.saturating_duration_since(p.started)),
                waited.join(", ")
            );
            Progress::Done(Err(err))
        } else {
            Progress::Wait
        }
    };
    // Resolve the target again on every frame.
    let node: Option<&UiNode> = match target {
        Target::Window => None,
        Target::Element(id) => match tree.get(*id) {
            Some(n) => Some(n),
            None => {
                return Progress::Done(Err(UiError::new(
                    ErrorCode::Stale,
                    format!("stale: element {id} is no longer in the window"),
                    "use a locator: locators are resolved again for every action",
                )));
            }
        },
        Target::Locator(l) => {
            let ids = match l.resolve(tree, &view) {
                Ok(ids) => ids,
                Err(e) => return Progress::Done(Err(e)),
            };
            match ids.as_slice() {
                [one] => tree.get(*one),
                [] => {
                    let err = UiError::new(
                        ErrorCode::NotFound,
                        format!("not_found: nothing matches `{}`", l.to_text()),
                        "see the closest elements, or take a snapshot",
                    )
                    .with_elements(l.closest(tree, &view));
                    return fail(p, Check::Attached, err);
                }
                many => return Progress::Done(Err(ambiguous(l, many, tree, &view))),
            }
        }
    };
    if let Some(n) = node {
        p.element = Some(ElementInfo::of(tree, n, &view));
    }
    // Rights before anything else: a refused call delivers nothing and waits for nothing. While a
    // question reserved for the user is open, nothing of an external client reaches the window.
    if let Err(e) = security::refuse_while_reserved_modal(&p.request.actor, tree) {
        return Progress::Done(Err(e));
    }
    let facts = match action {
        Action::Press { keys: text } => match key_facts(text, keys, tree, node) {
            Ok(f) => f,
            Err(e) => return Progress::Done(Err(e)),
        },
        _ => Vec::new(),
    };
    match authorize(&p.request.actor, action, node, &facts, &p.request.grants) {
        Ok(effects) => p.effects = effects,
        Err(e) => return Progress::Done(Err(e)),
    }
    let level = level.unwrap_or_else(|| action.default_level());
    let point = node.map(|n| action_point(n, action));
    // A drop does what the element it lands on declares: its effects join the drag's, and an
    // element without declared effects takes no drop of an external client (`SPEC-0319` v8
    // behaviour 16c).
    if let (Action::Drag { .. }, Some((x, y))) = (action, point)
        && p.request.actor.is_external()
    {
        match drop_effects(action, tree, &view, x, y, &p.request.grants) {
            Ok(more) => {
                p.effects.extend(more);
                p.effects.sort();
                p.effects.dedup();
            }
            Err(e) => return Progress::Done(Err(e)),
        }
    }
    for check in action.checks(force) {
        let Some(n) = node else { break };
        let info = || vec![ElementInfo::of(tree, n, &view)];
        let failed = match check {
            Check::Attached => None,
            Check::Visible => (!n.visible()).then(|| {
                UiError::new(
                    ErrorCode::NotVisible,
                    format!("not_visible: {} shows nothing", describe(n)),
                    "scroll it into view or open what contains it",
                )
            }),
            Check::Stable => {
                // Stable: the same bounds in an earlier frame than this one.
                let b = n.bounds();
                let same = matches!(p.seen, Some((_, id, ob)) if id == n.id && ob.same(&b));
                let stable = same && p.seen.is_some_and(|(f, _, _)| f < tree.frame);
                if !same {
                    p.seen = Some((tree.frame, n.id, b));
                }
                (!stable).then(|| {
                    UiError::new(
                        ErrorCode::DeadlineExceeded,
                        format!("deadline_exceeded: {} did not stop moving", describe(n)),
                        "it changed its bounds in every frame",
                    )
                })
            }
            Check::Enabled => (!n.enabled()).then(|| {
                UiError::new(
                    ErrorCode::NotEnabled,
                    format!("not_enabled: {} is disabled", describe(n)),
                    "use force: true only to test that a disabled element does nothing",
                )
            }),
            Check::Editable => (!n.editable()).then(|| {
                UiError::new(
                    ErrorCode::NotEditable,
                    format!("not_editable: {} takes no text", describe(n)),
                    "type into a text field",
                )
            }),
            Check::ReceivesEvents => {
                let (x, y) = point.unwrap_or_default();
                tree.obscuring(n.id, x, y).map(|o| {
                    UiError::new(
                        ErrorCode::Obscured,
                        format!(
                            "obscured: {} lies over {} at the action point",
                            describe(o),
                            describe(n)
                        ),
                        "close what covers it first",
                    )
                    .with_elements(vec![ElementInfo::of(tree, o, &view)])
                })
            }
        };
        if let Some(err) = failed {
            let err = if err.elements.is_empty() {
                err.with_elements(info())
            } else {
                err
            };
            return fail(p, check, err);
        }
        p.waits.entry(check).or_default();
    }
    // The rights of what receives the pointer (behaviour 35). `press` and `type` click an element
    // first that does not have the focus.
    let clicks = action.is_pointer() || node.is_some_and(|n| !tree.is_focused(n.id));
    let lands = match (node, point) {
        (Some(n), Some(at)) if clicks && level != Level::Semantic => Some((n.id, at)),
        _ => None,
    };
    if let (Some(n), Some((_, at))) = (node, lands)
        && p.request.actor.is_external()
    {
        let chosen = chosen_point(action);
        if chosen.is_some() && !n.visible_bounds.is_some_and(|b| b.contains(at.0, at.1)) {
            return Progress::Done(Err(UiError::invalid(
                "invalid: `position` lies outside the shown part of the element",
            )));
        }
        let (actor, grants) = (&p.request.actor, &p.request.grants);
        let chosen = force || chosen.is_some();
        match authorize_receivers(actor, &pressed(action), tree, n, at, chosen, grants) {
            Ok(more) => {
                p.effects.extend(more);
                p.effects.sort();
                p.effects.dedup();
            }
            Err(e) => return Progress::Done(Err(e)),
        }
    }
    let inputs = match plan(action, level, node, point, tree, &view) {
        Ok(i) => i,
        Err(e) => return Progress::Done(Err(e)),
    };
    p.inputs = inputs.clone();
    if p.request.actor.is_external() {
        commands.push(Command::Highlight {
            window: p.window,
            bounds: node.map(UiNode::bounds),
            point: point.filter(|_| action.is_pointer()),
            until: now + HIGHLIGHT,
        });
        p.phase = Phase::Highlight {
            until: now + HIGHLIGHT,
            inputs,
            level,
            element: node.map(|n| n.id),
            lands,
        };
        return Progress::Wait;
    }
    p.before = Some(tree.clone());
    commands.push(Command::Deliver {
        op: p.id,
        window: p.window,
        inputs,
        level,
        origin: p.request.actor.origin(),
    });
    p.phase = Phase::Delivered { frame: tree.frame };
    Progress::Wait
}

fn describe(n: &UiNode) -> String {
    let mut s = crate::tree::role_name(n.role());
    if let Some(name) = n.name() {
        s.push_str(&format!(" {name:?}"));
    }
    if let Some(t) = n.test_id() {
        s.push_str(&format!(" #{t}"));
    }
    s
}

/// The point the client chose for the action, relative to the element's top left.
fn chosen_point(action: &Action) -> Option<Point> {
    match action {
        Action::Click { position, .. }
        | Action::ContextClick { position, .. }
        | Action::Hover { position } => *position,
        _ => None,
    }
}

/// What the pointer does for `action`: `press` and `type` click the element once to focus it.
fn pressed(action: &Action) -> Action {
    if action.is_pointer() {
        return action.clone();
    }
    Action::Click {
        button: Button::Left,
        count: 1,
        modifiers: Vec::new(),
        position: None,
    }
}

/// The centre of the visible part, or `position` relative to the top left.
fn action_point(n: &UiNode, action: &Action) -> (f32, f32) {
    let b = n.bounds();
    match chosen_point(action) {
        Some(p) => (b.x + p.x, b.y + p.y),
        None => n.visible_bounds.unwrap_or(b).centre(),
    }
}

fn plan(
    action: &Action,
    level: Level,
    node: Option<&UiNode>,
    point: Option<(f32, f32)>,
    tree: &Tree,
    view: &View,
) -> Result<Vec<Input>, UiError> {
    let unsupported = |what: &str| {
        Err(UiError::new(
            ErrorCode::Unsupported,
            format!("unsupported: `{}` at the {what} level", action.verb()),
            "use the action's default level",
        ))
    };
    let semantic = |name: &str, value: Option<String>| -> Result<Vec<Input>, UiError> {
        let n = node.expect("semantic actions have an element");
        Ok(vec![Input::Semantic {
            element: n.id,
            action: name.to_owned(),
            value,
        }])
    };
    let (x, y) = point.unwrap_or_default();
    // Moves the focus to the element first, unless it has it.
    let focus = |out: &mut Vec<Input>| {
        if let Some(n) = node
            && !tree.is_focused(n.id)
        {
            if level == Level::Semantic {
                out.push(Input::Semantic {
                    element: n.id,
                    action: "focus".into(),
                    value: None,
                });
            } else {
                out.extend(pointer_inputs(
                    &Action::Click {
                        button: Button::Left,
                        count: 1,
                        modifiers: Vec::new(),
                        position: None,
                    },
                    x,
                    y,
                    None,
                ));
            }
        }
    };
    match (action, level) {
        (Action::Click { .. }, Level::Semantic) => semantic("click", None),
        (Action::ContextClick { .. }, Level::Semantic) => semantic("show-context-menu", None),
        (_, Level::Semantic) if action.is_pointer() => unsupported("semantic"),
        (Action::Drag { to, offset }, _) => {
            let end = match (to, offset) {
                (Some(l), _) => {
                    let l = Locator::from_json(l)?;
                    let id = one_now(&l, tree, view)?;
                    let n = tree.get(id).expect("resolved");
                    n.visible_bounds.unwrap_or_else(|| n.bounds()).centre()
                }
                (None, Some(o)) => (x + o.x, y + o.y),
                (None, None) => {
                    return Err(UiError::invalid("invalid: `drag` needs `to` or `offset`"));
                }
            };
            if level == Level::Native {
                return unsupported("native");
            }
            Ok(pointer_inputs(action, x, y, Some(end)))
        }
        (Action::Scroll { .. }, Level::Native) => unsupported("native"),
        (a, _) if a.is_pointer() => Ok(pointer_inputs(a, x, y, None)),
        (Action::Press { keys }, l) => {
            if l == Level::Native {
                return unsupported("native");
            }
            let mut out = Vec::new();
            focus(&mut out);
            out.extend(parse_keys(keys)?.into_iter().map(Input::Key));
            Ok(out)
        }
        (Action::Type { text, clear }, l) => {
            if l == Level::Native {
                return unsupported("native");
            }
            let mut out = Vec::new();
            focus(&mut out);
            if *clear {
                out.push(Input::Key(KeyPress {
                    modifiers: vec![primary()],
                    key: "a".into(),
                }));
                out.push(Input::Key(KeyPress {
                    modifiers: Vec::new(),
                    key: "backspace".into(),
                }));
            }
            out.push(Input::Text { text: text.clone() });
            Ok(out)
        }
        (Action::ScrollIntoView, _) => {
            // Shown already: nothing to do. Scrolling a hidden node needs its view's handler,
            // which GPUI 0.2.2 has no way to reach (phase 3).
            if node.is_some_and(UiNode::visible) {
                Ok(Vec::new())
            } else {
                unsupported("semantic")
            }
        }
        (_, Level::Window | Level::Native) => unsupported(if level == Level::Native {
            "native"
        } else {
            "window"
        }),
        (Action::Focus, Level::Semantic) => semantic("focus", None),
        (Action::Select, Level::Semantic) => semantic("click", None),
        (Action::Expand, Level::Semantic) => semantic("expand", None),
        (Action::Collapse, Level::Semantic) => semantic("collapse", None),
        (Action::Invoke, Level::Semantic) => semantic("click", None),
        (Action::ShowContextMenu, Level::Semantic) => semantic("show-context-menu", None),
        (Action::Increment, Level::Semantic) => semantic("increment", None),
        (Action::Decrement, Level::Semantic) => semantic("decrement", None),
        (Action::SetValue { value }, Level::Semantic) => semantic("set-value", Some(value.clone())),
        (_, Level::Semantic) => unsupported("semantic"),
    }
}
