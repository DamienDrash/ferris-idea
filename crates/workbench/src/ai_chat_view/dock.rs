//! The request dock of the AI Chat window (`SPEC-0363` behaviours 23–32, 34, 35): what the shown
//! session needs of the person — approvals, a sign-in, a question, Claude Code waiting in its
//! terminal — in a fixed region directly above the status line and the composer, at most half the
//! window high, its body scrolling inside while the heading and the buttons stay in view.
//!
//! Approvals are named by the ACP option kind, never by the agent's labels; `allow_always` is never
//! offered; Allow once and the sign-in methods carry `Effect::Trust` and ignore clicks for 700 ms
//! after the shown request changed (a filling bar says why); several requests are paged oldest
//! first, the shown one kept by its number.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_ai::presence_check::{self, PresenceAction, PresenceCheck, PresenceOutcome};
use ferris_idea_core::KeyboardApproval;

use ferris_idea_core::agent_host::{AgentSnapshot, Choice, PendingPermission};
use ferris_idea_core::ai_sessions::{Kind, Status};
use ferris_idea_i18n::protected;
use gpui::{
    AnyElement, BackgroundExecutor, ClipboardItem, Context, Div, Entity, FocusHandle, FontWeight,
    KeyDownEvent, Stateful, Window, div, prelude::*, px,
};

use super::keyboard_approval::{NOT_ENTER, NOT_FROM_KEYBOARD, POINTER_ONLY};
use super::sessions::CLAUDE_START;
use super::{AiChatEvent, AiChatView};
use crate::agents_view::{AgentsEvent, CARD_LINES, clean, readable};
use crate::editor_view::EditorView;
use crate::palette::{Palette, Status as Tone};
use crate::semantics::{Annotated, AxAction, EDITING, Effect, KeyDoes, Role, Semantics};
use crate::tips::Tipped;
use crate::workbench_view::c;

/// How long Allow once and the sign-in methods ignore clicks after the shown request changed
/// (behaviour 28).
pub const ARMING: Duration = Duration::from_millis(700);

/// The sign-in methods shown before "More ways" (behaviour 31).
const METHODS_SHOWN: usize = 3;

/// What the dock remembers between frames.
pub(super) struct Dock {
    /// The request shown per session (behaviour 24).
    shown: HashMap<String, u64>,
    /// What the dock showed when last drawn, and since when (behaviour 28).
    key: String,
    armed_at: Instant,
    /// The one source of the time that the delays of behaviours 28 and 30 are measured with: the
    /// system's clock in the product. Only gpui's test platform has a clock that can be moved, and
    /// it is compiled for tests alone (its feature `test-support` is a dev-dependency).
    clock: BackgroundExecutor,
    /// The request whose "Tell why" field is open, and the field.
    why: Option<(String, u64)>,
    why_field: Entity<EditorView>,
    /// The request under which the standing-approval note stands, per session (behaviour 27).
    noted: HashMap<String, u64>,
    /// Details of the sign-in or the question are open; the other sign-in methods are shown.
    pub(super) details: bool,
    more_ways: bool,
    /// Why a click did nothing.
    pub(super) note: Option<String>,
    /// The muted transcript lines of errors per session: after which entry, and the line; the
    /// errors already noted, by session and the time the error began (behaviour 33).
    pub(super) failed: HashMap<String, Vec<(u64, String)>>,
    pub(super) noted_errors: std::collections::HashSet<(String, u64)>,
    pub(super) focus: FocusHandle,
    /// The focus handles of the controls with `Effect::Trust` by test id, what each presses, the
    /// one focused and since when, and the one armed by Space and when (behaviour 30).
    trust_keys: HashMap<String, FocusHandle>,
    trust_targets: HashMap<String, TrustTarget>,
    /// The other buttons of a waiting request, by test id, and all of them in Tab order as drawn
    /// (behaviour 69).
    plain_keys: HashMap<String, FocusHandle>,
    stops: Vec<FocusHandle>,
    key_focus: Option<(String, Instant)>,
    key_armed: Option<(String, Instant)>,
    /// The operating system's presence check (tests put a scripted one in), and whether it is
    /// asking now.
    pub(super) presence: Arc<dyn PresenceCheck>,
    asking: bool,
}

/// What a control with `Effect::Trust` presses, and the action the system check names.
#[derive(Clone)]
enum TrustTarget {
    Allow {
        request: u64,
        option: String,
        action: String,
    },
    SignIn {
        method: String,
        action: String,
    },
    /// The address the agent asks to open for its sign-in (`SPEC-0348` v5.3 behaviour 44).
    OpenUrl {
        url: String,
        action: String,
    },
}

impl TrustTarget {
    fn action(&self) -> &str {
        match self {
            Self::Allow { action, .. }
            | Self::SignIn { action, .. }
            | Self::OpenUrl { action, .. } => action,
        }
    }
}

impl Dock {
    pub(super) fn new<T>(cx: &mut Context<T>) -> Self {
        Self {
            shown: HashMap::new(),
            key: String::new(),
            armed_at: cx.background_executor().now(),
            clock: cx.background_executor().clone(),
            why: None,
            why_field: cx.new(EditorView::field),
            noted: HashMap::new(),
            details: false,
            more_ways: false,
            note: None,
            failed: HashMap::new(),
            noted_errors: Default::default(),
            focus: cx.focus_handle(),
            trust_keys: HashMap::new(),
            trust_targets: HashMap::new(),
            plain_keys: HashMap::new(),
            stops: Vec::new(),
            key_focus: None,
            key_armed: None,
            presence: presence_check::system(),
            asking: false,
        }
    }

    /// The focus is on a Trust control.
    pub(super) fn on_trust(&self, window: &Window) -> bool {
        self.trust_keys.values().any(|h| h.is_focused(window))
    }

    /// The focus handle of the Trust control `id` (a Tab stop in every setting, behaviour 69).
    fn trust_handle<T>(&mut self, id: &str, cx: &mut Context<T>) -> FocusHandle {
        self.trust_keys
            .entry(id.to_owned())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// The next Tab stop of the waiting request: a button that Space or Enter presses.
    fn plain_stop<T>(&mut self, id: &str, cx: &mut Context<T>) -> FocusHandle {
        let handle = self
            .plain_keys
            .entry(id.to_owned())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        self.stops.push(handle.clone());
        handle
    }

    /// Whether Space armed control `id` (its label asks for the second Space).
    fn key_armed(&self, id: &str) -> bool {
        self.key_armed
            .as_ref()
            .is_some_and(|(i, at)| i == id && self.since(*at) < super::keyboard_approval::ARMED_FOR)
    }

    /// The request shown whose Allow once can be pressed now.
    pub(super) fn allowable(&self) -> Option<&str> {
        let allow = |t: &TrustTarget| matches!(t, TrustTarget::Allow { .. });
        // The part behind `@` is the size of the window.
        let request = self.key.split('@').next().unwrap_or_default();
        (self.armed() && self.trust_targets.values().any(allow)).then_some(request)
    }

    fn armed(&self) -> bool {
        self.since(self.armed_at) >= ARMING
    }

    /// The time passed since `at` by the dock's clock.
    fn since(&self, at: Instant) -> Duration {
        self.clock.now().saturating_duration_since(at)
    }
}

/// Whether a click on a Trust control came from the pointer. The toolkit also makes one when Space
/// or Enter is released on a focused button; that key was judged by [`AiChatView::trust_key`]
/// already, and its release must not approve what the setting refuses (behaviour 30).
fn by_pointer(event: &gpui::ClickEvent) -> bool {
    !matches!(event, gpui::ClickEvent::Keyboard(_))
}

/// What the shown session asks of the person.
enum Ask {
    Approval(AgentSnapshot),
    SignIn(AgentSnapshot),
    Question(String),
    Terminal(String),
    /// An error in words with its fix and Details (behaviour 33).
    Error(AgentSnapshot),
}

/// The question as the dock shows it before Details (behaviour 32): up to three lines, but the
/// question line and every answer offered after it always (hand test 221 finding k); and how
/// many lines are left out.
fn question_lines(text: &str) -> (String, usize) {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    if lines.len() <= 3 {
        return (lines.join("\n"), 0);
    }
    let option = |l: &str| ferris_idea_core::agent_host::is_option_line(l.trim());
    // Where the answers offered at the end begin, and the line asking before them.
    let mut first = lines.len();
    while first > 0 && (option(lines[first - 1]) || lines[first - 1].trim().is_empty()) {
        first -= 1;
    }
    if first < lines.len() && first > 0 {
        first -= 1;
    } else if first == lines.len() && lines[first - 1].trim_end().ends_with('?') {
        // No answers offered: the question at the end still stands.
        first -= 1;
    }
    let tail = &lines[first..];
    let head = 3usize.saturating_sub(tail.len()).min(first);
    let shown: Vec<&str> = lines[..head].iter().chain(tail).copied().collect();
    (shown.join("\n"), first - head)
}

/// Agent words as they may be drawn.
fn masked(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(&clean(text)).0
}

/// The lines of a proposed edit with their numbers: removed lines by the old number, added and
/// unchanged ones by the new (behaviour 25).
pub fn numbered_diff(old: Option<&str>, new: &str) -> Vec<(usize, char, String)> {
    let unified = ferris_idea_core::agent_turns::unified_diff("", old.unwrap_or(""), new);
    let (mut a, mut b) = (0usize, 0usize);
    let mut out = Vec::new();
    for l in unified.lines().skip(2) {
        if let Some(h) = l.strip_prefix("@@ ") {
            let num = |sign: char| {
                h.split_whitespace()
                    .find_map(|p| p.strip_prefix(sign))
                    .and_then(|p| p.split(',').next())
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(1)
            };
            a = num('-');
            b = num('+');
            continue;
        }
        let (sign, text) = l.split_at(l.chars().next().map_or(0, char::len_utf8));
        match sign {
            "-" => {
                out.push((a, '−', text.to_owned()));
                a += 1;
            }
            "+" => {
                out.push((b, '+', text.to_owned()));
                b += 1;
            }
            _ => {
                out.push((b, ' ', text.to_owned()));
                a += 1;
                b += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod question_tests {
    use super::question_lines;

    /// Hand test 221 finding k: every answer offered stands in the card, with its question.
    #[test]
    fn every_option_is_shown() {
        let ask = "Which file name do you want?\n[1] (Recommended) ht222.txt\n[2] ht221-2.txt\n[3] second.txt";
        assert_eq!(question_lines(ask), (ask.to_owned(), 0));
        let long = format!("I looked around.\nTwo folders.\nThree files.\n\n{ask}\n");
        assert_eq!(
            question_lines(&long),
            (ask.to_owned(), 4),
            "the prose goes behind Details, never an option"
        );
        let short = "One.\nWhich?\n- a";
        assert_eq!(question_lines(short), (short.to_owned(), 0));
        let prose = "line 1\nline 2\nline 3\nline 4\nline 5?";
        assert_eq!(
            question_lines(prose),
            ("line 1\nline 2\nline 5?".to_owned(), 2)
        );
        let mixed = "Done the first part.\nPick one:\n- a\n- b";
        assert_eq!(question_lines(mixed), ("Pick one:\n- a\n- b".to_owned(), 1));
    }
}

fn counts(lines: &[(usize, char, String)]) -> (usize, usize) {
    lines.iter().fold((0, 0), |(p, m), (_, s, _)| match s {
        '+' => (p + 1, m),
        '−' => (p, m + 1),
        _ => (p, m),
    })
}

fn node(role: Role, name: impl Into<String>, id: impl Into<String>) -> Semantics {
    Semantics::new(role).name(name.into()).test_id(id.into())
}

fn button_node(name: &str, id: &str, effect: Effect) -> Semantics {
    node(Role::Button, name, id)
        .action(AxAction::Click)
        .effects(&[effect])
}

impl AiChatView {
    /// What the shown session asks of the person, if anything.
    fn dock_ask(&self) -> Option<Ask> {
        if self.shown == self.chat_id || self.shown == CLAUDE_START {
            return None;
        }
        let session = self.shown_entry()?;
        if session.kind == Kind::ClaudeCode {
            let s = ferris_idea_core::terminal_agents::shared(&self.root).snapshot(&self.shown)?;
            return s.needs_person().then(|| Ask::Terminal(s.detail.clone()));
        }
        let s = self.sessions_registry.host().snapshot(&self.shown).ok()?;
        if session.status == Status::Error && session.needs_you {
            return Some(Ask::Error(s));
        }
        if s.exited {
            return None;
        }
        if !s.pending_approvals.is_empty() {
            return Some(Ask::Approval(s));
        }
        if s.signing.is_some() || s.needs_sign_in {
            return Some(Ask::SignIn(s));
        }
        if session.status == Status::NeedsInput {
            let last = self
                .agents
                .as_ref()
                .and_then(|_| {
                    self.sessions_registry
                        .host()
                        .read(&self.shown, s.output_seq.saturating_sub(50), 50)
                        .ok()
                })
                .and_then(|(_, e, _)| e.into_iter().rev().find(|e| e.kind == "message"))
                .map(|e| e.text);
            return Some(Ask::Question(last.unwrap_or(s.detail)));
        }
        None
    }

    /// The shown request of `s`: the one kept for the session, else the oldest.
    fn shown_request<'a>(&self, s: &'a AgentSnapshot) -> (usize, &'a PendingPermission) {
        let want = self.dock.shown.get(&s.id).copied();
        let at = s
            .pending_approvals
            .iter()
            .position(|p| Some(p.request) == want)
            .unwrap_or(0);
        (at, &s.pending_approvals[at])
    }

    /// Whether the keyboard focus is in the dock (tests, F2).
    pub fn focus_in_dock(&self, window: &Window, cx: &gpui::App) -> bool {
        self.dock.focus.contains_focused(window, cx)
    }

    /// Moves the focus to the dock (F2, a needs-you row; never to Allow, behaviour 30).
    pub fn focus_dock(&self, window: &mut Window, cx: &mut gpui::App) {
        window.focus(&self.dock.focus, cx);
    }

    /// Moves the keyboard focus to the Trust control `id` (Allow once, a sign-in method), as Tab
    /// does; whether it is drawn (tests, assistive technology).
    pub fn focus_trust_control(&self, id: &str, window: &mut Window, cx: &mut gpui::App) -> bool {
        self.dock
            .trust_keys
            .get(id)
            .map(|h| window.focus(h, cx))
            .is_some()
    }

    /// Uses `check` as the operating system's presence check (window tests use a scripted one).
    pub fn set_presence_check(&mut self, check: Arc<dyn PresenceCheck>) {
        self.dock.presence = check;
    }

    /// Shows the previous (`-1`) or next (`1`) request of the shown session (behaviour 24).
    pub fn page_dock(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Ok(s) = self.sessions_registry.host().snapshot(&self.shown) else {
            return;
        };
        let n = s.pending_approvals.len();
        if n < 2 {
            return;
        }
        let (at, _) = self.shown_request(&s);
        let to = (at as isize + delta).clamp(0, n as isize - 1) as usize;
        self.dock
            .shown
            .insert(s.id.clone(), s.pending_approvals[to].request);
        cx.notify();
    }

    /// The stops of Tab, the message field first and the buttons of a waiting request last
    /// (behaviour 69).
    pub(super) fn tab_stops(&self, cx: &gpui::App) -> Vec<FocusHandle> {
        let mut stops = vec![self.home(cx)];
        // Show at the refusal of one more plan session (`SPEC-0368` behaviour 32).
        stops.extend(self.plan_limit_stop(cx));
        if self.shown != self.chat_id
            && let Some(a) = &self.agents
        {
            stops.extend(if self.shown == CLAUDE_START {
                a.read(cx).card_stops(cx)
            } else {
                a.read(cx).picker_stops()
            });
        }
        let m = &self.menu;
        stops.extend([m.switcher.clone(), m.new.clone(), m.more.clone()]);
        if self.can_attach(cx) {
            stops.push(self.menu.attach.clone());
        }
        if self.shown != self.chat_id {
            stops.extend(self.dock.stops.iter().cloned());
        } else if super::not_ready(cx).is_some() {
            stops.push(self.menu.fix.clone());
        }
        stops
    }

    /// The dock's keys with the focus in it: ⌥← / ⌥→ page; in the reason field Enter sends and
    /// Escape cancels. Whether the key was taken.
    pub(super) fn dock_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let other = k.modifiers.alt || k.modifiers.control || k.modifiers.platform;
        let chat = self.shown == self.chat_id;
        if k.key == "tab" && !other {
            // Round the message field, the controls that follow it and the header's buttons;
            // between those and the field are a waiting request's buttons or, with nothing
            // waiting, the transcript's rows (behaviour 69).
            let stops = self.tab_stops(cx);
            let last = stops.len() - 1;
            let waiting = if chat { 0 } else { self.dock.stops.len() };
            let to = match stops.iter().position(|h| h.is_focused(window)) {
                // From the dock itself or the transcript: the request's buttons.
                None if waiting == 0 => return false,
                None if k.modifiers.shift => last,
                None => stops.len() - waiting,
                Some(at) => {
                    let to_rows = if k.modifiers.shift { 0 } else { last };
                    if at == to_rows && !chat && waiting == 0 && self.enter_rows(window, cx) {
                        return true;
                    }
                    let step = if k.modifiers.shift { last } else { 1 };
                    (at + step) % stops.len()
                }
            };
            window.focus(&stops[to], cx);
            cx.notify();
            return true;
        }
        if self.dock.why.is_some() && self.dock.why_field.read(cx).focus().is_focused(window) {
            match k.key.as_str() {
                "enter" if !k.modifiers.shift => self.send_reason(cx),
                "escape" => {
                    self.dock.why = None;
                    cx.notify();
                }
                _ => return false,
            }
            return true;
        }
        if !self.dock.focus.contains_focused(window, cx) {
            return false;
        }
        let focused = self
            .dock
            .trust_keys
            .iter()
            .find(|(_, h)| h.is_focused(window))
            .map(|(i, _)| i.clone());
        if let Some(id) = focused
            && self.trust_key(&id, event, cx)
        {
            return true;
        }
        match (k.key.as_str(), k.modifiers.alt) {
            ("left", true) => self.page_dock(-1, cx),
            ("right", true) => self.page_dock(1, cx),
            _ => return false,
        }
        true
    }

    /// Escape on an open "Tell why" field (`SPEC-0363` behaviour 55 step 2): it closes and the
    /// focus goes back to the dock. Whether it was open.
    pub(super) fn cancel_reason(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.dock.why.take().is_none() {
            return false;
        }
        window.focus(&self.dock.focus, cx);
        cx.notify();
        true
    }

    /// The keyboard approval setting in effect (behaviour 30): System check only where the
    /// platform offers one, else Pointer only.
    pub(super) fn keyboard_setting(&self, cx: &gpui::App) -> KeyboardApproval {
        let set = cx
            .try_global::<crate::appearance::CurrentIdeSettings>()
            .map(|s| s.0.ai.sessions.keyboard_approval)
            .unwrap_or_default();
        if set == KeyboardApproval::SystemCheck && !self.dock.presence.availability().is_available()
        {
            return KeyboardApproval::Pointer;
        }
        set
    }

    /// A key on the focused Trust control `id` (behaviour 30). Whether it was taken.
    fn trust_key(&mut self, id: &str, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        use super::keyboard_approval::{ARMED_FOR, Key, Verdict, verdict};
        let now = self.dock.clock.now();
        let since = match &self.dock.key_focus {
            Some((i, t)) if i == id => (*t).max(self.dock.armed_at),
            _ => now,
        };
        let armed = self
            .dock
            .key_armed
            .as_ref()
            .filter(|(i, _)| i == id)
            .map(|(_, t)| *t);
        let k = &event.keystroke;
        let key = Key {
            key: &k.key,
            modified: k.modifiers.modified(),
            held: event.is_held,
            synthetic: crate::semantics::is_synthesized(),
            origin: gpui::key_origin(),
        };
        let approving = matches!(k.key.as_str(), "space" | "enter");
        match verdict(self.keyboard_setting(cx), key, since, armed, now) {
            Verdict::Nothing(None) => return approving,
            Verdict::Nothing(Some(why)) => self.dock.note = Some(words(why).into()),
            Verdict::Disarm => {
                self.dock.key_armed = None;
                self.dock.note = None;
            }
            Verdict::Arm => {
                self.dock.key_armed = Some((id.to_owned(), now));
                self.dock.note = Some(String::from(protected!("ai-dock-press-again-note")));
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(ARMED_FOR).await;
                    this.update(cx, |_, cx| cx.notify()).ok();
                })
                .detach();
            }
            Verdict::Press => {
                self.dock.key_armed = None;
                self.dock.note = None;
                if let Some(t) = self.dock.trust_targets.get(id).cloned() {
                    self.press_target(t, cx);
                }
            }
            Verdict::AskSystem => self.ask_system(id, cx),
        }
        cx.notify();
        true
    }

    /// Presses what a Trust control presses (the keyboard path; the pointer goes through the
    /// buttons' own clicks with the arming of behaviour 28).
    fn press_target(&mut self, target: TrustTarget, cx: &mut Context<Self>) {
        match target {
            TrustTarget::Allow {
                request, option, ..
            } => self.decide(request, Choice::Option(option), None, cx),
            TrustTarget::SignIn { method, .. } => {
                if let Err(e) = self.sessions_registry.host().sign_in(&self.shown, &method) {
                    self.dock.note = Some(e);
                }
            }
            TrustTarget::OpenUrl { url, .. } => cx.open_url(&url),
        }
    }

    /// Opens the system's presence check naming the action of control `id` off the UI thread;
    /// only a confirmed check for the request still shown presses it (behaviour 30).
    fn ask_system(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(target) = self.dock.trust_targets.get(id).cloned() else {
            return;
        };
        let Some(action) = PresenceAction::new(target.action()) else {
            return;
        };
        if self.dock.asking {
            return;
        }
        self.dock.asking = true;
        self.dock.note = Some(String::from(protected!("ai-dock-check-confirm")));
        let check = self.dock.presence.clone();
        let key = self.dock.key.clone();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move { presence_check::ask(&*check, &action) })
                .await;
            this.update(cx, |this, cx| {
                this.dock.asking = false;
                this.dock.note = match outcome {
                    PresenceOutcome::Confirmed if this.dock.key == key => {
                        this.press_target(target, cx);
                        None
                    }
                    PresenceOutcome::Confirmed => {
                        Some(String::from(protected!("ai-dock-check-changed")))
                    }
                    PresenceOutcome::Refused => {
                        Some(String::from(protected!("ai-dock-check-refused")))
                    }
                    PresenceOutcome::Cancelled => {
                        Some(String::from(protected!("ai-dock-check-cancelled")))
                    }
                    PresenceOutcome::Failed(why) => {
                        Some(String::from(protected!("ai-dock-check-failed", why = why)))
                    }
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Allow once of `request` (behaviours 28, 29): ignored while the dock arms.
    fn allow(&mut self, request: u64, option: String, cx: &mut Context<Self>) {
        if !self.dock.armed() {
            self.dock.note = Some(String::from(protected!("ai-dock-allow-inactive")));
            cx.notify();
            return;
        }
        self.decide(request, Choice::Option(option), None, cx);
    }

    fn decide(
        &mut self,
        request: u64,
        choice: Choice,
        reason: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let id = self.shown.clone();
        if let Err(e) = self
            .sessions_registry
            .host()
            .respond_as(&id, request, choice, reason, None)
        {
            self.dock.note = Some(e);
        } else {
            self.dock.why = None;
            self.dock.shown.remove(&id);
        }
        self.look(cx);
        cx.notify();
    }

    /// Don't allow and send (behaviour 27): the rejection goes at once, the reason after the turn.
    fn send_reason(&mut self, cx: &mut Context<Self>) {
        let Some((_, request)) = self.dock.why.clone() else {
            return;
        };
        let Ok(s) = self.sessions_registry.host().snapshot(&self.shown) else {
            return;
        };
        let Some(option) = s
            .pending_approvals
            .iter()
            .find(|p| p.request == request)
            .and_then(reject_option)
        else {
            return;
        };
        let reason = self.dock.why_field.read(cx).state.buffer.text();
        self.dock.why_field.update(cx, |f, cx| f.set_text("", cx));
        self.decide(
            request,
            Choice::Option(option.0),
            Some(reason.trim()).filter(|r| !r.is_empty()),
            cx,
        );
    }

    pub(super) fn sign_in(&mut self, method: String, cx: &mut Context<Self>) {
        if !self.dock.armed() {
            self.dock.note = Some(String::from(protected!("ai-dock-button-inactive")));
            cx.notify();
            return;
        }
        if let Err(e) = self.sessions_registry.host().sign_in(&self.shown, &method) {
            self.dock.note = Some(e);
        }
        cx.notify();
    }

    /// Opens the address the agent asked for in the system browser, on the person's click only
    /// (`SPEC-0348` v5.3 behaviour 44, `SPEC-0363` v1.3 behaviour 31).
    fn open_sign_in_page(&mut self, url: String, cx: &mut Context<Self>) {
        if !self.dock.armed() {
            self.dock.note = Some(String::from(protected!("ai-dock-button-inactive")));
        } else {
            cx.open_url(&url);
            self.dock.note = Some(String::from(protected!("ai-dock-opened")));
        }
        cx.notify();
    }

    /// The dock as drawn now ([`Self::draw_dock`]). A button that had the keys and is gone, since its
    /// request was answered, hands them back to the composer.
    pub(super) fn dock(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let on_button = |v: &Self, w: &Window| v.dock.stops.iter().any(|h| h.is_focused(w));
        let had = on_button(self, window);
        self.dock.stops.clear();
        let drawn = self.draw_dock(window, cx);
        if had && !on_button(self, window) {
            window.focus(&self.focus(cx), cx);
        }
        drawn
    }

    /// The dock of the shown session, or nothing (it then takes no space, behaviour 23).
    fn draw_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ask = self.dock_ask();
        let size = window.viewport_size();
        let key = match &ask {
            None => String::new(),
            Some(Ask::Approval(s)) => format!("{}/r{}", s.id, self.shown_request(s).1.request),
            Some(Ask::SignIn(s)) => format!(
                "{}/sign/{:?}/{:?}/{:?}",
                s.id,
                s.signing,
                s.sign_in_failure.as_ref().map(|f| &f.0),
                s.open_request.as_ref().map(|r| (&r.url, r.time))
            ),
            Some(Ask::Question(_)) => format!("{}/q", self.shown),
            Some(Ask::Terminal(_)) => format!("{}/t", self.shown),
            Some(Ask::Error(_)) => format!("{}/e", self.shown),
        };
        // A change of the shown request, or a resize that moves the buttons, arms again.
        let key = format!(
            "{key}@{:.0}x{:.0}",
            f32::from(size.width),
            f32::from(size.height)
        );
        if key != self.dock.key {
            self.dock.key = key;
            self.dock.armed_at = self.dock.clock.now();
            self.dock.note = None;
            self.dock.details = false;
            self.dock.more_ways = false;
            self.dock.key_armed = None;
            self.dock.trust_targets.clear();
            cx.spawn(async move |this, cx| {
                for _ in 0..8 {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            })
            .detach();
        }
        let focused = self
            .dock
            .trust_keys
            .iter()
            .find(|(_, h)| h.is_focused(window))
            .map(|(i, _)| i.clone());
        if focused.as_ref() != self.dock.key_focus.as_ref().map(|(i, _)| i) {
            self.dock.key_focus = focused.map(|i| (i, self.dock.clock.now()));
        }
        let ask = ask?;
        let name = self
            .shown_entry()
            .map_or_else(|| self.shown.clone(), |s| masked(&s.name));
        let p = Palette::current();
        let error = matches!(ask, Ask::Error(_));
        let persons = matches!(ask, Ask::Approval(_) | Ask::SignIn(_));
        let (heading, warn, body, footer) = match ask {
            Ask::Error(s) => self.error_parts(&s, cx)?,
            Ask::Approval(s) => self.approval(&s, &name, cx),
            Ask::SignIn(s) => self.sign_in_parts(&s, &name, cx),
            Ask::Question(text) => {
                let text = readable(&masked(&text))
                    .full
                    .lines()
                    .map(|l| {
                        crate::ai_markdown::plain(&crate::ai_markdown::agent_runs(l, &self.root))
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                let (short, left_out) = question_lines(&text);
                let long = left_out > 0;
                let shown: String = if self.dock.details || !long {
                    text.clone()
                } else {
                    short
                };
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .relative()
                            .semantics(node(Role::Label, shown.clone(), "ai-dock-question"))
                            .child(shown),
                    )
                    .when(long, |d| {
                        d.child(div().flex().child(self.details_toggle(cx)))
                    });
                let footer = div()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(String::from(protected!("ai-dock-type-answer")));
                (
                    String::from(protected!("ai-dock-asks-you", name = name)),
                    false,
                    body,
                    footer,
                )
            }
            Ask::Terminal(text) => {
                let id = self.shown.clone();
                let text = readable(&masked(&text)).summary;
                let body = div()
                    .relative()
                    .semantics(node(Role::Label, text.clone(), "ai-dock-terminal-text"))
                    .child(text);
                let footer = div().flex().child(
                    crate::metrics::button(
                        "ai-dock-show-terminal",
                        String::from(protected!("ai-dock-show-terminal")),
                        true,
                    )
                    .relative()
                    .semantics(button_node(
                        protected!("ai-dock-show-terminal").as_str(),
                        "ai-dock-show-terminal",
                        Effect::None,
                    ))
                    .on_click(cx.listener(
                        move |_, _: &gpui::ClickEvent, _, cx| {
                            cx.emit(AiChatEvent::Agents(AgentsEvent::ShowTerminal(id.clone())))
                        },
                    )),
                );
                (
                    String::from(protected!("ai-dock-terminal-waits")),
                    false,
                    body,
                    footer,
                )
            }
        };
        let body = body.when(persons, |d| d.children(crate::language::own_words()));
        let note = self.dock.note.clone();
        Some(
            div()
                .id("ai-dock")
                .track_focus(&self.dock.focus)
                .relative()
                .semantics(node(Role::Region, heading.clone(), "ai-dock"))
                .flex_none()
                .w_full()
                .min_w_0()
                .max_h(size.height * 0.5)
                .flex()
                .flex_col()
                .gap_1()
                .pl_3()
                .pr_3()
                .py_2()
                .border_t_1()
                .border_color(c(p.separator))
                .bg(c(p.island))
                .child(
                    // The waiting bar on the left (behaviour 23).
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(3.))
                        .bg(c(if error {
                            p.status_text(Tone::Error)
                        } else {
                            p.accent
                        })),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_weight(FontWeight::SEMIBOLD)
                                .when(warn, |d| d.text_color(c(p.status_text(Tone::Warning))))
                                .relative()
                                .semantics(node(Role::Heading, heading.clone(), "ai-dock-heading"))
                                .child(heading),
                        )
                        .children(self.pager(cx)),
                )
                .child(
                    div()
                        .id("ai-dock-body")
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .overflow_y_scroll()
                        .text_sm()
                        .child(body),
                )
                .child(div().flex_none().min_w_0().child(footer))
                .when_some(note, |d, n| {
                    d.child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .relative()
                            .semantics(node(Role::Status, n.clone(), "ai-dock-note"))
                            .child(n),
                    )
                })
                .into_any_element(),
        )
    }

    /// "1 of 3" with ‹ › when the shown session has several requests (behaviour 24).
    fn pager(&self, cx: &mut Context<Self>) -> Option<Div> {
        let s = self.sessions_registry.host().snapshot(&self.shown).ok()?;
        let n = s.pending_approvals.len();
        if n < 2 {
            return None;
        }
        let (at, _) = self.shown_request(&s);
        let text = String::from(protected!("ai-dock-pager", at = at + 1, n = n));
        let arrow = |id: &'static str, label: &'static str, name: String, delta: isize| {
            super::small_button(id, label)
                .relative()
                .semantics(button_node(&name, id, Effect::None))
                .on_click(
                    cx.listener(move |this, _: &gpui::ClickEvent, _, cx| this.page_dock(delta, cx)),
                )
        };
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .child(arrow(
                    "ai-dock-previous",
                    "‹",
                    String::from(protected!("ai-dock-previous")),
                    -1,
                ))
                .child(
                    div()
                        .relative()
                        .semantics(node(Role::Status, text.clone(), "ai-dock-pager"))
                        .child(text),
                )
                .child(arrow(
                    "ai-dock-next",
                    "›",
                    String::from(protected!("ai-dock-next")),
                    1,
                )),
        )
    }

    pub(super) fn details_toggle(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let open = self.dock.details;
        let label = String::from(if open {
            protected!("ai-dock-hide-details")
        } else {
            protected!("ai-dock-details")
        });
        super::small_button("ai-dock-details", label.clone())
            .relative()
            .semantics(button_node(&label, "ai-dock-details", Effect::None).expanded(open))
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                this.dock.details = !this.dock.details;
                cx.notify();
            }))
    }

    /// [`Self::details_toggle`] as the next stop of Tab (behaviour 69).
    fn details_stop(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let handle = self.dock.plain_stop("ai-dock-details", cx);
        self.details_toggle(cx)
            .track_focus(&handle)
            .focus(|s| s.border_color(c(Palette::current().ui_text)))
    }

    /// The filling bar under a button that is not active yet (behaviour 28).
    fn arming_bar(&self) -> Option<Div> {
        let spent = self.dock.since(self.dock.armed_at);
        (spent < ARMING).then(|| {
            let part = spent.as_secs_f32() / ARMING.as_secs_f32();
            div()
                .h(px(2.))
                .w_full()
                .bg(c(Palette::current().separator))
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(part))
                        .bg(c(Palette::current().accent)),
                )
        })
    }

    /// Heading, warning style, body and buttons of an approval (behaviours 25–27, 29).
    fn approval(
        &mut self,
        s: &AgentSnapshot,
        name: &str,
        cx: &mut Context<Self>,
    ) -> (String, bool, Div, Div) {
        let p = Palette::current();
        let (_, r) = self.shown_request(s);
        let r = r.clone();
        let request = r.request;
        let command =
            (r.kind == "execute").then(|| r.command.clone().unwrap_or_else(|| r.title.clone()));
        let files = r.diffs.len();
        let (heading, warn) = match r.kind.as_str() {
            "execute" => (
                String::from(protected!("ai-dock-wants-command", name = name)),
                false,
            ),
            "delete" => (
                String::from(protected!("ai-dock-wants-delete", name = name)),
                true,
            ),
            "move" => (
                String::from(protected!("ai-dock-wants-move", name = name)),
                false,
            ),
            "edit" | "" if files > 1 => (
                String::from(protected!("ai-dock-wants-edit", name = name, files = files)),
                false,
            ),
            "edit" => (
                String::from(protected!(
                    "ai-dock-wants-edit",
                    name = name,
                    files = 1_usize
                )),
                false,
            ),
            "read" => (
                String::from(protected!("ai-dock-wants-read", name = name)),
                false,
            ),
            "fetch" => (
                String::from(protected!("ai-dock-wants-fetch", name = name)),
                false,
            ),
            "search" => (
                String::from(protected!("ai-dock-wants-search", name = name)),
                false,
            ),
            _ if files > 0 => (
                String::from(protected!("ai-dock-wants-edit", name = name, files = files)),
                false,
            ),
            _ => (
                String::from(protected!("ai-dock-wants-approval", name = name)),
                false,
            ),
        };
        let calls_it = String::from(protected!(
            "ai-dock-calls-it",
            name = name,
            title = masked(&r.title)
        ));
        let mut body = div().flex().flex_col().gap_1().min_w_0().child(
            div()
                .text_xs()
                .text_color(c(p.ui_muted))
                .relative()
                .semantics(node(Role::Label, calls_it.clone(), "ai-dock-calls-it"))
                .child(calls_it),
        );
        if r.similar_refused.is_some() {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(c(p.status_text(Tone::Warning)))
                    .child(String::from(protected!("ai-dock-refused-similar"))),
            );
        }
        if let Some(cmd) = &command {
            let cmd = masked(cmd);
            let root = self.root.clone();
            let cwd = r.cwd.as_deref().map(Path::new);
            let folder = cwd.unwrap_or(&root);
            let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
            let shown = crate::chrome::tilde(folder, home.as_deref());
            let place = if folder == root {
                String::from(protected!("ai-dock-in-project", folder = shown))
            } else {
                String::from(protected!("ai-dock-in-folder", folder = shown))
            };
            let copy = cmd.clone();
            body = body
                .child(
                    div()
                        .font_family(crate::fonts::editor_family())
                        .text_xs()
                        .min_w_0()
                        .relative()
                        .semantics(node(Role::Label, cmd.clone(), "ai-dock-command"))
                        .child(cmd.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(c(p.ui_muted))
                                .relative()
                                .semantics(node(Role::Label, place.clone(), "ai-dock-folder"))
                                .child(place),
                        )
                        .child(
                            super::small_button(
                                "ai-copy-command",
                                String::from(protected!("ai-dock-copy-command")),
                            )
                            .relative()
                            .semantics(button_node(
                                protected!("ai-dock-copy-command").as_str(),
                                &format!("ai-copy-command-{request}"),
                                Effect::None,
                            ))
                            .on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                                    this.dock.note =
                                        Some(String::from(protected!("ai-dock-copied-command")));
                                    cx.notify();
                                },
                            )),
                        ),
                );
            for (i, w) in crate::command_warning_words::warnings(&cmd, cwd, &root)
                .into_iter()
                .map(String::from)
                .enumerate()
            {
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(c(p.status_text(Tone::Warning)))
                        .relative()
                        .semantics(node(Role::Label, w.clone(), format!("ai-dock-warning-{i}")))
                        .child(format!("⚠ {w}")),
                );
            }
        } else if !r.diffs.is_empty() {
            for (i, d) in r.diffs.iter().enumerate() {
                let (plus, minus) = counts(&numbered_diff(d.old_text.as_deref(), &d.new_text));
                let line = format!("{} +{plus} −{minus}", masked(&d.path));
                body = body.child(
                    div()
                        .text_xs()
                        .relative()
                        .semantics(node(Role::Label, line.clone(), format!("ai-dock-file-{i}")))
                        .child(line),
                );
            }
            let d = &r.diffs[0];
            let mut lines = numbered_diff(d.old_text.as_deref(), &d.new_text);
            let more = lines.len().saturating_sub(CARD_LINES);
            lines.truncate(CARD_LINES);
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .font_family(crate::fonts::editor_family())
                    .text_xs()
                    .relative()
                    .semantics(node(Role::Table, masked(&d.path), "ai-dock-diff"))
                    .children(lines.into_iter().map(|(n, sign, text)| {
                        let text = masked(&text);
                        let (colour, spoken) = match sign {
                            '+' => (
                                p.status_text(Tone::Success),
                                String::from(protected!(
                                    "ai-dock-line-added",
                                    n = n,
                                    text = text.as_str()
                                )),
                            ),
                            '−' => (
                                p.status_text(Tone::Error),
                                String::from(protected!(
                                    "ai-dock-line-removed",
                                    n = n,
                                    text = text.as_str()
                                )),
                            ),
                            _ => (
                                p.ui_dim,
                                String::from(protected!(
                                    "ai-dock-line-unchanged",
                                    n = n,
                                    text = text.as_str()
                                )),
                            ),
                        };
                        div()
                            .flex()
                            .gap_2()
                            .whitespace_nowrap()
                            .text_color(c(colour))
                            .relative()
                            .semantics(Semantics::new(Role::Row).name(spoken))
                            .child(
                                div()
                                    .w(px(36.))
                                    .text_color(c(p.ui_dim))
                                    .child(format!("{n:>4}")),
                            )
                            .child(format!("{sign} {text}"))
                    }))
                    .when(more > 0, |d| {
                        d.child(
                            div()
                                .text_color(c(p.ui_dim))
                                .child(String::from(protected!("ai-dock-more-lines", more = more))),
                        )
                    }),
            );
        }
        // The buttons by option kind (behaviour 27); `allow_always` is never offered.
        let allow = r.options.iter().find(|o| o.kind == "allow_once").cloned();
        let reject = reject_option(&r);
        let standing = r.options.iter().any(|o| o.kind == "allow_always");
        let scope = if command.is_some() {
            protected!("ai-dock-scope-command")
        } else if files > 0 || r.kind == "edit" {
            protected!("ai-dock-scope-edit")
        } else {
            protected!("ai-dock-scope-request")
        };
        let scope = String::from(scope);
        let mut notes = div().flex().flex_col().gap_1().child(
            div()
                .text_xs()
                .relative()
                .semantics(node(Role::Label, scope.clone(), "ai-dock-scope"))
                .child(scope),
        );
        if reject.as_ref().is_some_and(|r| r.1) {
            let line = String::from(protected!("ai-dock-may-not-ask-again", name = name));
            notes = notes.child(
                div()
                    .text_xs()
                    .relative()
                    .semantics(node(Role::Label, line.clone(), "ai-dock-scope-reject"))
                    .child(line),
            );
        }
        if standing && *self.dock.noted.entry(s.id.clone()).or_insert(request) == request {
            let line = String::from(protected!("ai-dock-standing", name = name));
            notes = notes.child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(node(Role::Label, line.clone(), "ai-dock-standing"))
                    .child(line),
            );
        }
        let label_tip = |label: &str| {
            String::from(protected!(
                "ai-dock-agent-label",
                name = name,
                label = masked(label)
            ))
        };
        let mut buttons = div().flex().flex_wrap().items_start().gap_2();
        if let Some((option, _, label)) = reject.clone() {
            let id = format!("ai-dont-allow-{request}");
            let handle = self.dock.plain_stop(&id, cx);
            buttons = buttons
                .child(
                    crate::metrics::button(
                        gpui::SharedString::from(id.clone()),
                        String::from(protected!("ai-dock-dont-allow")),
                        false,
                    )
                    .track_focus(&handle)
                    .focus(|s| s.border_color(c(p.ui_text)))
                    .relative()
                    .semantics(button_node(
                        protected!("ai-dock-dont-allow").as_str(),
                        &id,
                        Effect::None,
                    ))
                    .tip_text(
                        format!("{id}-tip"),
                        ferris_idea_ui::tooltip::Tip::plain(label_tip(&label)),
                    )
                    .on_click(cx.listener(
                        move |this, _: &gpui::ClickEvent, _, cx| {
                            this.decide(request, Choice::Option(option.clone()), None, cx)
                        },
                    )),
                )
                .child({
                    let id = format!("ai-dont-allow-why-{request}");
                    let handle = self.dock.plain_stop(&id, cx);
                    let session = s.id.clone();
                    crate::metrics::button(
                        gpui::SharedString::from(id.clone()),
                        String::from(protected!("ai-dock-dont-allow-why")),
                        false,
                    )
                    .track_focus(&handle)
                    .focus(|s| s.border_color(c(p.ui_text)))
                    .relative()
                    .semantics(button_node(
                        protected!("ai-dock-dont-allow-why").as_str(),
                        &id,
                        Effect::None,
                    ))
                    .on_click(cx.listener(
                        move |this, _: &gpui::ClickEvent, window, cx| {
                            this.dock.why = Some((session.clone(), request));
                            let f = this.dock.why_field.read(cx).focus();
                            window.focus(&f, cx);
                            cx.notify();
                        },
                    ))
                });
        }
        let setting = self.keyboard_setting(cx);
        let hint = String::from(super::keyboard_approval::hint(setting));
        if let Some(a) = allow {
            let id = format!("ai-allow-{request}");
            let armed = self.dock.armed();
            let option = a.option_id.clone();
            let what = match (&command, r.diffs.first()) {
                (Some(cmd), _) => String::from(protected!(
                    "ai-dock-presence-run",
                    name = name,
                    command = masked(cmd)
                )),
                (None, Some(d)) if files == 1 => String::from(protected!(
                    "ai-dock-presence-edit",
                    name = name,
                    path = masked(&d.path)
                )),
                (None, _) if files > 1 => String::from(protected!(
                    "ai-dock-presence-edit-files",
                    name = name,
                    files = files
                )),
                _ => String::from(protected!(
                    "ai-dock-presence-other",
                    name = name,
                    title = masked(&r.title)
                )),
            };
            self.dock.trust_targets.insert(
                id.clone(),
                TrustTarget::Allow {
                    request,
                    option: option.clone(),
                    action: what,
                },
            );
            let handle = self.dock.trust_handle(&id, cx);
            self.dock.stops.push(handle.clone());
            let key_armed = self.dock.key_armed(&id);
            let label = String::from(if key_armed {
                protected!("ai-dock-press-again-allow")
            } else {
                protected!("ai-dock-allow-once")
            });
            let a11y = match setting {
                KeyboardApproval::Pointer => protected!("ai-dock-allow-spoken-pointer"),
                KeyboardApproval::SpaceTwice => protected!("ai-dock-allow-spoken-space"),
                KeyboardApproval::SystemCheck => protected!("ai-dock-allow-spoken-system"),
            };
            buttons = buttons.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        crate::metrics::button(gpui::SharedString::from(id.clone()), label, true)
                            .track_focus(&handle)
                            .focus(|s| s.border_color(c(p.ui_text)))
                            .when(!armed, |b| b.opacity(0.6))
                            .relative()
                            .semantics(button_node(a11y.as_str(), &id, Effect::Trust).description(
                                if armed {
                                    String::new()
                                } else {
                                    String::from(protected!("ai-dock-not-yet-active"))
                                },
                            ))
                            .tip_text(
                                format!("{id}-tip"),
                                ferris_idea_ui::tooltip::Tip::plain(label_tip(&a.name)),
                            )
                            .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                                if by_pointer(e) {
                                    this.allow(request, option.clone(), cx)
                                }
                            })),
                    )
                    .children(self.arming_bar()),
            );
        }
        let mut footer = div().flex().flex_col().gap_1().child(notes).child(buttons);
        if self.dock.why.as_ref() == Some(&(s.id.clone(), request)) {
            footer = footer.child(self.reason_row(name, cx));
        }
        if r.options.iter().any(|o| o.kind == "allow_once") {
            footer = footer.child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(node(Role::Label, hint.clone(), "ai-allow-hint"))
                    .child(hint),
            );
        }
        (heading, warn, body, footer)
    }

    /// The one-line field "Tell <agent> why (optional)" with Don't allow and send and Cancel.
    fn reason_row(&self, name: &str, cx: &mut Context<Self>) -> Div {
        let p = Palette::current();
        let placeholder = String::from(protected!("ai-dock-tell-why", name = name));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(crate::fonts::editor_line_height() + 6.))
                    .px_1()
                    .border_1()
                    .border_color(c(p.field_border()))
                    .rounded(px(4.))
                    .bg(gpui::rgb(p.background))
                    .overflow_hidden()
                    .relative()
                    .semantics(
                        Semantics::new(Role::TextInput)
                            .name(placeholder.clone())
                            .test_id("ai-dont-allow-reason")
                            .action(AxAction::Click)
                            .effects(&[Effect::None])
                            // Enter answers the agent's request (SPEC-0319 behaviour 56f).
                            .takes(EDITING, KeyDoes::Effects(vec![Effect::None]))
                            .takes(&["enter"], KeyDoes::Effects(vec![Effect::Trust])),
                    )
                    .child(crate::field_hint::with_hint(
                        &self.dock.why_field,
                        placeholder,
                        cx,
                    )),
            )
            .child(
                crate::metrics::button(
                    "ai-dont-allow-send",
                    String::from(protected!("ai-dock-send-refusal")),
                    false,
                )
                .relative()
                .semantics(button_node(
                    protected!("ai-dock-send-refusal").as_str(),
                    "ai-dont-allow-send",
                    Effect::None,
                ))
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.send_reason(cx))),
            )
            .child(
                crate::metrics::button(
                    "ai-dont-allow-cancel",
                    String::from(protected!("ai-dock-cancel")),
                    false,
                )
                .relative()
                .semantics(button_node(
                    protected!("ai-dock-cancel").as_str(),
                    "ai-dont-allow-cancel",
                    Effect::None,
                ))
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    this.dock.why = None;
                    cx.notify();
                })),
            )
    }

    /// The sign-in in its phases (behaviour 31): the methods, signing in with Cancel, and
    /// "didn't work" with Try again.
    fn sign_in_parts(
        &mut self,
        s: &AgentSnapshot,
        name: &str,
        cx: &mut Context<Self>,
    ) -> (String, bool, Div, Div) {
        let p = Palette::current();
        let method_name = |id: &str| {
            s.auth_methods
                .iter()
                .find(|m| m.id == id)
                .map_or_else(|| masked(id), |m| masked(&m.name))
        };
        // The person gave this agent the login keychain (`SPEC-0348` v5.4 behaviour 42): said
        // where it signs in.
        let keychain = s.sandbox.as_ref().is_some_and(|b| b.keychain).then(|| {
            let line = String::from(protected!("ai-dock-keychain", name = name));
            div()
                .text_color(c(p.status_text(Tone::Warning)))
                .relative()
                .semantics(node(Role::Status, line.clone(), "ai-keychain-warning"))
                .child(line)
        });
        if let Some(m) = &s.signing {
            let line = String::from(protected!(
                "ai-dock-signing-in",
                name = name,
                method = method_name(m)
            ));
            let mut body = div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w_0()
                .child(
                    div()
                        .relative()
                        .semantics(node(Role::Status, line.clone(), "ai-sign-in-waiting"))
                        .child(line),
                )
                .children(keychain);
            let mut footer = div().flex().gap_2();
            if let Some(r) = &s.open_request {
                let wants = String::from(protected!(
                    "ai-dock-wants-open",
                    name = name,
                    host = r.host.as_str()
                ));
                body = body.child(
                    div()
                        .relative()
                        .semantics(node(Role::Label, wants.clone(), "ai-sign-in-open-host"))
                        .child(wants),
                );
                if self.dock.details {
                    body = body.child(
                        div()
                            .font_family(crate::fonts::editor_family())
                            .text_xs()
                            .relative()
                            .semantics(node(Role::Label, r.url.clone(), "ai-sign-in-open-url"))
                            .child(r.url.clone()),
                    );
                }
                let id = "ai-sign-in-open";
                self.dock.trust_targets.insert(
                    id.to_owned(),
                    TrustTarget::OpenUrl {
                        url: r.url.clone(),
                        action: String::from(protected!(
                            "ai-dock-presence-open",
                            name = name,
                            host = r.host.as_str()
                        )),
                    },
                );
                let handle = self.dock.trust_handle(id, cx);
                self.dock.stops.push(handle.clone());
                let copy_stop = self.dock.plain_stop("ai-sign-in-copy-link", cx);
                let armed = self.dock.armed();
                let open_label = String::from(if self.dock.key_armed(id) {
                    protected!("ai-dock-press-again-open")
                } else {
                    protected!("ai-dock-open-browser")
                });
                let url = r.url.clone();
                let copy = r.url.clone();
                footer = footer
                    .child(
                        crate::metrics::button(id, open_label, true)
                            .track_focus(&handle)
                            .focus(|s| s.border_color(c(p.ui_text)))
                            .when(!armed, |b| b.opacity(0.6))
                            .relative()
                            .semantics(
                                button_node(
                                    &String::from(protected!(
                                        "ai-dock-open-spoken",
                                        host = r.host.as_str()
                                    )),
                                    id,
                                    Effect::Trust,
                                )
                                .description(if armed {
                                    String::new()
                                } else {
                                    String::from(protected!("ai-dock-not-yet-active"))
                                }),
                            )
                            .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                                if by_pointer(e) {
                                    this.open_sign_in_page(url.clone(), cx)
                                }
                            })),
                    )
                    .child(
                        crate::metrics::button(
                            "ai-sign-in-copy-link",
                            String::from(protected!("ai-dock-copy-link")),
                            false,
                        )
                        .track_focus(&copy_stop)
                        .focus(|s| s.border_color(c(p.ui_text)))
                        .relative()
                        .semantics(button_node(
                            protected!("ai-dock-copy-link").as_str(),
                            "ai-sign-in-copy-link",
                            Effect::None,
                        ))
                        .on_click(cx.listener(
                            move |this, _: &gpui::ClickEvent, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                                this.dock.note =
                                    Some(String::from(protected!("ai-dock-copied-link")));
                                cx.notify();
                            },
                        )),
                    )
                    .child(self.details_stop(cx));
            }
            let cancel_stop = self.dock.plain_stop("ai-sign-in-cancel", cx);
            let footer = footer.child(
                crate::metrics::button(
                    "ai-sign-in-cancel",
                    String::from(protected!("ai-dock-cancel")),
                    false,
                )
                .track_focus(&cancel_stop)
                .focus(|s| s.border_color(c(p.ui_text)))
                .relative()
                .semantics(button_node(
                    protected!("ai-dock-cancel-sign-in").as_str(),
                    "ai-sign-in-cancel",
                    Effect::None,
                ))
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                    if let Err(e) = this.sessions_registry.host().cancel_sign_in(&this.shown) {
                        this.dock.note = Some(e);
                    }
                    cx.notify();
                })),
            );
            return (
                String::from(protected!("ai-dock-needs-sign-in", name = name)),
                false,
                body,
                footer,
            );
        }
        let mut body = div().flex().flex_col().gap_1().min_w_0().children(keychain);
        if let Some((m, why)) = &s.sign_in_failure {
            let why = readable(&masked(why)).summary;
            let line = String::from(protected!(
                "ai-dock-sign-in-failed",
                method = method_name(m),
                why = why.trim_end_matches('.')
            ));
            body = body.child(
                div()
                    .text_color(c(p.status_text(Tone::Warning)))
                    .relative()
                    .semantics(node(Role::Status, line.clone(), "ai-sign-in-failed"))
                    .child(line),
            );
        }
        let sentence = String::from(protected!("ai-dock-choose-how", name = name));
        body = body.child(
            div()
                .relative()
                .semantics(node(Role::Label, sentence.clone(), "ai-sign-in-text"))
                .child(sentence),
        );
        if self.dock.details {
            let why = readable(&masked(&s.detail)).full;
            body = body.child(
                div()
                    .font_family(crate::fonts::editor_family())
                    .text_xs()
                    .relative()
                    .semantics(node(Role::Label, why.clone(), "ai-sign-in-reason"))
                    .child(why),
            );
        }
        let again = s.sign_in_failure.is_some();
        let armed = self.dock.armed();
        let all = s.auth_methods.len();
        let shown = if self.dock.more_ways {
            all
        } else {
            all.min(METHODS_SHOWN)
        };
        let mut methods = div().flex().flex_col().gap_1();
        for (i, m) in s.auth_methods.iter().take(shown).enumerate() {
            let label = if again {
                String::from(protected!("ai-dock-retry", method = masked(&m.name)))
            } else {
                String::from(protected!("ai-dock-sign-in", method = masked(&m.name)))
            };
            let id = format!("ai-sign-in-{i}");
            let method = m.id.clone();
            let description = masked(&m.description);
            self.dock.trust_targets.insert(
                id.clone(),
                TrustTarget::SignIn {
                    method: method.clone(),
                    action: String::from(protected!(
                        "ai-dock-presence-sign-in",
                        name = name,
                        method = masked(&m.name)
                    )),
                },
            );
            let handle = self.dock.trust_handle(&id, cx);
            self.dock.stops.push(handle.clone());
            methods = methods.child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div().flex().child(
                            crate::metrics::button(
                                gpui::SharedString::from(id.clone()),
                                if self.dock.key_armed(&id) {
                                    String::from(protected!("ai-dock-press-again-sign-in"))
                                } else {
                                    label.clone()
                                },
                                i == 0,
                            )
                            .track_focus(&handle)
                            .focus(|s| s.border_color(c(p.ui_text)))
                            .when(!armed, |b| b.opacity(0.6))
                            .relative()
                            .semantics(button_node(&label, &id, Effect::Trust).description(
                                if armed {
                                    String::new()
                                } else {
                                    String::from(protected!("ai-dock-not-yet-active"))
                                },
                            ))
                            .on_click(cx.listener(
                                move |this, e: &gpui::ClickEvent, _, cx| {
                                    if by_pointer(e) {
                                        this.sign_in(method.clone(), cx)
                                    }
                                },
                            )),
                        ),
                    )
                    .when(!description.is_empty(), |d| {
                        let first = description.lines().next().unwrap_or("").to_owned();
                        d.child(
                            div()
                                .id(gpui::SharedString::from(format!("{id}-description")))
                                .text_xs()
                                .truncate()
                                .text_color(c(p.ui_muted))
                                .relative()
                                .semantics(node(
                                    Role::Label,
                                    first.clone(),
                                    format!("{id}-description"),
                                ))
                                .tip_text(
                                    format!("{id}-description-tip"),
                                    ferris_idea_ui::tooltip::Tip::plain(description.clone()),
                                )
                                .child(first),
                        )
                    }),
            );
        }
        let mut row = div().flex().gap_2().child(self.details_stop(cx));
        if all > shown {
            let more_stop = self.dock.plain_stop("ai-sign-in-more", cx);
            let label = String::from(protected!("ai-dock-more-ways", n = all - shown));
            row = row.child(
                super::small_button("ai-sign-in-more", label.clone())
                    .track_focus(&more_stop)
                    .focus(|s| s.border_color(c(p.ui_text)))
                    .relative()
                    .semantics(button_node(&label, "ai-sign-in-more", Effect::None))
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.dock.more_ways = true;
                        cx.notify();
                    })),
            );
        }
        let footer = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(methods)
            .children(self.arming_bar())
            .child(row);
        (
            String::from(protected!("ai-dock-needs-sign-in", name = name)),
            false,
            body,
            footer,
        )
    }
}

/// The words of a key that allowed nothing.
fn words(why: &str) -> ferris_idea_i18n::Protected {
    match why {
        POINTER_ONLY => protected!("ai-dock-key-pointer-only"),
        NOT_FROM_KEYBOARD => protected!("ai-dock-key-from-program"),
        NOT_ENTER => protected!("ai-dock-key-not-enter"),
        _ => protected!("ai-dock-key-too-soon"),
    }
}

/// The option Don't allow answers: `reject_once`, else `reject_always` (then the agent may not
/// ask again); its id, whether it is the standing one, and the agent's label.
fn reject_option(r: &PendingPermission) -> Option<(String, bool, String)> {
    let pick = |kind: &str| r.options.iter().find(|o| o.kind == kind);
    pick("reject_once")
        .map(|o| (o.option_id.clone(), false, o.name.clone()))
        .or_else(|| pick("reject_always").map(|o| (o.option_id.clone(), true, o.name.clone())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0363` behaviour 29: every refusal of a key is told in its own sentence.
    #[test]
    fn each_refusal_of_a_key_has_its_own_sentence() {
        use super::super::keyboard_approval::TOO_SOON;
        for why in [POINTER_ONLY, NOT_FROM_KEYBOARD, NOT_ENTER, TOO_SOON] {
            assert_eq!(String::from(words(why)), why);
        }
    }

    #[test]
    fn diff_lines_carry_their_numbers_and_signs() {
        let lines = numbered_diff(Some("a\nb\nc\n"), "a\nB\nc\n");
        assert!(lines.contains(&(2, '−', "b".into())), "{lines:?}");
        assert!(lines.contains(&(2, '+', "B".into())), "{lines:?}");
        assert_eq!(counts(&lines), (1, 1));
    }
}
