//! A stand-in for a Secret Service on a private `dbus-daemon`, never on the bus of the person
//! running the tests (`SPEC-0321` behaviour 20, `SPEC-0008` behaviour 20). It answers as KeePassXC
//! does: a search in a locked database gives an empty list, no error, and storing an item works.
//! What `Unlock` and its prompt do is the test's choice. Also used by the tests of the pairing and database
//! crates.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use futures_lite::future::block_on;
use oo7::zbus::object_server::SignalEmitter;
use oo7::zbus::wire::{OwnedObjectPath, OwnedVariant, Variant};

const PRIVATE_BUS: &str = "FERRIS_IDEA_TEST_PRIVATE_BUS";

/// What the service does when asked to unlock its keyring.
#[derive(Clone, Copy, Default)]
#[allow(dead_code)] // Only the database crate's tests run a prompt.
pub enum Unlock {
    /// Opens it at once.
    Opens,
    /// Answers with a prompt; the keyring opens only when that is run, without a question.
    #[default]
    Prompts,
    /// Answers with a prompt the person dismisses.
    PromptIsDismissed,
    /// Answers with a prompt that nobody answers.
    PromptWaits,
    /// Answers with a prompt that cannot be shown.
    PromptFails,
    /// Fails.
    Refuses,
}

/// An item's secret as it is sent: session, parameters, value and content type.
type Sent = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

#[derive(Default)]
pub struct State {
    pub unlock: Mutex<Unlock>,
    pub locked: AtomicBool,
    /// Items stored, calls of `Unlock`, prompts run and prompts dismissed.
    pub created: AtomicUsize,
    pub asked: AtomicUsize,
    pub prompted: AtomicUsize,
    pub dismissed: AtomicUsize,
    /// The item stored last.
    item: Mutex<Option<Sent>>,
}

impl State {
    /// Locks the keyring; `Unlock` answers with `unlock` from now on.
    pub fn lock(&self, unlock: Unlock) {
        *self.unlock.lock().unwrap() = unlock;
        self.locked.store(true, SeqCst);
    }
}

fn path(p: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(p).unwrap()
}

struct Service(Arc<State>);

#[oo7::zbus::interface(name = "org.freedesktop.Secret.Service", crate = "oo7::zbus")]
impl Service {
    fn open_session(
        &self,
        _algorithm: &str,
        _key: OwnedVariant,
    ) -> (OwnedVariant, OwnedObjectPath) {
        // With the public key 1 every session has the same key, so a secret can be sent back as it
        // came.
        (oo7::Key::new(vec![1]).into(), path("/session"))
    }

    fn read_alias(&self, _name: &str) -> OwnedObjectPath {
        path("/keyring")
    }

    fn unlock(
        &self,
        objects: Vec<OwnedObjectPath>,
    ) -> oo7::zbus::fdo::Result<(Vec<OwnedObjectPath>, OwnedObjectPath)> {
        assert_eq!(objects, [path("/keyring")]);
        self.0.asked.fetch_add(1, SeqCst);
        match *self.0.unlock.lock().unwrap() {
            Unlock::Opens => {
                self.0.locked.store(false, SeqCst);
                Ok((objects, path("/")))
            }
            Unlock::Refuses => Err(oo7::zbus::fdo::Error::Failed("no".into())),
            _ => Ok((Vec::new(), path("/prompt"))),
        }
    }
}

struct Prompt(Arc<State>);

#[oo7::zbus::interface(name = "org.freedesktop.Secret.Prompt", crate = "oo7::zbus")]
impl Prompt {
    async fn prompt(
        &self,
        _window: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> oo7::zbus::fdo::Result<()> {
        self.0.prompted.fetch_add(1, SeqCst);
        let unlock = *self.0.unlock.lock().unwrap();
        let dismissed = match unlock {
            Unlock::PromptWaits => return Ok(()),
            Unlock::PromptFails => return Err(oo7::zbus::fdo::Error::Failed("no".into())),
            Unlock::PromptIsDismissed => true,
            _ => false,
        };
        self.0.locked.fetch_and(dismissed, SeqCst);
        Self::completed(&emitter, dismissed, Variant::from("")).await?;
        Ok(())
    }

    #[zbus(signal)]
    async fn completed(
        emitter: &SignalEmitter<'_>,
        dismissed: bool,
        result: Variant<'_>,
    ) -> oo7::zbus::Result<()>;

    fn dismiss(&self) {
        self.0.dismissed.fetch_add(1, SeqCst);
    }
}

struct Keyring(Arc<State>);

#[oo7::zbus::interface(name = "org.freedesktop.Secret.Collection", crate = "oo7::zbus")]
impl Keyring {
    #[zbus(property)]
    fn locked(&self) -> bool {
        self.0.locked.load(SeqCst)
    }

    fn search_items(&self, _attributes: HashMap<String, String>) -> Vec<OwnedObjectPath> {
        let there = !self.locked() && self.0.item.lock().unwrap().is_some();
        there.then(|| path("/keyring/1")).into_iter().collect()
    }

    fn create_item(
        &self,
        _properties: HashMap<String, OwnedVariant>,
        secret: Sent,
        _replace: bool,
    ) -> (OwnedObjectPath, OwnedObjectPath) {
        self.0.created.fetch_add(1, SeqCst);
        *self.0.item.lock().unwrap() = Some(secret);
        (path("/keyring/1"), path("/"))
    }
}

struct Item(Arc<State>);

#[oo7::zbus::interface(name = "org.freedesktop.Secret.Item", crate = "oo7::zbus")]
impl Item {
    fn get_secret(&self, _session: OwnedObjectPath) -> (Sent,) {
        (self.0.item.lock().unwrap().clone().unwrap(),)
    }

    fn delete(&self) -> OwnedObjectPath {
        *self.0.item.lock().unwrap() = None;
        path("/")
    }
}

/// Runs the ignored test `child` of this program with a private bus as its only session bus.
/// Without `dbus-daemon` it is skipped, except in CI.
pub fn run_on_private_bus(child: &str) {
    let dir = tempfile::tempdir().unwrap();
    let bus = format!("unix:path={}/bus", dir.path().display());
    let Ok(mut daemon) = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--nopidfile", "--print-address=1"])
        .arg(format!("--address={bus}"))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        assert!(
            std::env::var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "dbus-daemon is required"
        );
        eprintln!("skipped: dbus-daemon is not installed");
        return;
    };
    let mut line = String::new();
    let read = BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut line);
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", child, "--include-ignored", "--nocapture"])
        .env("DBUS_SESSION_BUS_ADDRESS", &bus)
        .env(PRIVATE_BUS, &bus)
        .output();
    let _ = daemon.kill();
    let _ = daemon.wait();
    read.unwrap();
    let output = output.unwrap();
    let text = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("locked child: done"), "{text}");
}

/// Serves the stand-in on the private bus; `None` when the child was not started by
/// [`run_on_private_bus`].
pub fn serve() -> Option<(Arc<State>, oo7::zbus::Connection)> {
    let Some(bus) = std::env::var_os(PRIVATE_BUS) else {
        eprintln!("not started on a private bus; nothing done");
        return None;
    };
    assert_eq!(std::env::var_os("DBUS_SESSION_BUS_ADDRESS"), Some(bus));
    let state = Arc::new(State::default());
    let served = block_on(async {
        oo7::zbus::connection::Builder::session()
            .serve_at("/org/freedesktop/secrets", Service(state.clone()))
            .serve_at("/keyring", Keyring(state.clone()))
            .serve_at("/keyring/1", Item(state.clone()))
            .serve_at("/prompt", Prompt(state.clone()))
            .name("org.freedesktop.secrets")
            .build()
            .await
            .unwrap()
    });
    Some((state, served))
}
