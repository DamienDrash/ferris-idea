//! SPEC-0352 AK-40 (v8, behaviours 117–120; core part): attachment files are copied into the
//! item's folder once, checked by name, kind, size and count, and listed without their content.

use std::path::PathBuf;

use ferris_idea_core::tickets::attachments::{self, FILE_MAX};
use ferris_idea_core::tickets::{Actor, Kind, NewItem, Store, StoreKind};

const NOW: u64 = 1_795_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-attachments-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn files_are_attached_once_and_listed_without_their_content() {
    let dir = temp("attach");
    let ws = dir.join("ws");
    std::fs::create_dir_all(ws.join("logs")).unwrap();
    std::fs::write(ws.join("logs/crash.txt"), "panic at save\n").unwrap();
    std::fs::write(ws.join("shot.png"), [0x89, b'P', b'N', b'G', 0xff, 0xfe]).unwrap();
    std::fs::write(ws.join("id_rsa"), "x").unwrap();
    std::fs::write(ws.join("big.bin"), vec![0u8; FILE_MAX as usize + 1]).unwrap();
    let store = Store::new(dir.join("store"), StoreKind::Private);
    let person = Actor::person("ada");
    let agent = Actor::agent("claude-code 2.1");
    let loaded = store.load();
    let plan = store
        .plan_create(&loaded, NewItem::new(Kind::Bug, "Crash"), &person, NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
    let loaded = store.load();
    let key = loaded.tickets[0].key.clone();

    // A text file: copied with one event of its size and hash; no question.
    let (name, bytes) = attachments::read_in_workspace(&ws, "logs/crash.txt").unwrap();
    assert_eq!(name, "crash.txt");
    let p = store
        .plan_attach(&loaded, &key, &name, bytes, &agent, NOW + 1)
        .unwrap();
    assert!(p.approval_needed.is_empty());
    assert_eq!(p.text(), Some("panic at save\n"));
    store.apply_attach(&p, false).unwrap();

    // The same name again is refused: an attachment never changes.
    let loaded = store.load();
    let (n, b) = attachments::read_in_workspace(&ws, "logs/crash.txt").unwrap();
    let again = store.plan_attach(&loaded, &key, &n, b, &person, NOW + 2);
    assert!(again.unwrap_err().contains("never changes"));

    // A binary file of an agent needs a person; written only with the confirmation.
    let (n, b) = attachments::read_in_workspace(&ws, "shot.png").unwrap();
    let p = store
        .plan_attach(&loaded, &key, &n, b.clone(), &agent, NOW + 3)
        .unwrap();
    assert!(p.text().is_none());
    assert!(p.approval_needed[0].contains("not scanned"), "{p:?}");
    assert!(store.apply_attach(&p, false).is_err());
    store.apply_attach(&p, true).unwrap();
    // The same file from a person needs nobody.
    let p = store
        .plan_attach(&loaded, &key, "shot copy.png", b, &person, NOW + 4)
        .unwrap();
    assert!(p.approval_needed.is_empty());

    // Refused: key material, a path out of the workspace, a link, a folder, too large.
    let err = |r: Result<(String, Vec<u8>), String>| r.unwrap_err();
    let (n, b) = attachments::read_in_workspace(&ws, "id_rsa").unwrap();
    let e = store
        .plan_attach(&loaded, &key, &n, b, &person, NOW)
        .unwrap_err();
    assert!(e.contains("key material"), "{e}");
    assert!(err(attachments::read_in_workspace(&ws, "../x")).contains("inside the workspace"));
    assert!(
        err(attachments::read_in_workspace(&ws, "/etc/hosts")).contains("inside the workspace")
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(ws.join("logs"), ws.join("via")).unwrap();
        let e = err(attachments::read_in_workspace(&ws, "via/crash.txt"));
        assert!(e.contains("symbolic link"), "{e}");
    }
    assert!(err(attachments::read_in_workspace(&ws, "logs")).contains("no regular file"));
    assert!(err(attachments::read_in_workspace(&ws, "big.bin")).contains("at most"));
    assert!(attachments::check_name(".hidden").is_err());
    assert!(attachments::check_name("a/b").is_err());
    assert!(attachments::check_name("server.PEM").is_err());
    assert!(attachments::check_name(".env.local").is_err());
    assert!(attachments::check_name("Report 2026-12.pdf").is_ok());

    // Listed by name with size, hash and text, from the folder; events record both.
    let loaded = store.load();
    let t = loaded.resolve(&key).unwrap();
    let (list, problems) = store.attachments(t);
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<_> = list.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["crash.txt", "shot.png"]);
    assert_eq!(list[0].bytes, 14);
    assert!(list[0].text && !list[1].text && list[0].recorded && list[1].recorded);
    assert_eq!(list[0].sha256.len(), 64);
    let events: Vec<_> = t
        .events
        .iter()
        .filter(|e| e.field == "attachment")
        .collect();
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].approved_by.as_deref(), Some("person:window"));
    assert_eq!(events[0].new["sha256"], serde_json::json!(list[0].sha256));
    assert!(t.state_verified);

    // A file put there by hand is unrecorded; a folder there is a problem.
    let folder = store.attachments_dir(t);
    std::fs::write(folder.join("by hand.txt"), "x").unwrap();
    std::fs::create_dir(folder.join("sub")).unwrap();
    let (list, problems) = store.attachments(t);
    assert!(list.iter().any(|a| a.name == "by hand.txt" && !a.recorded));
    assert_eq!(problems.len(), 1, "{problems:?}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(folder.join("crash.txt"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "private store files are the user's only");
    }
}
