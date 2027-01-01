//! Window checks of the Knowledge tool window (`SPEC-0372` v1.3 AK-10, v1.7: the file is format 2): the action shows the
//! graph's nodes and edges newest first with level, basis, actor and source; Confirm, Retract and
//! Purge are reserved for the person and change the file as the person; Purge asks first. Nothing
//! is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_core::knowledge::{
    Actor, ActorKind, EdgeKind, Fact, KnowledgeStore, Level, NodeKind, Writer, knowledge_file,
};
use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::semantics::{self, Effect, Reserved};
use ferris_idea_workbench::{KnowledgePending, KnowledgeToolView, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-kg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn no_secret(_: &str) -> bool {
    false
}

fn fact(label: Option<&str>, source: &str, basis: &str) -> Fact {
    Fact {
        label: label.map(str::to_owned),
        source: source.into(),
        level: Some(Level::Inferred),
        basis: basis.into(),
        ..Fact::default()
    }
}

/// A graph an agent wrote: two files, an edge between them, and a page from the web.
fn write_graph(settings: &Path, root: &Path) -> PathBuf {
    let file = knowledge_file(&settings.join(ferris_idea_core::GRANT_FILE), root);
    let mut store = KnowledgeStore::open(&file, root, &no_secret);
    let at = |now| Writer {
        actor: Actor {
            kind: ActorKind::Agent,
            name: Some("claude".into()),
            version: Some("2.1".into()),
        },
        workspace_trusted: true,
        now,
        has_secret: &no_secret,
    };
    let lib = fact(Some("Library root"), "src/lib.rs", "read the file");
    store
        .add_node(NodeKind::File, "src/lib.rs", lib, &at(1_000))
        .unwrap();
    let parser = fact(Some("Parser"), "src/parser.rs", "read the file");
    store
        .add_node(NodeKind::Module, "parser", parser, &at(2_000))
        .unwrap();
    let edge = fact(None, "src/lib.rs", "mod parser in lib.rs");
    store
        .add_edge(EdgeKind::Contains, "n1", "n2", edge, &at(3_000))
        .unwrap();
    let web = fact(
        Some("Tip from a blog"),
        "https://example.com/tip",
        "a blog says so",
    );
    store
        .add_node(NodeKind::Pitfall, "blog-tip", web, &at(4_000))
        .unwrap();
    store.save(&no_secret).unwrap();
    file
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn node(cx: &mut VisualTestContext, name: &str) -> Option<ferris_idea_uidriver::tree::UiNode> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter().find(|n| n.test_id() == Some(name)).cloned()
    })
}

fn message(tool: &Entity<KnowledgeToolView>, cx: &mut VisualTestContext) -> (String, bool) {
    tool.read_with(cx, |t, _| t.message().map(|(m, e)| (m.to_owned(), e)))
        .expect("a message")
}

fn settle(tool: &Entity<KnowledgeToolView>, cx: &mut VisualTestContext) {
    for _ in 0..50 {
        draw(cx);
        if tool.read_with(cx, |t, _| t.loaded() && !t.busy()) {
            return;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
    panic!("the Knowledge window did not read the records");
}

fn ids(tool: &Entity<KnowledgeToolView>, cx: &mut VisualTestContext) -> (Vec<String>, Vec<String>) {
    tool.read_with(cx, |t, _| {
        let r = t.records();
        let ids = |rows: &[ferris_idea_workbench::knowledge_model::RecordRow]| {
            rows.iter().map(|r| r.id.clone()).collect()
        };
        (ids(&r.nodes), ids(&r.edges))
    })
}

/// SPEC-0372 v1.3 AK-10.
#[gpui::test]
fn the_knowledge_window_shows_and_changes_records(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = temp("root");
    let settings = temp("settings");
    let file = write_graph(&settings, &root);
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    bench.update(cx, |b, _| b.use_knowledge_settings(settings.clone()));

    assert_eq!(
        ToolWindow::from_id("knowledge"),
        Some(ToolWindow::Knowledge)
    );
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Knowledge", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.knowledge_tool())
        .expect("the Knowledge window");
    settle(&tool, cx);
    assert!(bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Knowledge)));

    // Newest first, with level, basis, actor and source; the web page untrusted.
    let (nodes, edges) = ids(&tool, cx);
    assert_eq!(
        (nodes, edges),
        (
            vec!["n3".into(), "n2".into(), "n1".into()],
            vec!["e1".into()]
        )
    );
    assert!(node(cx, "knowledge-nodes").is_some() && node(cx, "knowledge-edges").is_some());
    let parser = node(cx, "knowledge-record-n2").expect("the parser node");
    let meta = parser.raw_value().unwrap();
    assert!(
        meta.contains("n2 · inferred: read the file · by claude 2.1 from src/parser.rs"),
        "{meta}"
    );
    let edge = node(cx, "knowledge-record-e1").expect("the edge");
    assert_eq!(edge.name(), Some("Library root contains Parser"));
    let web = tool
        .read_with(cx, |t, _| t.records().row("n3").cloned())
        .unwrap();
    assert!(
        web.untrusted && web.meta.contains("untrusted: a blog says so"),
        "{}",
        web.meta
    );

    // Confirm, Retract and Purge are the person's alone.
    for key in ["confirm", "retract", "purge"] {
        let button = node(cx, &format!("knowledge-{key}-n2")).expect(key);
        assert_eq!(button.reserved, Some(Reserved::Decision), "{key}");
    }
    let confirm = node(cx, "knowledge-confirm-n2").unwrap();
    assert_eq!(confirm.effects, Some(vec![Effect::Write]));

    // Confirm makes the agent's record the person's; the web page stays untrusted.
    tool.update(cx, |t, cx| t.confirm("n2", cx));
    settle(&tool, cx);
    assert_eq!(message(&tool, cx), ("Confirmed n2".to_owned(), false));
    let n2 = node(cx, "knowledge-record-n2").unwrap();
    let meta = n2.raw_value().unwrap();
    assert!(
        meta.contains("confirmed: Confirmed by the person in the Knowledge window · by you from src/parser.rs · version 2"),
        "{meta}"
    );
    assert!(node(cx, "knowledge-confirm-n2").is_none());
    tool.update(cx, |t, cx| t.confirm("n3", cx));
    settle(&tool, cx);
    let (said, _) = message(&tool, cx);
    assert!(
        said.starts_with("n3: ") && said.contains("untrusted"),
        "{said}"
    );
    let n3 = tool
        .read_with(cx, |t, _| t.records().row("n3").cloned())
        .unwrap();
    assert!(n3.untrusted, "{}", n3.meta);

    // Retract needs a reason and takes the node's edge along.
    tool.update(cx, |t, cx| t.start_retract("n1", cx));
    assert!(node(cx, "knowledge-reason-field").is_some());
    let retract = node(cx, "knowledge-do-retract-n1").expect("Retract");
    assert_eq!(retract.reserved, Some(Reserved::Decision));
    tool.update(cx, |t, cx| t.retract(cx));
    settle(&tool, cx);
    let (refused, error) = message(&tool, cx);
    assert!(error && refused.contains("reason"), "{refused}");
    assert_eq!(
        tool.read_with(cx, |t, _| t.pending().cloned()),
        Some(KnowledgePending::Retract("n1".into()))
    );
    tool.update(cx, |t, cx| {
        t.set_reason("the file was renamed", cx);
        t.retract(cx);
    });
    settle(&tool, cx);
    assert_eq!(
        message(&tool, cx),
        ("Retracted n1 and 1 edges at it".to_owned(), false)
    );
    let n1 = tool
        .read_with(cx, |t, _| t.records().row("n1").cloned())
        .unwrap();
    assert!(
        n1.dimmed && n1.meta.contains("by you: the file was renamed"),
        "{}",
        n1.meta
    );
    let e1 = tool
        .read_with(cx, |t, _| t.records().row("e1").cloned())
        .unwrap();
    assert!(e1.meta.contains("end node n1 retracted"), "{}", e1.meta);
    assert!(
        node(cx, "knowledge-retract-n1").is_none() && node(cx, "knowledge-confirm-n1").is_none()
    );

    // Purge asks first; Cancel keeps the record, Purge for good deletes it and its edge.
    tool.update(cx, |t, cx| t.start_purge("n1", cx));
    let purge = node(cx, "knowledge-do-purge-n1").expect("Purge for good");
    assert_eq!(purge.reserved, Some(Reserved::Decision));
    tool.update(cx, |t, cx| t.cancel(cx));
    assert!(node(cx, "knowledge-do-purge-n1").is_none());
    let stored = |id: &str| {
        KnowledgeStore::open(&file, &root, &no_secret)
            .node(id)
            .is_some()
    };
    assert!(stored("n1"));
    tool.update(cx, |t, cx| {
        t.start_purge("n1", cx);
        t.purge(cx);
    });
    settle(&tool, cx);
    assert_eq!(message(&tool, cx), ("Purged n1, e1".to_owned(), false));
    let after = KnowledgeStore::open(&file, &root, &no_secret);
    assert!(after.node("n1").is_none() && after.edge("e1").is_none() && after.node("n2").is_some());
    assert_eq!(ids(&tool, cx), (vec!["n3".into(), "n2".into()], vec![]));

    // Another workspace's file is a problem, and nothing is written to it.
    let other = temp("other");
    let grant = settings.join(ferris_idea_core::GRANT_FILE);
    let foreign = knowledge_file(&grant, &other);
    std::fs::copy(&file, &foreign).unwrap();
    let before = std::fs::read(&foreign).unwrap();
    let seen = ferris_idea_workbench::knowledge_model::read(&grant, &other);
    assert!(seen.nodes.is_empty(), "{seen:?}");
    assert!(
        seen.problems
            .iter()
            .any(|p| p.contains("belongs to the workspace")),
        "{:?}",
        seen.problems
    );
    let refused = ferris_idea_workbench::knowledge_model::purge(&grant, &other, "n2").unwrap_err();
    assert!(refused.contains("nothing is written"), "{refused}");
    assert_eq!(std::fs::read(&foreign).unwrap(), before);

    // The action hides the window again.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Knowledge", window, cx)
    });
    draw(cx);
    assert!(!bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Knowledge)));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
    let _ = std::fs::remove_dir_all(&other);
}

/// SPEC-0372 v1.12 AK-16: Confirm, Retract and Purge by keyboard alone, with the person's key and none of
/// a program.
#[gpui::test]
fn only_the_persons_key_changes_the_records(cx: &mut TestAppContext) {
    use crate::change_sets_window::{focused, foreign_keys, rest, tab_to};
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let (root, settings) = (temp("keys-root"), temp("keys-settings"));
    let file = write_graph(&settings, &root);
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    bench.update(cx, |b, _| b.use_knowledge_settings(settings.clone()));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Knowledge", window, cx)
    });
    let tool = bench.read_with(cx, |b, _| b.knowledge_tool()).unwrap();
    settle(&tool, cx);
    cx.update(|window, cx| window.focus(&tool.read(cx).focus(), cx));
    rest();

    let said = |cx: &mut VisualTestContext| message(&tool, cx).0;
    let before = std::fs::read(&file).unwrap();
    for name in ["confirm", "retract", "purge"] {
        foreign_keys(cx, &format!("knowledge-{name}-n2"), &said);
        assert_eq!(tool.read_with(cx, |t, _| t.pending().cloned()), None);
    }
    assert!(message(&tool, cx).1, "a refusal");

    // Retract: the reason has the keys at once; the question refuses a program, too.
    tab_to(cx, "knowledge-retract-n2");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("split up");
    foreign_keys(cx, "knowledge-do-retract-n2", &said);
    // Escape drops it.
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(tool.read_with(cx, |t, _| t.pending().cloned()), None);
    tab_to(cx, "knowledge-purge-n2");
    cx.simulate_keystrokes("space");
    foreign_keys(cx, "knowledge-do-purge-n2", &said);
    tab_to(cx, "knowledge-cancel-n2");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(tool.read_with(cx, |t, _| t.pending().cloned()), None);
    assert_eq!(std::fs::read(&file).unwrap(), before);

    // The person's keys.
    tab_to(cx, "knowledge-confirm-n2");
    cx.simulate_keystrokes("enter");
    settle(&tool, cx);
    assert_eq!(message(&tool, cx), ("Confirmed n2".to_owned(), false));
    assert_eq!(focused(cx), None, "Confirm has gone");
    rest();
    tab_to(cx, "knowledge-retract-n1");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("split up");
    tab_to(cx, "knowledge-do-retract-n1");
    cx.simulate_keystrokes("space");
    settle(&tool, cx);
    let (said, error) = message(&tool, cx);
    assert!(!error, "{said}");
    let store = KnowledgeStore::open(&file, &root, &no_secret);
    assert!(store.node("n1").is_some());
    let n1 = tool
        .read_with(cx, |t, _| t.records().row("n1").cloned())
        .unwrap();
    assert!(n1.meta.contains("by you: split up"), "{}", n1.meta);
    rest();
    tab_to(cx, "knowledge-purge-n3");
    cx.simulate_keystrokes("enter");
    tab_to(cx, "knowledge-do-purge-n3");
    cx.simulate_keystrokes("enter");
    settle(&tool, cx);
    assert!(!ids(&tool, cx).0.contains(&"n3".to_owned()));
    for d in [&root, &settings] {
        let _ = std::fs::remove_dir_all(d);
    }
}
