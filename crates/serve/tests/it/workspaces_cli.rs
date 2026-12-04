//! `SPEC-0364` AK-8 (command line): `--grant-workspace`, `--revoke-workspace` and `--devices`
//! change and show a device's grants; several folders are refused without `--pair`.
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

    // Several folders only with --pair.
    let out = serve(&[folder_s.as_str(), state_s.as_str(), "--stdio"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("only with --pair"));
}
