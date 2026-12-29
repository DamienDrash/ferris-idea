//! SPEC-0376 v1.3 AK-9: a paired device's agent tools in the window's process run as the device
//! with the person's agent rights; hybrid mode holds its writes for review. SPEC-0324 v12 AK-29 and
//! AK-30: an agent a device started is that device's, over calls and connections.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ferris_idea_mcp::device_window::{DeviceWindow, contract_of, release_agent_host};
use ferris_idea_mcp::window::{PendingWork, PermissionAnswer, PermissionRequest, QuitMode, Window};
use serde_json::json;

const DEVICE: &str = "device:ab12cd34ef56ab78:phone";

/// A window that answers no question: a right missing in the grant file stays missing.
struct Silent;

impl Window for Silent {
    fn ask(&self, _: PermissionRequest, reply: tokio::sync::oneshot::Sender<PermissionAnswer>) {
        drop(reply);
    }
    fn pending_work(&self, reply: tokio::sync::oneshot::Sender<PendingWork>) {
        drop(reply);
    }
    fn quit(&self, _: QuitMode, reply: tokio::sync::oneshot::Sender<Result<(), String>>) {
        drop(reply);
    }
}

/// A project with `app.py` and a settings folder; `write` in the grant file when asked.
fn setup(tag: &str, write: bool) -> (PathBuf, PathBuf, DeviceWindow) {
    let base = std::env::temp_dir().join(format!("idc-device-window-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let base = base.canonicalize().unwrap();
    let root = base.join("project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("app.py"), "a = 1\n").unwrap();
    let settings = base.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    let grants = settings.join(ferris_idea_core::GRANT_FILE);
    if write {
        ferris_idea_core::add_grant(&grants, &root, ferris_idea_core::Grant::Write).unwrap();
    }
    let window = DeviceWindow {
        window: Arc::new(Silent),
        settings: Some(settings),
    };
    (base, root, window)
}

fn replace(w: &DeviceWindow, root: &Path) -> Result<serde_json::Value, String> {
    w.call_as(
        root,
        DEVICE,
        "replace_text_in_file",
        json!({"path": "app.py", "old_text": "a = 1", "new_text": "a = 2", "dry_run": false}),
    )
}

fn read(root: &Path) -> String {
    std::fs::read_to_string(root.join("app.py")).unwrap()
}

/// With `write` in the person's grant file the device's call writes; without it the call is
/// refused and nothing changes.
#[test]
fn a_device_tool_runs_with_the_persons_agent_rights() {
    let (_base, root, w) = setup("granted", true);
    replace(&w, &root).unwrap();
    assert_eq!(read(&root), "a = 2\n");
    let (_base, root, w) = setup("refused", false);
    let e = replace(&w, &root).unwrap_err();
    assert!(e.contains("write"), "{e}");
    assert_eq!(read(&root), "a = 1\n");
    // The tools are listed, and the contract a device is checked against is known.
    let tools = w.tools(&root).unwrap();
    assert!(tools.to_string().contains("replace_text_in_file"));
    assert_eq!(
        contract_of("replace_text_in_file").unwrap()["rights"],
        json!(["write"])
    );
}

/// With hybrid mode on, the device's write is held for the person's review and the file on disk
/// stays as it was.
#[test]
fn hybrid_mode_holds_a_devices_write() {
    let (_base, root, w) = setup("hybrid", true);
    // The person turns hybrid mode on in the window. A device cannot change the switch: it needs
    // `settings`, a right no device is granted (SPEC-0324 behaviour 9a), and turning it off is
    // asked of the person in the window.
    let grants = root
        .parent()
        .unwrap()
        .join("settings")
        .join(ferris_idea_core::GRANT_FILE);
    ferris_idea_core::hybrid_mode::turn_on(&grants, "person", 1, None).unwrap();
    assert_eq!(
        contract_of("hybrid_mode_set").unwrap()["rights"],
        json!(["settings", "user-confirmation"])
    );
    let held = replace(&w, &root).unwrap();
    assert!(held.to_string().contains("ferris-idea/held"), "{held}");
    assert_eq!(read(&root), "a = 1\n", "{held}");
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "git {args:?}: {error}");
    String::from_utf8(out.stdout).unwrap()
}

/// SPEC-0324 AK-31: the tools that can rewrite history serve a device for everything else; what
/// rewrites is refused though the person gave agents `vcs-history`.
#[test]
fn a_device_never_rewrites_history_with_the_rights_of_the_person() {
    let (base, root, window) = setup("history", true);
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.name", "Test"]);
    git(&root, &["config", "user.email", "test@example.invalid"]);
    git(&root, &["add", "app.py"]);
    git(&root, &["commit", "-q", "-m", "first"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "second"]);
    git(&root, &["branch", "old"]);
    let bare = base.join("origin.git");
    git(&root, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    git(&root, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git(&root, &["push", "-q", "-u", "origin", "main"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "third"]);
    let grants = base.join("settings").join(ferris_idea_core::GRANT_FILE);
    use ferris_idea_core::Grant;
    for grant in [Grant::VcsWrite, Grant::VcsHistory, Grant::Remote] {
        ferris_idea_core::add_grant(&grants, &root, grant).unwrap();
    }
    let call = |tool: &str, arguments| window.call_as(&root, DEVICE, tool, arguments);
    let refs = || git(&root, &["for-each-ref", "refs/heads"]);
    let before = refs();
    for (tool, arguments) in [
        (
            "git_commit_action",
            json!({"commit": "HEAD", "action": "undo"}),
        ),
        (
            "git_commit_action",
            json!({"commit": "HEAD~1", "action": "reset", "mode": "hard"}),
        ),
        (
            "git_branch_action",
            json!({"action": "delete", "name": "old", "dry_run": false}),
        ),
        ("git_rebase", json!({"onto": "old", "dry_run": false})),
        ("git_pull", json!({"rebase": true, "dry_run": false})),
        (
            "git_commit",
            json!({"message": "x", "paths": [], "amend": true, "dry_run": false}),
        ),
    ] {
        let refused = call(tool, arguments).unwrap_err();
        assert!(refused.contains("not_granted"), "{tool}: {refused}");
        assert_eq!(refs(), before, "{tool}");
        let contract = contract_of(tool).unwrap();
        assert!(contract["rights"].to_string().contains("vcs-history"));
    }
    call(
        "git_commit_action",
        json!({"commit": "HEAD", "action": "revert"}),
    )
    .unwrap();
    call(
        "git_branch_action",
        json!({"action": "rename", "name": "old", "new_name": "older", "dry_run": false}),
    )
    .unwrap();
    call("git_pull", json!({"dry_run": false})).unwrap();
    std::fs::write(root.join("app.py"), "a = 3\n").unwrap();
    call(
        "git_commit",
        json!({"message": "fourth", "paths": ["app.py"], "dry_run": false}),
    )
    .unwrap();
    assert_eq!(git(&root, &["log", "-1", "--format=%s"]), "fourth\n");
    let _ = std::fs::remove_dir_all(&base);
}

const PHONE: &str = "device:aa11aa11aa11aa11:Phone";
const TABLET: &str = "device:bb22bb22bb22bb22:Tablet";
/// The device the revocation test takes away: a revocation reaches every project of the process, so
/// the tests beside it in the same process use another one.
const LOST_PHONE: &str = "device:cc33cc33cc33cc33:Phone";

/// [`setup`] with the `agents` right and the fake agent; `None` where no agent can be started.
fn setup_agents(tag: &str) -> Option<(PathBuf, PathBuf, DeviceWindow)> {
    if !super::agent_host::hostable() {
        return None;
    }
    let (base, root, w) = setup(tag, false);
    let grants = base.join("settings").join(ferris_idea_core::GRANT_FILE);
    ferris_idea_core::add_grant(&grants, &root, ferris_idea_core::Grant::Agents).unwrap();
    std::fs::write(
        ferris_idea_core::agent_host::host_file(&grants),
        format!(
            "max_agents = 4\n\n[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n",
            super::agent_host::fixture("core/tests/fixtures/fake-acp-agent.sh")
        ),
    )
    .unwrap();
    Some((base, root, w))
}

fn start_as(w: &DeviceWindow, root: &Path, who: &str) -> String {
    let started = w
        .call_as(
            root,
            who,
            "agent_host_start",
            json!({"agent": "fake", "dry_run": false}),
        )
        .unwrap();
    started["hosted"]["id"].as_str().unwrap().to_owned()
}

/// SPEC-0324 v12 AK-29, behaviour 9b: every call has an MCP server of its own, and still only the
/// device that started an agent prompts, reads and answers it: not another device, not a client that
/// names itself like the device. The other device sees that the agent runs and nothing it says. The
/// same device goes on after it connected again, also under another name.
#[test]
fn v12_only_the_device_that_started_an_agent_steers_and_reads_it() {
    let Some((_base, root, w)) = setup_agents("owner") else {
        return;
    };
    let id = start_as(&w, &root, PHONE);
    let ask = json!({"id": id, "text": "needs-approval", "wait_seconds": 10});
    let asked = w.call_as(&root, PHONE, "agent_host_prompt", ask).unwrap();
    let request = &asked["hosted"]["pending_approvals"][0];
    let (number, seen) = (
        request["request"].as_u64().unwrap(),
        request["seen"].as_str().unwrap(),
    );
    w.call_as(
        &root,
        PHONE,
        "ai_queue",
        json!({"action": "add", "session": id, "text": "zebra plan"}),
    )
    .unwrap();

    let clones = "device-aa11aa11aa11aa11-phone";
    for (tool, arguments) in [
        ("agent_host_prompt", json!({"id": id, "text": "mine now"})),
        ("agent_host_read", json!({"id": id})),
        ("ui.agent_host_read", json!({"id": id})),
        ("agent_wait", json!({"id": id, "timeout_seconds": 1})),
        ("agent_host_changes", json!({"id": id, "diff": true})),
        ("agent_host_configure", json!({"id": id, "mode": "code"})),
        (
            "agent_host_respond",
            json!({"id": id, "request": number, "cancel": true}),
        ),
        ("ai_queue", json!({"action": "list", "session": id})),
        ("ai_queue", json!({"action": "resume", "session": id})),
        (
            "ai_queue",
            json!({"action": "remove", "session": id, "item": 1}),
        ),
        (
            "ai_queue",
            json!({"action": "add", "session": id, "text": "mine now"}),
        ),
        (
            "agent_session_env",
            json!({"id": id, "reset_database": true, "dry_run": false}),
        ),
    ] {
        let e = w
            .call_as(&root, TABLET, tool, arguments)
            .expect_err(&format!("{tool} by another device"));
        assert!(e.contains("is conducted by"), "{tool}: {e}");
        assert!(e.contains(clones), "{tool}: {e}");
    }
    for approve in [true, false] {
        let e = w
            .answer_agent(&root, TABLET, &id, number, seen, approve)
            .unwrap_err();
        assert!(e.contains("is conducted by"), "{e}");
    }

    // It runs: the other device sees that, and no word of what it does or asks.
    let list = w
        .call_as(&root, TABLET, "agent_host_list", json!({}))
        .unwrap();
    let h = &list["hosted"][0];
    assert_eq!(h["id"], id, "{list}");
    assert_eq!(
        (&h["yours"], &h["steerable"]),
        (&json!(false), &json!(false))
    );
    let own = w
        .call_as(&root, PHONE, "agent_host_list", json!({}))
        .unwrap();
    assert_eq!(own["hosted"][0]["steerable"], true, "{own}");
    assert_eq!(own["hosted"][0]["title"], "needs-approval", "{own}");
    for tool in ["agent_host_list", "ai_sessions", "ai_inbox"] {
        let v = w.call_as(&root, TABLET, tool, json!({})).unwrap();
        for words in ["needs-approval", "zebra", "for your approval"] {
            assert!(!v.to_string().contains(words), "{tool}: {words}: {v}");
        }
    }

    // Everything the other device tried changed nothing: the request waits, and its own device,
    // connected again under another name, answers it.
    let renamed = "device:aa11aa11aa11aa11:My new phone";
    w.answer_agent(&root, renamed, &id, number, seen, true)
        .unwrap();
    let read = w
        .call_as(
            &root,
            renamed,
            "agent_host_read",
            json!({"id": id, "wait_seconds": 10}),
        )
        .unwrap();
    let all = read["entries"].to_string();
    assert!(all.contains("approved"), "{all}");
    assert!(!all.contains("mine now"), "{all}");
    w.call_as(&root, PHONE, "agent_host_stop", json!({"id": id}))
        .unwrap();
}

/// SPEC-0324 v12 AK-29: a client of the window's MCP server that names itself like the device is
/// another caller.
#[tokio::test(flavor = "multi_thread")]
async fn v12_a_client_named_like_a_device_is_not_the_device() {
    let Some((base, root, w)) = setup_agents("name") else {
        return;
    };
    let (w2, r2) = (w.clone(), root.clone());
    let id = tokio::task::spawn_blocking(move || start_as(&w2, &r2, PHONE))
        .await
        .unwrap();
    let grants = base.join("settings").join(ferris_idea_core::GRANT_FILE);
    let server = ferris_idea_mcp::IdeServer::with_permissions(
        ferris_idea_core::Workspace::open(&root).unwrap(),
        ferris_idea_core::load_agent_permissions(&grants, &root),
    );
    let answer = ferris_idea_mcp::call::call_response_as(
        server,
        PHONE,
        "1",
        "agent_host_read",
        json!({"id": id}),
    )
    .await
    .unwrap();
    assert!(answer.to_string().contains("is conducted by"), "{answer}");
}

/// SPEC-0324 v12 AK-30, behaviours 9b and 9e: every device with the right stops every agent and learns
/// nothing else of it; a revoked device loses its agents at once, and nobody inherits them; the
/// person starts and stops as before, and what the person started a device steers.
#[test]
fn v12_every_device_stops_an_agent_and_a_revoked_one_loses_its_agents() {
    let Some((_base, root, w)) = setup_agents("stop") else {
        return;
    };
    let id = start_as(&w, &root, LOST_PHONE);
    let ask = json!({"id": id, "text": "needs-approval", "wait_seconds": 10});
    w.call_as(&root, LOST_PHONE, "agent_host_prompt", ask)
        .unwrap();
    let stopped = w
        .call_as(&root, TABLET, "agent_host_stop", json!({"id": id}))
        .unwrap();
    assert_eq!(stopped["hosted"]["exited"], true, "{stopped}");
    let mut known: Vec<&String> = stopped["hosted"].as_object().unwrap().keys().collect();
    known.sort();
    assert_eq!(known, ["exited", "id", "state"], "{stopped}");
    let ended = w
        .call_as(&root, LOST_PHONE, "agent_host_read", json!({"id": id}))
        .unwrap();
    assert_eq!(ended["hosted"]["exited"], true, "{ended}");

    // The one that ended goes too: what it said stays readable at the host.
    let stopped = id;
    let id = start_as(&w, &root, LOST_PHONE);
    let mut released = ferris_idea_core::agent_host::release_device("cc33cc33cc33cc33");
    released.sort();
    assert_eq!(released, [stopped.as_str(), id.as_str()]);
    for (who, its) in [
        (LOST_PHONE, &id),
        (LOST_PHONE, &stopped),
        (TABLET, &id),
        (TABLET, &stopped),
    ] {
        let e = w
            .call_as(&root, who, "agent_host_read", json!({"id": its}))
            .unwrap_err();
        assert!(e.contains("not known who started"), "{who}, {its}: {e}");
    }
    let host = ferris_idea_core::agent_host::shared(&root);
    assert!(!host.snapshot(&id).unwrap().exited, "it runs on");
    host.prompt(&id, "hello from the window").unwrap();
    w.call_as(&root, TABLET, "agent_host_stop", json!({"id": id}))
        .unwrap();
}

/// SPEC-0393 AK-2, SPEC-0324 behaviour 9b: an agent a device started outlives its call and goes on
/// while the project's window is open; when that closes it ends like the others there. Another
/// project's agent goes on.
#[test]
fn a_devices_agent_outlives_its_call_and_ends_with_the_window() {
    let Some((_base, root, w)) = setup_agents("close") else {
        return;
    };
    let (_other_base, other_root, other_w) = setup_agents("close-other").unwrap();
    let id = start_as(&w, &root, PHONE);
    let other = start_as(&other_w, &other_root, PHONE);
    let runs = |root: &Path, id: &str| {
        let host = ferris_idea_core::agent_host::shared(root);
        host.snapshot(id).is_ok_and(|a| !a.exited)
    };
    assert!(runs(&root, &id), "it outlives the call");

    // The window holds the host as well: the device's hold goes first, the agent with the last.
    let window = ferris_idea_core::agent_host::shared(&root);
    release_agent_host(&root);
    assert!(runs(&root, &id), "the window is still there");
    let host = Arc::downgrade(&window);
    drop(window);
    assert_eq!(host.strong_count(), 0, "nothing holds the host");
    assert!(!runs(&root, &id));
    assert!(runs(&other_root, &other), "another project's goes on");

    // The project opened again takes devices as before.
    let id = start_as(&w, &root, PHONE);
    assert!(runs(&root, &id));
    release_agent_host(&root);
    release_agent_host(&other_root);
}
