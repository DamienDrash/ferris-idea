//! SPEC-0317 v12 AK-14: a folder on this computer opened with `local://` through a backend in this
//! process. A test program of its own, because Safe Mode is switched on for the whole process.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_remote::local::{LOCAL, LocalProject, Setup, local_folder};
use ferris_idea_remote::{HostSpec, ProjectLink, Unsaved};
use ferris_idea_session::{ErrorCode, Op, Reconnected};
use serde_json::json;

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-remote-local-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p/.ferris-idea")).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn setup(trust_file: &Path) -> Setup {
    let trust_file = trust_file.to_path_buf();
    Arc::new(move |b| {
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                trust_file: Some(trust_file.clone()),
                ..ferris_idea_host::HostOptions::default()
            },
        );
    })
}

fn op(at: usize, insert: &str) -> Op {
    Op {
        at,
        delete: 0,
        insert: insert.into(),
    }
}

#[test]
fn ak14_a_local_folder_opens_through_a_backend_in_this_process() {
    let dir = scratch();
    let project = dir.join("p");
    std::fs::write(project.join("a.txt"), "one\n").unwrap();
    std::fs::write(
        project.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"hello\"\ncommand = [\"sh\", \"-c\", \"echo hi\"]\n",
    )
    .unwrap();
    ferris_idea_core::trust::enforce();

    // The host string and the folder are checked before anything starts (details 1, 2).
    assert_eq!(HostSpec::parse("local://").unwrap(), HostSpec::Local);
    assert_eq!(HostSpec::Local.label(), LOCAL);
    assert!(HostSpec::parse("local://x").is_err());
    assert!(local_folder("p").is_err());
    assert!(local_folder(&dir.join("missing").display().to_string()).is_err());
    assert!(local_folder(&project.join("a.txt").display().to_string()).is_err());

    let state = dir.join("state");
    let trust_file = dir.join("settings/trusted-locations.toml");
    let mut p = LocalProject::open(
        &project.display().to_string(),
        &state,
        Some(dir.join("recovery")),
        Some(setup(&trust_file)),
    )
    .unwrap();
    assert_eq!(p.host(), LOCAL);
    assert_eq!(p.folder(), project.display().to_string());
    let d = p.describe();
    assert_eq!(d["backend"]["installed"], "in process", "{d}");
    assert_eq!(d["state"], "connected", "{d}");
    // Nothing listens: the backend has no reattach socket and its state folder is private.
    assert!(p.backend().config().run_dir.is_none());
    let id = p.session_ref().info.session.clone();
    assert!(p.backend().socket_of(&id).is_none());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&state).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    // The tree lists the folder; an edit and a save reach the file.
    let names: Vec<String> = p
        .session()
        .list(".")
        .unwrap()
        .iter()
        .filter_map(|e| e["name"].as_str().map(str::to_owned))
        .collect();
    assert!(names.contains(&"a.txt".to_owned()), "{names:?}");
    let s = p.session();
    s.open_doc("a.txt").unwrap();
    s.edit("a.txt", &[op(4, "two\n")]).unwrap();
    assert!(s.settle(Duration::from_secs(10)));
    s.save("a.txt", false).unwrap();
    assert_eq!(
        std::fs::read_to_string(project.join("a.txt")).unwrap(),
        "one\ntwo\n"
    );

    // A break and a reconnect resume the same session; the unsaved edit survives.
    p.break_connection();
    p.session().edit("a.txt", &[op(0, "# ")]).unwrap();
    let r = p.reconnect().unwrap();
    assert!(matches!(r, Reconnected::Resumed { .. }), "{r:?}");
    assert_eq!(p.session_ref().info.session, id);
    assert!(p.session().settle(Duration::from_secs(10)));
    assert_eq!(p.session_ref().doc("a.txt").unwrap().text(), "# one\ntwo\n");

    // Safe Mode: an untrusted folder runs nothing (detail 4).
    let e = p
        .session_ref()
        .call_within(
            "run.start",
            json!({ "name": "hello" }),
            Duration::from_secs(30),
        )
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("Safe mode"), "{e:?}");

    // Closing refuses while a file is unsaved, then saves it when told so.
    assert!(p.close(Unsaved::Refuse).is_err());
    assert_eq!(p.close(Unsaved::Save).unwrap(), vec!["a.txt".to_owned()]);
    assert_eq!(
        std::fs::read_to_string(project.join("a.txt")).unwrap(),
        "# one\ntwo\n"
    );
    let audit = std::fs::read_to_string(state.join("remote/audit.jsonl")).unwrap();
    assert!(audit.contains("local:window"), "{audit}");
    let _ = std::fs::remove_dir_all(&dir);
}
