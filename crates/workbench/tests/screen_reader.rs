//! What a screen reader gets (`SPEC-0319` behaviour 45, AK-13): the tree the toolkit hands to the
//! system against the tree the UI driver works on, for the project window, Settings and the drawn
//! Delete question; secrets stay out of it; what a screen reader asks for lands where the person's
//! click would, and never answers for the person. The toolkit's test platform plays the screen
//! reader; no window is shown.
//!
//! A program of its own: safe mode, for the banner, holds for the whole process, and no other
//! consumer of the tree runs beside the screen reader.

#![cfg(target_os = "macos")]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ferris_idea_uidriver::Live;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics::{
    self, Annotated, AxAction, Consumer, Effect, Reserved, Role, Semantics, Tree,
};
use ferris_idea_workbench::settings_model::Page;
use gpui::accesskit::{Action, NodeId};
use gpui::{
    Context, Entity, FocusHandle, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, Styled, TestAppContext, VisualTestContext, Window, div, px,
};
use serde_json::Value;

#[path = "it/a_language_of_the_run.rs"]
mod a_language_of_the_run;
#[path = "screen_reader/editor.rs"]
mod editor;
#[path = "screen_reader/release.rs"]
mod release;

/// One node as both sides name it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Said {
    role: String,
    name: Option<String>,
    description: Option<String>,
    value: Option<String>,
    disabled: bool,
    selected: Option<bool>,
    expanded: Option<bool>,
    checked: Option<bool>,
    actions: Vec<String>,
}

/// The dump of the tree the toolkit gave to the system in the last frame.
fn dump(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .expect("no tree went to the system")
}

/// The nodes with a test id the system got, and how many nodes there are besides the window's and
/// the lines of an editor, which the driver has as its value (their own tests: `editor`).
fn system(dump: &str) -> (BTreeMap<String, Said>, usize) {
    let dump: Value = serde_json::from_str(dump).unwrap();
    let nodes = dump["nodes"].as_object().unwrap();
    let said = nodes
        .values()
        .filter_map(|n| {
            let aria = &n["aria"];
            let text = |key: &str| aria[key].as_str().map(str::to_owned);
            Some((
                text("author_id")?,
                Said {
                    role: text("role").unwrap(),
                    name: text("label"),
                    description: text("description"),
                    value: text("value"),
                    disabled: aria["disabled"] == true,
                    selected: aria["selected"].as_bool(),
                    expanded: aria["expanded"].as_bool(),
                    checked: text("toggled").map(|t| t == "True"),
                    actions: aria["on_action"]
                        .as_array()
                        .map(|a| a.iter().map(|a| a.as_str().unwrap().to_owned()).collect())
                        .unwrap_or_default(),
                },
            ))
        })
        .collect();
    let lines = nodes.values().filter(|n| n["aria"]["role"] == "TextRun");
    (said, nodes.len() - 1 - lines.count())
}

fn driver_tree(cx: &mut VisualTestContext) -> Rc<Tree> {
    cx.update(|window, _| semantics::tree(semantics::window_id(window)))
        .expect("the driver has a tree")
}

/// Whether the person alone answers `n`: the system is offered no action of it.
fn held_back(n: &ferris_idea_uidriver::tree::UiNode) -> bool {
    n.reserved.is_some()
        || n.effects
            .as_ref()
            .is_some_and(|e| e.contains(&Effect::Trust))
}

/// AK-13 for the window as it is now; returns the test ids compared.
fn agree(place: &str, cx: &mut VisualTestContext) -> Vec<String> {
    let (system, count) = system(&dump(cx));
    let tree = driver_tree(cx);
    let driver: BTreeMap<String, Said> = tree
        .iter()
        .filter_map(|n| {
            let mut actions = Vec::new();
            for (action, name) in [(AxAction::Click, "Click"), (AxAction::Focus, "Focus")] {
                if n.node.supports_action(action) && !held_back(n) {
                    actions.push(name.to_owned());
                }
            }
            let (mut name, mut value) = (n.name(), n.raw_value());
            // The words of a label go to the system as its value (behaviour 45d).
            if n.role() == Role::Label && value.is_none() {
                value = name.take();
            }
            Some((
                n.test_id()?.to_owned(),
                Said {
                    role: format!("{:?}", n.role()),
                    name: name.map(str::to_owned),
                    description: n.node.description().map(str::to_owned),
                    value: value.map(str::to_owned),
                    disabled: !n.enabled(),
                    selected: n.selected(),
                    expanded: n.expanded(),
                    checked: n.checked(),
                    actions,
                },
            ))
        })
        .collect();
    let differ: Vec<String> = driver
        .iter()
        .filter(|(id, said)| system.get(*id) != Some(said))
        .map(|(id, said)| format!("{id}: driver {said:?}, system {:?}", system.get(id)))
        .chain(
            system
                .keys()
                .filter(|id| !driver.contains_key(*id))
                .map(|id| format!("{id}: only the system has it")),
        )
        .collect();
    assert!(
        differ.is_empty(),
        "{place}: {} of {} nodes differ:\n{}",
        differ.len(),
        driver.len(),
        differ.join("\n")
    );
    assert_eq!(count, tree.len(), "{place}: nodes without a test id too");
    driver.into_keys().collect()
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A project of two files in safe mode, with settings files of the test's own.
fn project(cx: &mut TestAppContext) -> Folder {
    // The tests run side by side, each with a folder of its own.
    static NUMBER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-screen-reader-{}-{number}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("project/a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(dir.join("project/b.txt"), "three\n").unwrap();
    ferris_idea_core::trust::enforce();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        let mut settings = ferris_idea_core::IdeSettings::default();
        // No test starts the Claude Code of this computer.
        settings.ai.claude_program = "/nonexistent/claude".into();
        cx.set_global(CurrentIdeSettings(settings));
        cx.set_global(ferris_idea_workbench::dialogs::DrawnConfirmations);
    });
    Folder(dir)
}

fn workbench<'a>(
    root: &Path,
    cx: &'a mut TestAppContext,
) -> (Entity<WorkbenchView>, &'a mut VisualTestContext) {
    let root = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

#[gpui::test]
fn ak13_the_system_gets_the_tree_of_the_driver(cx: &mut TestAppContext) {
    let dir = project(cx);
    let root = dir.0.join("project");
    let (bench, cx) = workbench(&root, cx);
    let has = |ids: &[String], wanted: &[&str]| {
        for id in wanted {
            assert!(ids.iter().any(|i| i == id), "{id} is missing: {ids:?}");
        }
    };
    // Without a reader nothing is built (behaviour 7).
    assert!(cx.update(|w, _| semantics::tree(semantics::window_id(w)).is_none()));

    cx.simulate_accessibility_activation();
    let window = agree("the project window", cx);
    has(
        &window,
        &["safe-mode-banner", "trust-project", "project-row-a.txt"],
    );

    let path = root.join("b.txt");
    bench.update_in(cx, |b, window, cx| {
        b.ask_delete(std::slice::from_ref(&path), window, cx)
    });
    let question = agree("the Delete question", cx);
    has(&question, &["delete-confirm", "delete-ok", "delete-cancel"]);
    // Cancel, asked for by the screen reader.
    press("delete-cancel", Action::Click, cx);
    assert!(bench.read_with(cx, |b, _| b.delete_question()).is_none());
    assert!(path.is_file());

    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::SystemSettings, window, cx)
    });
    let settings = agree("Settings", cx);
    has(&settings, &["settings-close", "settings-search"]);
    let focused = driver_tree(cx)
        .announced()
        .and_then(|n| n.test_id().map(str::to_owned));
    let said: Value = serde_json::from_str(&dump(cx)).unwrap();
    let key = said["gpui_focus"].as_str().unwrap();
    assert_eq!(
        said["nodes"][key]["aria"]["author_id"].as_str(),
        focused.as_deref(),
        "the focus"
    );
}

/// The test id of the node the system was told has the focus.
fn announced(cx: &mut VisualTestContext) -> Option<String> {
    let said: Value = serde_json::from_str(&dump(cx)).unwrap();
    let key = said["gpui_focus"].as_str()?;
    let id = said["nodes"][key]["aria"]["author_id"].as_str()?;
    Some(id.to_owned())
}

/// What only the person switches in Settings has no action for the system, and the keyboard alone
/// reaches and switches it, announced on the way; so does the masked key field, without its text.
#[gpui::test]
fn the_keyboard_answers_what_is_held_back_in_settings(cx: &mut TestAppContext) {
    let dir = project(cx);
    let (bench, cx) = workbench(&dir.0.join("project"), cx);
    cx.simulate_accessibility_activation();
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    let down_to = |id: &str, cx: &mut VisualTestContext| {
        for _ in 0..24 {
            if announced(cx).as_deref() == Some(id) {
                return;
            }
            cx.simulate_keystrokes("down");
        }
        panic!("{id} is never announced");
    };
    let held_back = |id: &str, cx: &mut VisualTestContext| {
        let (nodes, _) = system(&dump(cx));
        assert!(nodes[id].actions.is_empty(), "{id}: {:?}", nodes[id]);
        nodes[id].clone()
    };
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::AgentRights, window, cx)
    });
    let id = "settings-outside-mcp";
    down_to(id, cx);
    let before = held_back(id, cx);
    // It lowers security: the row asks, with the keys on Keep Off (SPEC-0388 behaviour 48).
    cx.simulate_keystrokes("enter");
    assert_eq!(announced(cx).as_deref(), Some("settings-exposes-keep"));
    held_back("settings-exposes-turn-on", cx);
    assert_eq!(held_back(id, cx).value, before.value, "only asks");
    cx.simulate_keystrokes("right enter");
    assert_ne!(held_back(id, cx), before, "Turn On changes nothing");
    assert_eq!(announced(cx).as_deref(), Some(id));

    // The Claude row asks at the first switch. Keep the API key has the keys first; ← goes to Use
    // my Claude plan (SPEC-0368 behaviour 3).
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    let id = "settings-ai-7";
    let (plan, keep) = (
        "settings-ai-claude-confirm-plan",
        "settings-ai-claude-confirm-keep",
    );
    for _ in 0..20 {
        cx.simulate_keystrokes("up");
    }
    down_to(id, cx);
    let value = |cx: &mut VisualTestContext| held_back(id, cx).value;
    for answer in ["enter", "escape", "left escape", "left right enter"] {
        cx.simulate_keystrokes("enter");
        assert_eq!(announced(cx).as_deref(), Some(keep), "before {answer}");
        cx.simulate_keystrokes(answer);
        assert_eq!(announced(cx).as_deref(), Some(id), "after {answer}");
        assert_eq!(value(cx).as_deref(), Some("API key"), "after {answer}");
    }
    cx.simulate_keystrokes("enter left");
    assert_eq!(announced(cx).as_deref(), Some(plan));
    held_back(plan, cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(value(cx).as_deref(), Some("My Claude plan"));
    assert_eq!(announced(cx).as_deref(), Some(id));
}

/// Asks for `action` on the node with the test id `id`, as a screen reader does; the click it
/// comes to is delivered as the app does (its own test: `ui_driver_window_tests`).
fn press(id: &str, action: Action, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let node = driver_tree(cx)
        .iter()
        .find(|n| n.test_id() == Some(id))
        .unwrap_or_else(|| panic!("{id} is not there"))
        .id;
    let asked = Rc::new(Cell::new(None));
    let at = asked.clone();
    semantics::on_press(move |x, y, _, _| at.set(Some(gpui::point(px(x), px(y)))));
    cx.simulate_accessibility_action(NodeId(node), action);
    if let Some(at) = asked.take() {
        cx.simulate_mouse_move(at, None, gpui::Modifiers::default());
        cx.simulate_click(at, gpui::Modifiers::default());
    }
    cx.run_until_parked();
}

const SECRET: &str = "correct-horse-battery";
const PLAIN: &str = "plain-host-name";

/// A window of buttons that write down their presses, fields with and without a secret.
struct Parts {
    pressed: Rc<RefCell<Vec<&'static str>>>,
    covered: Rc<Cell<bool>>,
    /// Of `allow`, and of what is typed into in the field `token`.
    focus: [FocusHandle; 2],
}

impl Render for Parts {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        semantics::begin_frame(window);
        let button = |id: &'static str, semantics: Semantics| {
            let pressed = self.pressed.clone();
            div()
                .w(px(200.))
                .h(px(30.))
                .on_mouse_up(MouseButton::Left, move |_, _, _| {
                    pressed.borrow_mut().push(id)
                })
                .semantics(semantics.name(id).test_id(id).action(AxAction::Click))
        };
        let new = || Semantics::new(Role::Button);
        div()
            .size_full()
            .child(button("free", new()))
            .child(button("off", new().enabled(false)))
            .child(
                button("allow", new().effects(&[Effect::Trust]))
                    .track_focus(&self.focus[0])
                    .on_key_down({
                        let pressed = self.pressed.clone();
                        move |_, _, _| pressed.borrow_mut().push("allow by key")
                    }),
            )
            .child(button("decide", new().reserved(Reserved::Decision)))
            .child(
                div().w(px(200.)).h(px(30.)).semantics(
                    Semantics::new(Role::PasswordInput)
                        .name("Password")
                        .value(SECRET)
                        .test_id("password"),
                ),
            )
            .child(
                div()
                    .w(px(200.))
                    .h(px(30.))
                    .semantics(
                        Semantics::new(Role::TextInput)
                            .name("Token")
                            .value(SECRET)
                            .test_id("token")
                            .secret(),
                    )
                    .child(div().track_focus(&self.focus[1])),
            )
            .child(
                div().w(px(200.)).h(px(30.)).semantics(
                    Semantics::new(Role::TextInput)
                        .name("Host")
                        .value(PLAIN)
                        .test_id("host"),
                ),
            )
            .children(self.covered.get().then(|| {
                button("cover", new().overlay(true))
                    .absolute()
                    .top_0()
                    .left_0()
            }))
            .children(semantics::frame_end(false))
    }
}

type Pressed = Rc<RefCell<Vec<&'static str>>>;

fn parts(cx: &mut TestAppContext) -> (Pressed, Rc<Cell<bool>>, &mut VisualTestContext) {
    let (pressed, covered) = (Pressed::default(), Rc::new(Cell::new(false)));
    let (p, c) = (pressed.clone(), covered.clone());
    let window = cx.add_window(move |_, cx| Parts {
        pressed: p,
        covered: c,
        focus: [cx.focus_handle(), cx.focus_handle()],
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(600.), px(400.)));
    cx.simulate_accessibility_activation();
    (pressed, covered, cx)
}

#[gpui::test]
fn the_focus_is_announced_without_a_word_of_the_view(cx: &mut TestAppContext) {
    let (pressed, _, cx) = parts(cx);
    assert_eq!(announced(cx), None);
    let focus = |at: usize, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let view = window.root::<Parts>().flatten().unwrap();
            let handle = view.read(cx).focus[at].clone();
            window.focus(&handle, cx);
        });
        cx.run_until_parked();
    };
    focus(0, cx);
    assert_eq!(announced(cx).as_deref(), Some("allow"));
    cx.simulate_keystrokes("space");
    assert_eq!(*pressed.borrow(), ["allow by key"]);
    // The focus is on an undescribed element in the field.
    focus(1, cx);
    assert_eq!(announced(cx).as_deref(), Some("token"));
    // The driver's rules for keys go by the view's own word, as before.
    assert!(driver_tree(cx).focused().is_none());
}

#[gpui::test]
fn a_secret_never_reaches_the_system(cx: &mut TestAppContext) {
    let (_, _, cx) = parts(cx);
    let dump = dump(cx);
    let (nodes, _) = system(&dump);
    assert_eq!(nodes["password"].name.as_deref(), Some("Password"));
    assert_eq!(nodes["password"].value, None);
    assert_eq!(nodes["token"].value, None);
    assert_eq!(nodes["host"].value.as_deref(), Some(PLAIN));
    assert!(!dump.contains(SECRET), "{dump}");
}

#[gpui::test]
fn a_screen_reader_presses_what_the_person_could_and_answers_nothing_for_them(
    cx: &mut TestAppContext,
) {
    let (pressed, covered, cx) = parts(cx);
    press("free", Action::Click, cx);
    assert_eq!(*pressed.borrow(), ["free"]);
    for id in ["off", "allow", "decide"] {
        press(id, Action::Click, cx);
        assert_eq!(*pressed.borrow(), ["free"], "{id}");
    }
    let (nodes, _) = system(&dump(cx));
    for id in ["allow", "decide"] {
        assert!(nodes[id].actions.is_empty(), "{id}: {:?}", nodes[id]);
    }
    // What lies over the button would get the click: nothing is pressed.
    covered.set(true);
    cx.update(|window, _| window.refresh());
    press("free", Action::Click, cx);
    assert_eq!(*pressed.borrow(), ["free"]);
}

/// What the tests below change in their window, and the way its rows are described.
#[derive(Clone, Default)]
struct Shape {
    label: &'static str,
    wide: bool,
    off: bool,
    chosen: usize,
    without_last: bool,
}

struct Changing(Rc<RefCell<Shape>>);

impl Render for Changing {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        semantics::begin_frame(window);
        let shape = self.0.borrow().clone();
        let rows = 4 - usize::from(shape.without_last);
        let row = move |i: usize| {
            let semantics = Semantics::new(Role::Button)
                .name(if i == 1 { shape.label } else { "Row" })
                .test_id(format!("row-{i}"))
                .enabled(!(shape.off && i == 2))
                .focused(shape.chosen == i)
                .action(AxAction::Click)
                .effects(&[Effect::None]);
            let width = if shape.wide && i == 0 { 90. } else { 40. };
            div().w(px(width)).h(px(20.)).semantics(semantics)
        };
        div()
            .size_full()
            .semantics(Semantics::new(Role::List).test_id("list"))
            .children((0..rows).map(row))
            .children(semantics::frame_end(false))
    }
}

/// What the system holds, in the order of the ids.
fn held(cx: &mut VisualTestContext) -> Vec<(NodeId, gpui::accesskit::Node)> {
    cx.run_until_parked();
    let mut nodes = cx.accessibility_tree();
    nodes.sort_by_key(|(id, _)| id.0);
    nodes
}

/// Draws the window; what the system holds then must be what it holds when the window remembers
/// nothing of the frames before and says everything again. Returns that.
fn says_all(what: &str, cx: &mut VisualTestContext) -> Vec<(NodeId, gpui::accesskit::Node)> {
    cx.update(|window, _| window.refresh());
    let kept = held(cx);
    let tree = driver_tree(cx);
    cx.update(|window, _| {
        semantics::forget(semantics::window_id(window));
        window.refresh();
    });
    assert_eq!(kept, held(cx), "{what}");
    let anew = driver_tree(cx);
    assert!(tree.iter().eq(anew.iter()), "{what}");
    assert_eq!(tree.announced(), anew.announced(), "{what}");
    kept
}

/// An answer that is spoken, with a button drawn in it, and labels described in other ways.
struct Spoken(Rc<RefCell<(&'static str, Live)>>);

impl Render for Spoken {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        semantics::begin_frame(window);
        let (sentence, live) = *self.0.borrow();
        let line = || div().w(px(200.)).h(px(20.));
        let label = |id: &str| Semantics::new(Role::Label).test_id(id);
        let button = Semantics::new(Role::Button)
            .name("Trust Project…")
            .test_id("button")
            .action(AxAction::Click)
            .effects(&[Effect::None]);
        div()
            .size_full()
            .child(
                line()
                    .semantics(Semantics::spoken("answer", sentence, live))
                    .child(div().size(px(10.)).semantics(button)),
            )
            .child(line().semantics(label("named").name("Not connected")))
            .child(line().semantics(label("both").name("State").value("Ready")))
            .children(semantics::frame_end(false))
    }
}

/// Behaviours 45c and 45d (AK-30, AK-31): the system is told which sentence to speak, and what a label
/// says is its value there, not said a second time as its name.
#[gpui::test]
fn the_system_gets_what_is_spoken_and_the_words_of_a_label(cx: &mut TestAppContext) {
    use gpui::accesskit;
    let said = Rc::new(RefCell::new(("Not started", Live::Polite)));
    let shown = said.clone();
    let window = cx.add_window(move |_, _| Spoken(shown));
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_accessibility_activation();
    let node = |cx: &mut VisualTestContext, id: &str| {
        let nodes = says_all(id, cx);
        let found = nodes.into_iter().find(|(_, n)| n.author_id() == Some(id));
        found.unwrap_or_else(|| panic!("no {id}"))
    };
    let (first, answer) = node(cx, "answer");
    assert_eq!(answer.live(), Some(accesskit::Live::Polite));
    assert_eq!(
        (answer.label(), answer.value()),
        (None, Some("Not started"))
    );
    assert!(answer.children().is_empty(), "the button is not spoken");
    assert_eq!(node(cx, "button").1.live(), None);

    // Another sentence at the same place is a change of the same node.
    *said.borrow_mut() = ("Not done", Live::Assertive);
    let (second, answer) = node(cx, "answer");
    assert_eq!(second, first);
    assert_eq!(answer.live(), Some(accesskit::Live::Assertive));
    assert_eq!(answer.value(), Some("Not done"));

    let (_, named) = node(cx, "named");
    let words = (named.label(), named.value(), named.live());
    assert_eq!(words, (None, Some("Not connected"), None));
    let (_, both) = node(cx, "both");
    assert_eq!((both.label(), both.value()), (Some("State"), Some("Ready")));
    agree("the spoken window", cx);
}

/// Behaviour 41: a frame says only what changed, and the system still holds the tree of the frame
/// shown, whatever changes, also when a reader comes later, leaves or comes back.
#[gpui::test]
fn what_is_kept_between_frames_is_never_old(cx: &mut TestAppContext) {
    let shape = Rc::new(RefCell::new(Shape {
        label: "One",
        chosen: 9,
        ..Shape::default()
    }));
    let mut windows = Vec::new();
    for _ in 0..2 {
        let shape = shape.clone();
        let window = cx.add_window(move |_, _| Changing(shape));
        windows.push(VisualTestContext::from_window(window.into(), cx).into_mut());
    }
    let mut windows = windows.into_iter();
    let (cx, other) = (windows.next().unwrap(), windows.next().unwrap());
    let has_tree = |cx: &mut VisualTestContext| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| semantics::tree(semantics::window_id(window)).is_some())
    };
    assert!(!has_tree(cx));
    // The driver works first, the reader comes later.
    semantics::set_consumer(Consumer::Driver, true);
    assert!(has_tree(cx));
    semantics::set_consumer(Consumer::Driver, false);
    cx.simulate_accessibility_activation();
    let mut before = says_all("a reader came", cx);
    assert_eq!(before.len(), 6);

    type Change = fn(&mut Shape);
    let changes: [(&str, Change); 6] = [
        ("a label", |s| s.label = "Two"),
        ("an enabled state", |s| s.off = true),
        ("the focus", |s| s.chosen = 3),
        ("bounds", |s| s.wide = true),
        ("a removed node", |s| s.without_last = true),
        ("a node that came back", |s| s.without_last = false),
    ];
    for (what, change) in changes {
        change(&mut shape.borrow_mut());
        let now = says_all(what, cx);
        // The focus is no property of a node.
        assert_eq!(now == before, what == "the focus", "{what}");
        before = now;
        // The state is the driver's too.
        let last = driver_tree(cx).focused().map(|n| n.id);
        assert_eq!(
            last.is_some(),
            shape.borrow().chosen == 3 && now_has(cx, "row-3")
        );
    }
    assert_eq!(announced(cx).as_deref(), Some("row-3"));

    // The window is not described for a reader of another one.
    assert!(!has_tree(other));
    other.simulate_accessibility_activation();
    assert_eq!(says_all("the second window", other), held(cx));

    // Gone and back before the next frame: the adapter has an empty tree and gets all of it.
    cx.simulate_accessibility_deactivation();
    cx.simulate_accessibility_activation();
    assert_eq!(says_all("a reader came back", cx), before);
    cx.simulate_accessibility_deactivation();
    shape.borrow_mut().label = "Three";
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.simulate_accessibility_activation();
    assert_ne!(says_all("a reader came back later", cx), before);
}

fn now_has(cx: &mut VisualTestContext, id: &str) -> bool {
    driver_tree(cx).iter().any(|n| n.test_id() == Some(id))
}

/// Describes itself with a child that fills it, as an element without a better way does.
struct ByChild(gpui::Stateful<gpui::Div>);

impl ParentElement for ByChild {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.0.extend(elements);
    }
}

/// Elements with borders, padding, scrolling and broken sizes, each described both ways.
struct BothWays(gpui::ScrollHandle);

impl Render for BothWays {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui::StatefulInteractiveElement;
        semantics::begin_frame(window);
        let says = |id: String| Semantics::new(Role::Group).test_id(id);
        let mut all = Vec::new();
        for (n, side) in [10.3, 33.35, 57.5].into_iter().enumerate() {
            for border in [0., 1., 3.] {
                for scrolls in [false, true] {
                    let id = format!("{n}-{border}-{scrolls}");
                    let part = div()
                        .id(gpui::ElementId::Name(id.clone().into()))
                        .w(px(side * 2.))
                        .h(px(side))
                        .p(px(2.7))
                        .ml(px(0.4))
                        .border(px(border));
                    let part = match scrolls {
                        true => part.overflow_y_scroll().track_scroll(&self.0),
                        false => part,
                    };
                    let ByChild(part) = ByChild(part).semantics(says(format!("child {id}")));
                    let inner = div()
                        .h(px(90.))
                        .w(px(7.2))
                        .semantics(says(format!("in {id}")));
                    all.push(part.semantics(says(format!("note {id}"))).child(inner));
                }
            }
        }
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .children(all)
            .children(semantics::frame_end(false))
    }
}

/// An element is described where a child filling it would be painted, without that child.
#[gpui::test]
fn an_element_is_described_where_a_child_filling_it_is(cx: &mut TestAppContext) {
    let scroll = gpui::ScrollHandle::new();
    let handle = scroll.clone();
    let window = cx.add_window(move |_, _| BothWays(handle));
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_accessibility_activation();
    for down in [0., 12.5] {
        scroll.set_offset(gpui::point(px(0.), px(-down)));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let tree = driver_tree(cx);
        let find = |id: String| tree.iter().find(|n| n.test_id() == Some(&id)).unwrap();
        let mut compared = 0;
        for node in tree.iter() {
            let Some(id) = node.test_id().and_then(|id| id.strip_prefix("note ")) else {
                continue;
            };
            let child = find(format!("child {id}"));
            assert_eq!(node.bounds(), child.bounds(), "{id}");
            assert_eq!(node.visible_bounds, child.visible_bounds, "{id}");
            compared += 1;
        }
        assert_eq!(compared, 18);
    }
}

/// What the frames of a measured window do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Frames {
    /// The selection goes to the next row, as with an arrow key.
    Select,
    /// Every row moves, as when the list is scrolled.
    Move,
}

/// Many described rows, as a long list has, with the frames drawn so far.
struct Many(usize, Frames, usize);

impl Render for Many {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        semantics::begin_frame(window);
        self.2 += 1;
        let (selected, down) = match self.1 {
            Frames::Select => (self.2 % self.0, 0.),
            Frames::Move => (3, (self.2 % 50) as f32),
        };
        let row = |i: usize| {
            let semantics = Semantics::new(Role::TreeItem)
                .name(format!("Row {i}"))
                .test_id(format!("row-{i}"))
                .selected(i == selected)
                .action(AxAction::Click)
                .effects(&[Effect::None]);
            div().w(px(20.)).h(px(8.)).semantics(semantics)
        };
        div()
            .size_full()
            .pt(px(down))
            .flex()
            .flex_wrap()
            .children((0..self.0).map(row))
            .children(semantics::frame_end(false))
    }
}

/// Who reads the tree of a measured window.
#[derive(Clone, Copy, PartialEq)]
enum Reads {
    Nobody,
    Driver,
    ScreenReader,
}

/// The processor time in milliseconds one drawn frame of `cx`'s window takes. The frame is work of
/// this thread alone and waits for nothing, so on a quiet computer this is the time on the clock;
/// on a busy one it leaves out the time other programs had the processor.
/// Returns it with the number of elements in the tree of that frame. The other windows are not
/// drawn meanwhile, and what one of them keeps for its reader is no work of this one.
fn frame(reads: Reads, cx: &mut VisualTestContext) -> (f64, usize) {
    let used = || ferris_idea_core::thread_cpu::used().expect("the time of the thread");
    cx.update(|window, cx| {
        semantics::set_consumer(Consumer::Driver, reads == Reads::Driver);
        window.refresh();
        let start = used();
        window.draw(cx).clear(cx);
        let took = used().saturating_sub(start).as_secs_f64() * 1000.;
        semantics::set_consumer(Consumer::Driver, false);
        let tree = semantics::tree(semantics::window_id(window));
        (took, tree.map_or(0, |t| t.len()))
    })
}

/// Behaviour 41, for the UI driver and for a screen reader: what the tree of 5,000 nodes adds to a
/// frame, at most 1 ms at the 95th percentile. The windows take turns frame by frame, so what the
/// computer does besides meets all of them, and two windows without a reader are the control: when
/// they differ by more than 0.2 ms, the measurement says nothing. Only a release build says
/// something, so it runs by name.
///
/// In each frame the selection moves on, so something always changes. What a frame costs in which
/// all 5,000 elements move at once is printed beside it: every node is new then.
#[gpui::test]
#[ignore = "a measurement: release build"]
fn ak12_the_cost_of_the_tree(cx: &mut TestAppContext) {
    const ARMS: [Reads; 4] = [
        Reads::Nobody,
        Reads::Driver,
        Reads::ScreenReader,
        Reads::Nobody,
    ];
    let mut failed = Vec::new();
    for (nodes, frames) in [
        (500, Frames::Select),
        (5_000, Frames::Select),
        (5_000, Frames::Move),
    ] {
        let mut windows: Vec<&mut VisualTestContext> = Vec::new();
        for reads in ARMS {
            let window = cx.add_window(move |_, _| Many(nodes, frames, 0));
            let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
            cx.simulate_resize(gpui::size(px(1400.), px(900.)));
            if reads == Reads::ScreenReader {
                cx.simulate_accessibility_activation();
            }
            windows.push(cx);
        }
        let mut times = vec![Vec::new(); ARMS.len()];
        for turn in 0..330 {
            for step in 0..ARMS.len() {
                let arm = (turn + step) % ARMS.len();
                let (took, elements) = frame(ARMS[arm], windows[arm]);
                let read = ARMS[arm] != Reads::Nobody;
                assert_eq!(elements, if read { nodes } else { 0 });
                if turn >= 30 {
                    times[arm].push(took);
                }
            }
        }
        let p95: Vec<f64> = times
            .iter_mut()
            .map(|all| {
                all.sort_by(f64::total_cmp);
                all[all.len() * 95 / 100]
            })
            .collect();
        let without = p95[0].min(p95[3]);
        let control = (p95[0] - p95[3]).abs();
        let (driver, reader) = (p95[1] - without, p95[2] - without);
        println!(
            "{{\"nodes\":{nodes},\"frames\":\"{frames:?}\",\"without_ms_p95\":{without:.3},\"control_ms\":{control:.3},\"driver_added_ms\":{driver:.3},\"reader_added_ms\":{reader:.3}}}"
        );
        if control > 0.2 {
            failed.push(format!(
                "not measured: the control differs by {control:.3} ms"
            ));
        } else if (nodes, frames) == (5_000, Frames::Select) && driver.max(reader) > 1. {
            failed.push(format!(
                "5,000 nodes add {driver:.3} ms for the driver, {reader:.3} ms for a reader"
            ));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// SPEC-0369 AK-24: the safe mode bar and the question before a file that may hold credentials is read
/// out keep Ferris IDEA's own words, whatever language of their own the person uses.
#[test]
fn no_question_takes_words_of_the_own_language() {
    a_language_of_the_run::asks_in_its_own_words(&[
        (
            "workbench_held_back.rs",
            "ak13_the_system_gets_the_tree_of_the_driver",
            "trust-project",
        ),
        (
            "workbench_release.rs",
            "release::only_the_persons_key_releases_a_file",
            "release-text-show",
        ),
    ]);
}
