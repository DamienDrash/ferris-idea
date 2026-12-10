//! Window checks of the Change Sets tool window (`SPEC-0340` v3 AK-8): the action shows the sets
//! newest first with their metadata, the selected set's files and hunks; each button is the
//! change-set tool call an agent would make; a refusal is shown as the tool's message; Accept
//! declares `write`, and a secret-looking file's hunk text is a secret value with its Accept
//! reserved for the person. The calls go to a fake source; nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::semantics::{self, Effect, Reserved};
use ferris_idea_workbench::{
    ChangeSetCall, ChangeSetsToolView, WorkbenchView, set_change_set_source,
};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use serde_json::{Value, json};

/// The calls the fake source was given.
static CALLS: Mutex<Vec<(String, Value)>> = Mutex::new(Vec::new());

fn temp() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-cs-win-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn hunk(n: u64, old: &str, new: &str) -> Value {
    json!({"number": n, "kind": "modified", "old_start": n, "old_end": n, "new_start": n,
           "new_end": n, "old_lines": [old], "new_lines": [new]})
}

/// Answers as the change-set tools would for two sets; Undo is refused as a conflict.
fn fake(call: &ChangeSetCall) -> Result<Value, String> {
    CALLS
        .lock()
        .unwrap()
        .push((call.tool.clone(), call.arguments.clone()));
    let a = &call.arguments;
    match (call.tool.as_str(), a["id"].as_str()) {
        ("change_set_status", None) => Ok(json!({"sets": [
            {"id": "cs-old", "name": "Old work", "created": 1, "agent": "bot", "counts": {"rejected": 1}},
            {"id": "cs-new", "name": "Tidy the app", "created": 2, "agent": "claude 2.1",
             "task": "T-7", "model": "opus", "counts": {"pending": 2, "applied": 1}},
        ]})),
        ("change_set_status", Some(id)) => Ok(json!({
            "id": id, "name": "Tidy the app",
            "meta": {"task": "T-7", "agent": "claude 2.1", "model": "opus",
                     "cost": {"input_tokens": 1200, "output_tokens": 300, "amount": 0.4, "currency": "USD"}},
            "files": [
                {"path": "src/a.py", "status": "pending", "rejected_hunks": [], "matches_base": true},
                {"path": ".env", "status": "pending", "rejected_hunks": [], "matches_base": true},
                {"path": "src/b.py", "status": "applied", "rejected_hunks": [], "matches_written": true},
            ],
        })),
        ("change_set_diff", Some(id)) => Ok(json!({"id": id, "files": [
            {"path": "src/a.py", "hunks": [hunk(1, "a = 1", "a = 10"), hunk(2, "b = 2", "b = 20")]},
            {"path": ".env", "hunks": [hunk(1, "KEY=old", "KEY=new")]},
            {"path": "src/b.py", "hunks": [hunk(1, "x", "y")]},
        ]})),
        ("change_set_apply", _) => Ok(json!({"applied": ["src/a.py"]})),
        ("change_set_reject", _) => Ok(json!({"files": [{"path": "src/a.py"}]})),
        ("change_set_undo", _) => {
            Err("conflict: src/b.py changed since the set wrote it; nothing was written".into())
        }
        _ => Err("unexpected".into()),
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear());
}

/// The node with test id `name` in the semantic tree of the frame just drawn.
fn node(cx: &mut VisualTestContext, name: &str) -> Option<ferris_idea_uidriver::tree::UiNode> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter().find(|n| n.test_id() == Some(name)).cloned()
    })
}

fn settle(tool: &Entity<ChangeSetsToolView>, cx: &mut VisualTestContext) {
    for _ in 0..50 {
        draw(cx);
        if tool.read_with(cx, |t, _| t.loaded() && !t.busy()) {
            return;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
    panic!("the Change Sets window did not read the sets");
}

fn last_call(tool: &str) -> Value {
    CALLS
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find(|(t, _)| t == tool)
        .map(|(_, a)| a.clone())
        .unwrap_or_else(|| panic!("{tool} was called"))
}

/// SPEC-0340 v3 AK-8.
#[gpui::test]
fn the_change_sets_window_reviews_through_the_tools(cx: &mut TestAppContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    set_change_set_source(Arc::new(fake));
    let root = temp();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));

    assert_eq!(
        ToolWindow::from_id("change_sets"),
        Some(ToolWindow::ChangeSets)
    );
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.ChangeSets", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.change_sets_tool())
        .expect("the Change Sets window");
    settle(&tool, cx);
    assert!(bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::ChangeSets)));

    // Newest first; the set with pending files is shown with its metadata, files and hunks.
    let ids: Vec<String> =
        tool.read_with(cx, |t, _| t.rows().iter().map(|r| r.id.clone()).collect());
    assert_eq!(ids, ["cs-new", "cs-old"]);
    let detail = tool.read_with(cx, |t, _| t.detail().cloned()).unwrap();
    assert_eq!(detail.id, "cs-new");
    assert!(
        detail
            .meta
            .contains(&("Cost", "1200 tokens in · 300 tokens out · 0.40 USD".into()))
    );
    assert_eq!(detail.file("src/a.py").unwrap().hunks.len(), 2);
    let row = node(cx, "change-sets-set-cs-new").expect("the set's row");
    assert!(row.name().unwrap().contains("2 pending"), "{row:?}");

    // Accept declares `write`; Reject none; a secret-looking file's text and Accept are guarded.
    let accept = node(cx, "change-sets-accept-file-src/a.py").expect("Accept File");
    assert_eq!(accept.effects, Some(vec![Effect::Write]));
    assert_eq!(accept.reserved, None);
    let reject = node(cx, "change-sets-reject-file-src/a.py").expect("Reject File");
    assert_eq!(reject.effects, Some(vec![Effect::None]));
    let hunk_a = node(cx, "change-sets-hunk-src/a.py-2").expect("hunk 2 of a.py");
    assert!(!hunk_a.secret);
    let secret_accept = node(cx, "change-sets-accept-file-.env").expect("Accept File of .env");
    assert_eq!(secret_accept.reserved, Some(Reserved::Decision));
    let all = node(cx, "change-sets-accept-all").expect("Accept All");
    assert_eq!(all.reserved, Some(Reserved::Decision));
    assert!(
        node(cx, "change-sets-hunk-.env-1")
            .expect("the .env hunk")
            .secret
    );

    // Unchecking hunk 1 and Accept File applies only hunk 2, for real.
    let check = node(cx, "change-sets-check-src/a.py-1").expect("the check box");
    assert_eq!(check.checked(), Some(true));
    tool.update(cx, |t, cx| t.toggle_hunk("src/a.py", 1, cx));
    assert_eq!(
        node(cx, "change-sets-check-src/a.py-1").unwrap().checked(),
        Some(false)
    );
    tool.update(cx, |t, cx| {
        t.act(
            ferris_idea_workbench::change_sets_model::Action::AcceptFile("src/a.py".into()),
            cx,
        )
    });
    settle(&tool, cx);
    assert_eq!(
        last_call("change_set_apply"),
        json!({"id": "cs-new", "dry_run": false, "hunks": {"src/a.py": [2]}})
    );
    assert_eq!(
        tool.read_with(cx, |t, _| t.message().map(|(m, e)| (m.to_owned(), e))),
        Some(("Applied 1 file".to_owned(), false))
    );

    // Reject on a hunk rejects that hunk.
    tool.update(cx, |t, cx| {
        t.act(
            ferris_idea_workbench::change_sets_model::Action::RejectHunk("src/a.py".into(), 2),
            cx,
        )
    });
    settle(&tool, cx);
    assert_eq!(
        last_call("change_set_reject"),
        json!({"id": "cs-new", "hunks": {"src/a.py": [2]}})
    );

    // Undo is refused: the tool's message is shown as a refusal.
    tool.update(cx, |t, cx| {
        t.act(
            ferris_idea_workbench::change_sets_model::Action::UndoSet,
            cx,
        )
    });
    settle(&tool, cx);
    assert_eq!(
        last_call("change_set_undo"),
        json!({"id": "cs-new", "dry_run": false})
    );
    let (message, error) = tool
        .read_with(cx, |t, _| t.message().map(|(m, e)| (m.to_owned(), e)))
        .unwrap();
    assert!(error && message.starts_with("conflict:"), "{message}");
    assert!(
        node(cx, "change-sets-message")
            .unwrap()
            .name()
            .unwrap()
            .starts_with("conflict:")
    );

    // A click on the other set shows it.
    let r = node(cx, "change-sets-set-cs-old")
        .and_then(|n| n.visible_bounds)
        .expect("the other set's row is in view");
    cx.simulate_click(
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
        Modifiers::none(),
    );
    settle(&tool, cx);
    assert_eq!(last_call("change_set_status"), json!({"id": "cs-old"}));

    // The action hides it again.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.ChangeSets", window, cx)
    });
    draw(cx);
    assert!(!bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::ChangeSets)));
    let _ = std::fs::remove_dir_all(&root);
}
