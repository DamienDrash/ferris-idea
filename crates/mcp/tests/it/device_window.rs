//! SPEC-0376 v1.3 AK-9: a paired device's agent tools in the window's process run as the device
//! with the person's agent rights; hybrid mode holds its writes for review.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ferris_idea_mcp::device_window::{DeviceWindow, contract_of};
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
