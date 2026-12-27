//! SPEC-0376: the window accepts paired devices for its local project, and a device works with
//! the window's unsaved buffers.

use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::{
    Console, Identity, Side, Store, connect_known, fingerprint, start_pairing,
};
use ferris_idea_remote::accept::{ACCESS_OFF, AcceptError, Access, WINDOW_CLOSED, loopback};
use ferris_idea_remote::{LocalProject, ProjectLink, Unsaved};
use ferris_idea_session::{ClientSession, Op, Right};

/// Answers as the person in the dialog would and keeps what it was shown.
struct Dialog {
    confirm: bool,
    grant: Vec<Right>,
    lines: Mutex<Vec<String>>,
    offered: Mutex<Vec<Right>>,
}

impl Console for Dialog {
    fn show(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, _: &str) -> bool {
        self.confirm
    }
    fn rights(&self, _: &str, offered: &[Right]) -> Vec<Right> {
        *self.offered.lock().unwrap() = offered.to_vec();
        self.grant.clone()
    }
    fn rights_or_cancel(&self, device: &str, offered: &[Right]) -> Option<Vec<Right>> {
        // An empty grant stands for *Cancel* in the rights step.
        let rights = self.rights(device, offered);
        (!rights.is_empty()).then_some(rights)
    }
}

impl Dialog {
    fn new(confirm: bool, grant: Vec<Right>) -> Arc<Self> {
        Arc::new(Self {
            confirm,
            grant,
            lines: Mutex::default(),
            offered: Mutex::default(),
        })
    }

    fn code(&self) -> String {
        let lines = self.lines.lock().unwrap();
        let line = lines.iter().find(|l| l.contains(" code ")).unwrap();
        let code = line.rsplit(" code ").next().unwrap();
        code.split_whitespace().next().unwrap().to_owned()
    }
}

struct Window {
    _dir: tempfile::TempDir,
    project: PathBuf,
    config: PathBuf,
    p: LocalProject,
}

fn private(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
}

/// A local project open in process with an unsaved edit of `a.txt`.
fn window() -> Window {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    private(&root);
    let project = root.join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("a.txt"), "hello\n").unwrap();
    let config = root.join("config");
    private(&config);
    let mut p = LocalProject::open(
        &project.display().to_string(),
        &root.join("state"),
        None,
        None,
    )
    .unwrap();
    let s = p.session();
    s.open_doc("a.txt").unwrap();
    s.edit("a.txt", &[op(0, "unsaved ")]).unwrap();
    assert!(s.settle(Duration::from_secs(5)));
    Window {
        _dir: dir,
        project,
        config,
        p,
    }
}

fn op(at: usize, insert: &str) -> Op {
    Op {
        at,
        delete: 0,
        insert: insert.into(),
    }
}

fn access(config: &Path, dialog: &Arc<Dialog>) -> Access {
    Access {
        addr: loopback(),
        allow_network: false,
        qr: false,
        store: Store::open_file(Side::Serve, &config.join("remote")).unwrap(),
        audit_dir: config.to_path_buf(),
        console: dialog.clone(),
    }
}

struct Device {
    _dir: tempfile::TempDir,
    store: Store,
    id: Identity,
}

fn device() -> Device {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    private(&root);
    let store = Store::open_file(Side::Window, &root.join("remote")).unwrap();
    let id = store.identity().unwrap();
    Device {
        _dir: dir,
        store,
        id,
    }
}

fn pair_and_open(w: &Window, d: &Device, dialog: &Dialog, addr: SocketAddr) -> ClientSession {
    let p = start_pairing(&addr.to_string(), &dialog.code(), &d.id, "phone").unwrap();
    p.confirm(&d.store).unwrap();
    let t = connect_known(&addr.to_string(), &d.store, &d.id, "phone").unwrap();
    ClientSession::open(t, w.project.to_str().unwrap(), "test", "paired", None).unwrap()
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

fn audit(w: &Window) -> String {
    std::fs::read_to_string(w.config.join("remote/audit.jsonl")).unwrap_or_default()
}

/// AK-1, AK-3: a device paired through the window reads and edits the window's unsaved buffer;
/// a save from the device writes the one buffer; its lines are in the shared audit log.
#[test]
fn ak1_a_device_works_with_the_windows_unsaved_buffer() {
    let mut w = window();
    let dialog = Dialog::new(true, vec![Right::View, Right::Edit]);
    assert!(w.p.remote_access().is_none(), "nothing listens before");
    let addr = w.p.accept_devices(access(&w.config, &dialog)).unwrap();
    assert!(addr.ip().is_loopback(), "{addr}");
    let d = device();
    let mut s = pair_and_open(&w, &d, &dialog, addr);
    assert_eq!(s.info.rights, ["view", "edit"]);
    // The rights the dialog offered start with `view`; `ui` is none of them (SPEC-0324 v8).
    let offered = dialog.offered.lock().unwrap().clone();
    assert_eq!(offered.first(), Some(&Right::View), "{offered:?}");

    // The window's unsaved text, not the file's.
    assert_eq!(s.open_doc("a.txt").unwrap().text(), "unsaved hello\n");
    let end = "unsaved hello\n".len();
    s.edit("a.txt", &[op(end, "from the phone\n")]).unwrap();
    assert!(s.settle(Duration::from_secs(5)));
    let both = "unsaved hello\nfrom the phone\n";
    assert!(
        wait(Duration::from_secs(5), || {
            let ws = w.p.session();
            ws.pump(Duration::from_millis(20));
            ws.doc("a.txt").is_some_and(|doc| doc.text() == both)
        }),
        "the window's editor gets the device's edit"
    );
    s.save("a.txt", false).unwrap();
    assert_eq!(
        std::fs::read_to_string(w.project.join("a.txt")).unwrap(),
        both
    );

    let state = w.p.remote_access().unwrap();
    assert!(
        ferris_idea_remote::accept::window_listeners().contains(&state),
        "remote_access_status names the window's listener (behaviour 13)"
    );
    let fp = fingerprint(&d.id.public);
    assert!(!state.network);
    assert!(
        !state.pairing,
        "a used pairing window pairs no second device"
    );
    assert_eq!(state.devices.len(), 1, "{state:?}");
    assert!(
        state.devices[0].starts_with(&format!("device:{fp}:")),
        "{state:?}"
    );
    let log = audit(&w);
    assert!(log.contains(&format!("device:{fp}")), "{log}");
    assert!(
        log.contains("\"device.pair\"") && log.contains("rights view,edit"),
        "who was let in, with which rights: {log}"
    );
    assert!(
        matches!(w.p.accept_devices(access(&w.config, &dialog)), Err(AcceptError::AlreadyOn(a)) if a == addr)
    );

    // Switching access off ends the device's session within a second (behaviour 11).
    w.p.stop_access(ACCESS_OFF);
    assert!(w.p.remote_access().is_none());
    assert!(wait(Duration::from_secs(1), || {
        w.p.backend().connected_peers("device:").is_empty()
    }));
    assert!(audit(&w).contains(ACCESS_OFF));
}

/// AK-4: closing the window's project ends the device sessions with `window-closed`.
#[test]
fn ak4_closing_the_window_ends_the_device_sessions() {
    let mut w = window();
    let dialog = Dialog::new(true, vec![Right::View]);
    let addr = w.p.accept_devices(access(&w.config, &dialog)).unwrap();
    let d = device();
    let _s = pair_and_open(&w, &d, &dialog, addr);
    let backend = w.p.backend().clone();
    assert_eq!(backend.connected_peers("device:").len(), 1);
    w.p.close(Unsaved::Discard).unwrap();
    assert!(wait(Duration::from_secs(1), || {
        backend.connected_peers("device:").is_empty()
    }));
    assert!(audit(&w).contains(WINDOW_CLOSED), "{}", audit(&w));
    // Nothing listens any more.
    assert!(std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err());
}

/// AK-2, AK-3: a declined pairing stores nothing; wildcard addresses and the network without the
/// checkbox are refused before anything listens.
#[test]
fn ak2_ak3_declined_pairings_and_refused_addresses() {
    let mut w = window();
    for addr in ["0.0.0.0:0", "[::ffff:127.0.0.1]:0"] {
        let mut a = access(&w.config, &Dialog::new(true, vec![Right::View]));
        a.addr = addr.parse().unwrap();
        a.allow_network = true;
        assert!(matches!(
            w.p.accept_devices(a),
            Err(AcceptError::NotAnAddress(_))
        ));
    }
    let mut a = access(&w.config, &Dialog::new(true, vec![Right::View]));
    a.addr = "192.0.2.1:0".parse().unwrap();
    assert!(matches!(w.p.accept_devices(a), Err(AcceptError::Listen(_))));
    assert!(w.p.remote_access().is_none());

    let dialog = Dialog::new(false, vec![Right::View]);
    let addr = w.p.accept_devices(access(&w.config, &dialog)).unwrap();
    let d = device();
    let p = start_pairing(&addr.to_string(), &dialog.code(), &d.id, "phone").unwrap();
    assert!(p.confirm(&d.store).is_err());
    assert!(d.store.hosts().unwrap().is_empty());
    let serve = Store::open_file(Side::Serve, &w.config.join("remote")).unwrap();
    assert!(serve.devices().unwrap().is_empty());
    w.p.stop_access(ACCESS_OFF);

    // *They match*, then *Cancel* in the rights: nothing is stored on either side.
    let dialog = Dialog::new(true, Vec::new());
    let addr = w.p.accept_devices(access(&w.config, &dialog)).unwrap();
    let p = start_pairing(&addr.to_string(), &dialog.code(), &d.id, "phone").unwrap();
    assert!(p.confirm(&d.store).is_err());
    assert!(d.store.hosts().unwrap().is_empty());
    assert!(serve.devices().unwrap().is_empty());
}
