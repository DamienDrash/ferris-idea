//! The list of paired devices changed by several processes at once (`SPEC-0321` v13 behaviour 19,
//! AK-34 to AK-36). The other processes are this test program itself, started again for one test
//! with [`ROLE`] set; every one works on a folder of the test, never on the person's.
#![cfg(unix)]

use std::path::Path;
use std::process::{Child, Command};

use ferris_idea_pairing::{Side, Store, fingerprint};

/// What a started copy of this program does; unset in a normal run.
const ROLE: &str = "FERRIS_TEST_STORE_ROLE";
/// The folder it works on.
const DIR: &str = "FERRIS_TEST_STORE_DIR";

fn store(dir: &Path) -> Store {
    Store::open_file(Side::Serve, dir).unwrap()
}

fn key(n: u8) -> [u8; 32] {
    [n; 32]
}

/// Starts this program again to do `role` on `dir`.
fn start(role: &str, dir: &Path) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "store_processes::another_process", "--nocapture"])
        .env(ROLE, role)
        .env(DIR, dir)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

/// Waits until the started process says it is at work.
fn at_work(dir: &Path, role: &str) {
    let mark = dir.with_file_name(format!("{role}.ready"));
    let start = std::time::Instant::now();
    while !mark.exists() {
        assert!(start.elapsed().as_secs() < 30, "{role} did not start");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// The part of the other processes; nothing in a normal run.
#[test]
fn another_process() {
    let (Ok(role), Some(dir)) = (std::env::var(ROLE), std::env::var_os(DIR)) else {
        return;
    };
    let dir = Path::new(&dir);
    let store = store(dir);
    let ready = || std::fs::write(dir.with_file_name(format!("{role}.ready")), "").unwrap();
    let stop = dir.with_file_name("stop");
    match role.as_str() {
        // Another window gives and takes `edit` on every device, again and again.
        "busy" => {
            ready();
            while !stop.exists() {
                for n in 0..DEVICES {
                    toggle_edit(&store, &fingerprint(&key(n)));
                }
            }
        }
        // Another process hangs while it changes the list.
        "hung" => {
            let _held = ferris_idea_core::file_lock::beside(&store.list_path()).unwrap();
            ready();
            std::thread::sleep(std::time::Duration::from_secs(600));
        }
        // Another process starts for the first time.
        "first" => {
            let id = store.identity().unwrap();
            let name = format!("id-{}", std::process::id());
            std::fs::write(dir.with_file_name(name), fingerprint(&id.public)).unwrap();
        }
        other => panic!("no role {other}"),
    }
}

fn root() -> (tempfile::TempDir, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    std::fs::set_permissions(t.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let dir = t.path().join("remote");
    (t, dir)
}

/// Ends the started process with the test, also when it fails.
struct Ended(Child);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn toggle_edit(store: &Store, fp: &str) {
    store
        .change_rights(fp, |now| {
            let mut rights = now.to_vec();
            rights.retain(|r| r != "edit");
            if rights.len() == now.len() {
                rights.push("edit".into());
            }
            Ok(rights)
        })
        .unwrap();
}

/// The devices of the busy test.
const DEVICES: u8 = 30;

/// SPEC-0321/AK-34: while another process changes the same devices, no revocation, no right and
/// no workspace taken away comes back.
#[test]
fn ak34_nothing_withdrawn_comes_back_from_another_process() {
    let (t, dir) = root();
    let mine = store(&dir);
    let wide = ["view".to_owned(), "edit".to_owned(), "run".to_owned()];
    for n in 0..DEVICES {
        mine.add_device(&key(n), "phone", &wide).unwrap();
        mine.grant_workspace(&fingerprint(&key(n)), "/w", &wide)
            .unwrap();
    }
    let mut other = Ended(start("busy", &dir));
    at_work(&dir, "busy");
    for n in 0..DEVICES {
        let fp = fingerprint(&key(n));
        match n % 3 {
            0 => assert!(mine.revoke(&fp).unwrap()),
            1 => {
                let without_run =
                    |now: &[String]| Ok(now.iter().filter(|r| *r != "run").cloned().collect());
                assert!(mine.change_rights(&fp, without_run).unwrap().is_some());
            }
            _ => assert!(mine.revoke_workspace(&fp, "/w").unwrap()),
        }
    }
    std::fs::write(t.path().join("stop"), "").unwrap();
    assert!(other.0.wait().unwrap().success());

    // The file itself, not only the record beside it.
    let text = std::fs::read_to_string(mine.list_path()).unwrap();
    let list: toml::Value = toml::from_str(&text).unwrap();
    let listed = |fp: &str| {
        list["devices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["fingerprint"].as_str() == Some(fp))
    };
    let mut back = Vec::new();
    for n in 0..DEVICES {
        let found = mine.device_for(&key(n)).unwrap();
        let ok = match n % 3 {
            0 => found.is_none() && !listed(&fingerprint(&key(n))),
            1 => found.is_some_and(|d| !d.rights.contains(&"run".to_owned())),
            _ => found.is_some_and(|d| d.workspaces == Some(Vec::new())),
        };
        if !ok {
            back.push(n);
        }
    }
    assert!(back.is_empty(), "came back of {DEVICES}: {back:?}");
}

/// SPEC-0321/AK-35: a process that hangs with the lock keeps no revoked device and no remote
/// access; every other change is refused and changes nothing.
#[test]
fn ak35_a_hung_process_keeps_no_revoked_device() {
    let (_t, dir) = root();
    let mine = store(&dir);
    let view = ["view".to_owned()];
    mine.add_device(&key(1), "gone", &view).unwrap();
    mine.add_device(&key(2), "stays", &view).unwrap();
    let (gone, stays) = (fingerprint(&key(1)), fingerprint(&key(2)));
    let hung = Ended(start("hung", &dir));
    at_work(&dir, "hung");
    let before = std::fs::read(mine.list_path()).unwrap();

    // It holds before the call returns, which waits for the lock.
    std::thread::scope(|s| {
        let call = s.spawn(|| store(&dir).revoke(&gone).unwrap());
        let asked = std::time::Instant::now();
        while mine.device_for(&key(1)).unwrap().is_some() {
            assert!(asked.elapsed().as_secs() < 1, "still paired");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(call.join().unwrap());
    });
    assert!(mine.revoked().unwrap().contains(&gone));
    assert!(
        mine.devices()
            .unwrap()
            .iter()
            .all(|d| d.fingerprint != gone)
    );
    mine.add_device(&key(1), "gone", &view).unwrap_err();

    let refused = mine
        .set_rights(&stays, &["view".into(), "edit".into()])
        .unwrap_err();
    assert!(refused.0.contains("nothing was changed"), "{refused}");
    mine.add_device(&key(3), "new", &view).unwrap_err();
    assert_eq!(mine.device_for(&key(3)).unwrap(), None);
    assert_eq!(mine.device_for(&key(2)).unwrap().unwrap().rights, view);
    mine.set_access_off(true).unwrap();
    assert!(mine.access_off().unwrap());
    assert_eq!(std::fs::read(mine.list_path()).unwrap(), before);

    // Once it is gone, the next change writes the revocation and the switch into the list.
    drop(hung);
    mine.set_rights(&stays, &["view".into(), "edit".into()])
        .unwrap();
    let text = std::fs::read_to_string(mine.list_path()).unwrap();
    assert!(text.contains("access_off = true"), "{text}");
    assert!(text.contains(&format!("revoked = [\"{gone}\"]")), "{text}");
    mine.set_access_off(false).unwrap();
    assert!(!mine.access_off().unwrap());
}

/// SPEC-0321/AK-36: an old list written back whole, as a version without the lock does, brings
/// no revoked device back; a record that cannot be read gives no access.
#[test]
fn ak36_an_old_list_written_back_brings_no_revoked_device_back() {
    let (_t, dir) = root();
    let mine = store(&dir);
    mine.add_device(&key(1), "phone", &["view".into()]).unwrap();
    mine.add_device(&key(2), "tablet", &["view".into()])
        .unwrap();
    let old = std::fs::read(mine.list_path()).unwrap();
    let fp = fingerprint(&key(1));
    mine.revoke(&fp).unwrap();
    std::fs::write(mine.list_path(), &old).unwrap();
    assert_eq!(mine.device_for(&key(1)).unwrap(), None);
    assert!(mine.is_revoked(&fp).unwrap());
    mine.add_device(&key(1), "phone", &["view".into()])
        .unwrap_err();
    // The next change removes it from the file as well.
    mine.set_rights(&fingerprint(&key(2)), &["view".into(), "edit".into()])
        .unwrap();
    let text = std::fs::read_to_string(mine.list_path()).unwrap();
    assert!(!text.contains("phone"), "{text}");

    let record = mine.list_path().with_extension("revoked");
    std::fs::remove_file(&record).unwrap();
    std::fs::create_dir(&record).unwrap();
    mine.device_for(&key(2)).unwrap_err();
    mine.devices().unwrap_err();
}

/// SPEC-0321/AK-34: processes that start for the first time at once agree on one key.
#[test]
fn ak34_first_starts_at_once_make_one_key() {
    let (t, dir) = root();
    store(&dir);
    let mut all: Vec<Ended> = (0..6).map(|_| Ended(start("first", &dir))).collect();
    for p in &mut all {
        assert!(p.0.wait().unwrap().success());
    }
    let mine = fingerprint(&store(&dir).identity().unwrap().public);
    let mut seen = 0;
    for entry in std::fs::read_dir(t.path()).unwrap() {
        let path = entry.unwrap().path();
        if path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("id-")
        {
            seen += 1;
            assert_eq!(std::fs::read_to_string(path).unwrap(), mine);
        }
    }
    assert_eq!(seen, 6);
}
