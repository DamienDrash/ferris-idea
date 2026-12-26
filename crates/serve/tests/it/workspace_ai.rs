//! `SPEC-0386` AK-30 (behaviour 68i): a person's key stays in the server as long as they are signed in. On
//! the fake engine, whose gateway program hands its input and output to the test (`workspace_agents`). No
//! provider is asked.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ferris_idea_netguard::relay::hub::Relay;
use ferris_idea_netguard::relay::provider::Upstream;
use ferris_idea_operations::ai_use::AiUse;
use ferris_idea_operations::org::{AiMode, Role};
use ferris_idea_session::ErrorCode;
use serde_json::json;

use crate::workspace_served::{refused, serve, session};
use crate::workspace_start::{Setup, WAIT, gateway, selfhost_of, setup};

pub(crate) const KEY: &str = "sk-test-0123456789-abcdef";
/// Answers the server's check; the relay's end is the test, over two pipes beside the program.
pub(crate) const NEW: &str = "#!/bin/sh\ncase \"$*\" in\n*--relay*) d=$(dirname \"$0\"); cat \"$d/up\" & exec cat > \"$d/down\" ;;\nesac\n";
/// As an image from before the relay: an unknown option ends it.
pub(crate) const OLD: &str =
    "#!/bin/sh\ncase \"$*\" in\n*--relay*) echo x >> \"$0.asked\"; exit 1 ;;\nesac\n";

pub(crate) struct Ai {
    pub(crate) s: Setup,
    pub(crate) root: PathBuf,
    pub(crate) folder: PathBuf,
    /// Who is signed in and may run something.
    pub(crate) people: Arc<Mutex<Vec<&'static str>>>,
}

/// What the server's file says besides [`crate::workspace_start::setup`]'s own.
pub(crate) fn more() -> String {
    more_with("ai = \"own_key\"")
}

/// The same with `ai` as the organisation's lines for AI.
pub(crate) fn more_with(ai: &str) -> String {
    more_for(ai, "\"anthropic\"")
}

/// The same with `providers` as the list of allowed ones; the agent's is the first.
pub(crate) fn more_for(ai: &str, providers: &str) -> String {
    format!(
        "{}\nmax_hours = 24\n[organisation]\nid = \"acme\"\n{ai}\n\
         ai_providers = [{providers}]\n{}",
        gateway(),
        crate::workspace_agents::defined()
    )
}

pub(crate) fn ai(program: &str) -> Ai {
    let tls = ferris_idea_web::fetch::client(std::iter::empty().collect(), true).unwrap();
    let nowhere = Arc::new(|_: &str| Err(std::io::ErrorKind::ConnectionRefused.into()));
    ai_with(program, &more(), Upstream::through(tls, nowhere))
}

/// A server of the file `more` whose relay asks `upstream`; under `capped` it pays with [`KEY`].
pub(crate) fn ai_with(program: &str, more: &str, upstream: Upstream) -> Ai {
    let s = setup(more, None);
    let root = s.dir.path().canonicalize().unwrap();
    let file = root.join("gateway");
    std::fs::write(&file, program).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).unwrap();
    let pipes = ["up", "down"].map(|p| root.join(p));
    assert!(
        Command::new("mkfifo")
            .args(&pipes)
            .status()
            .unwrap()
            .success()
    );
    s.engine
        .run_locally("/usr/bin/ferris-idea-serve", file.to_str().unwrap());
    let people = Arc::new(Mutex::new(vec!["device:Ada", "device:Bob"]));
    let known = Arc::clone(&people);
    let may = Arc::new(move |who: &str| known.lock().unwrap().contains(&who));
    let org = selfhost_of(&root, more).organisation;
    let paid = matches!(org.ai, AiMode::Capped { .. }).then(|| {
        let ledger = root.join("data/usage/ai");
        std::fs::create_dir_all(&ledger).unwrap();
        (KEY.to_owned().into(), AiUse::open(&ledger).unwrap())
    });
    let make = move |record| Relay::new(org, paid, upstream, record);
    s.server.relay(may, Box::new(make)).unwrap();
    let folder = root.join("data/projects/shop");
    Ai {
        s,
        root,
        folder,
        people,
    }
}

impl Ai {
    pub(crate) fn log(&self) -> String {
        self.s.records.lock().unwrap().join("\n")
    }

    pub(crate) fn until(&self, what: &str, done: impl Fn() -> bool) {
        let since = Instant::now();
        while !done() {
            assert!(since.elapsed() < WAIT, "not {what}:\n{}", self.log());
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

/// Behaviour 68i: a key is taken only from somebody signed in who may run something and only for an allowed
/// provider; nobody else sees that it is there, nothing repeats it, and it goes with the sign-in.
#[test]
fn a_persons_key_stays_until_their_sign_in_ends() {
    let a = ai(OLD);
    let set = serve(&a.s, &a.folder);
    let ada = session(&set, &a.folder, "Ada", Role::Runner);
    let bob = session(&set, &a.folder, "Bob", Role::Runner);
    let eve = session(&set, &a.folder, "Eve", Role::Runner);
    let editor = session(&set, &a.folder, "Ada", Role::Editor);
    let give = json!({"provider": "anthropic", "key": KEY});
    let keys = |s: &ferris_idea_session::ClientSession| {
        s.call("ai.status", json!({})).unwrap()["keys"].clone()
    };
    for (who, params, code) in [
        (&eve, give.clone(), ErrorCode::NotGranted),
        (&editor, give.clone(), ErrorCode::NotGranted),
        (
            &ada,
            json!({"provider": "openai", "key": KEY}),
            ErrorCode::NotGranted,
        ),
        (
            &ada,
            json!({"provider": "anthropic", "key": "short"}),
            ErrorCode::Invalid,
        ),
        (&ada, json!({"provider": "anthropic"}), ErrorCode::Invalid),
        (
            &ada,
            json!({"provider": "anthropic", "key": 7}),
            ErrorCode::Invalid,
        ),
        (
            &ada,
            json!({"provider": "anthropic", "key": KEY, "for": "Bob"}),
            ErrorCode::Invalid,
        ),
    ] {
        let e = refused(who, "ai.key", params);
        assert_eq!(e.code, code, "{}", e.message);
        assert!(!e.message.contains(KEY), "{}", e.message);
    }
    assert_eq!(keys(&ada), json!([]));

    let said = ada.call("ai.key", give.clone()).unwrap();
    assert_eq!(said, json!({"keys": ["anthropic"]}));
    assert_eq!(keys(&bob), json!([]), "it is Ada's");
    bob.call("ai.key", give.clone()).unwrap();
    ada.call("ai.key", json!({"provider": "anthropic", "key": null}))
        .unwrap();
    assert_eq!((keys(&ada), keys(&bob)), (json!([]), json!(["anthropic"])));

    ada.call("ai.key", give).unwrap();
    a.people.lock().unwrap().retain(|p| *p != "device:Ada");
    a.until("forgotten", || keys(&ada) == json!([]));
    assert_eq!(keys(&bob), json!(["anthropic"]), "Bob is still signed in");

    let log = a.log();
    assert!(
        log.contains("device:Ada:Ada | ai.key | anthropic | given"),
        "{log}"
    );
    assert!(!log.contains(KEY) && !log.contains("openai"), "{log}");
    // A key that nobody could be held to is not kept.
    a.s.written
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let e = refused(
        &bob,
        "ai.key",
        json!({"provider": "anthropic", "key": null}),
    );
    assert_eq!(e.code, ErrorCode::Unavailable);
    assert_eq!(keys(&bob), json!(["anthropic"]));
}
