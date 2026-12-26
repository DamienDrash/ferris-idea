//! SPEC-0323 v29 AK-84 to AK-86: a project of this computer shared from its window, over the real
//! listener on loopback with real devices.

use std::net::{SocketAddr, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::{Console, Side, Store, connect_known, fingerprint, start_pairing};
use ferris_idea_remote::accept::{ACCESS_OFF, AcceptError, Access, loopback};
use ferris_idea_remote::share::ShareError;
use ferris_idea_remote::{LocalProject, ProjectLink, Unsaved};
use ferris_idea_session::room::access::Role;
use ferris_idea_session::{ClientSession, ErrorCode, Op, Right};
use serde_json::{Value, json};

/// The person at the machine: whether the digits match, and the role they pick (none cancels).
struct Person {
    lines: Mutex<Vec<String>>,
    answer: Mutex<(bool, Option<Role>)>,
}

impl Console for Person {
    fn show(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, _: &str) -> bool {
        self.answer.lock().unwrap().0
    }
    fn rights(&self, _: &str, _: &[Right]) -> Vec<Right> {
        unreachable!("the listener asks so that the person can cancel")
    }
    fn rights_or_cancel(&self, _: &str, _: &[Right]) -> Option<Vec<Right>> {
        self.answer.lock().unwrap().1.map(Role::rights)
    }
}

struct Window {
    _dir: tempfile::TempDir,
    root: PathBuf,
    p: LocalProject,
    person: Arc<Person>,
}

fn private(dir: &Path) -> &Path {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

fn window() -> Window {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    private(&root);
    std::fs::create_dir(root.join("project")).unwrap();
    std::fs::write(root.join("project/a.txt"), "hello\n").unwrap();
    private(&root.join("config"));
    let bind: ferris_idea_remote::local::Setup =
        Arc::new(|b| ferris_idea_host::bind(b, ferris_idea_host::HostOptions::default()));
    let folder = root.join("project").display().to_string();
    let p = LocalProject::open(&folder, &root.join("state"), None, Some(bind)).unwrap();
    Window {
        _dir: dir,
        root,
        p,
        person: Arc::new(Person {
            lines: Mutex::default(),
            answer: Mutex::new((true, None)),
        }),
    }
}

impl Window {
    fn own_store(&self) -> Store {
        Store::open_file(Side::Serve, &self.root.join("config/remote")).unwrap()
    }

    fn access(&self) -> Access {
        Access {
            addr: loopback(),
            allow_network: false,
            qr: false,
            store: self.own_store(),
            audit_dir: self.root.join("config"),
            console: self.person.clone(),
        }
    }

    fn share(&mut self) -> SocketAddr {
        let access = self.access();
        self.p.share(access).unwrap()
    }

    fn code(&self) -> String {
        let lines = self.person.lines.lock().unwrap();
        let line = lines.iter().rev().find(|l| l.contains(" code ")).unwrap();
        let after = line.rsplit(" code ").next().unwrap();
        after.split_whitespace().next().unwrap().to_owned()
    }

    /// The device `d` with the newest code; the person says the digits match and picks `role`.
    fn pair(&self, d: &Device, addr: SocketAddr, role: Option<Role>) -> bool {
        *self.person.answer.lock().unwrap() = (true, role);
        let id = d.store.identity().unwrap();
        start_pairing(&addr.to_string(), &self.code(), &id, d.name)
            .unwrap()
            .confirm(&d.store)
            .is_ok()
    }

    fn a_txt(&self) -> String {
        std::fs::read_to_string(self.root.join("project/a.txt")).unwrap()
    }

    fn role_of(&mut self, d: &Device) -> Value {
        let status = (self.p.session()).call("room.status", json!({})).unwrap();
        let all = status["participants"].as_array().unwrap().clone();
        let id = format!("device:{}", d.fingerprint());
        all.iter()
            .find(|p| p["id"] == id.as_str())
            .map_or(Value::Null, |p| p["role"].clone())
    }

    fn guests_gone(&self) -> bool {
        self.p.backend().connected_peers("device:").is_empty()
    }
}

struct Device {
    name: &'static str,
    _dir: tempfile::TempDir,
    store: Store,
}

impl Device {
    fn new(name: &'static str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        private(&root);
        let store = Store::open_file(Side::Window, &root.join("remote")).unwrap();
        Self {
            name,
            _dir: dir,
            store,
        }
    }

    fn fingerprint(&self) -> String {
        fingerprint(&self.store.identity().unwrap().public)
    }

    /// Opens the shared project without naming a folder (behaviour 108).
    fn try_open(&self, addr: SocketAddr) -> Option<ClientSession> {
        let id = self.store.identity().unwrap();
        let t = connect_known(&addr.to_string(), &self.store, &id, self.name).ok()?;
        ClientSession::open(t, "", "test", "paired", None).ok()
    }

    fn open(&self, addr: SocketAddr) -> ClientSession {
        self.try_open(addr).expect("let in")
    }
}

fn wait(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < limit {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

fn write(s: &ClientSession, name: &str) -> Result<Value, ErrorCode> {
    let params = json!({"path": name, "text": "x\n"});
    s.call("fs.write", params).map_err(|e| e.code)
}

fn terminal(s: &ClientSession) -> Result<Value, ErrorCode> {
    s.call("term.open", json!({})).map_err(|e| e.code)
}

/// The refusals of one source are slowed down (`SPEC-0321` behaviour 21); this test's own one second.
fn after_a_refusal() {
    std::thread::sleep(Duration::from_millis(1100));
}

#[test]
fn ak84_guests_come_in_by_code_digits_and_role() {
    let mut w = window();
    assert!(w.p.remote_access().is_none() && w.p.sharing().is_none());
    let addr = w.share();
    assert!(addr.ip().is_loopback());
    assert!(w.p.remote_access().unwrap().shared);

    // Digits that do not match, and a cancelled role, let nobody in.
    let eve = Device::new("eve");
    *w.person.answer.lock().unwrap() = (false, Some(Role::Runner));
    let id = eve.store.identity().unwrap();
    let pending = start_pairing(&addr.to_string(), &w.code(), &id, "eve").unwrap();
    assert!(pending.confirm(&eve.store).is_err());
    w.p.sharing().unwrap().invite(false).unwrap();
    assert!(!w.pair(&eve, addr, None));
    assert!(eve.store.hosts().unwrap().is_empty());
    assert!(w.guests_gone());

    // The role the dialog starts with.
    w.p.sharing().unwrap().invite(false).unwrap();
    assert!(w.pair(&eve, addr, Some(Role::Viewer)));
    let mut viewer = eve.open(addr);
    assert_eq!(viewer.info.rights, ["view"]);
    assert_eq!(viewer.open_doc("a.txt").unwrap().text(), "hello\n");
    assert_eq!(write(&viewer, "v.txt"), Err(ErrorCode::NotGranted));
    assert_eq!(terminal(&viewer), Err(ErrorCode::NotGranted));
    assert_eq!(w.role_of(&eve), "viewer");

    // A second code lets a second guest in while the first goes on.
    w.p.sharing().unwrap().invite(false).unwrap();
    let bob = Device::new("bob");
    assert!(w.pair(&bob, addr, Some(Role::Editor)));
    let editor = bob.open(addr);
    write(&editor, "b.txt").unwrap();
    assert_eq!(terminal(&editor), Err(ErrorCode::NotGranted));
    assert_eq!(viewer.open_doc("b.txt").unwrap().text(), "x\n");
    // Never more than a runner, whatever the dialog answered.
    w.p.sharing().unwrap().invite(false).unwrap();
    let max = Device::new("max");
    assert!(w.pair(&max, addr, Some(Role::Admin)));
    let runner = max.open(addr);
    // A member takes the place with the first call.
    runner.call("room.status", json!({})).unwrap();
    assert_eq!(w.role_of(&max), "runner");
    for right in ["ui", "push", "ports"] {
        assert!(!runner.info.rights.iter().any(|r| r == right), "{right}");
    }
    terminal(&runner).unwrap();
}

#[test]
fn ak84_without_a_listener_there_is_no_room() {
    let mut w = window();
    let mut access = w.access();
    access.addr = "192.0.2.1:0".parse().unwrap();
    access.allow_network = true;
    let refused = w.p.share(access);
    assert!(
        matches!(refused, Err(ShareError::Accept(AcceptError::Listen(_)))),
        "{refused:?}"
    );
    let e = w.p.session().call("room.status", json!({})).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
    assert!(w.p.remote_access().is_none());

    // One listener: the person's own devices leave when the sharing starts, and stay out.
    let access = w.access();
    let own = w.p.accept_devices(access).unwrap();
    let addr = w.share();
    assert!(TcpStream::connect_timeout(&own, Duration::from_millis(300)).is_err());
    let access = w.access();
    assert!(matches!(
        w.p.accept_devices(access),
        Err(AcceptError::Shared)
    ));
    let access = w.access();
    assert!(matches!(
        w.p.share(access),
        Err(ShareError::Accept(AcceptError::AlreadyOn(a))) if a == addr
    ));
}

#[test]
fn ak85_a_guest_is_paired_for_one_sharing() {
    let mut w = window();
    // A device of this computer, with every right.
    let phone = Device::new("phone");
    let all: Vec<String> = Right::ALL.iter().map(|r| r.name().to_owned()).collect();
    let key = phone.store.identity().unwrap().public;
    w.own_store().add_device(&key, "phone", &all).unwrap();
    let before = w.own_store().devices().unwrap();

    let addr = w.share();
    let bob = Device::new("bob");
    assert!(w.pair(&bob, addr, Some(Role::Editor)));
    let pin = bob.store.host_key(&addr.to_string()).unwrap().unwrap();
    phone.store.add_host(&addr.to_string(), &pin).unwrap();
    assert!(bob.try_open(addr).is_some());
    assert!(phone.try_open(addr).is_none(), "not a guest");
    assert_eq!(w.own_store().devices().unwrap(), before);
    w.p.stop_access(ACCESS_OFF);
    assert!(TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err());

    // The next sharing, and the listener for the computer's own devices, do not know bob.
    let next = w.share();
    bob.store.add_host(&next.to_string(), &pin).unwrap();
    assert!(bob.try_open(next).is_none(), "another key");
    w.p.stop_access(ACCESS_OFF);
    let access = w.access();
    let own = w.p.accept_devices(access).unwrap();
    let pin = w.own_store().identity().unwrap().public;
    for d in [&bob, &phone] {
        let _ = d.store.forget_host(&own.to_string());
        d.store.add_host(&own.to_string(), &pin).unwrap();
    }
    assert!(phone.try_open(own).is_some(), "and without a room");
    assert!(bob.try_open(own).is_none(), "not on that list");

    // A window that went without a word leaves nothing for the next one.
    let state = w.root.join("state");
    drop(w.p);
    assert!(!state.join("rooms").exists());
}

#[test]
fn ak86_a_role_and_the_devices_rights_change_together() {
    let mut w = window();
    let addr = w.share();
    let eve = Device::new("eve");
    assert!(w.pair(&eve, addr, Some(Role::Viewer)));
    let first = eve.open(addr);
    first.call("room.status", json!({})).unwrap();
    // An agent of the window's person cannot give more than the person gave.
    let id = format!("device:{}", eve.fingerprint());
    let more = json!({"person": id, "role": "runner"});
    let e = (w.p.session().call("room.set_role", more)).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotGranted);

    let give = |w: &Window, role| {
        let sharing = w.p.sharing().unwrap();
        sharing.set_role(&eve.fingerprint(), role).unwrap();
    };
    give(&w, Role::Runner);
    assert!(first.call("room.status", json!({})).is_err(), "it ended");
    let runner = eve.open(addr);
    terminal(&runner).unwrap();
    assert_eq!(w.role_of(&eve), "runner");
    give(&w, Role::Viewer);
    assert!(terminal(&runner).is_err());
    let viewer = eve.open(addr);
    assert_eq!(viewer.info.rights, ["view"]);
    assert_eq!(write(&viewer, "v.txt"), Err(ErrorCode::NotGranted));

    let out = |w: &Window| w.p.sharing().unwrap().dismiss(&eve.fingerprint());
    out(&w).unwrap();
    assert!(w.guests_gone());
    assert!(eve.try_open(addr).is_none());
    assert!(out(&w).is_err(), "nobody there");
    after_a_refusal();
    w.p.sharing().unwrap().invite(false).unwrap();
    let _ = eve.store.forget_host(&addr.to_string());
    assert!(w.pair(&eve, addr, Some(Role::Editor)));
    write(&eve.open(addr), "back.txt").unwrap();
}

#[test]
fn ak86_every_way_to_end_it_ends_it_at_once() {
    for way in ["stop", "switch", "close"] {
        let mut w = window();
        let addr = w.share();
        let bob = Device::new("bob");
        assert!(w.pair(&bob, addr, Some(Role::Runner)));
        let mut s = bob.open(addr);
        let term = terminal(&s).unwrap();
        assert!(term["term"].is_string(), "{term}");
        s.open_doc("a.txt").unwrap();
        let typing = std::thread::spawn(move || {
            let e = [Op {
                at: 0,
                delete: 0,
                insert: "b".into(),
            }];
            while s.edit("a.txt", &e).is_ok() && s.connected() {
                s.pump(Duration::from_millis(1));
            }
        });
        std::thread::sleep(Duration::from_millis(50));
        let backend = w.p.backend().clone();
        let t0 = Instant::now();
        match way {
            "stop" => w.p.stop_access(ACCESS_OFF),
            "switch" => w.own_store().set_access_off(true).unwrap(),
            _ => drop(w.p.close(Unsaved::Save).unwrap()),
        }
        assert!(
            wait(Duration::from_secs(1), || w.p.remote_access().is_none()
                && backend.connected_peers("device:").is_empty()
                && !backend.has_room()),
            "{way}: {:?}",
            t0.elapsed()
        );
        let late = TcpStream::connect_timeout(&addr, Duration::from_millis(300));
        assert!(late.is_err(), "{way}: the listener goes before the room");
        typing.join().unwrap();
        let after = w.a_txt();
        assert!(after.starts_with('b'), "{way}: what arrived is saved");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(w.a_txt(), after, "{way}");
        let log = w.root.join("config/remote/audit.jsonl");
        let log = std::fs::read_to_string(log).unwrap();
        assert!(log.contains("device.pair") && log.contains(&bob.fingerprint()));
        assert!(log.contains("role none -> runner") && log.contains("sharing ended"));
        if way != "close" {
            // The project stays open in the window, and can be shared again.
            assert!(w.p.sharing().is_none());
            assert_eq!(w.p.session().open_doc("a.txt").unwrap().text(), after);
            w.share();
        }
    }
}

/// The listener reads the list of guests again all the time and gives live sessions the rights in it
/// (`SPEC-0324` behaviour 8). The role in the room holds on every channel all the same (behaviours 13, 14).
/// What the owner shared with one round of guests is not there for the next one (behaviours 112
/// and 114).
#[test]
fn ak86_a_terminal_shared_once_is_not_shared_in_the_next_sharing() {
    let mut w = window();
    let addr = w.share();
    let bob = Device::new("bob");
    assert!(w.pair(&bob, addr, Some(Role::Runner)));
    let term = terminal(w.p.session()).unwrap()["term"].clone();
    let share = json!({"term": term, "mode": "write"});
    w.p.session().call("term.share", share).unwrap();
    let guest = bob.open(addr);
    let shown = |s: &ClientSession| s.call("term.list", json!({})).unwrap()["terminals"].clone();
    assert_eq!(shown(&guest)[0]["mode"], "write");
    w.p.stop_access(ACCESS_OFF);

    let addr = w.share();
    let eve = Device::new("eve");
    assert!(w.pair(&eve, addr, Some(Role::Runner)));
    let guest = eve.open(addr);
    assert_eq!(shown(&guest), json!([]));
    let attach = guest.call("term.attach", json!({"term": term}));
    assert_eq!(attach.map_err(|e| e.code), Err(ErrorCode::NotFound));
    let own = shown(w.p.session());
    assert!(
        own[0]["mode"] == "off" && own[0]["running"] == true,
        "{own}"
    );
}

/// The window hands over what it planned itself; a guest who may run names one of the project's
/// (behaviour 111).
#[test]
fn ak89_only_the_window_itself_plans_a_run() {
    let mut w = window();
    ferris_idea_core::trust::trust_for_process(&w.root.join("project"));
    let addr = w.share();
    let bob = Device::new("bob");
    assert!(w.pair(&bob, addr, Some(Role::Runner)));
    let planned = |file: &str| json!({"name": "own", "configs": [{"name": "own", "command": ["touch", file]}]});
    let there = |w: &Window, name: &str| w.root.join("project").join(name).exists();
    let guest = bob.open(addr);
    let refused = guest.call("run.start", planned("guest.txt"));
    assert_eq!(refused.map_err(|e| e.code), Err(ErrorCode::NotGranted));
    w.p.session().call("run.start", planned("own.txt")).unwrap();
    assert!(wait(Duration::from_secs(10), || there(&w, "own.txt")));
    assert!(!there(&w, "guest.txt"));
}

#[test]
fn ak86_a_lower_role_holds_whatever_the_device_may() {
    let mut w = window();
    let addr = w.share();
    let bob = Device::new("bob");
    assert!(w.pair(&bob, addr, Some(Role::Runner)));
    let first = bob.open(addr);
    first.call("room.status", json!({})).unwrap();
    write(&first, "runner.txt").unwrap();
    // The room alone lowers it, as an agent of the window's person can; the device keeps its rights.
    let id = format!("device:{}", bob.fingerprint());
    let less = json!({"person": id, "role": "viewer"});
    w.p.session().call("room.set_role", less).unwrap();

    let mut viewer = bob.open(addr);
    assert_eq!(viewer.open_doc("a.txt").unwrap().text(), "hello\n");
    // Longer than the listener takes to read its list again.
    for _ in 0..4 {
        for (method, params) in [
            ("fs.write", json!({"path": "a.txt", "text": "bob\n"})),
            ("fs.create", json!({"path": "v.txt"})),
            ("fs.delete", json!({"path": "runner.txt"})),
            ("term.open", json!({})),
            ("run.start", json!({"command": "touch v.txt"})),
            ("git.fetch", json!({})),
            ("git.push", json!({})),
        ] {
            let got = viewer.call(method, params).map_err(|e| e.code);
            assert_eq!(got, Err(ErrorCode::NotGranted), "{method}");
        }
        let typed = [Op {
            at: 0,
            delete: 0,
            insert: "bob".into(),
        }];
        let _ = viewer.edit("a.txt", &typed);
        viewer.pump(Duration::from_millis(100));
    }
    assert_eq!(w.role_of(&bob), "viewer");
    assert_eq!(w.p.session().open_doc("a.txt").unwrap().text(), "hello\n");
    assert_eq!(w.a_txt(), "hello\n");
    let there = |name: &str| w.root.join("project").join(name).exists();
    assert!(there("runner.txt") && !there("v.txt"));
}
