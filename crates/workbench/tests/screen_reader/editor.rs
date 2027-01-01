//! What a screen reader gets of an editor (`SPEC-0319` v21 behaviour 45f, AK-33): its lines, the
//! caret and the selection, also in a large file and while it is worked in by keyboard or mouse
//! alone; nothing of a file that may hold credentials.

use gpui::accesskit::{Node, Role as SystemRole};

use super::*;

/// The editor `id` and its runs of text, as the system holds them, after both the kept and the new
/// description agreed.
pub(super) fn editor_of(
    id: &str,
    what: &str,
    cx: &mut VisualTestContext,
) -> (Node, Vec<(NodeId, Node)>) {
    let held = says_all(what, cx);
    let node = |id: NodeId| held.iter().find(|(of, _)| *of == id).map(|(_, n)| n);
    let (_, editor) = held
        .iter()
        .find(|(_, n)| n.author_id() == Some(id))
        .unwrap_or_else(|| panic!("{what}: no {id}"));
    assert_eq!(editor.role(), SystemRole::MultilineTextInput, "{what}");
    let runs: Vec<_> = editor
        .children()
        .iter()
        .map(|id| (*id, node(*id).expect("a child that is there").clone()))
        .filter(|(_, n)| n.role() == SystemRole::TextRun)
        .collect();
    let mut value = String::new();
    for (_, run) in &runs {
        let words = run.value().unwrap();
        let chars = run.character_lengths().len();
        let bytes: usize = run
            .character_lengths()
            .iter()
            .map(|l| usize::from(*l))
            .sum();
        assert_eq!(
            (words.len(), words.chars().count()),
            (bytes, chars),
            "{what}"
        );
        let (places, widths) = (run.character_positions(), run.character_widths());
        assert_eq!(places.unwrap().len(), chars, "{what}");
        assert_eq!(widths.unwrap().len(), chars, "{what}");
        assert!(places.unwrap().is_sorted(), "{what}: {places:?}");
        assert!(run.text_direction().is_some(), "{what}");
        value.push_str(words);
    }
    assert_eq!(editor.value().unwrap_or_default(), value, "{what}");
    (editor.clone(), runs)
}

/// The words of the line the caret is on, the characters before it in its run, and what is
/// selected, all from what the system holds.
fn caret_of(editor: &Node, runs: &[(NodeId, Node)]) -> Option<(String, usize, String)> {
    let selection = editor.text_selection()?;
    let run = |id| runs.iter().position(|(of, _)| *of == id).expect("a run");
    let at = |p: gpui::accesskit::TextPosition| (run(p.node), p.character_index);
    let (a, b) = (at(selection.anchor), at(selection.focus));
    let (from, to) = (a.min(b), a.max(b));
    let mut selected = String::new();
    for (ix, (_, node)) in runs.iter().enumerate().take(to.0 + 1).skip(from.0) {
        let first = if ix == from.0 { from.1 } else { 0 };
        let last = if ix == to.0 { to.1 } else { usize::MAX };
        let words = node.value().unwrap().chars();
        selected.extend(words.take(last).skip(first));
    }
    let line = runs[b.0].1.value().unwrap().to_owned();
    Some((line, b.1, selected))
}

fn said(what: &str, cx: &mut VisualTestContext) -> (String, usize, String) {
    let (editor, runs) = editor_of("editor", what, cx);
    caret_of(&editor, &runs).unwrap_or_else(|| panic!("{what}: no caret"))
}

fn said_is(what: &str, wanted: (&str, usize, &str), cx: &mut VisualTestContext) {
    let (line, at, selected) = said(what, cx);
    assert_eq!((line.as_str(), at, selected.as_str()), wanted, "{what}");
}

pub(super) fn open(bench: &Entity<WorkbenchView>, file: &Path, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, window, cx| {
        b.open(file, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    let shown = bench.read_with(cx, |b, _| b.active_path());
    assert_eq!(shown.as_deref(), Some(file));
}

pub(super) fn window<'a>(
    files: &[(&str, &str)],
    cx: &'a mut TestAppContext,
) -> (
    Folder,
    PathBuf,
    Entity<WorkbenchView>,
    &'a mut VisualTestContext,
) {
    let dir = project(cx);
    let root = dir.0.join("project");
    for (name, text) in files {
        std::fs::write(root.join(name), text).unwrap();
    }
    let (bench, cx) = workbench(&root, cx);
    cx.simulate_accessibility_activation();
    (dir, root, bench, cx)
}

#[gpui::test]
fn an_editor_says_its_lines_its_caret_and_its_selection(cx: &mut TestAppContext) {
    let text = "alpha beta\n\tgrün = 1;\n\nlast";
    let (_dir, root, bench, cx) = window(&[("c.txt", text)], cx);
    open(&bench, &root.join("c.txt"), cx);
    agree("an open file", cx);
    let (editor, runs) = editor_of("editor", "open", cx);
    assert_eq!(editor.label(), Some("c.txt"));
    assert_eq!(editor.value(), Some(text));
    assert_eq!(runs.len(), 4, "one run for each line");
    assert_eq!(runs[1].1.word_starts(), [0, 1, 6, 8, 9]);
    let tops: Vec<f64> = runs.iter().map(|(_, n)| n.bounds().unwrap().y0).collect();
    assert!(tops.is_sorted_by(|a, b| a < b), "{tops:?}");
    assert_eq!(announced(cx).as_deref(), Some("editor"));

    // By keyboard alone.
    said_is("at the start", ("alpha beta\n", 0, ""), cx);
    cx.simulate_keystrokes("right right");
    said_is("two to the right", ("alpha beta\n", 2, ""), cx);
    cx.simulate_keystrokes("shift-right shift-right");
    said_is("two selected", ("alpha beta\n", 4, "ph"), cx);
    cx.simulate_keystrokes("shift-down");
    let (_, _, selected) = said("across lines", cx);
    assert!(selected.starts_with("pha beta\n\t"), "{selected:?}");
    cx.simulate_keystrokes("right down");
    said_is("an empty line", ("\n", 0, ""), cx);
    cx.simulate_input("ö");
    said_is("typed", ("ö\n", 1, ""), cx);
    cx.simulate_keystrokes("enter");
    said_is("a new line", ("\n", 0, ""), cx);
    cx.simulate_keystrokes("cmd-a");
    let (_, _, selected) = said("all", cx);
    assert_eq!(selected, "alpha beta\n\tgrün = 1;\nö\n\nlast");

    // By mouse alone: a click, a drag.
    let (_, runs) = editor_of("editor", "before the click", cx);
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    let (first, places) = (&runs[0].1, runs[0].1.character_positions().unwrap());
    let bounds = first.bounds().unwrap();
    let before = |ix: usize| {
        let x = bounds.x0 + f64::from(places[ix]) + 1.;
        gpui::point(
            px((x / scale) as f32),
            px(((bounds.y0 + bounds.y1) / 2. / scale) as f32),
        )
    };
    cx.simulate_click(before(6), gpui::Modifiers::none());
    said_is("clicked", ("alpha beta\n", 6, ""), cx);
    cx.simulate_mouse_down(before(0), MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_move(before(5), MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_up(before(5), MouseButton::Left, gpui::Modifiers::none());
    said_is("dragged", ("alpha beta\n", 5, "alpha"), cx);

    // The focus asked for by a screen reader comes without a click: the caret stays.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateProjectToolWindow", window, cx)
    });
    cx.run_until_parked();
    assert_ne!(announced(cx).as_deref(), Some("editor"));
    let tree = driver_tree(cx);
    let node = tree.iter().find(|n| n.test_id() == Some("editor")).unwrap();
    let (x, y) = node.visible_bounds.expect("in view").centre();
    assert!(
        tree.obscuring(node.id, x, y).is_none(),
        "something covers the editor: {:?}",
        tree.obscuring(node.id, x, y)
    );
    press("editor", Action::Focus, cx);
    assert_eq!(announced(cx).as_deref(), Some("editor"));
    said_is("focused", ("alpha beta\n", 5, "alpha"), cx);

    // Beside it a second view of the file, with a caret of its own.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("SplitVertically", window, cx)
    });
    cx.run_until_parked();
    let second = driver_tree(cx)
        .iter()
        .filter_map(|n| n.test_id())
        .find(|id| id.starts_with("editor-") && id["editor-".len()..].parse::<u8>().is_ok())
        .expect("the second editor")
        .to_owned();
    let (first, _) = editor_of("editor", "the first of two", cx);
    let (beside, _) = editor_of(&second, "the second", cx);
    assert_eq!(first.value(), beside.value());
}

#[gpui::test]
fn a_large_file_gives_what_is_in_view(cx: &mut TestAppContext) {
    let many: String = (1..=100_000).map(|i| format!("line {i}\n")).collect();
    let long = format!("{}\nshort\n", "word ".repeat(20_000));
    let (_dir, root, bench, cx) = window(&[("many.txt", &many), ("long.txt", &long)], cx);
    open(&bench, &root.join("many.txt"), cx);
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.go_to(50_000, 3, cx));
    cx.run_until_parked();
    let (_, runs) = editor_of("editor", "in the middle", cx);
    assert!((10..100).contains(&runs.len()), "{} runs", runs.len());
    let line = said("in the middle", cx);
    let driver = driver_tree(cx);
    let node = driver.iter().find(|n| n.test_id() == Some("editor"));
    let view = ferris_idea_uidriver::tree::View::in_process();
    let info = ferris_idea_uidriver::ElementInfo::of(&driver, node.unwrap(), &view);
    let caret = info.caret.expect("the caret");
    assert_eq!(
        line,
        (
            format!("line {}\n", caret.line),
            caret.column - 1,
            String::new()
        )
    );
    assert!((50_000..=50_001).contains(&caret.line), "{caret:?}");

    // All of it selected: what is in view is.
    cx.simulate_keystrokes("cmd-a");
    let (editor_node, runs) = editor_of("editor", "all selected", cx);
    let (_, _, selected) = caret_of(&editor_node, &runs).expect("the caret is in view");
    assert_eq!(Some(selected.as_str()), editor_node.value());
    // The caret out of view: nothing in view is named as its place.
    cx.simulate_keystrokes("cmd-home");
    let at = driver_tree(cx)
        .iter()
        .find(|n| n.test_id() == Some("editor"))
        .and_then(|n| n.visible_bounds)
        .unwrap()
        .centre();
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(px(at.0), px(at.1)),
        delta: gpui::ScrollDelta::Lines(gpui::point(0., -300.)),
        ..Default::default()
    });
    let (away, runs) = editor_of("editor", "scrolled away", cx);
    assert!(!runs[0].1.value().unwrap().starts_with("line 1\n"));
    assert!(caret_of(&away, &runs).is_none());

    // A very long line is given in parts, around the caret.
    open(&bench, &root.join("long.txt"), cx);
    let (_, runs) = editor_of("editor", "a long line", cx);
    assert_eq!(runs.len(), 10 + 2, "2,000 characters, and two lines more");
    assert_eq!(runs[0].1.next_on_line(), Some(runs[1].0));
    assert_eq!(runs[1].1.previous_on_line(), Some(runs[0].0));
    cx.simulate_keystrokes("cmd-right");
    let (words, at, _) = said("its end", cx);
    assert!(words.ends_with("word \n"), "{words:?}");
    assert_eq!(at, words.chars().count() - 1);
}

#[gpui::test]
fn a_folded_line_says_what_stands_for_the_rest(cx: &mut TestAppContext) {
    let code = "fn first() {\n    let a = 1;\n    let b = 2;\n}\n\nfn second() {}\n";
    let (_dir, root, bench, cx) = window(&[("d.rs", code)], cx);
    open(&bench, &root.join("d.rs"), cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("CollapseAllRegions", window, cx)
    });
    let (editor, _) = editor_of("editor", "folded", cx);
    let value = editor.value().unwrap();
    assert!(!value.contains("let a"), "{value:?}");
    assert!(value.contains("..."), "{value:?}");
    assert!(value.contains("fn second"), "{value:?}");
}

#[gpui::test]
fn a_file_that_may_hold_credentials_keeps_its_text(cx: &mut TestAppContext) {
    let held_back = format!("TOKEN={SECRET}\n");
    let (_dir, root, bench, cx) = window(&[(".env", &held_back)], cx);
    open(&bench, &root.join(".env"), cx);
    agree("a file that may hold credentials", cx);
    let (editor, runs) = editor_of("editor", "held back", cx);
    assert_eq!((editor.value(), runs.len()), (None, 0));
    assert!(editor.text_selection().is_none());
    assert_eq!(
        editor.description(),
        Some(
            "This file may hold keys or passwords, so its text is not given to assistive tools. To let them read it until it is closed, choose Show Text to Screen Readers… in Find Action"
        )
    );
    assert!(!dump(cx).contains(SECRET));
    // It is typed in and gets the focus as any other.
    cx.simulate_input("x");
    assert!(!dump(cx).contains(SECRET));
    assert_eq!(announced(cx).as_deref(), Some("editor"));
}
