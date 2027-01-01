//! Window checks of the Memory tool window (`SPEC-0343` v2 AK-7): the action shows the stored
//! entries this workspace sees by layer, each with trust, origin, date and validity; an untrusted
//! entry and a problem of the file are shown; Delete of a project entry declares `write` and
//! removes it from the file; Delete of a user entry is reserved for the person; another
//! workspace's entry never shows. v3 AK-8: Edit, Save and Confirm as mine, reserved for the person.
//! v8 AK-13: the team layer of the project file under its own heading. Nothing is drawn on a
//! screen.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::semantics::{self, Effect, Reserved};
use ferris_idea_workbench::{MemoryToolView, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-mem-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// A memory file as the person could write it by hand (SPEC-0343 behaviour 6).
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

fn message(tool: &Entity<MemoryToolView>, cx: &mut VisualTestContext) -> Option<(String, bool)> {
    tool.read_with(cx, |t, _| t.message().map(|(m, e)| (m.to_owned(), e)))
}

fn open_window(
    cx: &mut TestAppContext,
    root: &Path,
    settings: &Path,
) -> (Entity<MemoryToolView>, &'static mut VisualTestContext) {
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    let dir = settings.to_path_buf();
    bench.update(cx, |b, _| b.use_memory_settings(dir));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Memory", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.memory_tool())
        .expect("the Memory window");
    settle(&tool, cx);
    (tool, cx)
}

fn settle(tool: &Entity<MemoryToolView>, cx: &mut VisualTestContext) {
    for _ in 0..50 {
        draw(cx);
        if tool.read_with(cx, |t, _| t.loaded() && !t.busy()) {
            return;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
    panic!("the Memory window did not read the entries");
}

/// SPEC-0343 v2 AK-7.
#[gpui::test]
fn the_memory_window_shows_and_deletes_entries(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = temp("root");
    let settings = temp("settings");
    let file = write_memory(&settings, &root);
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    bench.update(cx, |b, _| b.use_memory_settings(settings.clone()));

    assert_eq!(ToolWindow::from_id("memory"), Some(ToolWindow::Memory));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Memory", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.memory_tool())
        .expect("the Memory window");
    settle(&tool, cx);
    assert!(bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Memory)));

    // This workspace's entries by layer; another workspace's never; the broken one named.
    let loaded = tool.read_with(cx, |t, _| t.entries().clone());
    let ids: Vec<&str> = loaded.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["m2", "m1", "m3"]);
    assert!(
        loaded.problems.iter().any(|p| p.contains("entry m5")),
        "{:?}",
        loaded.problems
    );
    assert!(node(cx, "memory-layer-task").is_some() && node(cx, "memory-layer-user").is_some());
    let untrusted = node(cx, "memory-entry-m2").expect("the task entry");
    let meta = untrusted.raw_value().unwrap();
    assert!(
        meta.contains("task T-7 · trust: untrusted · by bot from https://example.com/issue/1"),
        "{meta}"
    );
    assert!(loaded.rows[0].untrusted);
    let mine = node(cx, "memory-entry-m3").expect("the user entry");
    assert!(mine.raw_value().unwrap().contains("trust: yours · by you"));
    assert!(mine.raw_value().unwrap().contains("valid until"));

    // Delete: `write` for a project entry, reserved for the person in the user layer.
    let delete = node(cx, "memory-delete-m1").expect("Delete of m1");
    assert_eq!(delete.effects, Some(vec![Effect::Write]));
    assert_eq!(delete.reserved, None);
    let user_delete = node(cx, "memory-delete-m3").expect("Delete of m3");
    assert_eq!(user_delete.reserved, Some(Reserved::Settings));

    tool.update(cx, |t, cx| t.delete("m1", cx));
    settle(&tool, cx);
    assert_eq!(
        tool.read_with(cx, |t, _| t.message().map(|(m, e)| (m.to_owned(), e))),
        Some(("Deleted m1".to_owned(), false))
    );
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("\"m1\"") && text.contains("\"m4\"") && text.contains("\"m5\""));
    assert!(node(cx, "memory-entry-m1").is_none());

    // An unknown id is refused with the store's message.
    tool.update(cx, |t, cx| t.delete("m99", cx));
    settle(&tool, cx);
    let (message, error) = tool
        .read_with(cx, |t, _| t.message().map(|(m, e)| (m.to_owned(), e)))
        .unwrap();
    assert!(
        error && message.contains("no memory entry m99"),
        "{message}"
    );

    // The action hides it again.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Memory", window, cx)
    });
    draw(cx);
    assert!(!bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Memory)));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0343 v3 AK-8.
#[gpui::test]
fn the_memory_window_edits_and_confirms_entries(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = temp("edit-root");
    let settings = temp("edit-settings");
    let file = write_memory(&settings, &root);
    let (tool, cx) = open_window(cx, &root, &settings);

    // Edit and Confirm as mine are the person's in every layer; no Confirm for the person's own.
    for id in ["m1", "m2", "m3"] {
        let edit = node(cx, &format!("memory-edit-{id}")).expect("Edit");
        assert_eq!(edit.reserved, Some(Reserved::Decision), "{id}");
        assert_eq!(edit.effects, Some(vec![Effect::Write]));
    }
    let confirm = node(cx, "memory-confirm-m2").expect("Confirm as mine of m2");
    assert_eq!(confirm.reserved, Some(Reserved::Decision));
    assert!(node(cx, "memory-confirm-m3").is_none());

    // Save changes the text and keeps author and trust.
    tool.update(cx, |t, cx| t.start_edit("m1", cx));
    assert_eq!(
        tool.read_with(cx, |t, _| t.editing().map(str::to_owned)),
        Some("m1".into())
    );
    assert!(node(cx, "memory-edit-field").is_some());
    let save = node(cx, "memory-save-m1").expect("Save");
    assert_eq!(save.reserved, Some(Reserved::Decision));
    tool.update(cx, |t, cx| {
        t.set_edit_text("Entry m1 changed", cx);
        t.save_edit(cx);
    });
    settle(&tool, cx);
    assert_eq!(message(&tool, cx), Some(("Saved m1".to_owned(), false)));
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("Entry m1 changed")
    );
    let m1 = node(cx, "memory-entry-m1").expect("m1");
    assert!(
        m1.raw_value()
            .unwrap()
            .contains("trust: agent · by claude 2.1")
    );
    assert!(tool.read_with(cx, |t, _| t.editing().is_none()));

    // A secret is refused, the file stays and the field stays open.
    let before = std::fs::read_to_string(&file).unwrap();
    tool.update(cx, |t, cx| {
        t.start_edit("m1", cx);
        t.set_edit_text("DB_PASSWORD=hunter2hunter2", cx);
        t.save_edit(cx);
    });
    settle(&tool, cx);
    let (refused, error) = message(&tool, cx).unwrap();
    assert!(error && refused.contains("secret"), "{refused}");
    assert!(!refused.contains("hunter2"), "{refused}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    assert_eq!(
        tool.read_with(cx, |t, _| t.editing().map(str::to_owned)),
        Some("m1".into())
    );

    // Cancel drops the change.
    tool.update(cx, |t, cx| t.cancel_edit(cx));
    assert!(node(cx, "memory-edit-field").is_none());

    // Confirm as mine makes the agent's untrusted entry the person's; the source stays.
    tool.update(cx, |t, cx| t.confirm("m2", cx));
    settle(&tool, cx);
    assert_eq!(
        message(&tool, cx),
        Some(("Confirmed m2 as yours".to_owned(), false))
    );
    let m2 = node(cx, "memory-entry-m2").expect("m2");
    let meta = m2.raw_value().unwrap();
    assert!(
        meta.contains("trust: yours · by you from https://example.com/issue/1"),
        "{meta}"
    );
    assert!(node(cx, "memory-confirm-m2").is_none());
    let text = std::fs::read_to_string(&file).unwrap();
    let m2 = text
        .split("[[entry]]")
        .find(|e| e.contains("id = \"m2\""))
        .unwrap();
    assert!(
        m2.contains("trust = \"user\"") && m2.contains("by = \"user\""),
        "{m2}"
    );
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// The `memory` node of `key` in the workspace's knowledge graph.
fn memory_node(
    settings: &Path,
    root: &Path,
    key: &str,
) -> Option<ferris_idea_core::knowledge::Node> {
    use ferris_idea_core::knowledge::{KnowledgeStore, NodeKind, knowledge_file};
    let grant = settings.join(ferris_idea_core::GRANT_FILE);
    let graph = KnowledgeStore::open(&knowledge_file(&grant, root), root, &|_| false);
    graph.find(NodeKind::Memory, key).cloned()
}

/// SPEC-0343 v6 AK-9a: the window's edits and deletions, and a hand edit of the file it reads
/// again, reach the knowledge graph at once; authors are kept, and the tool `memory` ends the
/// node of a deleted entry (behaviour 13a).
#[gpui::test]
fn the_memory_window_syncs_the_knowledge_graph(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = temp("graph-root");
    let settings = temp("graph-settings");
    let file = write_memory(&settings, &root);
    let clean = std::fs::read_to_string(&file)
        .unwrap()
        .replace("trust = \"sure\"", "trust = \"agent\"");
    std::fs::write(&file, clean).unwrap();
    let (tool, cx) = open_window(cx, &root, &settings);

    // Reading the entries brings the graph in line: the task and project entries, by their
    // authors; the user layer and another workspace's entry stay out.
    let m1 = memory_node(&settings, &root, "project/m1").expect("m1 in the graph");
    assert_eq!(
        m1.current.provenance.actor.name.as_deref(),
        Some("claude 2.1")
    );
    assert!(memory_node(&settings, &root, "task/m2").is_some());
    assert!(memory_node(&settings, &root, "user/m3").is_none());
    assert!(memory_node(&settings, &root, "project/m4").is_none());

    // Save writes the node's next version at once, still by the entry's author.
    tool.update(cx, |t, cx| {
        t.start_edit("m1", cx);
        t.set_edit_text("Entry m1 changed", cx);
        t.save_edit(cx);
    });
    settle(&tool, cx);
    assert_eq!(message(&tool, cx), Some(("Saved m1".to_owned(), false)));
    let m1 = memory_node(&settings, &root, "project/m1").unwrap();
    assert_eq!(m1.current.text.as_deref(), Some("Entry m1 changed"));
    assert_eq!(
        m1.current.provenance.actor.name.as_deref(),
        Some("claude 2.1")
    );

    // Delete ends the node, written by the tool `memory`.
    tool.update(cx, |t, cx| t.delete("m2", cx));
    settle(&tool, cx);
    assert_eq!(message(&tool, cx), Some(("Deleted m2".to_owned(), false)));
    let m2 = memory_node(&settings, &root, "task/m2").unwrap();
    assert!(m2.current.validity.until.is_some(), "ended");
    assert_eq!(m2.current.provenance.actor.name.as_deref(), Some("memory"));

    // A hand edit of the file reaches the graph when the window reads it again.
    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace("Entry m1 changed", "Entry m1 by hand");
    std::fs::write(&file, text).unwrap();
    tool.update(cx, |t, cx| t.refresh(cx));
    settle(&tool, cx);
    let m1 = memory_node(&settings, &root, "project/m1").unwrap();
    assert_eq!(m1.current.text.as_deref(), Some("Entry m1 by hand"));

    // A problem in the file ends no node: the entry left out may not be deleted.
    let text = std::fs::read_to_string(&file).unwrap();
    let broken: Vec<String> = text
        .split("[[entry]]")
        .map(|e| {
            if e.contains("id = \"m5\"") {
                e.replace("trust = \"agent\"", "trust = \"sure\"")
            } else {
                e.to_owned()
            }
        })
        .collect();
    let broken = broken.join("[[entry]]");
    assert_ne!(broken, text, "m5 is broken");
    std::fs::write(&file, broken).unwrap();
    tool.update(cx, |t, cx| t.refresh(cx));
    settle(&tool, cx);
    let loaded = tool.read_with(cx, |t, _| t.entries().clone());
    assert!(
        loaded
            .problems
            .iter()
            .any(|p| p.contains("no memory node was ended")),
        "{:?}",
        loaded.problems
    );
    let m5 = memory_node(&settings, &root, "project/m5").unwrap();
    assert!(m5.current.validity.until.is_none(), "m5 still holds");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// The team file of `root` as the team could write it by hand (SPEC-0343 v7 behaviour 24): a
/// member's entry, an agent's, and one with a secret.
fn write_team(root: &Path) -> PathBuf {
    let file = root.join(ferris_idea_core::memory::team::TEAM_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let entry = |id: &str, text: &str, updated: u64, extra: &str| {
        format!(
            "[[entry]]\nid = \"{id}\"\nlayer = \"team\"\nkind = \"convention\"\n\
             text = \"{text}\"\ncreated = 1000\nupdated = {updated}\n{extra}\n"
        )
    };
    let text = [
        entry(
            "t0000000a",
            "Migrations run before the tests",
            3000,
            "by = \"user\"\ntrust = \"user\"",
        ),
        entry(
            "t0000000b",
            "The build needs the vendored gpui",
            2000,
            "by = \"agent\"\nagent = \"claude 2.1\"\nsource = \"https://example.com/pr/4\"\n\
             trust = \"agent\"",
        ),
        entry(
            "t0000000c",
            "DB_PASSWORD=hunter2hunter2",
            1000,
            "by = \"user\"\ntrust = \"user\"",
        ),
    ]
    .concat();
    std::fs::write(&file, text).unwrap();
    file
}

/// The table of entry `id` in the file text `text`.
fn table_of<'a>(text: &'a str, id: &str) -> &'a str {
    text.split("[[entry]]")
        .find(|e| e.contains(&format!("id = \"{id}\"")))
        .unwrap_or_else(|| panic!("no entry {id} in {text}"))
}

/// SPEC-0343 v8 AK-13.
#[gpui::test]
fn the_memory_window_shows_and_changes_the_team_layer(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let root = temp("team-root");
    let settings = temp("team-settings");
    let file = write_memory(&settings, &root);
    let clean = std::fs::read_to_string(&file)
        .unwrap()
        .replace("trust = \"sure\"", "trust = \"agent\"");
    std::fs::write(&file, clean).unwrap();
    let team = write_team(&root);
    let (tool, cx) = open_window(cx, &root, &settings);

    // The team entries stand between Project and User, newest change first; the one with a
    // secret is left out and named without the secret.
    let loaded = tool.read_with(cx, |t, _| t.entries().clone());
    let ids: Vec<&str> = loaded.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["m2", "m1", "m5", "t0000000a", "t0000000b", "m3"]);
    let named = loaded.problems.join("\n");
    assert!(named.contains("entry t0000000c is left out"), "{named}");
    assert!(!named.contains("hunter2"), "{named}");
    let heading = node(cx, "memory-layer-team").expect("the Team heading");
    assert_eq!(heading.name(), Some("Team (2)"));

    // What the file holds as the person's is a member's; an agent's entry keeps its agent.
    let member = node(cx, "memory-entry-t0000000a").expect("the member's entry");
    let meta = member.raw_value().unwrap();
    assert!(meta.contains("trust: team · by a team member"), "{meta}");
    let agents = node(cx, "memory-entry-t0000000b").expect("the agent's entry");
    let meta = agents.raw_value().unwrap();
    assert!(
        meta.contains("trust: agent · by claude 2.1 from https://example.com/pr/4"),
        "{meta}"
    );

    // Delete declares `write`; Edit is the person's; Confirm for the team only for the agent's.
    let delete = node(cx, "memory-delete-t0000000a").expect("Delete");
    assert_eq!(delete.effects, Some(vec![Effect::Write]));
    assert_eq!(delete.reserved, None);
    let edit = node(cx, "memory-edit-t0000000a").expect("Edit");
    assert_eq!(edit.reserved, Some(Reserved::Decision));
    assert!(node(cx, "memory-confirm-t0000000a").is_none());
    let confirm = node(cx, "memory-confirm-t0000000b").expect("Confirm for the team");
    assert_eq!(confirm.name(), Some("Confirm for the team"));
    assert_eq!(confirm.reserved, Some(Reserved::Decision));

    // Confirm for the team: the file holds it as a member's, the row reads the team's.
    tool.update(cx, |t, cx| t.confirm("t0000000b", cx));
    settle(&tool, cx);
    assert_eq!(
        message(&tool, cx),
        Some(("Confirmed t0000000b for the team".to_owned(), false))
    );
    let text = std::fs::read_to_string(&team).unwrap();
    let b = table_of(&text, "t0000000b");
    assert!(
        b.contains("by = \"user\"")
            && b.contains("trust = \"user\"")
            && !b.contains("agent =")
            && b.contains("https://example.com/pr/4"),
        "{b}"
    );
    let meta = node(cx, "memory-entry-t0000000b")
        .unwrap()
        .raw_value()
        .unwrap()
        .to_owned();
    assert!(meta.contains("trust: team · by a team member"), "{meta}");
    assert!(node(cx, "memory-confirm-t0000000b").is_none());

    // Save changes the text in the team file and keeps its author.
    tool.update(cx, |t, cx| {
        t.start_edit("t0000000a", cx);
        t.set_edit_text("Migrations run first", cx);
        t.save_edit(cx);
    });
    settle(&tool, cx);
    assert_eq!(
        message(&tool, cx),
        Some(("Saved t0000000a".to_owned(), false))
    );
    let text = std::fs::read_to_string(&team).unwrap();
    let a = table_of(&text, "t0000000a");
    assert!(
        a.contains("Migrations run first") && a.contains("trust = \"user\""),
        "{a}"
    );

    // The team entries are `memory` nodes `team/<id>` (behaviour 29).
    assert!(memory_node(&settings, &root, "team/t0000000a").is_some());

    // Delete removes the entry from the team file; the private file never held it.
    let private = std::fs::read_to_string(&file).unwrap();
    tool.update(cx, |t, cx| t.delete("t0000000a", cx));
    settle(&tool, cx);
    assert_eq!(
        message(&tool, cx),
        Some(("Deleted t0000000a".to_owned(), false))
    );
    let text = std::fs::read_to_string(&team).unwrap();
    assert!(
        !text.contains("t0000000a") && text.contains("t0000000b") && text.contains("t0000000c"),
        "{text}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), private);
    assert!(node(cx, "memory-entry-t0000000a").is_none());
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0343 v10 AK-15: Edit, Save, Confirm and Delete by keyboard alone, with the person's key and none of a
/// program.
#[gpui::test]
fn only_the_persons_key_changes_the_entries(cx: &mut TestAppContext) {
    use crate::change_sets_window::{foreign_keys, rest, tab_to};
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let (root, settings) = (temp("keys-root"), temp("keys-settings"));
    let file = write_memory(&settings, &root);
    let (tool, cx) = open_window(cx, &root, &settings);
    cx.update(|window, cx| window.focus(&tool.read(cx).focus(), cx));
    rest();

    let said = |cx: &mut VisualTestContext| message(&tool, cx).unwrap().0;
    let before = std::fs::read_to_string(&file).unwrap();
    for name in ["edit-m1", "confirm-m1", "delete-m1", "delete-m3"] {
        foreign_keys(cx, &format!("memory-{name}"), &said);
        assert_eq!(
            tool.read_with(cx, |t, _| t.editing().map(str::to_owned)),
            None
        );
    }
    assert!(message(&tool, cx).unwrap().1, "a refusal");

    // Edit gives the field the keys; Escape drops the change; Save refuses a program.
    tab_to(cx, "memory-edit-m1");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("Mine ");
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(
        tool.read_with(cx, |t, _| t.editing().map(str::to_owned)),
        None
    );
    tab_to(cx, "memory-edit-m1");
    cx.simulate_keystrokes("space");
    cx.simulate_input("Mine ");
    foreign_keys(cx, "memory-save-m1", &said);
    settle(&tool, cx);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    tab_to(cx, "memory-save-m1");
    cx.simulate_keystrokes("enter");
    settle(&tool, cx);
    assert!(std::fs::read_to_string(&file).unwrap().contains("Mine "));
    rest();
    tab_to(cx, "memory-confirm-m1");
    cx.simulate_keystrokes("enter");
    settle(&tool, cx);
    assert!(
        node(cx, "memory-confirm-m1").is_none(),
        "it is the person's now"
    );
    rest();
    tab_to(cx, "memory-delete-m1");
    cx.simulate_keystrokes("space");
    settle(&tool, cx);
    assert!(node(cx, "memory-entry-m1").is_none());
    for d in [&root, &settings] {
        let _ = std::fs::remove_dir_all(d);
    }
}
