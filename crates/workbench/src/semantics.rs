//! The annotation helper of the semantic tree (`SPEC-0319` behaviour 1) and, on GPUI 0.2.2, its
//! **bridge producer** (ADR-0027 section 6): an element describes itself once with
//! `.semantics(Semantics::new(Role::Button).name("Commit").test_id("commit-button")…)`; while a
//! consumer is active (the self-test, an external driver call) the element's semantics and painted
//! bounds are recorded, and the window's frame ends with the finished tree. Without a consumer
//! nothing is recorded (behaviour 7). A window keeps what its last frame said: elements that say
//! the same and stand where they stood cost a comparison, not a new node (behaviour 41).
//!
//! A screen reader is the third consumer: while one is connected, the finished tree of each frame
//! goes to the toolkit as it is ([`crate::screen_reader`], behaviour 45); call sites do not change.
//!
//! Also here: the marking shown while an external client drives the window (behaviour 36) and
//! the hooks the window's driver host sets (emergency stop, the user's own input).

use ferris_idea_i18n::protected;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub use ferris_idea_uidriver::{
    AxAction, Effect, KeyDoes, KeysAt, LastFrame, Rect, Reserved, Role, Said, Semantics, ShownText,
    StopSource, TextClass, Tree, TreeBuilder,
};
use gpui::{
    App, FocusHandle, InteractiveElement, IntoElement, MouseDownEvent, MouseMoveEvent,
    ParentElement, ScrollEvent, StatefulInteractiveElement, Styled, Window, div, px,
};

/// The self-test wants the tree.
static SELFTEST: AtomicBool = AtomicBool::new(false);
/// The driver host has calls waiting for frames.
static DRIVER: AtomicBool = AtomicBool::new(false);
/// Whether a client operated a window since the person last chose in it.
static CHOICE: AtomicBool = AtomicBool::new(false);

/// Keys that only edit the text of a field or move in it.
pub const EDITING: &[&str] = &[
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "backspace",
    "delete",
    "shift-enter",
];

/// Who needs the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consumer {
    /// The window self-test (its driver steps).
    SelfTest,
    /// The driver host while external calls wait.
    Driver,
    /// A client operated a window and the person has not chosen since (`SPEC-0319` v24 behaviour 56i).
    Choice,
}

/// Starts or stops building the tree for `consumer`.
pub fn set_consumer(consumer: Consumer, on: bool) {
    match consumer {
        Consumer::SelfTest => SELFTEST.store(on, Ordering::Relaxed),
        Consumer::Driver => DRIVER.store(on, Ordering::Relaxed),
        Consumer::Choice => CHOICE.store(on, Ordering::Relaxed),
    }
}

/// Whether anyone needs the tree now: the self-test or the driver that of every window, a screen
/// reader that of the window being drawn, if it is one it reads.
pub fn active() -> bool {
    driven() || READ.get()
}

/// Whether the self-test or the driver needs it, not only a screen reader.
fn driven() -> bool {
    [&SELFTEST, &DRIVER, &CHOICE]
        .iter()
        .any(|on| on.load(Ordering::Relaxed))
}

#[derive(Default)]
struct WindowFrame {
    frame: u64,
    building: TreeBuilder,
    /// The element of the toolkit each described one is, by its place in `building`.
    elements: Vec<(usize, usize)>,
    /// What the elements say, kept from frame to frame.
    said: Said,
    last: LastFrame,
    complete: Option<Rc<Tree>>,
    shown: crate::screen_reader::Shown,
    /// The keyboard focus of each editor shown, by its test id.
    editors: Vec<(String, FocusHandle)>,
}

/// The frame of each window; a program has few windows.
#[derive(Default)]
struct Frames(Vec<(u64, WindowFrame)>);

impl Frames {
    fn of(&mut self, window: u64) -> &mut WindowFrame {
        let at = self.0.iter().position(|(id, _)| *id == window);
        let at = at.unwrap_or_else(|| {
            self.0.push((window, WindowFrame::default()));
            self.0.len() - 1
        });
        &mut self.0[at].1
    }
}

type FrameHook = Rc<dyn Fn(&mut Window, &mut App)>;
type StopHook = Rc<dyn Fn(StopSource, &mut Window, &mut App)>;
type InputHook = Rc<dyn Fn(&mut App)>;
type PressHook = Rc<dyn Fn(f32, f32, &mut Window, &mut App)>;

#[derive(Default)]
struct Hooks {
    on_frame: Option<FrameHook>,
    on_stop: Option<StopHook>,
    on_user_input: Option<InputHook>,
    on_press: Option<PressHook>,
}

/// What the marking shows in one window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marking {
    /// The clients driving it.
    pub clients: Vec<String>,
    /// Shown until then (30 s after a client's last call); `None`: until the stop.
    pub until: Option<Instant>,
    /// The element about to get input, until when.
    pub highlight: Option<(Rect, Instant)>,
    /// The action point of the last pointer action, until when.
    pub pointer: Option<((f32, f32), Instant)>,
}

thread_local! {
    static FRAMES: RefCell<Frames> = RefCell::new(Frames::default());
    /// The window whose frame with a tree is being drawn.
    static DRAWN: Cell<Option<u64>> = const { Cell::new(None) };
    static HOOKS: RefCell<Hooks> = RefCell::new(Hooks::default());
    static MARKINGS: RefCell<HashMap<u64, Marking>> = RefCell::new(HashMap::new());
    /// Whether a screen reader (or another program using the system's accessibility) reads the
    /// window being drawn.
    static READ: Cell<bool> = const { Cell::new(false) };
    static SYNTHESIZING: Cell<bool> = const { Cell::new(false) };
    /// A screen reader's press is being dispatched.
    static PRESSING: Cell<bool> = const { Cell::new(false) };
}

/// The id of `window` as the driver names windows.
pub fn window_id(window: &Window) -> u64 {
    window.window_handle().window_id().as_u64()
}

/// Starts the tree of a new frame of `window` (called by the render of the project window and of
/// the Welcome window).
pub fn begin_frame(window: &Window) {
    READ.set(window.is_a11y_active());
    let id = window_id(window);
    DRAWN.set(active().then_some(id));
    if !active() {
        return;
    }
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        let w = f.of(id);
        w.frame += 1;
        w.building = TreeBuilder::after(&mut w.last);
        w.elements.clear();
        w.editors.clear();
        w.said.begin();
    });
}

/// What a test sees of everything the windows describe (`SPEC-0369` AK-24): each element before the
/// tree keeps it, and the whole tree of a frame. Nothing else sets it.
pub struct Look {
    /// Called with an element before it is kept; it may change its words.
    pub each: fn(&mut Semantics),
    /// Called with the tree of a complete frame.
    pub whole: fn(&Tree),
}

static LOOK: std::sync::OnceLock<Look> = std::sync::OnceLock::new();

/// Sets `look` for this process.
pub fn look_at(look: Look) {
    let _ = LOOK.set(look);
}

/// Records one element of the frame being drawn.
fn record(window: u64, mut semantics: Semantics, bounds: Rect, visible: Option<Rect>) {
    if let Some(look) = LOOK.get() {
        (look.each)(&mut semantics);
    }
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        f.of(window).building.push(semantics, bounds, visible);
    });
}

/// Tells the tree being built what the editor with the test id `id` shows, once it is laid out, and
/// how it gets the keyboard focus (behaviour 45f); `None`: its text is held back.
pub(crate) fn describe_editor(
    window: &Window,
    id: String,
    focus: &FocusHandle,
    text: Option<ShownText>,
) {
    FRAMES.with(|f| {
        let mut f = f.borrow_mut();
        let w = f.of(window_id(window));
        w.editors.push((id.clone(), focus.clone()));
        if let Some(text) = text {
            w.building.text(id, text);
        }
    });
}

/// The keyboard focus of the editor with the test id `id` in the last frame of `window`.
pub(crate) fn editor_focus(window: u64, id: &str) -> Option<FocusHandle> {
    FRAMES.with(|f| {
        let f = f.borrow();
        let (_, w) = f.0.iter().find(|(id, _)| *id == window)?;
        let (_, focus) = w.editors.iter().find(|(of, _)| of == id)?;
        Some(focus.clone())
    })
}

/// The tree of the last frame `window` presented, if one was built.
pub fn tree(window: u64) -> Option<Rc<Tree>> {
    FRAMES.with(|f| {
        let f = f.borrow();
        let (_, w) = f.0.iter().find(|(id, _)| *id == window)?;
        w.complete.clone()
    })
}

/// Forgets the tree of a closed window.
pub fn forget(window: u64) {
    FRAMES.with(|f| f.borrow_mut().0.retain(|(id, _)| *id != window));
    MARKINGS.with(|m| m.borrow_mut().remove(&window));
    crate::client_choice::forget(window);
}

fn rect(b: gpui::Bounds<gpui::Pixels>) -> Rect {
    Rect::new(
        f32::from(b.origin.x),
        f32::from(b.origin.y),
        f32::from(b.size.width),
        f32::from(b.size.height),
    )
}

/// Records the bounds of a `hit_targets::mark` site as a node with that test id (migration
/// step 1, `SPEC-0319` behaviour 42): role, name and effects come with its annotation.
pub(crate) fn record_mark(window: &Window, name: &str, bounds: Rect, visible: Option<Rect>) {
    record(window_id(window), Semantics::marked(name), bounds, visible);
}

/// The annotation of an element (behaviour 1).
pub trait Annotated: ParentElement + Sized {
    /// Describes this element in the semantic tree: its bounds are those a child filling it would
    /// be painted at, clipped by the scroll areas and windows around it; nothing unless a consumer
    /// is active.
    fn semantics(mut self, mut semantics: Semantics) -> Self {
        if !active() {
            return self;
        }
        if let Some(look) = LOOK.get() {
            (look.each)(&mut semantics);
        }
        let said = match DRAWN.get() {
            Some(id) => FRAMES.with(|f| f.borrow_mut().of(id).said.keep(semantics)),
            None => Said::default().keep(semantics),
        };
        self.note(said, |said, b, element, window, _| {
            let Ok(said) = said.downcast::<Semantics>() else {
                return;
            };
            let bounds = rect(b);
            let visible = bounds.intersect(&rect(window.content_mask().bounds));
            let id = window_id(window);
            FRAMES.with(|f| {
                let mut f = f.borrow_mut();
                let w = f.of(id);
                if let Some(element) = element {
                    w.elements.push((element, w.building.len()));
                }
                w.building.push_kept(said, bounds, visible);
            });
        });
        self
    }
}

impl<E: ParentElement + Sized> Annotated for E {}

/// The last element of a window's frame: when it paints, every element of the frame has been
/// prepainted, so the tree is complete; the driver host's frame hook runs then.
/// `editor`: the focus is in the editor of an open file, whose keys do what the keymap says
/// (`SPEC-0319` v15 behaviour 56g).
pub fn frame_end(editor: bool) -> Option<impl IntoElement> {
    if !active() {
        return None;
    }
    Some(
        gpui::canvas(
            |_, _, _| {},
            move |_, _, window, cx| {
                let id = window_id(window);
                DRAWN.set(None);
                READ.set(false);
                record_drawn_prompt(window, cx);
                let focus = window.focused_path();
                let tree = FRAMES.with(|f| {
                    let mut f = f.borrow_mut();
                    let w = f.of(id);
                    let frame = w.frame;
                    let mut built = std::mem::take(&mut w.building);
                    built.keys_at(match editor {
                        true => KeysAt::Editor,
                        false => KeysAt::Elsewhere,
                    });
                    if let Some(index) = focus.iter().rev().find_map(|on| {
                        let at = w.elements.iter().rev().find(|(element, _)| element == on);
                        at.map(|(_, index)| *index)
                    }) {
                        built.focus_in(index);
                    }
                    let tree = Rc::new(built.finish_after(&mut w.last, frame));
                    w.complete = Some(tree.clone());
                    tree
                });
                if let Some(look) = LOOK.get() {
                    (look.whole)(&tree);
                }
                if window.is_a11y_active() {
                    let mut shown =
                        FRAMES.with(|f| std::mem::take(&mut f.borrow_mut().of(id).shown));
                    crate::screen_reader::show(&tree, &mut shown, window);
                    FRAMES.with(|f| f.borrow_mut().of(id).shown = shown);
                }
                if !driven() {
                    return;
                }
                let hook = HOOKS.with(|h| h.borrow().on_frame.clone());
                if let Some(hook) = hook {
                    hook(window, cx);
                }
            },
        )
        .absolute()
        .size_0(),
    )
}

/// The test id of the question drawn where the platform has no alert.
pub const DRAWN_PROMPT: &str = "native-prompt";

/// The test id of answer `ix` of that question (from 0, in the order of its answers).
pub fn drawn_prompt_answer(ix: usize) -> String {
    format!("{DRAWN_PROMPT}-answer-{ix}")
}

/// Records the question drawn over the window where the platform has no alert (Linux and
/// Windows, [`crate::drawn_prompt`]) as the last nodes of the frame (`SPEC-0281` v6 behaviour 9.6): a cover over the window,
/// a modal `alertdialog` named by the message with the detail as its description, and its answers
/// as buttons, the focused one marked and with `Enter`, the cancel answer with `Escape`.
/// All of it is reserved for the user (`SPEC-0319` v6 behaviour 35). Painted after the workbench,
/// the question's prepaint has recorded its bounds when this runs.
fn record_drawn_prompt(window: &Window, cx: &App) {
    let Some(prompt) = crate::drawn_prompt::shown(window) else {
        return;
    };
    let prompt = prompt.read(cx);
    let Some(question) = prompt.question_bounds() else {
        return;
    };
    let id = window_id(window);
    let viewport = window.viewport_size();
    let cover = Rect::new(
        0.,
        0.,
        f32::from(viewport.width),
        f32::from(viewport.height),
    );
    record(
        id,
        Semantics::new(Role::GenericContainer)
            .test_id(format!("{DRAWN_PROMPT}-cover"))
            .overlay(true),
        cover,
        Some(cover),
    );
    let question = rect(question);
    let mut dialog = Semantics::new(Role::AlertDialog)
        .name(prompt.message())
        .test_id(DRAWN_PROMPT)
        .modal()
        .reserved(Reserved::Decision);
    if let Some(detail) = prompt.detail() {
        dialog = dialog.description(detail);
    }
    record(id, dialog, question, question.intersect(&cover));
    for (ix, answer) in prompt.answers().iter().enumerate() {
        let Some(bounds) = prompt.answer_bounds(ix) else {
            continue;
        };
        let keys: Vec<&str> = [
            (prompt.focused_answer() == Some(ix)).then_some("Enter"), // not-shown: names of keys
            (prompt.cancel_answer() == Some(ix)).then_some("Escape"), // not-shown: names of keys
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut button = Semantics::new(Role::Button)
            .name(answer.label().as_ref())
            .test_id(drawn_prompt_answer(ix))
            .action(AxAction::Click)
            .focused(prompt.focused_answer() == Some(ix))
            .reserved(Reserved::Decision);
        if !keys.is_empty() {
            button = button.keyboard_shortcut(keys.join(" "));
        }
        let bounds = rect(bounds);
        record(id, button, bounds, bounds.intersect(&cover));
    }
}

/// Sets what runs when a window's tree is complete (the driver host).
pub fn on_frame(hook: impl Fn(&mut Window, &mut App) + 'static) {
    HOOKS.with(|h| h.borrow_mut().on_frame = Some(Rc::new(hook)));
}

/// Sets what the emergency stop does (the driver host).
pub fn on_stop(hook: impl Fn(StopSource, &mut Window, &mut App) + 'static) {
    HOOKS.with(|h| h.borrow_mut().on_stop = Some(Rc::new(hook)));
}

/// Sets what the user's own input does while a client drives (the driver host).
pub fn on_user_input(hook: impl Fn(&mut App) + 'static) {
    HOOKS.with(|h| h.borrow_mut().on_user_input = Some(Rc::new(hook)));
}

/// Sets how a screen reader's press at a point of a window is delivered. The app hands it to the
/// window's input handler; nothing in this crate calls that handler (UISEC-9).
pub fn on_press(hook: impl Fn(f32, f32, &mut Window, &mut App) + 'static) {
    HOOKS.with(|h| h.borrow_mut().on_press = Some(Rc::new(hook)));
}

/// Presses at `x`, `y` of `window` for a screen reader (behaviour 45).
pub(crate) fn press_at(x: f32, y: f32, window: &mut Window, cx: &mut App) {
    if let Some(hook) = HOOKS.with(|h| h.borrow().on_press.clone()) {
        PRESSING.set(true);
        hook(x, y, window, cx);
        PRESSING.set(false);
    }
}

/// The emergency stop from the window: Esc, the Stop button, the menu item (behaviour 37).
pub fn emergency_stop(source: StopSource, window: &mut Window, cx: &mut App) {
    let hook = HOOKS.with(|h| h.borrow().on_stop.clone());
    if let Some(hook) = hook {
        hook(source, window, cx);
    }
}

thread_local! {
    static NO_ORIGIN: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` while input the driver synthesises is dispatched, so the window does not take it for
/// the user's own (behaviour 37).
pub fn synthesizing<R>(f: impl FnOnce() -> R) -> R {
    let before = SYNTHESIZING.with(|s| s.replace(true));
    let r = f();
    SYNTHESIZING.with(|s| s.set(before));
    r
}

/// Runs `f` as on a system that does not say where a key came from (Windows, Wayland): only for tests,
/// and only ever stricter.
pub fn without_key_origin<R>(f: impl FnOnce() -> R) -> R {
    let before = NO_ORIGIN.replace(true);
    let r = f();
    NO_ORIGIN.set(before);
    r
}

/// Whether the input being dispatched comes from the driver.
pub fn is_synthesized() -> bool {
    SYNTHESIZING.with(Cell::get)
}

/// Whether the input being dispatched was made in this program, by the driver or for a screen
/// reader, so the system has not seen it.
pub fn is_made_here() -> bool {
    is_synthesized() || PRESSING.get()
}

/// Sets or clears the marking of `window`.
pub fn set_marking(window: u64, marking: Option<Marking>) {
    MARKINGS.with(|m| {
        let mut m = m.borrow_mut();
        match marking {
            Some(k) => {
                m.insert(window, k);
            }
            None => {
                m.remove(&window);
            }
        }
    });
}

/// Whether the key being handled comes from the UI driver or another program, not from the person
/// at the keyboard: a control that decides something for the person takes no such key
/// (`SPEC-0319` v13 behaviour 56e).
pub fn key_of_a_program() -> bool {
    is_synthesized() || gpui::key_origin() == gpui::KeyOrigin::Program
}

/// Whether the system does not say where the key being handled came from (Windows, Wayland): there no
/// key answers for the person what an agent proposed (`SPEC-0340` behaviour 71).
pub fn key_without_origin() -> bool {
    NO_ORIGIN.get()
        || (cfg!(not(target_os = "macos")) && gpui::key_origin() == gpui::KeyOrigin::Unknown)
}

/// Whether keys come without their sender in the window of `cx`, so a question can say beforehand that it
/// takes a click (`SPEC-0319` v22 behaviour 45g). What a key does is judged by [`key_without_origin`].
pub fn keys_have_no_origin(cx: &App) -> bool {
    NO_ORIGIN.get()
        || cfg!(target_os = "windows")
        || (cfg!(not(target_os = "macos")) && cx.compositor_name().eq_ignore_ascii_case("wayland"))
}

/// A question or dialog that only the person answers, for the reason `why`: reserved and modal, so
/// no external client acts in the window while it is open (`SPEC-0319` behaviour 35).
pub fn for_the_person(id: &str, name: impl Into<String>, why: Reserved) -> Semantics {
    Semantics::new(Role::AlertDialog)
        .name(name)
        .test_id(id)
        .modal()
        .reserved(why)
}

/// The marking of `window`, if a client drives it.
pub fn marking(window: u64) -> Option<Marking> {
    MARKINGS.with(|m| m.borrow().get(&window).cloned())
}

fn user_input(cx: &mut App) {
    if is_synthesized() {
        return;
    }
    let hook = HOOKS.with(|h| h.borrow().on_user_input.clone());
    if let Some(hook) = hook {
        hook(cx);
    }
}

/// The marking while an external client drives this window (behaviour 36): a 2-pixel frame in the
/// accent colour, a chip "Automated by <client>" with Stop, the highlight of the next target and
/// a marker at the last pointer action point. Drawn over everything without taking space; it
/// notes the user's own pointer input, which pauses the client (behaviour 37).
pub fn automation_overlay(window: &Window) -> Option<gpui::AnyElement> {
    let marking = marking(window_id(window))?;
    if marking.clients.is_empty() || marking.until.is_some_and(|u| u <= Instant::now()) {
        return None;
    }
    let p = crate::palette::Palette::current();
    let c = |color: ferris_idea_ui::theme::Rgba| -> gpui::Hsla {
        gpui::rgba((color.rgb << 8) | u32::from(color.alpha)).into()
    };
    let accent = c(p.accent);
    let accent_text = c(p.accent_text);
    let now = Instant::now();
    // What stands in the overlay is placed from the inner edge of its frame.
    const FRAME: f32 = 2.;
    let mut overlay = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .border(px(FRAME))
        .border_color(accent)
        .child(
            gpui::canvas(
                |_, _, _| {},
                |_, _, window, _| {
                    window.on_mouse_event(|_: &MouseDownEvent, _, _, cx| user_input(cx));
                    window.on_mouse_event(|_: &MouseMoveEvent, _, _, cx| user_input(cx));
                    window.on_mouse_event(|_: &ScrollEvent, _, _, cx| user_input(cx));
                },
            )
            .absolute()
            .size_0(),
        );
    if let Some((r, until)) = marking.highlight
        && until > now
    {
        overlay = overlay.child(
            div()
                .debug_selector(|| "ui-automation-highlight".into())
                .absolute()
                .left(px(r.x - 2. - FRAME))
                .top(px(r.y - 2. - FRAME))
                .w(px(r.w + 4.))
                .h(px(r.h + 4.))
                .border_2()
                .border_color(accent)
                .rounded(px(3.)),
        );
    }
    if let Some(((x, y), until)) = marking.pointer
        && until > now
    {
        overlay = overlay.child(
            div()
                .debug_selector(|| "ui-automation-pointer".into())
                .absolute()
                .left(px(x - 6. - FRAME))
                .top(px(y - 6. - FRAME))
                .size(px(12.))
                .rounded_full()
                .border_2()
                .border_color(accent),
        );
    }
    let chip = div()
        .absolute()
        .bottom(px(28.))
        .right(px(12.))
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(px(4.))
        .bg(accent)
        .text_color(accent_text)
        .text_size(px(12.))
        .child(protected!("e4-automated-by", clients = marking.clients.join(", ")).to_string())
        // Read by the driver and, after the toolkit switch, by screen readers (UISEC-12).
        .semantics(
            Semantics::new(Role::Status)
                .name(
                    protected!("e4-automated-by", clients = marking.clients.join(", ")).to_string(),
                )
                .test_id("ui-automation")
                .overlay(true),
        )
        .child(
            div()
                .id("ui-automation-stop")
                .relative()
                .px_2()
                .rounded(px(3.))
                .border_1()
                .border_color(accent_text)
                .cursor_pointer()
                .child(protected!("e4-automation-stop").to_string())
                // Any client may stop the driving, as with `ui_driver_stop`.
                .semantics(
                    Semantics::new(Role::Button)
                        .name(protected!("e4-automation-stop").to_string())
                        .test_id("ui-automation-stop")
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .on_click(|_, window, cx| emergency_stop(StopSource::StopButton, window, cx)),
        );
    Some(overlay.child(chip).into_any_element())
}
