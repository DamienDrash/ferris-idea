//! `SPEC-0323` AK-80 over the wire: an admin of a room allows commands for one sign-in with the
//! passkey, and an answer that was used, or made for another sign-in, releases nothing.

use ferris_idea_identity::passkeys::{Desk, Registrant};
use ferris_idea_identity::people::People;
use ferris_idea_identity::sessions::Sessions;
use ferris_idea_identity::webauthn::RelyingParty;
use ferris_idea_identity::{KeyRing, MemoryProvider};
use ferris_idea_web::passkey::Passkeys;
use ferris_idea_web::signed_in::SignedIn;

use super::*;

#[test]
fn an_admin_allows_commands_with_the_passkey_for_one_sign_in() {
    let f = fixture();
    let backend = backend_for(&f);
    let ran = |_: &ferris_idea_session::Call| Ok(json!({"ran": true}));
    backend.register("run", "run.start", Right::Run, Arc::new(ran));
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = since.unwrap().as_secs();

    // Ada has a passkey and is signed in on two devices with it.
    let dir = f.state.join("identity");
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let mut people = People::load(&dir, keys.clone()).unwrap();
    let ada = people.add("Ada", false, now).unwrap();
    let code = people.create_enrolment(&ada, now).unwrap();
    let sessions = Arc::new(Sessions::default());
    let rp = RelyingParty::new("localhost", 8443);
    let desk = Arc::new(Desk::new(rp, &dir, keys, Arc::clone(&sessions)));
    let mut key = SoftKey::new();
    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&code), now)
        .unwrap();
    desk.register_json(&key.create(&options), now, &|_, _, _| true)
        .unwrap();
    let mut sign_in = || {
        let options = desk.sign_in_options("192.0.2.1", now).unwrap();
        desk.sign_in_json(&key.get(&options), now).unwrap().1
    };
    let (laptop, phone) = (sign_in(), sign_in());

    let records = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let (kept, writable) = (
        Arc::clone(&records),
        Arc::new(std::sync::atomic::AtomicBool::new(true)),
    );
    let open_log = Arc::clone(&writable);
    let audit = move |who: &str, action: &str, target: &str, outcome: &str, _: &str| {
        let open = open_log.load(std::sync::atomic::Ordering::SeqCst);
        if open {
            let line = format!("{who} {action} {target} {outcome}");
            kept.lock().unwrap().push(line);
        }
        open
    };
    let running = listen(
        WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: Right::ALL.to_vec(),
            signed_in: Some(SignedIn {
                review: Arc::new(|| {}),
                sessions: Arc::clone(&sessions),
                names: Arc::new(|_: &str| Some("Ada".to_owned())),
                rights: Right::ALL.to_vec(),
                passkeys: Some(Passkeys {
                    desk: Arc::clone(&desk),
                    audit: Arc::new(audit),
                }),
                oidc: None,
            }),
            limits: limits(),
        },
        backend.clone(),
    )
    .unwrap();
    let origin = origin_of(&running);
    let enter = |cookie: &str| {
        let cookie = format!("__Host-ferris-sid={cookie}");
        let request = post_ticket(running.addr().port(), &origin, &cookie);
        let answer = raw(running.addr(), client_config(&f.ca).unwrap(), &request);
        let ticket = json_of(&rt().block_on(answer).unwrap())["ticket"].clone();
        let (addr, ticket) = (running.addr(), ticket.as_str());
        let (transport, _) = upgrade_with(addr, "localhost", &f.ca, &origin, ticket).unwrap();
        open(transport, &f).unwrap()
    };
    let runs = |s: &ClientSession| match s.call("run.start", json!({})) {
        Ok(_) => true,
        Err(e) => {
            assert_eq!(e.code, ErrorCode::NotGranted, "{e}");
            false
        }
    };

    let secret = running.take_owner_secret().unwrap();
    let (transport, _) = connect(running.addr(), "localhost", &f.ca, &origin, &secret).unwrap();
    let owner = open(transport, &f).unwrap();
    owner.call("room.create", json!({"name": "web"})).unwrap();
    let link = owner.call("room.share", json!({"role": "editor"})).unwrap()["link"].clone();
    let one = enter(&laptop);
    one.call("room.join", json!({"link": link})).unwrap();
    let person = format!("person:{ada}");
    owner
        .call("room.set_role", json!({"person": person, "role": "admin"}))
        .unwrap();

    let (one, two) = (enter(&laptop), enter(&phone));
    for s in [&one, &two] {
        let room = s.call("room.join", json!({})).unwrap();
        let shown = (&room["role"], &room["commands"], &room["release"]);
        assert_eq!(shown, (&json!("admin"), &json!(false), &json!(true)));
        assert!(!runs(s));
    }
    let ask = |s: &ClientSession| s.call("room.release_challenge", json!({})).unwrap();
    let give = |s: &ClientSession, answer: &serde_json::Value| {
        s.call("room.release", json!({ "answer": answer }))
    };
    let refused = |s: &ClientSession, answer: &serde_json::Value| {
        let e = give(s, answer).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotGranted, "{e}");
        assert_eq!(e.message, "the passkey was not accepted", "no reason");
    };

    // The phone's answer on the laptop; the answer of a sign-in; none at all.
    refused(&one, &key.get(&ask(&two)));
    refused(
        &one,
        &key.get(&desk.sign_in_options("192.0.2.1", now).unwrap()),
    );
    refused(&one, &json!(null));
    assert!(!runs(&enter(&laptop)));
    // Nothing without a record.
    let answer = key.get(&ask(&one));
    writable.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        give(&one, &answer).unwrap_err().code,
        ErrorCode::Unavailable
    );
    writable.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(!runs(&enter(&laptop)));

    let answer = key.get(&ask(&one));
    give(&one, &answer).unwrap();
    let here = enter(&laptop);
    assert!(runs(&here) && !runs(&enter(&phone)));
    // Sent again, on either device, it gives nothing and takes nothing.
    refused(&two, &answer);
    refused(&one, &answer);
    assert!(runs(&here) && !runs(&enter(&phone)));

    // Signed out: the connection ends within a second, and a new sign-in starts without.
    let since = Instant::now();
    assert!(sessions.end(&laptop));
    while here.call("session.ping", json!({})).is_ok() {
        assert!(since.elapsed() < Duration::from_secs(1), "still connected");
        std::thread::sleep(Duration::from_millis(10));
    }
    let options = desk.sign_in_options("192.0.2.1", now).unwrap();
    let laptop = desk.sign_in_json(&key.get(&options), now).unwrap().1;
    assert!(!runs(&enter(&laptop)));

    let records = records.lock().unwrap().join("\n");
    let good = format!("{person} (Ada) room.release passkey:");
    assert_eq!(records.matches(&good).count(), 1, "{records}");
    for why in [
        "the challenge belongs to another ceremony or person",
        "the challenge is unknown or was used",
    ] {
        let line = format!("system room.release {why} refused");
        assert_eq!(records.matches(&line).count(), 2, "{line}: {records}");
    }
}
