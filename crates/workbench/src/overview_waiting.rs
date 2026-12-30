//! "Waiting for you" on top of the overview (`SPEC-0392` behaviours 13 to 19): what every project's
//! agents need of the person, with Allow Once in the row of a command.
//!
//! Only the person allows: Allow Once carries `Effect::Trust`, takes no click or key a program
//! sent, and acts only while the whole row is in view and uncovered, 700 ms after anything in the
//! list moved. What was shown is compared with what waits by the request's mark, asked of the
//! agent host itself at the press, never of the overview, which may be a second old.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use ferris_idea_ai::presence_check::{self, PresenceAction, PresenceCheck, PresenceOutcome};
use ferris_idea_core::KeyboardApproval;
use ferris_idea_core::agent_host::Choice;
use ferris_idea_core::ai_sessions::{self as sessions, command_warnings};
use ferris_idea_core::overview::{Asked, ComputerId, Request, State, Task, WorkingCopy, seen_mark};
use ferris_idea_i18n::{Protected, protected};
use ferris_idea_uidriver::Live;
use gpui::{
    BackgroundExecutor, Bounds, Context, Div, FocusHandle, FontWeight, Hitbox, HitboxBehavior,
    KeyDownEvent, Pixels, SharedString, Stateful, WeakEntity, Window, canvas, div, point,
    prelude::*, px,
};

use super::{OverviewView, coloured, row_frame, shown_root};
use crate::ai_chat_view::ARMING;
use crate::ai_chat_view::keyboard_approval::{
    ARMED_FOR, Key, NOT_ENTER, NOT_FROM_KEYBOARD, POINTER_ONLY, Verdict, verdict,
};
use crate::overview_model::{RowKey, state_icon};
use crate::overview_waiting_model::{End, WaitKey, WaitRow, WaitRows, drawn, find, folded};
use crate::palette::{Palette, Status as Tone};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics, is_synthesized};
use crate::workbench_view::c;

/// The distance of the points at which a row is looked at for something that covers it.
const LOOK_EVERY: f32 = 8.;
/// The end of the test id of Allow Once.
const ALLOW: &str = "allow";
// not-shown: ends of test ids
const REFUSE: &str = "refuse";
// not-shown: ends of test ids
const OPEN: &str = "open";
/// The most files of an edit named in a row.
const FILES_SHOWN: usize = 3;

/// Where a part of a row was drawn, for the one thing it says: did it move.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Row,
    Command,
    Allow,
}

/// What was drawn where, and since when nothing moved.
struct Watch {
    armed_at: Instant,
    before: HashMap<(WaitKey, Part), Hitbox>,
    now: HashMap<(WaitKey, Part), Hitbox>,
    /// The view is drawn again when the rows are armed.
    waking: bool,
}

impl Watch {
    /// The hitbox of the frame on screen.
    fn on_screen(&self, key: &WaitKey, part: Part) -> Option<&Hitbox> {
        self.now.get(&(key.clone(), part))
    }
}

/// How much of a row the person can see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Whole,
    Partly,
    /// It has no room in the list at any place.
    TooTall,
}

/// "Waiting for you" of one overview.
pub(super) struct Waiting {
    pub(super) rows: WaitRows,
    /// The long commands shown whole.
    unfolded: HashSet<WaitKey>,
    watch: Rc<RefCell<Watch>>,
    clock: BackgroundExecutor,
    /// The list's stop of Tab, and those of the selected row's buttons.
    pub(super) focus: FocusHandle,
    refuse: FocusHandle,
    allow: FocusHandle,
    other: FocusHandle,
    /// The row whose Allow Once has the focus, and since when; the one armed by Space.
    key_focus: Option<(WaitKey, Instant)>,
    key_armed: Option<(WaitKey, Instant)>,
    /// The press of the pointer began while Allow Once was active.
    pressed: bool,
    note: Option<(WaitKey, Protected)>,
    window_active: bool,
    presence: Arc<dyn PresenceCheck>,
    asking: bool,
    /// What waits already, and the sentence about the newest (behaviour 24).
    known: Option<HashSet<WaitKey>>,
    said: String,
}

impl Waiting {
    pub(super) fn new(cx: &mut Context<OverviewView>) -> Self {
        let clock = cx.background_executor().clone();
        let stop = |index: isize, cx: &mut Context<OverviewView>| {
            cx.focus_handle().tab_index(index).tab_stop(true)
        };
        Self {
            rows: WaitRows::default(),
            unfolded: HashSet::new(),
            watch: Rc::new(RefCell::new(Watch {
                armed_at: clock.now(),
                before: HashMap::new(),
                now: HashMap::new(),
                waking: false,
            })),
            clock,
            focus: stop(0, cx),
            refuse: stop(1, cx),
            allow: stop(1, cx),
            other: stop(1, cx),
            key_focus: None,
            key_armed: None,
            pressed: false,
            note: None,
            window_active: true,
            presence: presence_check::system(),
            asking: false,
            known: None,
            said: String::new(),
        }
    }

    /// The tab comes to the front: nothing that ended stays, everything counts as just come.
    pub(super) fn settle(&mut self) {
        self.rows.settle();
        self.note = None;
        self.key_armed = None;
        self.arm_again();
    }

    fn arm_again(&self) {
        self.watch.borrow_mut().armed_at = self.clock.now();
    }

    fn armed(&self) -> bool {
        let at = self.watch.borrow().armed_at;
        self.clock.now().saturating_duration_since(at) >= ARMING
    }

    /// Whether one of the row's buttons has the focus.
    pub(super) fn on_button(&self, window: &Window) -> bool {
        [&self.refuse, &self.allow, &self.other]
            .iter()
            .any(|h| h.is_focused(window))
    }

    /// Whether the focus is in this list.
    pub(super) fn has_focus(&self, window: &Window) -> bool {
        self.focus.is_focused(window) || self.on_button(window)
    }

    /// Before a frame: what was drawn becomes what is compared with. A window that came to the
    /// front and a button that something covered count as moved.
    fn begin(&mut self, window: &Window) {
        let active = window.is_window_active();
        let came = active && !self.window_active;
        self.window_active = active;
        let mut watch = self.watch.borrow_mut();
        watch.before = std::mem::take(&mut watch.now);
        let covered = watch
            .before
            .iter()
            .any(|((_, part), hitbox)| *part == Part::Allow && !uncovered(hitbox, window));
        if came || covered {
            watch.armed_at = self.clock.now();
        }
    }
}

/// Whether nothing lies over the part of `hitbox` that its list shows.
fn uncovered(hitbox: &Hitbox, window: &Window) -> bool {
    let seen = hitbox.bounds.intersect(&hitbox.content_mask.bounds);
    let (w, h) = (f32::from(seen.size.width), f32::from(seen.size.height));
    if w <= 0. || h <= 0. {
        return true;
    }
    let steps = |length: f32| {
        let last = (length - 1.).max(0.5);
        let count = (last / LOOK_EVERY).ceil() as usize;
        (0..=count).map(move |i| (i as f32 * LOOK_EVERY).clamp(0.5, last))
    };
    steps(h).all(|y| {
        steps(w).all(|x| {
            let at = point(seen.origin.x + px(x), seen.origin.y + px(y));
            hitbox.is_hovered_at(at, window)
        })
    })
}

/// How much of the row the list shows, by where it was drawn last.
fn look(hitbox: Option<&Hitbox>, window: &Window) -> Look {
    let Some(hitbox) = hitbox else {
        return Look::Partly;
    };
    let (row, list) = (hitbox.bounds, hitbox.content_mask.bounds);
    // Half a pixel is rounding.
    let slack = px(0.5);
    if row.size.height > list.size.height + slack {
        return Look::TooTall;
    }
    let inside = row.origin.x + slack >= list.origin.x
        && row.origin.y + slack >= list.origin.y
        && row.right() <= list.right() + slack
        && row.bottom() <= list.bottom() + slack;
    if inside && uncovered(hitbox, window) {
        Look::Whole
    } else {
        Look::Partly
    }
}

/// The words of a key that allowed nothing.
fn refusal(why: &str) -> Protected {
    match why {
        POINTER_ONLY => protected!("overview-ask-pointer-only"),
        NOT_FROM_KEYBOARD => protected!("overview-ask-not-from-keyboard"),
        NOT_ENTER => protected!("overview-ask-not-enter"),
        _ => protected!("overview-ask-too-soon"),
    }
}

/// What a row asks for, as it is drawn.
struct Words {
    heading: Protected,
    /// The command, or the files, the title: agent words, as they may be drawn.
    text: Option<String>,
    /// The whole command and folder stand there as they were sent.
    whole: bool,
    folder: Option<Protected>,
    warnings: Vec<Protected>,
    command: bool,
}

impl OverviewView {
    /// Puts the rows together and says once what is new (behaviours 13 and 24).
    pub(super) fn update_waiting(&mut self, held: bool) -> Vec<WaitRow> {
        let rows = self.waiting.rows.update(&self.overview, held).to_vec();
        if self.read_once {
            let open = rows.iter().filter(|r| r.end.is_none());
            let keys: HashSet<WaitKey> = open.clone().map(|r| r.key.clone()).collect();
            // What stood there when the overview was opened is read with the list.
            if let Some(known) = &self.waiting.known
                && let Some(new) = open.rev().find(|r| !known.contains(&r.key))
            {
                self.waiting.said = protected!("overview-ask-new", who = &new.who).into();
            }
            self.waiting.unfolded.retain(|k| keys.contains(k));
            self.waiting.known = Some(keys);
        }
        rows
    }

    pub(super) fn waiting_frame(&mut self, window: &Window) {
        self.waiting.begin(window);
        let on = match &self.selected {
            Some(RowKey::Wait(key)) if self.waiting.allow.is_focused(window) => Some(key.clone()),
            _ => None,
        };
        if on.as_ref() != self.waiting.key_focus.as_ref().map(|(k, _)| k) {
            self.waiting.key_focus = on.map(|k| (k, self.waiting.clock.now()));
            self.waiting.key_armed = None;
        }
    }

    /// The keyboard approval setting in effect (`SPEC-0363` behaviour 30).
    fn keyboard_setting(&self, cx: &gpui::App) -> KeyboardApproval {
        let set = cx
            .try_global::<crate::appearance::CurrentIdeSettings>()
            .map(|s| s.0.ai.sessions.keyboard_approval)
            .unwrap_or_default();
        if set == KeyboardApproval::SystemCheck
            && !self.waiting.presence.availability().is_available()
        {
            return KeyboardApproval::Pointer;
        }
        set
    }

    /// Whether the row of `key` has Allow Once: a command shown whole, as it was sent, on this
    /// computer (behaviours 14 and 17).
    fn offers_allow(&self, key: &WaitKey) -> bool {
        let Some((_, task, Some(ask))) = find(&self.overview, key) else {
            return false;
        };
        let words = self.words(task, Some(ask));
        words.command
            && words.whole
            && ask.can_allow
            && key.task.project.computer == ComputerId::This
            && !self.is_folded(key, ask)
    }

    fn is_folded(&self, key: &WaitKey, ask: &Request) -> bool {
        matches!(&ask.asked, Asked::Command { text, .. } if folded(text).is_some())
            && !self.waiting.unfolded.contains(key)
    }

    /// A key on the focused Allow Once. Whether it was taken.
    pub(super) fn allow_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.waiting.allow.is_focused(window) {
            return false;
        }
        let Some(RowKey::Wait(key)) = self.selected.clone() else {
            return false;
        };
        let k = &event.keystroke;
        let approving = matches!(k.key.as_str(), "space" | "enter");
        let now = self.waiting.clock.now();
        let moved = self.waiting.watch.borrow().armed_at;
        let since = match &self.waiting.key_focus {
            Some((on, at)) if *on == key => (*at).max(moved),
            _ => now,
        };
        let armed = (self.waiting.key_armed.as_ref())
            .filter(|(on, at)| *on == key && *at >= since)
            .map(|(_, at)| *at);
        let pressed = Key {
            key: &k.key,
            modified: k.modifiers.modified(),
            held: event.is_held,
            synthetic: is_synthesized(),
            origin: gpui::key_origin(),
        };
        let note = match verdict(self.keyboard_setting(cx), pressed, since, armed, now) {
            Verdict::Nothing(None) => return approving,
            Verdict::Nothing(Some(why)) => Some(refusal(why)),
            Verdict::Disarm => {
                self.waiting.key_armed = None;
                None
            }
            Verdict::Arm => {
                self.waiting.key_armed = Some((key.clone(), now));
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(ARMED_FOR).await;
                    this.update(cx, |this, cx| {
                        if this.waiting.key_armed.as_ref().is_some_and(|a| a.1 == now) {
                            this.waiting.key_armed = None;
                            this.waiting.note = None;
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                Some(protected!("overview-ask-space-again"))
            }
            Verdict::Press => {
                self.waiting.key_armed = None;
                self.allow_seen(&key, window, cx);
                return true;
            }
            Verdict::AskSystem => {
                self.ask_system(key, window, cx);
                return true;
            }
        };
        self.waiting.note = note.map(|n| (key, n));
        cx.notify();
        true
    }

    /// Allows the request of `key` if the person sees all of it now (behaviour 15); else says why
    /// not and brings the row into view.
    fn allow_seen(&mut self, key: &WaitKey, window: &mut Window, cx: &mut Context<Self>) {
        let look = {
            let watch = self.waiting.watch.borrow();
            look(watch.on_screen(key, Part::Row), window)
        };
        let note = match look {
            _ if !self.offers_allow(key) => protected!("overview-ask-gone"),
            Look::TooTall => protected!("overview-ask-too-tall"),
            Look::Partly => {
                self.waiting.arm_again();
                self.show_row(&RowKey::Wait(key.clone()));
                protected!("overview-ask-not-in-view")
            }
            Look::Whole => {
                self.respond(key, true, window, cx);
                return;
            }
        };
        self.waiting.note = Some((key.clone(), note));
        cx.notify();
    }

    /// The person's click on Allow Once.
    fn allow_click(&mut self, key: &WaitKey, window: &mut Window, cx: &mut Context<Self>) {
        let began = std::mem::take(&mut self.waiting.pressed);
        if is_synthesized() {
            return;
        }
        if !began || !self.waiting.armed() {
            self.waiting.note = Some((key.clone(), protected!("overview-ask-not-active")));
            cx.notify();
            return;
        }
        self.allow_seen(key, window, cx);
    }

    /// The system's presence check for the request of `key`; only a confirmed one, for a row that
    /// did not move or change meanwhile, allows it.
    fn ask_system(&mut self, key: WaitKey, window: &mut Window, cx: &mut Context<Self>) {
        if self.waiting.asking {
            return;
        }
        let Some((_, task, Some(ask))) = find(&self.overview, &key) else {
            return;
        };
        let Asked::Command { text, .. } = &ask.asked else {
            return;
        };
        let what = protected!(
            "overview-ask-system",
            agent = &task.agent_name,
            command = drawn(text).0
        );
        let Some(action) = PresenceAction::new(what.as_str()) else {
            return;
        };
        self.waiting.asking = true;
        self.waiting.note = Some((key.clone(), protected!("overview-ask-system-open")));
        let check = self.waiting.presence.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = cx
                .background_spawn(async move { presence_check::ask(&*check, &action) })
                .await;
            this.update_in(cx, |this, window, cx| {
                this.waiting.asking = false;
                let on = this.selected == Some(RowKey::Wait(key.clone()));
                let note = match outcome {
                    PresenceOutcome::Confirmed if on => {
                        this.allow_seen(&key, window, cx);
                        return;
                    }
                    PresenceOutcome::Failed(why) => {
                        protected!("overview-ask-system-failed", why = why)
                    }
                    _ => protected!("overview-ask-system-not-passed"),
                };
                this.waiting.note = Some((key, note));
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Answers exactly the request that was shown (behaviour 16): the host is asked now whether
    /// it still waits with that mark.
    fn respond(&mut self, key: &WaitKey, allow: bool, window: &mut Window, cx: &mut Context<Self>) {
        let end = match answer(key, allow) {
            Ok(command) if allow => End::Allowed(command),
            Ok(_) => End::Refused,
            Err(None) => End::Gone,
            Err(Some(why)) => {
                self.waiting.note = Some((key.clone(), Protected::english(why)));
                cx.notify();
                return;
            }
        };
        self.waiting.rows.answer(key, end);
        self.waiting.note = None;
        self.waiting.arm_again();
        // The buttons go; the list keeps the keys.
        if self.waiting.on_button(window) {
            window.focus(&self.waiting.focus, cx);
        }
        cx.notify();
    }

    fn words(&self, task: &Task, ask: Option<&Request>) -> Words {
        let agent = &task.agent_name;
        let plain = |heading, text: Option<String>| Words {
            heading,
            text,
            whole: false,
            folder: None,
            warnings: Vec::new(),
            command: false,
        };
        let Some(ask) = ask else {
            let heading = match task.state {
                State::SignInNeeded => protected!("overview-ask-sign-in", agent = agent),
                State::Error => protected!("overview-ask-error", agent = agent),
                _ => protected!("overview-ask-question", agent = agent),
            };
            let text = task.last_message.clone();
            return plain(heading, text.or_else(|| Some(task.sentence.clone())));
        };
        match &ask.asked {
            Asked::Command { text, folder } => {
                let (command, whole) = drawn(text);
                let root = match &task.copy {
                    WorkingCopy::ProjectFolder => &task.key.project.root,
                    WorkingCopy::Own { folder, .. } => folder,
                };
                let cwd = folder.as_deref().map(Path::new);
                let (place, whole_place) = drawn(&shown_root(cwd.unwrap_or(root)));
                let place = if cwd.is_none_or(|f| f == root.as_path()) {
                    match &task.copy {
                        WorkingCopy::ProjectFolder => {
                            protected!("overview-ask-in-project", folder = place)
                        }
                        WorkingCopy::Own { .. } => {
                            protected!("overview-ask-in-copy", folder = place)
                        }
                    }
                } else {
                    protected!("overview-ask-in", folder = place)
                };
                Words {
                    heading: protected!("overview-ask-command", agent = agent),
                    warnings: command_warnings::warnings(&command, cwd, root)
                        .into_iter()
                        .map(Protected::english)
                        .collect(),
                    text: Some(command),
                    whole: whole && whole_place,
                    folder: Some(place),
                    command: true,
                }
            }
            Asked::Edit { files } => {
                let mut names: Vec<String> =
                    files.iter().take(FILES_SHOWN).map(|f| drawn(f).0).collect();
                if files.len() > FILES_SHOWN {
                    let more = files.len() - FILES_SHOWN;
                    names.push(protected!("overview-ask-more-files", count = more).into());
                }
                let heading = protected!(
                    "overview-ask-edit",
                    agent = agent,
                    count = files.len().max(1)
                );
                plain(heading, Some(names.join("\n")))
            }
            Asked::Other { title } => plain(
                protected!("overview-ask-other", agent = agent),
                Some(drawn(title).0),
            ),
        }
    }

    /// The heading of the list, which has its focus.
    pub(super) fn waiting_heading(&self, count: usize, window: &Window) -> Stateful<Div> {
        let p = Palette::current();
        let on = self.waiting.focus.is_focused(window);
        let title = protected!("overview-ask-title", count = count);
        div()
            .id("overview-waiting")
            .track_focus(&self.waiting.focus)
            .flex_none()
            .px_3()
            .py_1()
            .border_1()
            .border_color(if on {
                c(p.focus_outline())
            } else {
                gpui::transparent_black()
            })
            .font_weight(FontWeight::SEMIBOLD)
            .relative()
            .semantics(
                Semantics::new(Role::List)
                    .name(title.as_str())
                    .test_id("overview-waiting")
                    .focused(on)
                    .handles_keys(super::LIST_KEYS),
            )
            .child(title.to_string())
            .child(
                div().absolute().size_0().overflow_hidden().child(
                    div()
                        .relative()
                        .semantics(Semantics::spoken(
                            "overview-waiting-new",
                            self.waiting.said.clone(),
                            Live::Polite,
                        ))
                        .child(self.waiting.said.clone()),
                ),
            )
    }

    /// Notes where a part of the row of `key` is drawn; when it moved, Allow Once is not active
    /// for a moment.
    fn watched(&self, key: &WaitKey, part: Part, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (watch, id) = (self.waiting.watch.clone(), (key.clone(), part));
        let view: WeakEntity<Self> = cx.weak_entity();
        canvas(
            move |bounds: Bounds<Pixels>, window, cx| {
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                let mut watch = watch.borrow_mut();
                let same = watch.before.get(&id).is_some_and(|was| match part {
                    // A line more under the buttons moves nothing in this row.
                    Part::Row => {
                        was.bounds.origin == bounds.origin
                            && was.bounds.size.width == bounds.size.width
                    }
                    Part::Command | Part::Allow => was.bounds == bounds,
                });
                if !same {
                    watch.armed_at = cx.background_executor().now();
                    if !std::mem::replace(&mut watch.waking, true) {
                        let view = view.clone();
                        cx.spawn(async move |cx| wake(view, cx).await).detach();
                    }
                }
                watch.now.insert(id, hitbox);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The line of a row that ended (behaviour 18).
    fn ended_row(&self, row: &WaitRow, end: &End, id: &str, selected: bool) -> Stateful<Div> {
        let p = Palette::current();
        let line = match end {
            End::Allowed(command) => protected!("overview-ask-allowed", command = command),
            End::Refused => protected!("overview-ask-refused"),
            End::Gone if row.key.ask.is_some() => protected!("overview-ask-gone"),
            End::Gone => protected!("overview-ask-over"),
        };
        row_frame(id, selected, false)
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(format!("{}, {line}", row.who))
                    .test_id(id)
                    .selected(selected),
            )
            .text_color(c(p.ui_muted))
            .child(div().flex_none().child(row.who.clone()))
            .child(div().min_w_0().truncate().child(line.to_string()))
    }

    pub(super) fn waiting_row(
        &mut self,
        row: &WaitRow,
        selected: bool,
        now: u64,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let key = row.key.clone();
        let id = wait_id(&key);
        let overview = self.overview.clone();
        let found = find(&overview, &key);
        let (project, task, ask) = match (&row.end, found) {
            (None, Some(found)) => found,
            (end, _) => {
                let end = end.clone().unwrap_or(End::Gone);
                return self.ended_row(row, &end, &id, selected).into_any_element();
            }
        };
        let p = Palette::current();
        let offset = crate::git_log_model::local_offset_cached();
        let age = crate::overview_model::age_words(task.since, now, offset);
        let words = self.words(task, ask);
        let title = task.title.clone();
        let computer = (key.task.project.computer != ComputerId::This)
            .then(|| overview.computers.get(&key.task.project.computer))
            .flatten()
            .map(|c| c.name.clone());
        let mut place = vec![project.project.name.clone()];
        place.extend(computer);
        place.extend(title);
        let place = place.join(" · ");
        let is_folded = ask.is_some_and(|a| self.is_folded(&key, a));
        let shown = match (&words.text, is_folded) {
            (Some(text), true) => folded(text).map(|(first, _)| format!("{first}\n…")),
            (text, _) => text.clone(),
        };
        let mut said = vec![words.heading.to_string(), place.clone(), age.clone()];
        said.extend(shown.clone());
        said.extend(words.folder.iter().map(ToString::to_string));
        said.extend(words.warnings.iter().map(ToString::to_string));
        let open = key.clone();
        let mut body = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(coloured(words.heading.to_string(), task.state)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(c(p.ui_muted))
                            .child(place),
                    )
                    .child(div().flex_1())
                    .child(div().flex_none().text_color(c(p.ui_muted)).child(age)),
            )
            .children(shown.map(|text| {
                div()
                    .min_w_0()
                    .w_full()
                    .when(words.command, |d| {
                        d.font_family(crate::fonts::editor_family())
                            .child(self.watched(&key, Part::Command, cx))
                    })
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(text.clone())
                            .test_id(format!("{id}-text")),
                    )
                    .child(text)
            }))
            .children(words.folder.as_ref().map(|f| {
                div()
                    .min_w_0()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(f.as_str())
                            .test_id(format!("{id}-folder")),
                    )
                    .child(f.to_string())
            }));
        let before = ask.is_some_and(|a| a.refused_before);
        let warnings = (words.warnings.iter().cloned())
            .chain(before.then(|| protected!("overview-ask-refused-before")));
        for (i, w) in warnings.enumerate() {
            body = body.child(
                div()
                    .text_color(c(p.status_text(Tone::Warning)))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(w.as_str())
                            .test_id(format!("{id}-warning-{i}")),
                    )
                    .child(format!("⚠ {w}")),
            );
        }
        body = body.child(self.waiting_buttons(&key, &id, task, ask, &words, selected, cx));
        let icon = crate::icon_images::icon(state_icon(task.state));
        row_frame(&id, selected, false)
            .items_start()
            .cursor_pointer()
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(said.join(", "))
                    .test_id(id.clone())
                    .selected(selected)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .child(self.watched(&key, Part::Row, cx))
            .child(div().flex_none().child(icon))
            .child(body)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                let key = RowKey::Wait(open.clone());
                this.selected = Some(key.clone());
                this.open(&key, cx);
                cx.notify();
            }))
            .into_any_element()
    }

    /// The buttons of a row and the line that says who may press Allow Once, or why nothing was
    /// allowed.
    #[allow(clippy::too_many_arguments)]
    fn waiting_buttons(
        &self,
        key: &WaitKey,
        id: &str,
        task: &Task,
        ask: Option<&Request>,
        words: &Words,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = Palette::current();
        let button = |name: &str, label: &Protected, focus: &FocusHandle, waits: String| {
            let effect = match name {
                ALLOW => Effect::Trust,
                _ => Effect::None,
            };
            let id = format!("{id}-{name}");
            crate::metrics::button(
                SharedString::from(id.clone()),
                label.to_string(),
                effect == Effect::Trust,
            )
            .flex_none()
            .when(selected, |b| {
                b.track_focus(focus)
                    .focus(|s| s.border_color(c(Palette::current().focus_outline())))
            })
            .relative()
            .semantics(
                Semantics::new(Role::Button)
                    .name(label.as_str())
                    .test_id(id)
                    .description(waits)
                    .action(AxAction::Click)
                    .effects(&[effect]),
            )
        };
        let mut buttons = div().flex().flex_wrap().items_center().gap_2();
        if ask.is_some_and(|a| a.can_refuse) {
            let key = key.clone();
            let label = protected!("overview-ask-refuse");
            buttons = buttons.child(
                button(REFUSE, &label, &self.waiting.refuse, String::new()).on_click(cx.listener(
                    move |this, _: &gpui::ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.respond(&key, false, window, cx);
                    },
                )),
            );
        }
        let allows = self.offers_allow(key);
        let long = match (&words.text, ask) {
            (Some(text), Some(ask)) if self.is_folded(key, ask) => folded(text).map(|(_, n)| n),
            _ => None,
        };
        if let Some(lines) = long {
            let key = key.clone();
            let label = protected!("overview-ask-show-all", count = lines);
            // The focus of its own is the list's other button: Allow Once comes in its place and
            // must not take a key meant for this one.
            buttons = buttons.child(
                button("show-all", &label, &self.waiting.other, String::new()).on_click(
                    cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.selected = Some(RowKey::Wait(key.clone()));
                        this.waiting.unfolded.insert(key.clone());
                        this.waiting.arm_again();
                        window.focus(&this.waiting.focus, cx);
                        cx.notify();
                    }),
                ),
            );
        } else if allows {
            let armed = self.waiting.armed();
            let label = protected!("overview-ask-allow");
            let press = key.clone();
            let waits = if armed {
                String::new()
            } else {
                protected!("overview-ask-not-yet").into()
            };
            buttons = buttons.child(
                button(ALLOW, &label, &self.waiting.allow, waits)
                    .when(!armed, |b| b.opacity(0.6))
                    .child(self.watched(key, Part::Allow, cx))
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|this, e: &gpui::MouseDownEvent, window, _| {
                            // The click that brings the window to the front may come before
                            // its next frame, which arms the rows again.
                            let front = !e.first_mouse
                                && this.waiting.window_active == window.is_window_active();
                            this.waiting.pressed = front && this.waiting.armed();
                        }),
                    )
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                        cx.stop_propagation();
                        // Space and Return come here too when they are let go; they were judged
                        // when they went down.
                        if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                            this.allow_click(&press, window, cx);
                        }
                    })),
            );
        }
        if long.is_none() {
            let label = match (ask.map(|a| &a.asked), task.state) {
                (Some(Asked::Edit { .. }), _) => protected!("overview-ask-review"),
                (Some(_), _) => protected!("overview-ask-open"),
                (None, State::NeedsInput) => protected!("overview-ask-answer"),
                (None, State::SignInNeeded) => protected!("overview-ask-sign-in-there"),
                (None, _) => protected!("overview-ask-open"),
            };
            let key = RowKey::Wait(key.clone());
            buttons = buttons.child(
                button(OPEN, &label, &self.waiting.other, String::new()).on_click(cx.listener(
                    move |this, _: &gpui::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.open(&key, cx);
                    },
                )),
            );
        }
        let note = (self.waiting.note.as_ref())
            .filter(|(on, _)| on == key)
            .map(|(_, note)| note.clone());
        let line = note.or_else(|| {
            if allows {
                Some(match self.keyboard_setting(cx) {
                    KeyboardApproval::Pointer => protected!("overview-ask-only-you-click"),
                    KeyboardApproval::SpaceTwice => protected!("overview-ask-only-you-space"),
                    KeyboardApproval::SystemCheck => protected!("overview-ask-only-you-system"),
                })
            } else {
                // A command that is not shown as it was sent is decided where its session is.
                (words.command && !words.whole).then(|| protected!("overview-ask-hidden"))
            }
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(buttons)
            .children(line.map(|line| {
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(line.as_str())
                            .test_id(format!("{id}-note")),
                    )
                    .child(line.to_string())
            }))
    }
}

/// The test id of the row of `key`.
fn wait_id(key: &WaitKey) -> String {
    let number = key.ask.as_ref().map_or(0, |(number, _)| *number);
    let root = key.task.project.root.display();
    format!("overview-wait-{root}-{}-{number}", key.task.session)
}

/// Answers the request of `key` when it still waits as it was shown, and gives its command;
/// `Err(None)` when it has gone.
fn answer(key: &WaitKey, allow: bool) -> Result<String, Option<String>> {
    let gone = || None::<String>;
    let (number, mark) = key.ask.as_ref().ok_or_else(gone)?;
    if key.task.project.computer != ComputerId::This {
        return Err(gone());
    }
    let (_, registry) = sessions::known()
        .into_iter()
        .find(|(root, _)| *root == key.task.project.root)
        .ok_or_else(gone)?;
    let host = registry.host();
    let session = &key.task.session;
    let now = host.snapshot(session).map_err(|_| gone())?;
    let waits = (now.pending_approvals.iter())
        .find(|p| p.request == *number && seen_mark(session, p) == *mark)
        .filter(|_| now.started_at == key.task.started_at)
        .ok_or_else(gone)?;
    let kinds: &[&str] = if allow {
        &["allow_once"]
    } else {
        &["reject_once", "reject_always"]
    };
    let option = kinds
        .iter()
        .find_map(|kind| waits.options.iter().find(|o| o.kind == *kind))
        .ok_or_else(gone)?;
    let choice = Choice::Option(option.option_id.clone());
    host.respond_as(session, *number, choice, None, None)
        .map_err(Some)?;
    Ok(drawn(waits.command.as_deref().unwrap_or_default()).0)
}

/// Draws the view again once the rows have stood still long enough.
async fn wake(view: WeakEntity<OverviewView>, cx: &mut gpui::AsyncApp) {
    loop {
        cx.background_executor().timer(ARMING).await;
        let armed = view.update(cx, |this, cx| {
            cx.notify();
            let armed = this.waiting.armed();
            if armed {
                this.waiting.watch.borrow_mut().waking = false;
            }
            armed
        });
        if !matches!(armed, Ok(false)) {
            return;
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use gpui::{Render, TestAppContext, VisualTestContext, size};

    use super::*;

    /// A row in a list of 100 pixels, moved by `top`, with a cover over a corner of it.
    struct Plate {
        top: f32,
        height: f32,
        cover: bool,
        row: Rc<RefCell<Option<Hitbox>>>,
    }

    impl Render for Plate {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = self.row.clone();
            let look = canvas(
                move |bounds, window, _| {
                    *row.borrow_mut() = Some(window.insert_hitbox(bounds, HitboxBehavior::Normal));
                },
                |_, _, _, _| {},
            );
            let mut plate = div().size_full().child(
                div().h(px(100.)).w(px(300.)).overflow_hidden().child(
                    div()
                        .relative()
                        .mt(px(self.top))
                        .h(px(self.height))
                        .child(look.absolute().inset_0()),
                ),
            );
            if self.cover {
                let corner = div().absolute().top(px(50.)).left(px(280.));
                plate = plate.child(corner.size(px(12.)).occlude());
            }
            plate
        }
    }

    /// SPEC-0392 behaviour 15: a row counts as seen only with all of it in the list and nothing
    /// over any part of it.
    #[gpui::test]
    fn a_row_is_seen_only_whole_and_uncovered(cx: &mut TestAppContext) {
        let row = Rc::new(RefCell::new(None));
        let kept = row.clone();
        let window = cx.add_window(move |_, _| Plate {
            top: 10.,
            height: 60.,
            cover: false,
            row,
        });
        let plate = window.root(cx).unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.simulate_resize(size(px(400.), px(300.)));
        for (top, height, cover, seen) in [
            (10., 60., false, Look::Whole),
            (10., 60., true, Look::Partly),
            (-1., 60., false, Look::Partly),
            (41., 60., false, Look::Partly),
            (0., 100., false, Look::Whole),
            (0., 101., false, Look::TooTall),
        ] {
            plate.update(&mut cx, |p, cx| {
                (p.top, p.height, p.cover) = (top, height, cover);
                cx.notify();
            });
            cx.run_until_parked();
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let hitbox = kept.borrow().clone();
                let is = look(hitbox.as_ref(), window);
                assert_eq!(is, seen, "top {top}, height {height}, cover {cover}");
            });
        }
    }
}
