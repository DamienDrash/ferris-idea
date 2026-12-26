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
            let mut rounds = 0;
            while !stop.exists() {
                rounds += 1;
                for n in 0..DEVICES {
                    toggle_edit(&store, &fingerprint(&key(n)));
                }
            }
            std::fs::write(dir.with_file_name("rounds"), format!("{rounds}")).unwrap();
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
        .change_rights(fp, "busy", |now| {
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
            0 => assert!(mine.revoke(&fp, "test").unwrap()),
            1 => {
                let without_run =
                    |now: &[String]| Ok(now.iter().filter(|r| *r != "run").cloned().collect());
                assert!(
                    mine.change_rights(&fp, "test", without_run)
                        .unwrap()
                        .is_some()
                );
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
        let call = s.spawn(|| store(&dir).revoke(&gone, "test").unwrap());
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
        .set_rights(&stays, &["view".into(), "edit".into()], "test")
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
    mine.set_rights(&stays, &["view".into(), "edit".into()], "test")
        .unwrap();
    let text = std::fs::read_to_string(mine.list_path()).unwrap();
    assert!(text.contains("access_off = true"), "{text}");
    assert!(text.contains(&format!("revoked = [\"{gone}\"]")), "{text}");
    mine.set_access_off(false).unwrap();
    assert!(!mine.access_off().unwrap());
}

/// The lines about the rights of `fp`: the method, who, the rights before and after.
fn rights_lines(state: &Path, fp: &str) -> Vec<(String, String, Vec<String>, Vec<String>)> {
    ferris_idea_pairing::audit::read_log(state, Some(fp), 2000)
        .into_iter()
        .map(|l| {
            assert!(l["time"].as_u64().is_some_and(|t| t > 0), "{l}");
            let of = |key: &str| l[key].as_str().unwrap().to_owned();
            let list = |key: &str| serde_json::from_value(l[key].clone()).unwrap();
            (of("method"), of("peer"), list("before"), list("after"))
        })
        .collect()
}

/// SPEC-0321/AK-39: two processes change the rights of one device at once: each change has one
/// line, which starts from the rights the last one left; the same rights again have none.
#[test]
fn ak39_every_change_of_rights_of_two_processes_has_one_line() {
    let (t, dir) = root();
    let mine = store(&dir);
    let mut held = vec!["view".to_owned(), "edit".to_owned()];
    for n in 0..DEVICES {
        mine.add_device(&key(n), "phone", &held).unwrap();
    }
    let fp = fingerprint(&key(0));
    mine.set_rights(&fp, &["edit".into(), "view".into()], "test")
        .unwrap();
    assert!(rights_lines(t.path(), &fp).is_empty());
    mine.set_rights(&fp, &held, "test").unwrap();
    let mut other = Ended(start("busy", &dir));
    at_work(&dir, "busy");
    for n in 0..40 {
        let toggle_run = |now: &[String]| {
            let mut rights = now.to_vec();
            rights.retain(|r| r != "run");
            if n % 2 == 0 {
                rights.push("run".into());
            }
            Ok(rights)
        };
        mine.change_rights(&fp, "test", toggle_run).unwrap();
    }
    std::fs::write(t.path().join("stop"), "").unwrap();
    assert!(other.0.wait().unwrap().success());
    let rounds = std::fs::read_to_string(t.path().join("rounds")).unwrap();

    let lines = rights_lines(t.path(), &fp);
    let by = |who: &str| lines.iter().filter(|l| l.1 == who).count();
    assert_eq!((by("test"), by("busy").to_string()), (40, rounds));
    for (method, _, before, after) in lines {
        assert_eq!((method.as_str(), &before), ("device.rights", &held));
        held = after;
    }
    assert_eq!(mine.device_for(&key(0)).unwrap().unwrap().rights, held);
}

/// SPEC-0321/AK-39: without its line a right is taken away but never given, whether the log
/// refuses the line or hangs; a line that comes too late is corrected.
#[test]
fn ak39_without_the_log_rights_are_only_taken() {
    use std::io::BufRead;
    let (t, dir) = root();
    let mine = store(&dir);
    let names = |list: &[&str]| -> Vec<String> { list.iter().map(|r| (*r).to_owned()).collect() };
    mine.add_device(&key(1), "phone", &names(&["view", "edit", "run", "ports"]))
        .unwrap();
    let fp = fingerprint(&key(1));
    let set = |list: &[&str]| mine.set_rights(&fp, &names(list), "test");
    let rights = || mine.device_for(&key(1)).unwrap().unwrap().rights;
    let log = dir.join("audit.jsonl");

    // The log cannot be written.
    std::fs::create_dir(&log).unwrap();
    let said = set(&["view", "edit", "run"]).unwrap_err().0;
    assert!(said.contains("the log does not say so"), "{said}");
    assert_eq!(rights(), names(&["view", "edit", "run"]));
    let said = set(&["view", "edit", "run", "push"]).unwrap_err().0;
    assert!(said.contains("was given no right"), "{said}");
    assert_eq!(rights(), names(&["view", "edit", "run"]));
    let said = set(&["view", "edit", "push"]).unwrap_err().0;
    assert!(said.contains("was given none"), "{said}");
    assert_eq!(rights(), names(&["view", "edit"]));
    std::fs::remove_dir(&log).unwrap();

    // The log hangs: nobody reads the pipe.
    let made = Command::new("mkfifo").arg(&log).status().unwrap();
    assert!(made.success());
    set(&["view", "edit", "push"]).unwrap_err();
    assert_eq!(rights(), names(&["view", "edit"]));
    std::thread::scope(|s| {
        let asked = std::time::Instant::now();
        let call = s.spawn(|| set(&["view", "run"]).unwrap_err());
        while rights() != names(&["view"]) {
            assert!(asked.elapsed().as_secs() < 1, "still has {:?}", rights());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        call.join().unwrap();
    });
    // It answers again: both lines come late, and each is followed by what holds.
    let mut options = std::fs::OpenOptions::new();
    let pipe = options.read(true).write(true).open(&log).unwrap();
    let mut told: Vec<(String, String)> = std::io::BufReader::new(pipe)
        .lines()
        .take(4)
        .map(|l| {
            let l: serde_json::Value = serde_json::from_str(&l.unwrap()).unwrap();
            (l["method"].to_string(), l["after"].to_string())
        })
        .collect();
    told.sort();
    let expected = [
        ("device.rights", r#"["view","edit","push"]"#),
        ("device.rights", r#"["view","run"]"#),
        ("device.rights_failed", r#"["view","edit"]"#),
        ("device.rights_failed", r#"["view"]"#),
    ];
    let mut expected = expected.map(|(m, a)| (format!("\"{m}\""), a.to_owned()));
    expected.sort();
    assert_eq!(told, expected);
    std::fs::remove_file(&log).unwrap();

    // The line is written and the list cannot be saved: the log says that too.
    use std::os::unix::fs::PermissionsExt;
    let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
    set(&["view", "edit"]).unwrap();
    mode(0o500);
    let failed = set(&["view"]);
    mode(0o700);
    failed.unwrap_err();
    assert_eq!(rights(), names(&["view", "edit"]));
    let lines = rights_lines(t.path(), &fp);
    let methods: Vec<&str> = lines.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(
        methods,
        ["device.rights", "device.rights", "device.rights_failed"]
    );
    assert_eq!(lines[2].3, names(&["view", "edit"]));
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
    mine.revoke(&fp, "test").unwrap();
    std::fs::write(mine.list_path(), &old).unwrap();
    assert_eq!(mine.device_for(&key(1)).unwrap(), None);
    assert!(mine.is_revoked(&fp).unwrap());
    mine.add_device(&key(1), "phone", &["view".into()])
        .unwrap_err();
    // The next change removes it from the file as well.
    mine.set_rights(
        &fingerprint(&key(2)),
        &["view".into(), "edit".into()],
        "test",
    )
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
