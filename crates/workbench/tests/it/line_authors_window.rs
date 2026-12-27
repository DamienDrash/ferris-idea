//! Window check of the line authors (`SPEC-0340` v9 AK-20): the action switches the column on and
//! off per editor; an agent's lines, the person's and those nobody recorded are told apart in the
//! column and in the semantic tree a screen reader reads, across typing, undo and a later write
//! of an agent. Nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_vcs::attribution::{ATTRIBUTION_FILE, AttributionStore, Author};
use ferris_idea_workbench::blame_model::Cell;
use ferris_idea_workbench::semantics;
use ferris_idea_workbench::{EditorView, WorkbenchView, line_author_id};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

const BASE: &str = "one\ntwo\nthree\nfour\n";
const WRITTEN: &str = "one\ntwo\nby agent\nfour\n";

fn workspace() -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("ferris-idea-line-authors-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), WRITTEN).unwrap();
    std::fs::write(root.join("b.txt"), BASE).unwrap();
    root.canonicalize().unwrap()
}

fn agent(name: &str) -> Author {
    Author {
        agent: name.into(),
        session: None,
        change_set: Some("cs-7".into()),
        time: 1_790_000_000_000,
    }
}

fn draw(cx: &mut VisualTestContext) {
    // The second frame has the boxes where the first one painted the lines.
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// The names of the authors' nodes in the frame just drawn, by the line they begin on.
fn spoken(cx: &mut VisualTestContext) -> Vec<(usize, String)> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a semantic tree");
        (0..20)
            .filter_map(|line| {
                let id = line_author_id(line);
                let node = tree.iter().find(|n| n.test_id() == Some(&id))?;
                Some((line + 1, node.name()?.to_owned()))
            })
            .collect()
    })
}

/// What the column shows per line; `*` marks a line with an agent's background.
fn column(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |e, _| {
        let authors = e.line_authors().expect("the line authors are shown");
        (0..authors.lines().len())
            .map(|l| match authors.cell(l) {
                Cell::Author { label, tint } => {
                    format!("{label}{}", if tint.is_some() { "*" } else { "" })
                }
                other => panic!("{other:?}"),
            })
            .collect()
    })
}

/// SPEC-0340 v9 AK-20.
#[gpui::test]
fn the_column_tells_agents_the_person_and_unknown_lines_apart(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = workspace();
    let store = AttributionStore::of(&root);
    store
        .record("a.txt", Some(BASE), WRITTEN, agent("claude-code 2.1"))
        .unwrap();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    let open = |name: &str, cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| {
            b.open(&root.join(name), window, cx);
            b.focus_editor(window, cx);
        });
        draw(cx);
        bench
            .read_with(cx, |b, _| b.active_editor_entity())
            .expect("an editor is open")
    };
    let toggle = |cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| {
            b.menu_action("FerrisIDEA.LineAuthors", window, cx)
        });
        draw(cx);
    };
    let other = open("b.txt", cx);
    let view = open("a.txt", cx);

    // Off by default; on for this editor only.
    assert!(spoken(cx).is_empty());
    toggle(cx);
    assert!(other.read_with(cx, |e, _| e.line_authors().is_none()));
    assert_eq!(
        column(&view, cx),
        ["unknown", "unknown", "claude-code 2.1*", "unknown"]
    );
    let nodes = spoken(cx);
    assert_eq!(nodes.len(), 3, "{nodes:?}");
    assert_eq!(nodes[0], (1, "Lines 1 to 2: unknown author".into()));
    assert!(
        nodes[1].0 == 3 && nodes[1].1.starts_with("Line 3: agent claude-code 2.1, "),
        "{nodes:?}"
    );
    assert_eq!(nodes[2], (4, "Line 4: unknown author".into()));
    let card = view.read_with(cx, |e, _| e.line_authors().unwrap().hover(2).unwrap());
    assert_eq!(card[0], "Agent claude-code 2.1");
    assert_eq!(card[2], "Change set cs-7");

    // The person types a line above the agent's: theirs says so, the agent's moves along.
    view.update(cx, |e, cx| e.select_range(3..3, cx));
    cx.simulate_input("\nmine");
    assert_eq!(
        spoken(cx)
            .iter()
            .map(|(l, s)| (*l, s.split(',').next().unwrap()))
            .collect::<Vec<_>>(),
        [
            (1, "Line 1: unknown author"),
            (2, "Line 2: you"),
            (3, "Line 3: unknown author"),
            (4, "Line 4: agent claude-code 2.1"),
            (5, "Line 5: unknown author"),
        ]
    );
    // Saving keeps it.
    view.update(cx, |e, cx| e.run_action("SaveDocument", cx));
    draw(cx);
    assert_eq!(column(&view, cx)[1], "You");

    // A second agent, one that calls itself "You", writes the file: the column follows the text
    // and the records by itself, and the agent does not pass as the person.
    let before = view.read_with(cx, |e, _| e.state.buffer.text());
    let after = before.replace("four", "4").replace("one", "1");
    view.update(cx, |e, cx| e.apply_agent_edit(&after, true, cx))
        .unwrap();
    draw(cx);
    assert_eq!(column(&view, cx)[0], "unknown");
    store
        .record("a.txt", Some(&before), &after, agent("You"))
        .unwrap();
    cx.executor().advance_clock(Duration::from_secs(2));
    draw(cx);
    assert_eq!(
        column(&view, cx),
        [
            "agent You*",
            "You",
            "unknown",
            "claude-code 2.1*",
            "agent You*"
        ]
    );

    // Undo takes the agent's lines away; nobody is said to have written the old ones.
    view.update(cx, |e, cx| e.run_action("$Undo", cx));
    draw(cx);
    assert_eq!(
        column(&view, cx),
        ["unknown", "You", "unknown", "claude-code 2.1*", "unknown"]
    );
    // The person changes the agent's line: it is theirs.
    let end = view.read_with(cx, |e, _| {
        let text = e.state.buffer.text();
        text.find("by agent").unwrap() + "by agent".len()
    });
    view.update(cx, |e, cx| e.select_range(end..end, cx));
    cx.simulate_input("!");
    draw(cx);
    assert_eq!(column(&view, cx)[3], "You");

    // Off again.
    toggle(cx);
    assert!(view.read_with(cx, |e, _| e.line_authors().is_none()));
    assert!(spoken(cx).is_empty());

    // Records that cannot be read: the reason instead of a column that says "unknown".
    std::fs::write(root.join(ATTRIBUTION_FILE), "{").unwrap();
    toggle(cx);
    assert!(view.read_with(cx, |e, _| e.line_authors().is_none()));
    let status = bench.read_with(cx, |b, cx| b.status_message(cx));
    assert!(
        status
            .as_deref()
            .is_some_and(|s| s.starts_with("Cannot show the line authors of a.txt: ")),
        "{status:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
