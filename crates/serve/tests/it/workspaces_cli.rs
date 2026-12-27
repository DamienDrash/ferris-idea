//! `SPEC-0364` AK-8 (command line): `--grant-workspace`, `--revoke-workspace` and `--devices`
//! change and show a device's grants; v2 AK-9: `--stdio` with several folders.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output};

use ferris_idea_pairing::{Side, Store};

fn serve(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .arg("serve")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn workspace_grants_are_changed_and_shown_on_the_command_line() {
    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let root = t.path().canonicalize().unwrap();
    let (state, folder) = (root.join("state"), root.join("project"));
    std::fs::create_dir(&folder).unwrap();
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    store.identity().unwrap();
    store
        .add_device(&[7u8; 32], "phone", &["view".into(), "edit".into()])
        .unwrap();
    let fp = store.devices().unwrap()[0].fingerprint.clone();
    let (state_s, folder_s) = (state.display().to_string(), folder.display().to_string());
    let common = ["--state-dir", state_s.as_str(), "--key-file"];
    let devices = || {
        let out = serve(&[&["--devices"][..], &common[..]].concat());
        assert!(out.status.success(), "{out:?}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert!(devices().contains("paired before grants"), "{}", devices());

    let out = serve(
        &[
            &["--grant-workspace", &fp, &folder_s, "edit"][..],
            &common[..],
        ]
        .concat(),
    );
    assert!(out.status.success(), "{out:?}");
    let listed = devices();
    assert!(
        listed.contains(&format!("{folder_s} (view,edit)")),
        "{listed}"
    );

    let out = serve(&[&["--revoke-workspace", &fp, &folder_s][..], &common[..]].concat());
    assert!(out.status.success(), "{out:?}");
    assert!(devices().contains("workspaces: none"), "{}", devices());

    // A folder that does not exist, and a device that is not paired.
    let missing = root.join("nope").display().to_string();
    let out = serve(
        &[
            &["--grant-workspace", &fp, &missing, "view"][..],
            &common[..],
        ]
        .concat(),
    );
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let out = serve(
        &[
            &["--grant-workspace", "0000", &folder_s, "view"][..],
            &common[..],
        ]
        .concat(),
    );
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}

/// `SPEC-0321` AK-39 on the real process: `--rights` leaves one line that names the command line,
/// the same rights again none; with a sealed log that cannot be written it still takes away.
#[test]
fn a_change_of_rights_on_the_command_line_is_logged_once() {
    let t = tempfile::tempdir().unwrap();
    let private = |p: &std::path::Path, mode| {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    private(t.path(), 0o700);
    let state = t.path().canonicalize().unwrap().join("state");
    std::fs::create_dir(&state).unwrap();
    private(&state, 0o700);
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    store.identity().unwrap();
    store
        .add_device(&[7u8; 32], "phone", &["view".into(), "edit".into()])
        .unwrap();
    let fp = store.devices().unwrap()[0].fingerprint.clone();
    let state_s = state.display().to_string();
    let rights = |list: &str| {
        let out = serve(&["--rights", &fp, list, "--state-dir", &state_s, "--key-file"]);
        out.status.code()
    };
    let changes = || -> Vec<String> {
        ferris_idea_pairing::audit::read_log(&state, Some(&fp), 100)
            .iter()
            .map(|l| format!("{} {} {}", l["peer"], l["before"], l["after"]))
            .collect()
    };
    let first = r#""command line" ["view","edit"] ["view","edit","run"]"#;
    assert_eq!(rights("edit,run"), Some(0));
    assert_eq!(rights("run,edit"), Some(0));
    assert_eq!(changes(), [first]);

    private(&state.join("identity-keys"), 0o755);
    assert_eq!(rights("edit,run,push"), Some(78));
    assert_eq!(rights("run"), Some(0));
    let second = r#""command line" ["view","edit","run"] ["view","run"]"#;
    assert_eq!(changes(), [first, second]);
}

/// `SPEC-0364` v2 AK-9 on the real process: `serve A B --stdio` opens the folder the hello names,
/// and refuses one outside the set; a nested folder list is refused before anything is served.
#[test]
fn stdio_serves_the_folder_of_the_set_the_hello_names() {
    use std::process::Stdio;
    use std::sync::Arc;

    let t = tempfile::tempdir().unwrap();
    let root = t.path().canonicalize().unwrap();
    let (state, run) = (root.join("state"), root.join("run"));
    for folder in ["alpha", "beta", "outside"] {
        std::fs::create_dir(root.join(folder)).unwrap();
    }
    std::fs::write(root.join("beta/b.txt"), "beta\n").unwrap();
    let open = |project: &std::path::Path| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
            .arg("serve")
            .args([root.join("alpha"), root.join("beta")])
            .arg("--stdio")
            .arg("--state-dir")
            .arg(&state)
            .arg("--run-dir")
            .arg(&run)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let transport = ferris_idea_session::Transport {
            reader: Box::new(child.stdout.take().unwrap()),
            writer: Box::new(child.stdin.take().unwrap()),
            closer: Arc::new(|| {}),
        };
        let session = ferris_idea_session::ClientSession::open(
            transport,
            &project.display().to_string(),
            "t",
            "h",
            None,
        );
        (child, session)
    };
    let (mut child, session) = open(&root.join("beta"));
    let mut session = session.unwrap();
    assert_eq!(session.open_doc("b.txt").unwrap().text(), "beta\n");
    drop(session);
    let _ = child.kill();
    let _ = child.wait();
    let (mut child, refused) = open(&root.join("outside"));
    let e = refused.map(|_| ()).unwrap_err();
    assert!(e.message.contains("workspace-not-served"), "{e}");
    let _ = child.kill();
    let _ = child.wait();

    let (alpha, inner) = (root.join("alpha"), root.join("alpha/inner"));
    std::fs::create_dir(&inner).unwrap();
    let out = serve(&[alpha.to_str().unwrap(), inner.to_str().unwrap(), "--stdio"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("nested"),
        "{out:?}"
    );
}

/// `SPEC-0364` v2 AK-11–AK-13 on the real process: `--add-workspace` and `--remove-workspace`
/// change the set of a running `--pair` listener through its owner-only control socket.
#[test]
fn a_running_listener_gets_and_loses_workspaces_through_its_control_socket() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;

    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let root = t.path().canonicalize().unwrap();
    let (state, run) = (root.join("state"), root.join("run"));
    for folder in ["alpha", "beta", "alpha/inner"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    std::fs::create_dir(&state).unwrap();
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    store.identity().unwrap();
    store
        .add_device(&[7u8; 32], "phone", &["view".into()])
        .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .arg("serve")
        .arg(root.join("alpha"))
        .args([
            "--pair",
            "--listen",
            "127.0.0.1:0",
            "--key-file",
            "--state-dir",
        ])
        .arg(&state)
        .arg("--run-dir")
        .arg(&run)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let t0 = std::time::Instant::now();
    let socket = loop {
        let found = std::fs::read_dir(&run).ok().and_then(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                // The control socket, not a session's reattach socket in the same folder.
                .find(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("serve-") && n.ends_with(".sock"))
                })
        });
        if let Some(p) = found {
            break p;
        }
        assert!(t0.elapsed().as_secs() < 30, "no control socket");
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&run), 0o700);
    assert_eq!(mode(&socket), 0o600);
    let run_s = run.display().to_string();
    let change = |args: &[&str]| serve(&[args, &["--run-dir", run_s.as_str()][..]].concat());

    // Behaviour 23a: a listener without previews says so.
    let shown = ferris_idea_session::control::send(&run, None, r#"{"previews":true}"#).unwrap();
    assert_eq!(
        shown,
        serde_json::json!({"ok": true, "on": false, "previews": []})
    );

    let beta = root.join("beta").display().to_string();
    let out = change(&["--add-workspace", &beta]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "workspace beta added\n"
    );
    let inner = root.join("alpha/inner").display().to_string();
    let out = change(&["--add-workspace", &inner]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("nested"),
        "{out:?}"
    );

    // A line that is no command is answered with an error and changes nothing.
    let mut raw = std::os::unix::net::UnixStream::connect(&socket).unwrap();
    writeln!(raw, r#"{{"method":"session.hello"}}"#).unwrap();
    let mut answer = String::new();
    BufReader::new(&raw).read_line(&mut answer).unwrap();
    assert!(answer.contains("\"ok\":false"), "{answer}");

    let out = change(&["--remove-workspace", "beta"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "workspace beta removed\n"
    );
    let out = change(&["--remove-workspace", "alpha"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("last workspace"));

    // Two sockets: without --listen the command names both ports and changes nothing.
    std::fs::write(run.join("serve-1.sock"), "").unwrap();
    let out = change(&["--add-workspace", &beta]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("--listen"),
        "{out:?}"
    );
    let _ = child.kill();
    let _ = child.wait();
    let audit = crate::sealed_audit(&state);
    assert!(
        audit.contains("workspace.add") && audit.contains("workspace.remove"),
        "{audit}"
    );
}

/// `SPEC-0364` v2 behaviours 8, 24 on the real process, as the window sees them: a paired window's
/// project in alpha is told `workspace.changed` when the owner adds and removes beta through the
/// control socket, and its `workspace.list` follows the set.
#[test]
fn a_paired_window_follows_the_set_of_a_running_listener() {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    use ferris_idea_pairing::WorkspaceGrant;
    use ferris_idea_remote::{LiveProject, PairedProject, Timing, WORKSPACE_CHANGED};

    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let root = t.path().canonicalize().unwrap();
    let (state, run, keys) = (root.join("state"), root.join("run"), root.join("window"));
    for dir in [&state, &keys, &root.join("alpha"), &root.join("beta")] {
        std::fs::create_dir(dir).unwrap();
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let host = Store::open_file(Side::Serve, &state.join("remote")).unwrap();
    let window = Store::open_file(Side::Window, &keys.join("remote")).unwrap();
    let (host_id, window_id) = (host.identity().unwrap(), window.identity().unwrap());
    let grant = |f: &str| WorkspaceGrant {
        folder: root.join(f).display().to_string(),
        rights: vec!["view".into(), "edit".into()],
    };
    host.add_device_with(
        &window_id.public,
        "window",
        &["view".into(), "edit".into()],
        Some(vec![grant("alpha"), grant("beta")]),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .arg("serve")
        .arg(root.join("alpha"))
        .args([
            "--pair",
            "--listen",
            "127.0.0.1:0",
            "--key-file",
            "--state-dir",
        ])
        .arg(&state)
        .arg("--run-dir")
        .arg(&run)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // The control socket `serve-<port>.sock` names the port the listener took.
    let t0 = Instant::now();
    let port = loop {
        let found = std::fs::read_dir(&run).ok().and_then(|entries| {
            entries.filter_map(Result::ok).find_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.strip_prefix("serve-")?
                    .strip_suffix(".sock")?
                    .parse::<u16>()
                    .ok()
            })
        });
        if let Some(port) = found {
            break port;
        }
        assert!(t0.elapsed().as_secs() < 30, "no control socket");
        std::thread::sleep(Duration::from_millis(100));
    };
    let address = format!("127.0.0.1:{port}");
    window.add_host(&address, &host_id.public).unwrap();
    let alpha = root.join("alpha").display().to_string();
    let project = PairedProject::open_with(&address, &alpha, None, window, window_id).unwrap();
    let live = LiveProject::start(Box::new(project), Timing::default());
    let ids = |live: &LiveProject| -> Vec<(String, bool)> {
        let listed = live.workspaces().unwrap().unwrap();
        listed.into_iter().map(|w| (w.id, w.current)).collect()
    };
    assert_eq!(ids(&live), [("alpha".to_owned(), true)]);
    let told = |live: &LiveProject| {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(5) {
            if live
                .take_host_events()
                .iter()
                .any(|(m, _)| m == WORKSPACE_CHANGED)
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    };
    let run_s = run.display().to_string();
    let change = |args: &[&str]| serve(&[args, &["--run-dir", run_s.as_str()][..]].concat());

    let beta = root.join("beta").display().to_string();
    assert!(change(&["--add-workspace", &beta]).status.success());
    assert!(told(&live), "the window is told the set changed");
    assert_eq!(
        ids(&live),
        [("alpha".to_owned(), true), ("beta".to_owned(), false)]
    );
    assert!(change(&["--remove-workspace", "beta"]).status.success());
    assert!(told(&live), "and again when beta goes");
    assert_eq!(ids(&live), [("alpha".to_owned(), true)]);

    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    let _ = child.kill();
    let _ = child.wait();
}
