//! The guests of one sharing (`SPEC-0323` v29 behaviours 108, 109; part of AK-84 and AK-85): a key pair
//! and a list of their own, in memory, and a new code for each guest on the same address.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_pairing::{
    Console, Limits, ListenOptions, Running, Side, Store, Timing, connect_known, listen,
    start_pairing,
};
use ferris_idea_session::{Backend, BackendConfig, ClientSession, Right};

/// Shows codes, and waits for the test before it says that the digits match.
struct Person {
    lines: Mutex<Vec<String>>,
    answer: Mutex<Receiver<bool>>,
}

impl Console for Person {
    fn show(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_owned());
    }
    fn confirm(&self, _: &str, _: &str, _: &str) -> bool {
        self.answer.lock().unwrap().recv().unwrap_or(false)
    }
    fn rights(&self, _: &str, _: &[Right]) -> Vec<Right> {
        vec![Right::View]
    }
}

struct Host {
    running: Running,
    person: Arc<Person>,
    say: Sender<bool>,
}

impl Host {
    /// Shares `root/project` with guests only; the computer's own store is in `root/state/remote`.
    fn share(root: &Path) -> Self {
        let state = root.join("state");
        let backend = Backend::new(BackendConfig {
            state_dir: Some(state.clone()),
            folder: Some(root.join("project")),
            peer: "listener".into(),
            ..BackendConfig::default()
        });
        let (say, answer) = channel();
        let person = Arc::new(Person {
            lines: Mutex::default(),
            answer: Mutex::new(answer),
        });
        let options = ListenOptions {
            addr: "127.0.0.1:0".parse().unwrap(),
            allow_network: false,
            new_device: true,
            qr: false,
            // The waits after a refusal are tested in `listener`; here they are over at once.
            timing: Timing {
                attempts_per_minute: 1000,
                backoff: Duration::from_millis(1),
                backoff_cap: Duration::from_millis(1),
                ..Timing::default()
            },
            limits: Limits::default(),
        };
        let store = Store::for_guests(own(root));
        let running = listen(options, store, backend, person.clone()).unwrap();
        Self {
            running,
            person,
            say,
        }
    }

    /// The newest code.
    fn code(&self) -> String {
        let lines = self.person.lines.lock().unwrap();
        let line = lines.iter().rev().find(|l| l.contains(" code ")).unwrap();
        let after = line.rsplit(" code ").next().unwrap();
        after.split_whitespace().next().unwrap().to_owned()
    }

    fn address(&self) -> String {
        self.running.addr.to_string()
    }

    /// Lets a new device in with `code` and answers its store.
    fn let_in(&self, dir: &Path, code: &str) -> Store {
        let guest = Store::open_file(Side::Window, dir).unwrap();
        let id = guest.identity().unwrap();
        self.say.send(true).unwrap();
        let pending = start_pairing(&self.address(), code, &id, "guest").unwrap();
        pending.confirm(&guest).unwrap();
        guest
    }

    /// A session for `guest`, when the host lets it in. The device's own side of the handshake is done
    /// before the host has checked its key, so only an answer of the host counts.
    fn open(&self, guest: &Store) -> Option<ClientSession> {
        std::thread::sleep(Duration::from_millis(5));
        let id = guest.identity().unwrap();
        let t = connect_known(&self.address(), guest, &id, "guest").ok()?;
        ClientSession::open(t, "", "test", "paired", None).ok()
    }

    fn lets_in(&self, guest: &Store) -> bool {
        self.open(guest).is_some()
    }

    fn refusals(&self) -> usize {
        let lines = self.person.lines.lock().unwrap();
        let refused = |l: &&String| l.starts_with("refused a connection");
        lines.iter().filter(refused).count()
    }
}

fn own(root: &Path) -> Store {
    Store::open_file(Side::Serve, &root.join("state/remote")).unwrap()
}

fn root() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap();
    for d in ["project", "state"] {
        std::fs::create_dir(p.join(d)).unwrap();
        let mode = std::fs::Permissions::from_mode(0o700);
        std::fs::set_permissions(p.join(d), mode).unwrap();
    }
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).unwrap();
    (t, p)
}

fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    all.sort();
    all
}

#[test]
fn a_guests_key_opens_this_sharing_and_nothing_else() {
    let (_t, root) = root();
    // A device of this computer, paired before.
    let phone = Store::open_file(Side::Window, &root.join("phone")).unwrap();
    let phone_key = phone.identity().unwrap().public;
    own(&root)
        .add_device(&phone_key, "phone", &["view".to_owned()])
        .unwrap();
    own(&root).identity().unwrap();
    let before = (
        own(&root).devices().unwrap(),
        names(&root.join("state/remote")),
    );

    let host = Host::share(&root);
    let guest = host.let_in(&root.join("guest"), &host.code());
    assert!(host.lets_in(&guest));
    let pin = guest.host_key(&host.address()).unwrap().unwrap();
    assert_ne!(pin, own(&root).identity().unwrap().public, "its own key");
    phone.add_host(&host.address(), &pin).unwrap();
    assert!(!host.lets_in(&phone), "not on the list of guests");
    // Nothing of the guest is on the disk but its line in the log.
    let after = (
        own(&root).devices().unwrap(),
        names(&root.join("state/remote")),
    );
    assert_eq!(after.0, before.0);
    let new: Vec<_> = after.1.iter().filter(|n| !before.1.contains(n)).collect();
    assert!(new.iter().all(|n| n.contains("audit")), "{new:?}");

    host.running.stop();
    let next = Host::share(&root);
    guest.add_host(&next.address(), &pin).unwrap();
    assert!(!next.lets_in(&guest), "the next sharing has another key");
    let new_pin = next.running.store().identity().unwrap().public;
    guest.forget_host(&next.address()).unwrap();
    guest.add_host(&next.address(), &new_pin).unwrap();
    assert!(!next.lets_in(&guest), "and another list");
    next.running.stop();
}

#[test]
fn each_code_lets_one_guest_in_while_the_others_stay() {
    let (_t, root) = root();
    let host = Host::share(&root);
    let first = host.code();
    let one = host.let_in(&root.join("one"), &first);
    let working = host.open(&one).unwrap();
    assert!(!host.running.pairing_open());
    assert!(host.running.open_pairing(false).unwrap());
    let second = host.code();
    assert_ne!(first, second);
    let late = Store::open_file(Side::Window, &root.join("late")).unwrap();
    let late_id = late.identity().unwrap();
    let _ = start_pairing(&host.address(), &first, &late_id, "late");
    let t0 = Instant::now();
    while host.refusals() == 0 && t0.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(host.refusals(), 1, "a used code");

    // While somebody is at the digits there is no other code.
    std::thread::sleep(Duration::from_millis(5));
    let two = Store::open_file(Side::Window, &root.join("two")).unwrap();
    let two_id = two.identity().unwrap();
    let pending = start_pairing(&host.address(), &second, &two_id, "two").unwrap();
    assert!(!host.running.open_pairing(false).unwrap());
    host.say.send(true).unwrap();
    pending.confirm(&two).unwrap();
    assert!(host.lets_in(&one) && host.lets_in(&two));
    working.call("session.ping", serde_json::json!({})).unwrap();

    // Taken off the list the key opens nothing, and a new code lets the device in again.
    let list = host.running.store();
    let fp = &list.devices().unwrap()[0].fingerprint;
    assert!(list.forget_device(fp).unwrap());
    assert!(!host.lets_in(&one) && host.lets_in(&two));
    assert!(host.running.open_pairing(false).unwrap());
    let code = host.code();
    let one = host.let_in(&root.join("one"), &code);
    assert!(host.lets_in(&one));
    host.running.stop();
    assert!(!host.running.open_pairing(false).unwrap());
}

#[test]
fn switching_remote_access_off_on_the_computer_ends_the_sharing() {
    let (_t, root) = root();
    own(&root).set_access_off(true).unwrap();
    // The person's start switches it on again, as for the computer's own devices.
    let host = Host::share(&root);
    std::thread::sleep(Duration::from_millis(400));
    assert!(!host.running.stopped());
    own(&root).set_access_off(true).unwrap();
    let t0 = Instant::now();
    while !host.running.stopped() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(host.running.stopped());
    assert!(t0.elapsed() < Duration::from_secs(1), "{:?}", t0.elapsed());
}
