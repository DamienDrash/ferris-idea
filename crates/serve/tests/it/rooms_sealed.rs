//! `SPEC-0385` AK-52 and AK-53: the rooms of real servers sealed at rest, taken over, given new
//! keys beside a running server, accepted by the owner, exported.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_session::room::folder_of;
use ferris_idea_session::{ClientSession, ErrorCode, RpcError, Transport};
use serde_json::{Value, json};

use crate::operations_cli::{selfhost, setup};
use crate::wss_serve::{certs, free_port, start};

const TEXT: &str = "marker of a deleted file\n";

struct Ssh {
    child: Child,
    session: ClientSession,
}

impl Drop for Ssh {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn ssh(project: &Path, state: &Path) -> Result<Ssh, RpcError> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .args(["serve", "--stdio", "--state-dir"])
        .arg(state)
        .arg(project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let transport = Transport {
        reader: Box::new(child.stdout.take().unwrap()),
        writer: Box::new(child.stdin.take().unwrap()),
        closer: Arc::new(|| {}),
    };
    match ClientSession::open(transport, &project.display().to_string(), "t", "h", None) {
        Ok(session) => Ok(Ssh { child, session }),
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(e)
        }
    }
}

impl Ssh {
    fn change(&self, kind: &str, path: &str) {
        let change = json!({"kind": kind, "path": path, "text": TEXT});
        let set = json!({ "changes": [change] });
        self.session.call("room.apply", set).unwrap();
    }

    fn at_rest(&self) -> Value {
        self.session.call("room.status", json!({})).unwrap()["at_rest"].clone()
    }

    fn history(&self) -> usize {
        let all = self.session.call("room.history", json!({})).unwrap();
        all["entries"].as_array().unwrap().len()
    }
}

fn command(state: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .args(["serve", "--state-dir"])
        .arg(state)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn said(o: &Output) -> String {
    let (out, err) = (&o.stdout, &o.stderr);
    format!(
        "{}{}",
        String::from_utf8_lossy(out),
        String::from_utf8_lossy(err)
    )
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(files(&e.path()));
        } else if e.file_name() != "room.lock" {
            out.insert(e.path(), std::fs::read(e.path()).unwrap());
        }
    }
    out
}

fn has(dir: &Path, text: &str) -> bool {
    files(dir)
        .values()
        .any(|b| b.windows(text.len()).any(|w| w == text.as_bytes()))
}

fn copy(from: &Path, to: &Path) {
    let done = Command::new("cp").arg("-Rp").args([from, to]).status();
    assert!(done.unwrap().success());
}

/// Waits until a room's files stop changing: the pump writes them just after the answer.
fn settled(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let t0 = Instant::now();
    let mut last = files(dir);
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let now = files(dir);
        if now == last {
            return now;
        }
        assert!(t0.elapsed() < Duration::from_secs(20), "never at rest");
        last = now;
    }
}

/// The sealed audit log. Unlike `crate::sealed_audit` it allows the plain one beside: the sessions
/// over SSH before the first listener wrote that.
fn audit(state: &Path) -> String {
    let identity = ferris_idea_serve::identity::open(state, false).unwrap();
    let query = ferris_idea_identity::service::Query {
        limit: Some(500),
        ..Default::default()
    };
    let records = identity.query(&query).unwrap();
    serde_json::to_string(&records.iter().collect::<Vec<_>>()).unwrap()
}

struct Place {
    _dir: tempfile::TempDir,
    root: PathBuf,
    project: PathBuf,
    state: PathBuf,
    room: PathBuf,
}

/// A project whose plain room was made over SSH, with three changes, one a deleted file.
fn place() -> Place {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (project, state) = (root.join("project"), root.join("state"));
    std::fs::create_dir_all(&project).unwrap();
    let room = state.join("rooms").join(folder_of(&project));
    let s = ssh(&project, &state).unwrap();
    s.session
        .call("room.create", json!({"name": "demo"}))
        .unwrap();
    s.change("create", "kept.txt");
    s.change("create", "gone.txt");
    s.change("delete", "gone.txt");
    assert_eq!(s.at_rest(), "plain", "no server with keys was ever here");
    settled(&room);
    assert!(has(&room, "gone.txt") && has(&room, TEXT));
    assert!(!state.join("identity").exists(), "no key store was asked");
    Place {
        _dir: dir,
        root,
        project,
        state,
        room,
    }
}

/// AK-52: a listener seals what is there before it listens; an SSH session beside it works on the
/// same sealed room, over a `--rekey` too; without the key nobody gets in.
#[test]
fn a_listener_seals_the_rooms_and_a_rekey_runs_beside_it() {
    let p = place();
    let c = certs(&p.root);
    let server = start(&p.project, &p.state, &c, &[]);
    assert!(!has(&p.room, "gone.txt") && !has(&p.room, TEXT) && !has(&p.room, "demo"));
    assert!(!p.room.join("blobs").exists());

    let s = ssh(&p.project, &p.state).unwrap();
    assert_eq!((s.at_rest(), s.history()), (json!("sealed"), 3));
    s.session.call("room.undo", json!({})).unwrap();
    let back = std::fs::read_to_string(p.project.join("gone.txt")).unwrap();
    assert_eq!(back, TEXT);
    let before = settled(&p.room);
    let backup = p.root.join("backup");
    copy(&p.state, &backup);

    let done = command(&p.state, &["--rekey"]);
    assert!(done.status.success(), "{}", said(&done));
    assert!(said(&done).contains("key version 2"), "{}", said(&done));
    assert!(!p.state.join("identity-keys/kek-1").exists());
    let after = files(&p.room);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>()
    );
    assert!(after.iter().all(|(path, bytes)| before[path] != *bytes));
    s.change("create", "later.txt");
    settled(&p.room);
    let again = ssh(&p.project, &p.state).unwrap();
    assert_eq!(again.history(), 5, "nothing written meanwhile is lost");
    drop((s, again));
    drop(server);
    let log = audit(&p.state);
    for action in ["room.seal", "keys.rekey"] {
        assert!(log.contains(action), "{action} is not recorded");
    }

    // The backup opens with the keys it was made with; without them nobody gets in.
    assert_eq!(ssh(&p.project, &backup).unwrap().history(), 4);
    std::fs::remove_dir_all(backup.join("identity-keys")).unwrap();
    let room = backup.join("rooms");
    let untouched = files(&room);
    let e = ssh(&p.project, &backup)
        .err()
        .expect("opened without its key");
    assert_eq!(e.code, ErrorCode::Unavailable, "{e}");
    assert_eq!(files(&room), untouched);
}

/// AK-52: an older plain copy is refused until the owner accepts it; nothing is done without the
/// record, and no state folder is made for a typing error.
#[test]
fn an_older_plain_room_waits_for_the_owner() {
    let p = place();
    let plain = p.root.join("plain");
    copy(&p.room, &plain);
    let c = certs(&p.root);
    drop(start(&p.project, &p.state, &c, &[]));
    std::fs::remove_dir_all(&p.room).unwrap();
    copy(&plain, &p.room);
    // The other projects of a server are served although this room is refused.
    let server = start(&p.project, &p.state, &c, &[]);
    let e = ssh(&p.project, &p.state)
        .err()
        .expect("a plain copy opened");
    assert_eq!(e.code, ErrorCode::Unavailable, "{e}");
    let project = p.project.to_str().unwrap();
    let old = files(&p.room);
    let asked = command(&p.state, &["--accept-room", project]);
    assert_eq!(asked.status.code(), Some(1), "{}", said(&asked));
    assert!(said(&asked).contains("--yes"), "{}", said(&asked));
    assert_eq!(files(&p.room), old);
    let done = command(&p.state, &["--accept-room", project, "--yes"]);
    assert!(done.status.success(), "{}", said(&done));
    assert_eq!(ssh(&p.project, &p.state).unwrap().history(), 3);
    assert!(!has(&p.room, "gone.txt"));
    drop(server);
    assert!(audit(&p.state).contains("room.accept"));

    let missing = p.root.join("typo");
    assert!(!command(&missing, &["--rekey"]).status.success());
    assert!(!missing.exists());
    // What lies where the log belongs and is none moves aside whole, and the record is written to
    // the log that starts instead (behaviour 38).
    let damaged = p.root.join("damaged-audit");
    std::fs::create_dir_all(damaged.join("identity")).unwrap();
    std::fs::write(damaged.join("identity/audit"), "in the way").unwrap();
    let o = command(&damaged, &["--rekey"]);
    assert!(o.status.success(), "{}", said(&o));
    let log = audit(&damaged);
    assert!(
        log.contains("audit.broken") && log.contains("keys.rekey"),
        "{log}"
    );
    let kept = files(&damaged.join("identity"));
    let aside = |f: &Path| f.display().to_string().contains("/audit-broken-");
    assert!(kept.iter().any(|(f, b)| aside(f) && b == b"in the way"));

    // A log that cannot be written, here for a link, which is never followed: nothing is done.
    let fresh = p.root.join("no-audit");
    let elsewhere = p.root.join("elsewhere");
    std::fs::create_dir_all(fresh.join("identity")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, fresh.join("identity/audit")).unwrap();
    let o = command(&fresh, &["--rekey"]);
    assert!(!o.status.success());
    assert!(said(&o).contains("nothing was changed"), "{}", said(&o));
    let keys = fresh.join("identity-keys");
    assert!(keys.join("kek-1").exists() && !keys.join("kek-2").exists());
    assert!(!elsewhere.exists());
}

/// AK-52: `kill -9` in the middle of the start that takes over a large plain room, four times.
#[test]
fn a_start_killed_while_it_takes_over_is_finished_by_the_next() {
    let p = place();
    let line = std::fs::read_to_string(p.room.join("journal.jsonl")).unwrap();
    std::fs::write(p.room.join("journal.jsonl"), line.repeat(20_000)).unwrap();
    for i in 0..300 {
        let name = format!("{i:064x}");
        std::fs::write(p.room.join("blobs").join(name), format!("{i} {TEXT}")).unwrap();
    }
    let whole = files(&p.room);
    let c = certs(&p.root);
    for wait in [1, 60, 120, 180] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
            .args(["serve", "--wss", "--state-dir"])
            .arg(&p.state)
            .args(["--listen", &format!("127.0.0.1:{}", free_port())])
            .arg("--wss-cert")
            .arg(&c.cert)
            .arg("--wss-key")
            .arg(&c.key)
            .arg("--wss-secret-file")
            .arg(p.root.join(format!("secret-{wait}")))
            .arg(&p.project)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        // Killed once so many deleted files are sealed: always between the first and the last step.
        let count = |d: &str| std::fs::read_dir(p.room.join(d)).map_or(0, Iterator::count);
        let t0 = Instant::now();
        while count("kept") < wait {
            assert!(t0.elapsed() < Duration::from_secs(60), "no take-over");
            assert!(child.try_wait().unwrap().is_none(), "the server ended");
            std::thread::sleep(Duration::from_millis(1));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(count("blobs") > 0, "the kill came after the take-over");
    }
    drop(start(&p.project, &p.state, &c, &[]));
    assert!(!has(&p.room, "marker") && !p.room.join("blobs").exists());
    let identity = ferris_idea_serve::identity::open(&p.state, false).unwrap();
    let room = identity.rooms().open(&p.room).unwrap();
    for name in ["journal.jsonl", "room.json"] {
        assert_eq!(*room.plain_file(name).unwrap(), whole[&p.room.join(name)]);
    }
    for i in 0..300 {
        let kept = room.kept(&format!("{i:064x}")).unwrap().unwrap();
        assert_eq!(&kept[..], format!("{i} {TEXT}").as_bytes());
    }
}

/// AK-53: the archive of a self-hosted server holds its sealed room in the clear, and the next
/// server takes it over from there.
#[test]
fn a_sealed_room_survives_export_and_import() {
    use ferris_idea_operations::export::import;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    let (data, file) = setup(&root, &c, free_port(), "");
    let project = data.join("projects/demo");
    let name = folder_of(&project);
    let room = data.join("audit/rooms").join(&name);
    {
        let s = ssh(&project, &data.join("audit")).unwrap();
        s.session
            .call("room.create", json!({"name": "demo"}))
            .unwrap();
        s.change("create", "gone.txt");
        s.change("delete", "gone.txt");
        settled(&room);
    }
    let plain = files(&room);
    drop(selfhost(&file, &[]));
    assert!(!has(&room, TEXT) && !has(&room, "gone.txt"));

    let out = root.join("acme.tar");
    let o = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .arg("export")
        .arg("--config")
        .arg(&file)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", said(&o));
    let new = root.join("new");
    std::fs::create_dir_all(&new).unwrap();
    import(&out, &new).unwrap();
    let there = new.join("audit/rooms").join(&name);
    for (path, bytes) in &plain {
        let rel = path.strip_prefix(&room).unwrap();
        assert_eq!(std::fs::read(there.join(rel)).unwrap(), *bytes, "{rel:?}");
    }
    // The new server has keys of its own.
    let identity = ferris_idea_serve::identity::open(&new, false).unwrap();
    let (taken, failed) = identity.rooms().seal_all().unwrap();
    assert!(taken == 1 && failed.is_empty(), "{taken} {failed:?}");
    assert!(!has(&there, TEXT));
}
