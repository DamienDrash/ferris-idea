//! The window's language on the tool windows that decide about what programs may do with the
//! person's changes and knowledge (`SPEC-0369` behaviours 1 to 4 and 34): Change Sets, Knowledge
//! and Memory speak German, a program's key still decides nothing and the person's key does, and
//! what was said follows a change of language. The language is one value for the whole process, so
//! these tests have a process of their own.
//!
//! Window tests need gpui's test support, which the workspace enables on macOS only.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ferris_idea_core::knowledge::{
    Actor, ActorKind, EdgeKind, Fact, KnowledgeStore, Level, NodeKind, Writer, knowledge_file,
};
use ferris_idea_workbench::semantics;
use ferris_idea_workbench::{ChangeSetCall, WorkbenchView, set_change_set_source};
use gpui::{TestAppContext, VisualTestContext, px};
use serde_json::{Value, json};

/// The language and the fake source belong to the process: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

/// How many calls changed something.
static DECIDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn turn() -> MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    ferris_idea_i18n::set_language("de");
    turn
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-language-decisions-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// A project window of `root`, with its test context.
fn project(
    cx: &mut TestAppContext,
    root: &Path,
) -> (gpui::Entity<WorkbenchView>, &'static mut VisualTestContext) {
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    (bench, cx)
}

/// Draws until `done` says so.
fn until(cx: &mut VisualTestContext, done: impl Fn(&mut VisualTestContext) -> bool) {
    for _ in 0..50 {
        draw(cx);
        if done(cx) {
            return;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
    panic!("the window did not come to rest");
}

/// The name of the control `name` as assistive technology and the frame have it.
fn named(cx: &mut VisualTestContext, name: &str) -> String {
    let node = node(cx, name).unwrap_or_else(|| panic!("{name} is shown"));
    node.name().unwrap_or_default().to_owned()
}

fn fake(call: &ChangeSetCall) -> Result<Value, String> {
    match (call.tool.as_str(), call.arguments["id"].as_str()) {
        ("change_set_status", None) => Ok(json!({"sets": [
            {"id": "cs", "name": "Tidy the app", "created": 2, "agent": "claude 2.1",
             "counts": {"pending": 1}},
        ]})),
        ("change_set_status", Some(id)) => Ok(json!({"id": id, "name": "Tidy the app",
            "meta": {"task": "T-7"},
            "files": [{"path": "src/a.py", "status": "pending", "rejected_hunks": [],
                       "matches_base": false}]})),
        ("change_set_diff", Some(id)) => Ok(json!({"id": id, "files": [{"path": "src/a.py",
            "hunks": [{"number": 1, "kind": "modified", "old_start": 1, "old_end": 1,
                       "new_start": 1, "new_end": 1, "old_lines": ["a"], "new_lines": ["b"]}]}]})),
        (tool, _) => {
            DECIDED.lock().unwrap().push(tool.to_owned());
            Ok(json!({"applied": ["src/a.py"]}))
        }
    }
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

fn focused(cx: &mut VisualTestContext) -> Option<String> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.focused()?.test_id().map(str::to_owned)
    })
}

fn tab_to(cx: &mut VisualTestContext, name: &str) {
    for _ in 0..40 {
        if focused(cx).as_deref() == Some(name) {
            draw(cx);
            let node = node(cx, name).unwrap();
            assert_eq!(
                node.visible_bounds,
                Some(node.bounds()),
                "{name} is in view"
            );
            return;
        }
        cx.simulate_keystrokes("tab");
    }
    panic!("Tab does not reach {name}");
}

fn rest() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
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

fn write_memory(settings: &Path, root: &Path) -> PathBuf {
    let ws = root.to_string_lossy();
    let file = ferris_idea_core::memory::memory_file(&settings.join(ferris_idea_core::GRANT_FILE));
    let entry = |id: &str, layer: &str, extra: &str| {
        format!(
            "[[entry]]\nid = \"{id}\"\nlayer = \"{layer}\"\nkind = \"convention\"\n\
             text = \"Entry {id}\"\ncreated = 1000\nupdated = 1000\n{extra}\n"
        )
    };
    let text = [
        "next_id = 6\n".to_owned(),
        entry(
            "m1",
            "project",
            &format!(
                "workspace = \"{ws}\"\nby = \"agent\"\nagent = \"claude 2.1\"\ntrust = \"agent\""
            ),
        ),
        entry(
            "m2",
            "task",
            &format!(
                "workspace = \"{ws}\"\ntask = \"T-7\"\nby = \"agent\"\nagent = \"bot\"\n\
                 source = \"https://example.com/issue/1\"\ntrust = \"untrusted\""
            ),
        ),
        entry(
            "m3",
            "user",
            "by = \"user\"\ntrust = \"user\"\nvalid_until = 4000000000",
        ),
        entry(
            "m4",
            "project",
            "workspace = \"/elsewhere\"\nby = \"agent\"\ntrust = \"agent\"",
        ),
        entry(
            "m5",
            "project",
            &format!("workspace = \"{ws}\"\nby = \"agent\"\ntrust = \"sure\""),
        ),
    ]
    .concat();
    std::fs::write(&file, text).unwrap();
    file
}

/// A program's Enter and Space on the control `name` decide nothing, and the window says so in
/// German.
#[track_caller]
fn a_program_decides_nothing(
    cx: &mut VisualTestContext,
    name: &str,
    said: &dyn Fn(&mut VisualTestContext) -> String,
) {
    tab_to(cx, name);
    for key in ["enter", "space"] {
        semantics::synthesizing(|| cx.simulate_keystrokes(key));
    }
    draw(cx);
    let said = said(cx);
    assert!(
        said.starts_with("Von einem Programm gesendete Tasten"),
        "{said}"
    );
}

#[gpui::test]
fn change_sets_in_german_are_decided_by_the_person_alone(cx: &mut TestAppContext) {
    let _turn = turn();
    set_change_set_source(Arc::new(fake));
    let (bench, cx) = project(cx, &temp("cs"));
    let settings = temp("cs-settings");
    bench.update(cx, |b, _| b.use_change_sets_settings(settings));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.ChangeSets", window, cx)
    });
    let tool = bench.read_with(cx, |b, _| b.change_sets_tool()).unwrap();
    let idle = |cx: &mut VisualTestContext| {
        until(cx, |cx| tool.read_with(cx, |t, _| t.loaded() && !t.busy()));
    };
    idle(cx);
    cx.update(|window, cx| window.focus(&tool.read(cx).focus(), cx));
    assert_eq!(named(cx, "change-sets-accept-all"), "Alle annehmen");
    assert_eq!(named(cx, "change-sets-reject-all"), "Alle ablehnen");
    assert_eq!(named(cx, "hybrid-mode"), "Hybridmodus");
    let warning = tool.read_with(cx, |t, _| t.detail().unwrap().files[0].warning.clone());
    assert_eq!(
        warning.as_deref(),
        Some("Seit dem Änderungsvorschlag geändert: Annehmen wird verweigert")
    );
    let said = |cx: &mut VisualTestContext| {
        tool.read_with(cx, |t, _| t.message().map(|(m, _)| m))
            .unwrap_or_default()
    };
    rest();
    a_program_decides_nothing(cx, "change-sets-accept-all", &said);
    idle(cx);
    assert!(DECIDED.lock().unwrap().is_empty());
    semantics::synthesizing(|| cx.simulate_keystrokes("shift-tab tab"));
    cx.simulate_keystrokes("shift-tab tab");
    rest();
    tab_to(cx, "change-sets-accept-all");
    cx.simulate_keystrokes("enter");
    idle(cx);
    assert_eq!(*DECIDED.lock().unwrap(), ["change_set_apply"]);
    assert_eq!(said(cx), "1 Datei angewendet");
    ferris_idea_i18n::set_language("en");
    draw(cx);
    assert_eq!(said(cx), "Applied 1 file");
    idle(cx);
    assert_eq!(named(cx, "change-sets-accept-all"), "Accept All");
}

#[gpui::test]
fn knowledge_in_german_is_decided_by_the_person_alone(cx: &mut TestAppContext) {
    let _turn = turn();
    let (root, settings) = (temp("kg"), temp("kg-settings"));
    let file = write_graph(&settings, &root);
    let (bench, cx) = project(cx, &root);
    bench.update(cx, |b, _| b.use_knowledge_settings(settings));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Knowledge", window, cx)
    });
    let tool = bench.read_with(cx, |b, _| b.knowledge_tool()).unwrap();
    let idle = |cx: &mut VisualTestContext| {
        until(cx, |cx| tool.read_with(cx, |t, _| t.loaded() && !t.busy()));
    };
    idle(cx);
    cx.update(|window, cx| window.focus(&tool.read(cx).focus(), cx));
    assert_eq!(named(cx, "knowledge-confirm-n1"), "Bestätigen");
    assert_eq!(named(cx, "knowledge-purge-n1"), "Endgültig löschen…");
    let meta = |cx: &mut VisualTestContext| {
        tool.read_with(cx, |t, _| t.records().row("n1").unwrap().meta.clone())
    };
    assert!(
        meta(cx).contains("von claude 2.1, Quelle: "),
        "{}",
        meta(cx)
    );
    let said = |cx: &mut VisualTestContext| {
        tool.read_with(cx, |t, _| t.message().map(|(m, _)| m))
            .unwrap_or_default()
    };
    let before = std::fs::read(&file).unwrap();
    rest();
    a_program_decides_nothing(cx, "knowledge-confirm-n1", &said);
    idle(cx);
    assert_eq!(std::fs::read(&file).unwrap(), before);
    cx.simulate_keystrokes("shift-tab tab");
    rest();
    tab_to(cx, "knowledge-confirm-n1");
    cx.simulate_keystrokes("enter");
    idle(cx);
    assert_eq!(said(cx), "n1 bestätigt");
    assert_ne!(std::fs::read(&file).unwrap(), before);
    ferris_idea_i18n::set_language("en");
    draw(cx);
    idle(cx);
    assert_eq!(said(cx), "Confirmed n1");
    assert!(
        meta(cx).contains("confirmed: Confirmed by the person"),
        "{}",
        meta(cx)
    );
}

#[gpui::test]
fn memory_in_german_is_decided_by_the_person_alone(cx: &mut TestAppContext) {
    let _turn = turn();
    let (root, settings) = (temp("mem"), temp("mem-settings"));
    let file = write_memory(&settings, &root);
    let (bench, cx) = project(cx, &root);
    bench.update(cx, |b, _| b.use_memory_settings(settings));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Memory", window, cx)
    });
    let tool = bench.read_with(cx, |b, _| b.memory_tool()).unwrap();
    let idle = |cx: &mut VisualTestContext| {
        until(cx, |cx| tool.read_with(cx, |t, _| t.loaded() && !t.busy()));
    };
    idle(cx);
    cx.update(|window, cx| window.focus(&tool.read(cx).focus(), cx));
    assert_eq!(named(cx, "memory-delete-m1"), "Löschen");
    assert_eq!(named(cx, "memory-confirm-m1"), "Als eigenen bestätigen");
    let said = |cx: &mut VisualTestContext| {
        tool.read_with(cx, |t, _| t.message().map(|(m, _)| m))
            .unwrap_or_default()
    };
    let before = std::fs::read(&file).unwrap();
    rest();
    a_program_decides_nothing(cx, "memory-delete-m1", &said);
    idle(cx);
    assert_eq!(std::fs::read(&file).unwrap(), before);
    cx.simulate_keystrokes("shift-tab tab");
    rest();
    tab_to(cx, "memory-delete-m1");
    cx.simulate_keystrokes("enter");
    idle(cx);
    assert!(said(cx).starts_with("m1 gelöscht"), "{}", said(cx));
    assert_ne!(std::fs::read(&file).unwrap(), before);
}
