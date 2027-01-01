//! `SPEC-0394` behaviours 3 to 12 (AK-15 to AK-18, AK-20, AK-22): the preview beside a Markdown file in a
//! window of the test harness, each way once by mouse alone and once by keyboard alone. Whether the window's
//! texts are heard and its language are values of the whole process, so these tests have one of their
//! own and take turns.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ferris_idea_core::{IdeSettings, PreviewView};
use ferris_idea_uidriver::Role;
use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile};
use ferris_idea_workbench::semantics::{self, Consumer};
use ferris_idea_workbench::{Area, EditorView, WorkbenchView};
use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Point, TestAppContext,
    VisualTestContext, point, px,
};

type Bench = Entity<WorkbenchView>;
type Editor = Entity<EditorView>;

/// The project that nobody trusted.
const UNTRUSTED: &str = "untrusted";

static TURN: Mutex<()> = Mutex::new(());

const README: &str = "# Lantern Books\n\nA small shop.\n\n| Day | From |\n|:--|--:|\n| Friday | 10:00 |\n| Saturday | 11:00 |\n\n- [x] Print the signs\n- [ ] Check\n\nSee [the notes](docs/HELPERS.md#keys) or [write](https://lantern.example/contact).\n";
const NOTES: &str = "# Notes\n\nText.\n\n## Keys\n\nUnder the mat.\n";

struct Project {
    root: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn window(tag: &str, cx: &mut TestAppContext) -> (Bench, &'static mut VisualTestContext, Project) {
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let root = std::env::temp_dir().join(format!("ferris-preview-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("docs")).unwrap();
    let root = root.canonicalize().unwrap();
    for (path, text) in [
        ("README.md", README),
        ("docs/HELPERS.md", NOTES),
        ("a.txt", "one\ntwo\n"),
    ] {
        std::fs::write(root.join(path), text).unwrap();
    }
    // Safe mode holds for the whole process: every project but one is trusted.
    ferris_idea_core::trust::enforce();
    if tag != UNTRUSTED {
        ferris_idea_core::trust::trust_for_process(&root);
    }
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(root.join(".settings.toml")));
        cx.set_global(CurrentIdeSettings(IdeSettings::default()));
    });
    semantics::set_consumer(Consumer::SelfTest, true);
    cx.executor().allow_parking();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1700.), px(860.)));
    cx.run_until_parked();
    (bench, cx, Project { root, _turn: turn })
}

/// Presses and releases one key after the other: the toolkit presses the focused button on the release.
fn keys(cx: &mut VisualTestContext, keys: &'static str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        let keystroke = gpui::Keystroke::parse(key).unwrap();
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        cx.run_until_parked();
    }
}

fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    for _ in 0..600 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("timed out: {what}");
}

fn open(bench: &Bench, cx: &mut VisualTestContext, file: &Path) -> Editor {
    bench.update_in(cx, |b, window, cx| {
        b.open(file, window, cx);
        b.focus_editor(window, cx);
    });
    until(cx, "the file is open", |cx| {
        bench.read_with(cx, |b, _| b.active_path()).as_deref() == Some(file)
    });
    bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .expect("an editor is open")
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn nodes(cx: &mut VisualTestContext) -> Vec<UiNode> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
        tree.iter().cloned().collect()
    })
}

fn find(cx: &mut VisualTestContext, id: &str) -> Option<UiNode> {
    let mut found = nodes(cx);
    found.retain(|n| n.test_id() == Some(id));
    assert!(found.len() < 2, "{id} is said {} times", found.len());
    found.pop()
}

#[track_caller]
fn node(cx: &mut VisualTestContext, id: &str) -> UiNode {
    find(cx, id).unwrap_or_else(|| panic!("{id} is not drawn"))
}

fn middle(n: &UiNode) -> Point<gpui::Pixels> {
    let (x, y) = n.visible_bounds.expect("it is in view").centre();
    point(px(x), px(y))
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let at = middle(&node(cx, id));
    cx.simulate_click(at, Modifiers::none());
    draw(cx);
}

/// Lets the pause after the last key pass and what follows it be drawn.
fn read(bench: &Bench, cx: &mut VisualTestContext) {
    until(cx, "the preview is up to date", |cx| {
        cx.executor().advance_clock(Duration::from_millis(200));
        let shown = bench.read_with(cx, |b, cx| {
            b.preview_pane(cx).is_some_and(|p| p.read(cx).up_to_date())
        });
        draw(cx);
        shown
    });
}

fn show(bench: &Bench, cx: &mut VisualTestContext, file: &Path, view: &'static str) -> Editor {
    let editor = open(bench, cx, file);
    draw(cx);
    keys(cx, view);
    draw(cx);
    if view != CODE {
        read(bench, cx);
    }
    editor
}

const CODE: &str = "cmd-alt-4";
const SPLIT: &str = "cmd-alt-5";
const PREVIEW: &str = "cmd-alt-6";

fn marked(bench: &Bench, cx: &mut VisualTestContext) -> Option<(usize, Option<usize>)> {
    draw(cx);
    bench.read_with(cx, |b, cx| b.preview_pane(cx)?.read(cx).marked())
}

fn in_code(editor: &Editor, cx: &mut VisualTestContext) -> bool {
    draw(cx);
    cx.update(|window, cx| editor.read(cx).focus().is_focused(window))
}

fn in_preview(bench: &Bench, cx: &mut VisualTestContext) -> bool {
    draw(cx);
    bench.update_in(cx, |b, window, cx| {
        b.preview_pane(cx)
            .is_some_and(|p| p.read(cx).focus().is_focused(window))
    })
}

/// AK-15, AK-18: the three views by keys; the caret stays, the choice is that of the kind of file and is
/// kept, and a file without a preview says so.
#[gpui::test]
fn the_views_change_by_key_and_are_kept_per_kind(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("views", cx);
    let readme = project.root.join("README.md");
    let editor = open(&bench, cx, &readme);
    assert!(
        find(cx, "preview-content").is_none(),
        "a file opens as code"
    );
    editor.update(cx, |e, cx| e.go_to(2, 3, cx));
    let caret = editor.read_with(cx, |e, _| e.caret());

    keys(cx, SPLIT);
    read(&bench, cx);
    assert!(in_code(&editor, cx), "the keyboard stays in the code");
    assert_eq!(node(cx, "preview-block-0").role(), Role::Heading);
    assert_eq!(node(cx, "preview-block-0").name(), Some("Lantern Books"));
    keys(cx, PREVIEW);
    assert!(in_preview(&bench, cx));
    assert!(find(cx, "preview-divider").is_none(), "only the preview");
    keys(cx, CODE);
    assert!(in_code(&editor, cx));
    assert!(find(cx, "preview-content").is_none());
    assert_eq!(editor.read_with(cx, |e, _| e.caret()), caret);

    keys(cx, SPLIT);
    open(&bench, cx, &project.root.join("docs/HELPERS.md"));
    read(&bench, cx);
    assert_eq!(node(cx, "preview-block-0").name(), Some("Notes"));
    let kept = ferris_idea_core::load_ide_settings(&project.root.join(".settings.toml"));
    assert_eq!(kept.preview.markdown, PreviewView::Split);
    assert_eq!(kept.preview.json, PreviewView::Code);

    let text = open(&bench, cx, &project.root.join("a.txt"));
    draw(cx);
    keys(cx, SPLIT);
    assert!(find(cx, "preview-content").is_none());
    assert!(in_code(&text, cx));
    let said = bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned());
    assert!(said.contains("no preview"), "{said}");
}

/// AK-16, AK-20: typing changes the preview after a pause and draws nothing before; the caret's line and its
/// part carry the mark, in a table the row; undo takes the text back.
#[gpui::test]
fn typing_renews_the_preview_and_the_mark_goes_with_the_caret(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("typing", cx);
    let editor = show(&bench, cx, &project.root.join("README.md"), SPLIT);
    assert_eq!(marked(&bench, cx), Some((0, None)));
    editor.update(cx, |e, cx| e.go_to(7, 0, cx));
    let (table, row) = marked(&bench, cx).unwrap();
    assert_eq!(row, Some(2), "Saturday is the second row under the header");
    assert_eq!(
        node(cx, &format!("preview-row-{table}-2")).name(),
        Some("Saturday | 11:00")
    );

    semantics::set_consumer(Consumer::SelfTest, false);
    editor.update(cx, |e, cx| e.go_to(2, 13, cx));
    draw(cx);
    // The first key changes "saved" to "not saved", which is drawn at once.
    cx.simulate_input("!");
    draw(cx);
    let drawn = |cx: &mut VisualTestContext| {
        bench.read_with(cx, |b, cx| b.preview_pane(cx).unwrap().read(cx).drawn())
    };
    let before = drawn(cx);
    for key in ["a", "b", "c", "d"] {
        cx.simulate_input(key);
        cx.run_until_parked();
    }
    assert_eq!(
        drawn(cx),
        before,
        "a key alone draws nothing in the preview"
    );
    semantics::set_consumer(Consumer::SelfTest, true);
    read(&bench, cx);
    assert_eq!(
        node(cx, "preview-block-1").name(),
        Some("A small shop.!abcd")
    );
    assert_eq!(
        node(cx, "preview-truth").name(),
        Some("Shows what you typed, not saved yet")
    );
    for _ in 0..5 {
        keys(cx, "cmd-z");
    }
    read(&bench, cx);
    assert_eq!(node(cx, "preview-block-1").name(), Some("A small shop."));
}

/// AK-20: what belongs to the last line of a long document is in view, also while it is written.
#[gpui::test]
fn the_end_of_a_long_document_is_in_view(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("long", cx);
    let long: String = (0..600).map(|n| format!("Paragraph {n}.\n\n")).collect();
    std::fs::write(project.root.join("long.md"), long).unwrap();
    let editor = show(&bench, cx, &project.root.join("long.md"), SPLIT);
    editor.update(cx, |e, cx| e.go_to(1198, 14, cx));
    draw(cx);
    cx.simulate_input(" The end.");
    read(&bench, cx);
    let last = node(cx, "preview-block-599");
    assert_eq!(last.name(), Some("Paragraph 599. The end."));
    let seen = last.visible_bounds.expect("the last block is in view");
    assert!(seen.same(&last.bounds()), "whole: {seen:?}");
}

/// AK-15, AK-20 by mouse alone: a click on a row puts the caret on its line, the line between the halves is
/// dragged and made equal, a link opens the file at its heading.
#[gpui::test]
fn the_preview_is_used_by_mouse_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("mouse", cx);
    let readme = project.root.join("README.md");
    let editor = show(&bench, cx, &readme, SPLIT);
    let line = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.line_of(e.caret()));
    editor.update(cx, |e, cx| e.go_to(7, 0, cx));
    let (table, _) = marked(&bench, cx).unwrap();
    click(cx, &format!("preview-row-{table}-1"));
    assert_eq!(line(cx), 6);
    assert_eq!(marked(&bench, cx), Some((table, Some(1))));
    click(cx, "preview-block-0");
    assert_eq!(line(cx), 0);

    let width = |cx: &mut VisualTestContext| node(cx, "preview-content").bounds().w;
    let (was, from) = (width(cx), middle(&node(cx, "preview-divider")));
    let none = Modifiers::none();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(10.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(120.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_up(from + point(px(120.), px(0.)), MouseButton::Left, none);
    let now = width(cx);
    assert!((was - now - 120.).abs() < 8., "{was} became {now}");
    let position = middle(&node(cx, "preview-divider"));
    for click_count in [1, 2] {
        cx.simulate_event(MouseDownEvent {
            position,
            modifiers: none,
            button: MouseButton::Left,
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position,
            modifiers: none,
            button: MouseButton::Left,
            click_count,
        });
    }
    assert!((width(cx) - was).abs() < 2.);

    click(cx, "preview-link-0");
    let helpers = project.root.join("docs/HELPERS.md");
    until(cx, "the notes are open", |cx| {
        bench.read_with(cx, |b, _| b.active_path()).as_ref() == Some(&helpers)
    });
    let notes = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    assert_eq!(notes.read_with(cx, |e, _| e.line_of(e.caret())), 4);
}

/// AK-15 by keyboard alone: the next area reaches the preview, Tab its links and the line between the halves,
/// Escape the code; a web address is asked about and nothing opens before the answer.
#[gpui::test]
fn the_preview_is_used_by_keyboard_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("keys", cx);
    let editor = show(&bench, cx, &project.root.join("README.md"), SPLIT);
    keys(cx, "alt-f6");
    assert!(in_preview(&bench, cx));
    let has_keys = |cx: &mut VisualTestContext, id: &str| {
        draw(cx);
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
            tree.focused().and_then(|n| n.test_id()) == Some(id)
        })
    };
    assert!(has_keys(cx, "preview-content"));
    keys(cx, "tab");
    assert!(has_keys(cx, "preview-link-0"));
    keys(cx, "tab");
    assert!(has_keys(cx, "preview-link-1"));
    keys(cx, "enter");
    let (question, detail) = cx.pending_prompt().expect("the address is asked about");
    assert!(question.contains("browser"), "{question}");
    assert!(
        detail.contains("https://lantern.example/contact"),
        "{detail}"
    );
    assert!(cx.opened_url().is_none(), "nothing opens before the answer");
    cx.simulate_prompt_answer("Cancel");
    draw(cx);
    assert!(cx.opened_url().is_none());

    keys(cx, "tab");
    assert!(has_keys(cx, "preview-divider-keys"));
    let width = |cx: &mut VisualTestContext| node(cx, "preview-content").bounds().w;
    let was = width(cx);
    keys(cx, "right");
    assert!(width(cx) < was - 20.);
    keys(cx, "enter");
    assert!((width(cx) - was).abs() < 2.);
    keys(cx, "shift-tab");
    assert!(has_keys(cx, "preview-link-1"));
    keys(cx, "escape");
    assert!(in_code(&editor, cx));

    keys(cx, "alt-f6");
    keys(cx, "alt-f6");
    assert!(
        !in_preview(&bench, cx) && !in_code(&editor, cx),
        "the next area"
    );
}

/// AK-22: beside the code in a wide group, below it in a narrow one.
#[gpui::test]
fn the_preview_stands_below_the_code_in_a_narrow_group(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("narrow", cx);
    show(&bench, cx, &project.root.join("README.md"), SPLIT);
    let place = |cx: &mut VisualTestContext| {
        let (line, page) = (node(cx, "preview-divider"), node(cx, "preview-content"));
        (line.bounds(), page.bounds())
    };
    let (line, page) = place(cx);
    assert!(line.h > line.w && page.x > line.x, "{line:?} {page:?}");
    // The Project panel takes a third of the window.
    cx.simulate_resize(gpui::size(px(1440.), px(900.)));
    let (line, page) = place(cx);
    assert!(line.h > line.w && page.x > line.x, "{line:?} {page:?}");
    cx.simulate_resize(gpui::size(px(1000.), px(860.)));
    let (line, page) = place(cx);
    assert!(line.w > line.h && page.y > line.y, "{line:?} {page:?}");
}

/// AK-17: the texts of the preview follow the window's language.
#[gpui::test]
fn the_preview_speaks_the_windows_language(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("words", cx);
    show(&bench, cx, &project.root.join("README.md"), SPLIT);
    for (tag, truth) in [
        ("de", "Zeigt den jetzigen Text, wie gespeichert"),
        ("zh-CN", "显示当前文本，与已保存的相同"),
        ("bg", "Показва сегашния текст, както е запазен"),
        ("en", "Shows the present text, same as saved"),
    ] {
        // The setting is overruled by FERRIS_IDEA_LANG, which Cargo sets for the tests.
        ferris_idea_i18n::set_language(tag);
        cx.update(|_, cx| cx.refresh_windows());
        assert_eq!(node(cx, "preview-truth").name(), Some(truth), "{tag}");
    }
}

const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="36"><rect width="72" height="36" fill="#ffd27a"/></svg>"##;

fn with_pictures(project: &Project) -> PathBuf {
    let outside = project.root.with_extension("svg");
    std::fs::write(&outside, LOGO).unwrap();
    std::fs::create_dir_all(project.root.join("img")).unwrap();
    std::fs::write(project.root.join("img/logo.svg"), LOGO).unwrap();
    std::fs::write(project.root.join("img/broken.png"), "not a picture").unwrap();
    std::os::unix::fs::symlink(&outside, project.root.join("img/link.svg")).unwrap();
    let up = format!("../{}", outside.file_name().unwrap().to_string_lossy());
    let text = format!(
        "# Shop\n\n![Logo](img/logo.svg)\n\n![Broken](img/broken.png)\n\n![Link](img/link.svg)\n\n![Up]({up}) ![Whole]({})\n\n![Web](https://lantern.example/web.png)\n\n[![Notes](img/logo.svg)](docs/HELPERS.md)\n",
        outside.display()
    );
    let file = project.root.join("pictures.md");
    std::fs::write(&file, text).unwrap();
    file
}

fn drawn(bench: &Bench, cx: &mut VisualTestContext) -> usize {
    bench.read_with(cx, |b, cx| {
        b.preview_pane(cx).unwrap().read(cx).pictures_drawn()
    })
}

/// AK-10, behaviour 12: a picture of the project is drawn in its own size, everything else is its
/// description with the reason; a picture that is a link leads there; a changed file is read again.
#[gpui::test]
fn pictures_of_the_project_are_drawn_and_no_others(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("pictures", cx);
    let file = with_pictures(&project);
    show(&bench, cx, &file, SPLIT);
    until(cx, "the picture is drawn", |cx| drawn(&bench, cx) == 1);
    let logo = node(cx, "preview-block-1");
    assert_eq!((logo.role(), logo.name()), (Role::Image, Some("Logo")));
    let high = logo.bounds().h;
    assert!((36. ..60.).contains(&high), "in its own size: {high}");
    let mut said = nodes(cx);
    said.retain(|n| {
        n.test_id()
            .is_some_and(|id| id.starts_with("preview-block-"))
    });
    let all: Vec<_> = said
        .iter()
        .map(|n| format!("{:?}: {:?}", n.name(), n.node.description()))
        .collect();
    let all = all.join("\n");
    assert!(all.contains("Broken") && all.contains("no PNG"), "{all}");
    assert!(all.contains("Link") && all.contains("Web"), "{all}");
    assert_eq!(drawn(&bench, cx), 1, "nothing from outside: {all}");

    let taller = LOGO.replace("height=\"36\"", "height=\"72\"");
    std::fs::write(project.root.join("img/logo.svg"), taller).unwrap();
    until(cx, "the changed file is read again", |cx| {
        cx.executor().advance_clock(Duration::from_secs(2));
        node(cx, "preview-block-1").bounds().h > high + 30.
    });

    let link = nodes(cx)
        .into_iter()
        .find(|n| n.role() == Role::Link && n.name() == Some("Notes"));
    let at = middle(&link.expect("the picture is a link"));
    cx.simulate_click(at, Modifiers::none());
    let helpers = project.root.join("docs/HELPERS.md");
    until(cx, "the notes are open", |cx| {
        bench.read_with(cx, |b, _| b.active_path()).as_ref() == Some(&helpers)
    });
    let _ = std::fs::remove_file(project.root.with_extension("svg"));
}

/// AK-13: in safe mode no picture is read before Show Pictures, by mouse and by keyboard; it gives no
/// trust.
#[gpui::test]
fn safe_mode_asks_before_it_draws_pictures(cx: &mut TestAppContext) {
    let (bench, cx, project) = window(UNTRUSTED, cx);
    let file = with_pictures(&project);
    show(&bench, cx, &file, SPLIT);
    draw(cx);
    assert_eq!(drawn(&bench, cx), 0);
    assert_eq!(node(cx, "preview-show-pictures").role(), Role::Button);
    click(cx, "preview-show-pictures");
    until(cx, "the picture is drawn", |cx| drawn(&bench, cx) == 1);
    assert!(find(cx, "preview-show-pictures").is_none());
    assert!(bench.read_with(cx, |b, _| b.safe_mode()));

    let other = project.root.join("other.md");
    std::fs::write(&other, "![Logo](img/logo.svg)\n").unwrap();
    open(&bench, cx, &other);
    read(&bench, cx);
    assert_eq!(drawn(&bench, cx), 0, "for each document");
    keys(cx, "alt-f6 shift-tab enter");
    until(cx, "the picture is drawn", |cx| drawn(&bench, cx) == 1);
    let _ = std::fs::remove_file(project.root.with_extension("svg"));
}

const OFFERS: &str = "{\"sale\": \"Winter\", \"offers\": [\n  {\"id\": 1, \"title\": \"Momo\"}\n  {\"id\": 2, \"title\": \"Krabat\"}\n]}\n";
const STOCK: &str = "title;price\nMomo;14\nKrabat;11;new\n";

fn data(project: &Project) -> (PathBuf, PathBuf) {
    let (json, csv) = (
        project.root.join("offers.json"),
        project.root.join("stock.csv"),
    );
    std::fs::write(&json, OFFERS).unwrap();
    std::fs::write(&csv, STOCK).unwrap();
    (json, csv)
}

fn named(cx: &mut VisualTestContext, role: Role, name: &str) -> UiNode {
    let mut found = nodes(cx);
    found.retain(|n| n.role() == role && n.name() == Some(name));
    assert_eq!(found.len(), 1, "{name}");
    found.remove(0)
}

fn row(bench: &Bench, cx: &mut VisualTestContext) -> Option<usize> {
    draw(cx);
    bench.read_with(cx, |b, cx| b.preview_pane(cx)?.read(cx).row())
}

/// AK-15, AK-21 by mouse alone: what stands before the fault is a tree, the fault and its line are named,
/// the comma is put in and taken back; a node leads to its line, folds, and the array becomes a table.
#[gpui::test]
fn json_is_a_tree_and_a_table_by_mouse_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("json-mouse", cx);
    let (json, _) = data(&project);
    let editor = show(&bench, cx, &json, SPLIT);
    let line = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.line_of(e.caret()));
    assert_eq!(node(cx, "preview-fault").name(), Some("A comma is missing"));
    assert_eq!(
        node(cx, "preview-truth").name(),
        Some("Only what stands before the fault")
    );
    assert_eq!(node(cx, "preview-content").role(), Role::Tree);
    click(cx, "preview-go-to-fault");
    assert_eq!(line(cx), 2);
    assert!(in_code(&editor, cx));
    click(cx, "preview-put-comma");
    read(&bench, cx);
    assert!(find(cx, "preview-fault").is_none());
    let fixed = OFFERS.replace("\"Momo\"}", "\"Momo\"},");
    let text = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.state.buffer.text());
    assert_eq!(text(cx), fixed);

    let krabat = named(cx, Role::TreeItem, "title: \"Krabat\"");
    cx.simulate_click(middle(&krabat), Modifiers::none());
    assert_eq!(line(cx), 2);
    assert_eq!(
        named(cx, Role::TreeItem, "title: \"Krabat\"").selected(),
        Some(true)
    );
    click(cx, "preview-as-table");
    read(&bench, cx);
    assert_eq!(node(cx, "preview-content").role(), Role::Table);
    assert_eq!(node(cx, "preview-cell-1-1").name(), Some("title: Krabat"));
    assert_eq!(row(&bench, cx), Some(1), "the caret's line is its row");
    click(cx, "preview-row-0");
    assert_eq!(line(cx), 1);
    click(cx, "preview-as-tree");
    read(&bench, cx);
    assert_eq!(
        named(cx, Role::TreeItem, "0: {2 names}").selected(),
        Some(true)
    );

    keys(cx, "cmd-alt-5");
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    keys(cx, "cmd-z");
    assert_eq!(text(cx), OFFERS, "one undo takes the comma back");
    read(&bench, cx);
    assert_eq!(
        node(cx, "preview-truth").name(),
        Some("Older than the text, from before the fault")
    );
    named(cx, Role::TreeItem, "title: \"Krabat\"");
}

/// AK-15 by keyboard alone: the arrows go through the tree and fold it, Tab reaches the buttons.
#[gpui::test]
fn json_is_a_tree_and_a_table_by_keyboard_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("json-keys", cx);
    let (json, _) = data(&project);
    let editor = show(&bench, cx, &json, SPLIT);
    let line = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.line_of(e.caret()));
    // The buttons come after the line between the halves: Tree, Table, Go to Line, the comma.
    keys(cx, "alt-f6 shift-tab");
    draw(cx);
    let at = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
        tree.focused().and_then(|n| n.test_id()).map(str::to_owned)
    });
    assert_eq!(at.as_deref(), Some("preview-put-comma"));
    keys(cx, "enter");
    read(&bench, cx);
    assert!(find(cx, "preview-fault").is_none());
    assert!(in_preview(&bench, cx));
    keys(cx, "home down down down down");
    assert_eq!((row(&bench, cx), line(cx)), (Some(4), 1));
    named(cx, Role::TreeItem, "id: 1");
    keys(cx, "left");
    assert_eq!(row(&bench, cx), Some(3), "to the entry around it");
    keys(cx, "left");
    assert_eq!(
        named(cx, Role::TreeItem, "0: {2 names}").expanded(),
        Some(false)
    );
    keys(cx, "right right");
    assert_eq!(row(&bench, cx), Some(4));
    keys(cx, "shift-tab enter");
    read(&bench, cx);
    assert_eq!(node(cx, "preview-content").role(), Role::Table);
    keys(cx, "tab down");
    assert_eq!((row(&bench, cx), line(cx)), (Some(1), 2));
    keys(cx, "escape");
    assert!(in_code(&editor, cx));
}

/// AK-5, AK-15: a CSV file is a table with the separator that was found; both switches by mouse and by
/// keyboard, a row leads to its line and one with too many cells says so.
#[gpui::test]
fn csv_is_a_table_with_its_switches(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("csv", cx);
    let (_, csv) = data(&project);
    let editor = show(&bench, cx, &csv, SPLIT);
    let line = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.line_of(e.caret()));
    assert_eq!(node(cx, "preview-column-1").name(), Some("price"));
    assert_eq!(
        node(cx, "preview-separator-semicolon").selected(),
        Some(true)
    );
    let uneven = node(cx, "preview-row-1");
    let about = uneven.node.description().unwrap_or_default().to_owned();
    assert!(about.contains("3 cells"), "{about}");
    click(cx, "preview-row-1");
    assert_eq!(line(cx), 2);
    click(cx, "preview-header-row");
    read(&bench, cx);
    assert_eq!(node(cx, "preview-cell-0-0").name(), Some("Column 1: title"));
    click(cx, "preview-separator-comma");
    read(&bench, cx);
    assert!(find(cx, "preview-column-1").is_none(), "one column");

    // The same by keyboard: the switch is the last button, the separators stand before it.
    keys(cx, "shift-tab shift-tab shift-tab shift-tab enter");
    read(&bench, cx);
    assert_eq!(
        node(cx, "preview-separator-semicolon").selected(),
        Some(true)
    );
    keys(cx, "tab tab tab enter");
    read(&bench, cx);
    assert_eq!(node(cx, "preview-header-row").checked(), Some(true));
    keys(cx, "tab end");
    assert_eq!((row(&bench, cx), line(cx)), (Some(1), 2));
    let kept = ferris_idea_core::load_ide_settings(&project.root.join(".settings.toml"));
    assert_eq!(kept.preview.csv, PreviewView::Split);
    assert_eq!(kept.preview.markdown, PreviewView::Code, "per kind of file");
}

/// Its table is wider than half of a group of 853 px, and one that is wider than the whole group.
const SHELVES: &str =
    "title;shelf;price\nMomo;A 3;14\nKrabat;B 1;11;new\n\"The Neverending Story\";;18.50\n";

fn tables(project: &Project) -> (PathBuf, PathBuf) {
    let (shelves, orders) = (
        project.root.join("shelves.csv"),
        project.root.join("orders.csv"),
    );
    std::fs::write(&shelves, SHELVES).unwrap();
    let names: Vec<String> = (0..16).map(|n| format!("column {n}")).collect();
    let mut rows = names.join(";") + "\n";
    for n in 0..200 {
        rows += &format!("{n};{}\n", ["x"; 15].join(";"));
    }
    std::fs::write(&orders, rows).unwrap();
    (shelves, orders)
}

/// Whether the preview stands below the code; if not, it stands beside it.
fn is_below(cx: &mut VisualTestContext) -> bool {
    let line = node(cx, "preview-divider").bounds();
    let page = node(cx, "preview-content").bounds();
    let below = line.w > line.h;
    let (under, right) = (page.y >= line.y + line.h, page.x >= line.x + line.w);
    assert_eq!((under, right), (below, !below), "{line:?} {page:?}");
    below
}

/// Whether the part is in view as a whole.
fn is_whole(cx: &mut VisualTestContext, id: &str) -> bool {
    let n = node(cx, id);
    n.visible_bounds.is_some_and(|seen| seen.same(&n.bounds()))
}

fn drag(cx: &mut VisualTestContext, from: Point<gpui::Pixels>, by: Point<gpui::Pixels>) {
    let none = Modifiers::none();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    for part in [0.1, 0.5, 1.] {
        cx.simulate_mouse_move(from + by * part, MouseButton::Left, none);
    }
    cx.simulate_mouse_up(from + by, MouseButton::Left, none);
    draw(cx);
}

/// AK-25 by mouse alone: a table that does not fit beside the code stands below it, a narrow one beside
/// it; the line between the halves turns nothing; the bar brings the last column of a wider one.
#[gpui::test]
fn a_wide_table_stands_below_the_code_by_mouse_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("wide-mouse", cx);
    cx.simulate_resize(gpui::size(px(1440.), px(900.)));
    let (shelves, orders) = tables(&project);
    let (_, narrow) = data(&project);
    let editor = open(&bench, cx, &shelves);
    click(cx, "show-as");
    click(cx, "show-as-split");
    read(&bench, cx);
    assert!(is_below(cx));
    assert_eq!(node(cx, "preview-cell-1-3").name(), Some("Column 4: new"));
    for id in ["preview-column-2", "preview-column-3", "preview-cell-1-3"] {
        assert!(is_whole(cx, id), "{id}");
    }
    assert!(find(cx, "preview-sideways").is_none(), "it fits");
    click(cx, "preview-cell-1-3");
    assert_eq!(editor.read_with(cx, |e, _| e.line_of(e.caret())), 2);
    let was = node(cx, "preview-content").bounds().h;
    let line = middle(&node(cx, "preview-divider"));
    drag(cx, line, point(px(0.), px(-150.)));
    assert!(is_below(cx) && node(cx, "preview-content").bounds().h > was + 100.);

    open(&bench, cx, &narrow);
    read(&bench, cx);
    assert!(!is_below(cx), "this one fits");
    let line = middle(&node(cx, "preview-divider"));
    drag(cx, line, point(px(150.), px(0.)));
    assert!(!is_below(cx), "who draws the line has chosen");

    open(&bench, cx, &orders);
    read(&bench, cx);
    assert!(is_below(cx));
    let position = middle(&node(cx, "preview-row-2"));
    cx.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-130.))),
        ..Default::default()
    });
    assert!(find(cx, "preview-row-0").is_none(), "the rows rolled");
    assert!(
        is_whole(cx, "preview-column-0"),
        "and the columns did not with them"
    );
    assert!(find(cx, "preview-column-15").is_none());
    let bar = node(cx, "preview-sideways").bounds();
    let start = point(px(bar.x + 30.), px(bar.y + bar.h / 2.));
    drag(cx, start, point(px(bar.w), px(0.)));
    assert!(is_whole(cx, "preview-column-15"));
    assert!(!is_whole(cx, "preview-row-9"), "the first columns are out");
    for _ in 0..3 {
        cx.simulate_click(start, Modifiers::none());
    }
    assert!(is_whole(cx, "preview-column-0"), "a click beside the thumb");
}

/// AK-25 by keyboard alone: the table stays below while it is typed, goes beside the code when there is
/// room, and the arrows reach its last column.
#[gpui::test]
fn a_wide_table_stands_below_the_code_by_keyboard_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("wide-keys", cx);
    cx.simulate_resize(gpui::size(px(1440.), px(900.)));
    let (shelves, orders) = tables(&project);
    let editor = show(&bench, cx, &shelves, SPLIT);
    assert!(is_below(cx) && is_whole(cx, "preview-cell-1-3"));
    assert!(in_code(&editor, cx), "the keyboard stays in the code");
    keys(cx, "cmd-a");
    cx.simulate_input("a;b");
    read(&bench, cx);
    assert!(find(cx, "preview-column-2").is_none(), "two columns");
    assert!(is_below(cx), "nothing jumps while it is typed");
    cx.simulate_resize(gpui::size(px(1700.), px(900.)));
    assert!(!is_below(cx), "the group has another width");

    let editor = show(&bench, cx, &orders, SPLIT);
    assert!(is_below(cx));
    keys(cx, "alt-f6");
    assert!(in_preview(&bench, cx));
    assert!(find(cx, "preview-column-15").is_none());
    for _ in 0..12 {
        keys(cx, "right");
    }
    assert!(is_whole(cx, "preview-column-15"));
    for _ in 0..12 {
        keys(cx, "left");
    }
    assert!(is_whole(cx, "preview-column-0"));
    keys(cx, "escape");
    assert!(in_code(&editor, cx));
}

/// A picture of 60 x 30 and one of 80 x 40 pixels.
const PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x3c\x00\x00\x00\x1e\x08\x06\x00\x00\x00\x70\x98\x7d\x4f\x00\x00\x00\x3b\x49\x44\x41\x54\x78\xda\xed\xcf\x31\x01\x00\x00\x04\x00\x30\x71\x44\x14\x51\x2b\x0a\x68\x60\xc7\x02\x2c\xb2\x7a\x3e\x09\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\x61\xe1\xdb\x02\xd4\x48\xe5\x29\x37\xd8\xe7\xe2\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";
const LARGER_PNG: &[u8] = b"\x89\x50\x4e\x47\x0d\x0a\x1a\x0a\x00\x00\x00\x0d\x49\x48\x44\x52\x00\x00\x00\x50\x00\x00\x00\x28\x08\x06\x00\x00\x00\x69\x60\x7d\x01\x00\x00\x00\x4f\x49\x44\x41\x54\x78\xda\xed\xd0\x31\x01\x00\x00\x04\x00\x30\x71\x44\x14\x51\x2b\x3a\xb8\x1c\x3b\x56\x60\x91\xd5\xc3\x5d\x48\x10\x28\x50\xa0\x40\x04\x0a\x14\x28\x10\x81\x02\x05\x0a\x44\xa0\x40\x81\x02\x11\x28\x50\xa0\x40\x04\x0a\x14\x28\x10\x81\x02\x05\x0a\x44\xa0\x40\x81\x02\x11\x28\x50\xa0\x40\x04\x0a\xfc\x61\x01\xb6\x9a\x09\x43\xd2\x5a\x3d\x92\x00\x00\x00\x00\x49\x45\x4e\x44\xae\x42\x60\x82";

fn scale(bench: &Bench, cx: &mut VisualTestContext) -> f32 {
    draw(cx);
    let scale = |b: &WorkbenchView, cx: &gpui::App| b.preview_pane(cx)?.read(cx).picture_scale();
    bench.read_with(cx, scale).expect("a picture is shown")
}

/// Whether it is shown whole, and how far its middle lies from the pane's.
fn lies(bench: &Bench, cx: &mut VisualTestContext) -> (bool, (f32, f32)) {
    draw(cx);
    bench.read_with(cx, |b, cx| {
        let pane = b.preview_pane(cx).expect("a picture is shown");
        pane.read(cx).picture_place()
    })
}

fn said(cx: &mut VisualTestContext) -> String {
    let counted = node(cx, "preview-counted");
    counted.name().unwrap_or_default().to_owned()
}

/// AK-15, AK-18 by mouse alone: a drawing beside its text, in every size, dragged and rolled; while its
/// text has a fault the drawing from before stays and says so; what comes from outside is counted.
#[gpui::test]
fn a_drawing_is_used_by_mouse_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("svg-mouse", cx);
    // So low that sixteen times the drawing, 1152 x 576, is larger than the pane both ways.
    cx.simulate_resize(gpui::size(px(1700.), px(500.)));
    let file = project.root.join("logo.svg");
    std::fs::write(&file, LOGO).unwrap();
    let editor = show(&bench, cx, &file, SPLIT);
    let content = node(cx, "preview-content");
    assert_eq!(content.role(), Role::Image);
    assert_eq!(content.name(), Some("Preview of logo.svg"));
    assert_eq!(scale(&bench, cx), 1., "never larger than it is at first");
    assert!(lies(&bench, cx).0);
    assert_eq!(node(cx, "preview-fit").selected(), Some(true));

    for _ in 0..8 {
        click(cx, "preview-larger");
    }
    assert_eq!(scale(&bench, cx), 16., "sixteen times is the most");
    let from = middle(&content);
    let none = Modifiers::none();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(50.), px(20.)), MouseButton::Left, none);
    cx.simulate_mouse_up(from + point(px(50.), px(20.)), MouseButton::Left, none);
    cx.simulate_mouse_move(from, None, none);
    assert_eq!(lies(&bench, cx), (false, (50., 20.)));
    for (delta, modifiers) in [((-10., -20.), none), ((0., -100.), Modifiers::command())] {
        cx.simulate_event(gpui::ScrollEvent {
            position: from,
            delta: gpui::ScrollDelta::Pixels(point(px(delta.0), px(delta.1))),
            modifiers,
            touch_phase: gpui::TouchPhase::Moved,
            source: Default::default(),
        });
        if modifiers == none {
            assert_eq!(lies(&bench, cx), (false, (40., 0.)));
        }
    }
    let smaller = scale(&bench, cx);
    assert!(smaller < 16. && smaller > 8., "{smaller}");
    click(cx, "preview-own-size");
    assert_eq!(scale(&bench, cx), 1.);
    assert_eq!(node(cx, "preview-own-size").selected(), Some(true));
    click(cx, "preview-smaller");
    assert!(scale(&bench, cx) < 0.7);
    click(cx, "preview-fit");
    assert_eq!(lies(&bench, cx), (true, (0., 0.)));

    let start = LOGO.chars().count() - "</svg>".len();
    let end_with = |cx: &mut VisualTestContext, tail: &str| {
        editor.update(cx, |e, cx| {
            let end = e.state.buffer.text().chars().count();
            e.replace_ranges(&[(start..end, tail.to_owned())], cx);
        });
        read(&bench, cx);
    };
    end_with(cx, "\n<g");
    let truth = node(cx, "preview-truth");
    let older = "Older than the text, from before the fault";
    assert_eq!(truth.name(), Some(older));
    assert_eq!(node(cx, "preview-content").role(), Role::Image);
    let fault = node(cx, "preview-fault");
    assert_eq!(fault.name(), Some("The text is not well-formed XML"));
    click(cx, "preview-go-to-fault");
    assert!(in_code(&editor, cx));
    end_with(
        cx,
        "\n<image href=\"https://lantern.example/a.png\" width=\"9\" height=\"9\"/></svg>",
    );
    assert!(find(cx, "preview-fault").is_none());
    let counted = said(cx);
    let outside = "1 picture from outside left out · SVG, 72 × 36";
    assert!(counted.starts_with(outside), "{counted}");
    let kept = ferris_idea_core::load_ide_settings(&project.root.join(".settings.toml"));
    assert_eq!(kept.preview.svg, PreviewView::Split);
    assert_eq!(kept.preview.markdown, PreviewView::Code);
}

/// AK-15 by keyboard alone; a picture has a tab of its own without code, comes back with it, stands in a second
/// group too, and is read again when its file changes.
#[gpui::test]
fn a_picture_is_used_by_keyboard_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("png-keys", cx);
    let file = project.root.join("shelf.png");
    std::fs::write(&file, PNG).unwrap();
    std::fs::write(project.root.join("none.png"), "not a picture").unwrap();
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    read(&bench, cx);
    let active = |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.active_path());
    assert_eq!(active(cx), Some(file.clone()));
    assert!(bench.read_with(cx, |b, _| b.active_editor_entity().is_none()));
    assert!(in_preview(&bench, cx), "the picture has the keyboard");
    assert_eq!(node(cx, "preview-content").role(), Role::Image);
    let counted = said(cx);
    assert!(counted.starts_with("PNG, 60 × 30 · 100 %"), "{counted}");
    let truth = node(cx, "preview-truth");
    assert_eq!(truth.name(), Some("Shows the file on the disk"));

    for _ in 0..7 {
        keys(cx, "cmd-=");
    }
    assert_eq!(scale(&bench, cx), 16.);
    keys(cx, "left");
    let still = "960 x 480 is smaller than the pane and stays in its middle";
    assert_eq!(lies(&bench, cx).1, (0., 0.), "{still}");
    cx.simulate_resize(gpui::size(px(1100.), px(500.)));
    draw(cx);
    keys(cx, "left");
    assert_eq!(lies(&bench, cx).1, (40., 0.));
    keys(cx, "right down");
    assert_eq!(lies(&bench, cx).1, (0., -40.));
    keys(cx, "cmd--");
    assert!(scale(&bench, cx) < 16.);
    keys(cx, "cmd-0");
    assert_eq!(scale(&bench, cx), 1.);
    keys(cx, "tab enter");
    assert!(lies(&bench, cx).0, "Fit is the first button");
    keys(cx, "tab tab tab enter");
    assert_eq!(scale(&bench, cx), 1.5, "the last one makes it larger");

    keys(cx, SPLIT);
    let note = bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned());
    assert_eq!(note, "A picture has no text to show.");

    std::fs::write(&file, LARGER_PNG).unwrap();
    until(cx, "the new picture is read", |cx| {
        cx.executor().advance_clock(Duration::from_secs(2));
        draw(cx);
        said(cx).starts_with("PNG, 80 × 40")
    });

    bench.update_in(cx, |b, window, cx| b.split_editor(false, window, cx));
    read(&bench, cx);
    let mut shown = nodes(cx);
    shown.retain(|n| n.role() == Role::Image && n.name() == Some("Preview of shelf.png"));
    assert_eq!(shown.len(), 2, "each group shows it");
    let named: Vec<_> = shown.iter().filter_map(UiNode::test_id).collect();
    assert_eq!(named, ["preview-content", "split-preview-content"]);
    bench.update_in(cx, |b, window, cx| b.unsplit(window, cx));
    keys(cx, "cmd-w");
    assert_eq!(active(cx), None);
    keys(cx, "cmd-shift-t");
    read(&bench, cx);
    assert!(in_preview(&bench, cx));

    let none = project.root.join("none.png");
    bench.update_in(cx, |b, window, cx| b.open(&none, window, cx));
    read(&bench, cx);
    let place = node(cx, "preview-place");
    let why = "No preview of this file. Not loaded: it is no PNG, JPEG, GIF, WebP or SVG picture";
    assert_eq!(place.name(), Some(why));
}

/// The test id, the place and the size of every part of the top bar but the button for the views.
fn beside_the_button(cx: &mut VisualTestContext) -> Vec<(String, String)> {
    let bar = nodes(cx);
    let of_the_bar = bar.iter().filter(|n| {
        let b = n.bounds();
        b.y + b.h <= 44. && b.h < 40.
    });
    let parts = of_the_bar.filter_map(|n| {
        let id = n.test_id().filter(|id| !id.starts_with("show-as"))?;
        Some((id.to_owned(), format!("{:?}", n.bounds())))
    });
    let mut parts: Vec<_> = parts.collect();
    parts.sort();
    for id in ["run-widget", "search-everywhere-button"] {
        assert!(parts.iter().any(|(i, _)| i == id), "{id}: {parts:?}");
    }
    parts
}

fn note(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
}

/// AK-19 by mouse alone: the button names the present view, its menu switches and ticks, previews go off
/// and come back, and nothing beside the button ever moves.
#[gpui::test]
fn the_button_of_the_views_is_used_by_mouse_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("button-mouse", cx);
    let (offers, _) = data(&project);
    let picture = project.root.join("shelf.png");
    std::fs::write(&picture, PNG).unwrap();

    open(&bench, cx, &project.root.join("a.txt"));
    assert!(find(cx, "show-as").is_none(), "a text has no preview");
    let bar = beside_the_button(cx);
    open(&bench, cx, &offers);
    let button = node(cx, "show-as");
    assert_eq!(button.name(), Some("Show this file as: Code"));
    let place = button.bounds();
    assert_eq!(beside_the_button(cx), bar);

    click(cx, "show-as");
    assert_eq!(node(cx, "show-as-menu").role(), Role::Menu);
    assert_eq!(node(cx, "show-as-code").checked(), Some(true));
    assert_eq!(node(cx, "show-as-split").checked(), Some(false));
    click(cx, "show-as");
    assert!(find(cx, "show-as-menu").is_none(), "a second click closes");
    for (row, name) in [("show-as-split", "Split"), ("show-as-preview", "Preview")] {
        click(cx, "show-as");
        click(cx, row);
        read(&bench, cx);
        assert!(find(cx, "show-as-menu").is_none());
        let button = node(cx, "show-as");
        let said = format!("Show this file as: {name}");
        assert_eq!(button.name(), Some(said.as_str()));
        assert!(button.bounds().same(&place), "as wide as its longest word");
        assert_eq!(beside_the_button(cx), bar, "{name}");
        let split = find(cx, "preview-divider").is_some();
        assert_eq!(split, name == "Split");
    }
    click(cx, "show-as");
    assert_eq!(node(cx, "show-as-preview").checked(), Some(true));
    let outside = middle(&node(cx, "preview-content"));
    cx.simulate_click(outside, Modifiers::none());
    assert!(find(cx, "show-as-menu").is_none(), "a click beside closes");

    // A picture has nothing but its preview.
    bench.update_in(cx, |b, window, cx| b.open(&picture, window, cx));
    read(&bench, cx);
    assert_eq!(beside_the_button(cx), bar);
    click(cx, "show-as");
    assert!(node(cx, "show-as-preview").enabled());
    for row in ["show-as-code", "show-as-split"] {
        let n = node(cx, row);
        assert!(!n.enabled(), "{row}");
        let why = n.node.description().unwrap_or_default();
        assert_eq!(why, "A picture has no text to show.");
        click(cx, row);
        assert!(find(cx, "show-as-menu").is_some(), "{row} does nothing");
    }
    assert_eq!(node(cx, "show-as-preview").checked(), Some(true));

    click(cx, "show-as-off");
    draw(cx);
    assert!(find(cx, "show-as").is_none());
    let content = node(cx, "preview-content");
    assert_eq!(content.role(), Role::Image, "a picture still opens");
    open(&bench, cx, &offers);
    assert!(find(cx, "preview-content").is_none());
    assert!(find(cx, "show-as").is_none());
    assert!(note(&bench, cx).starts_with("Previews are off"));
    click(cx, "answer-button");
    read(&bench, cx);
    assert!(node(cx, "show-as").bounds().same(&place));
    assert_eq!(
        node(cx, "show-as").name(),
        Some("Show this file as: Preview")
    );
    assert_eq!(beside_the_button(cx), bar);
}

/// Goes from area to area and then from part to part, as a person without a mouse does.
fn reach(bench: &Bench, cx: &mut VisualTestContext, area: Area, id: &str) {
    let mut left = 12;
    while bench.update_in(cx, |b, window, cx| b.focused_area(window, cx)) != Some(area) {
        assert!(left > 0, "{area:?} is not reached");
        left -= 1;
        keys(cx, "alt-f6");
        draw(cx);
    }
    for _ in 0..30 {
        draw(cx);
        let there = cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
            tree.announced().and_then(UiNode::test_id) == Some(id)
        });
        if there {
            return;
        }
        keys(cx, "tab");
    }
    panic!("{id} is not reached");
}

/// AK-19 by keyboard alone, with previews off none of their keys is left, and it is kept.
#[gpui::test]
fn the_button_of_the_views_is_used_by_keyboard_alone(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("button-keys", cx);
    let (offers, _) = data(&project);
    let editor = open(&bench, cx, &offers);
    let saved = |project: &Project| {
        ferris_idea_core::load_ide_settings(&project.root.join(".settings.toml")).preview
    };

    reach(&bench, cx, Area::Header, "show-as");
    keys(cx, "enter");
    assert_eq!(node(cx, "show-as-code").selected(), Some(true));
    keys(cx, "escape");
    assert!(find(cx, "show-as-menu").is_none());
    keys(cx, "enter down");
    assert_eq!(node(cx, "show-as-split").selected(), Some(true));
    keys(cx, "end");
    assert_eq!(node(cx, "show-as-off").selected(), Some(true));
    keys(cx, "home down enter");
    read(&bench, cx);
    assert!(find(cx, "show-as-menu").is_none(), "one Return, one choice");
    assert_eq!(node(cx, "show-as").name(), Some("Show this file as: Split"));
    assert_eq!(saved(&project).json, PreviewView::Split);

    reach(&bench, cx, Area::Header, "show-as");
    keys(cx, "space end enter");
    draw(cx);
    assert!(find(cx, "show-as").is_none());
    assert!(in_code(&editor, cx), "the keyboard goes back to the code");
    assert!(!saved(&project).enabled);
    assert_eq!(
        saved(&project).json,
        PreviewView::Split,
        "the choice is kept"
    );
    keys(cx, PREVIEW);
    assert!(find(cx, "preview-content").is_none(), "the key is gone");

    reach(&bench, cx, Area::Status, "answer-button");
    keys(cx, "enter");
    read(&bench, cx);
    assert!(saved(&project).enabled);
    assert_eq!(node(cx, "show-as").name(), Some("Show this file as: Split"));
    keys(cx, PREVIEW);
    assert_eq!(
        node(cx, "show-as").name(),
        Some("Show this file as: Preview")
    );
}

/// Behaviour 12: a small picture stands in the line of its text, in the middle of the line's height; the
/// mark and a click hold for the whole paragraph, and typing before it changes only the text.
#[gpui::test]
fn a_small_picture_stands_in_the_line_of_its_text(cx: &mut TestAppContext) {
    let (bench, cx, project) = window("line-picture", cx);
    with_pictures(&project);
    let file = project.root.join("line.md");
    let text = "# Shop\n\nBooks ![Logo](img/logo.svg) and `a b` more.\n\nEnd.\n";
    std::fs::write(&file, text).unwrap();
    let editor = show(&bench, cx, &file, SPLIT);
    until(cx, "the picture is drawn", |cx| drawn(&bench, cx) == 1);
    let [before, logo, after] = [1, 2, 3].map(|n| node(cx, &format!("preview-block-{n}")));
    assert_eq!(before.name(), Some("Books"));
    assert_eq!((logo.role(), logo.name()), (Role::Image, Some("Logo")));
    assert_eq!(after.name(), Some("and a b more."));
    let [b, l, a] = [&before, &logo, &after].map(UiNode::bounds);
    assert!(b.x + b.w <= l.x && l.x + l.w <= a.x, "{b:?} {l:?} {a:?}");
    for text in [&b, &a] {
        let off = (text.y + text.h / 2.) - (l.y + l.h / 2.);
        assert!(off.abs() < 1.5, "in the middle of the line: {off}");
    }

    click(cx, "preview-block-3");
    assert_eq!(editor.read_with(cx, |e, _| e.line_of(e.caret())), 2);
    assert_eq!(marked(&bench, cx), Some((1, None)), "the whole paragraph");
    editor.update(cx, |e, cx| e.go_to(2, 0, cx));
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.simulate_input("Old ");
    read(&bench, cx);
    assert_eq!(node(cx, "preview-block-1").name(), Some("Old Books"));
    assert!(node(cx, "preview-block-2").bounds().x > l.x + 10.);
}
