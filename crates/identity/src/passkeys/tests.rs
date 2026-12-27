//! `SPEC-0385` AK-10 to AK-13 through the desk, with a software ES256 authenticator made by `ring`
//! at run time.

use data_encoding::BASE64URL_NOPAD;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use serde_json::json;

use super::*;
use crate::cbor::{self, Cbor};
use crate::{KeyRing, MemoryProvider};

const NOW: u64 = 1_900_000_000;
const ORIGIN: &str = "https://ide.test:8443";
const FLAGS: u8 = 0x01 | 0x04; // UP | UV
const AT: u8 = 0x40;

struct Authenticator {
    key: EcdsaKeyPair,
    id: Vec<u8>,
    counter: u32,
}

impl Authenticator {
    fn new(id: u8) -> Self {
        let rng = SystemRandom::new();
        let doc = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        Self {
            key: EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, doc.as_ref(), &rng)
                .unwrap(),
            id: vec![id; 32],
            counter: 0,
        }
    }

    fn data(&self, flags: u8, attested: &[u8]) -> Vec<u8> {
        let h = ring::digest::digest(&ring::digest::SHA256, b"ide.test");
        [h.as_ref(), &[flags], &self.counter.to_be_bytes(), attested].concat()
    }

    fn create(&self, options: &Value, name: &str) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let p = self.key.public_key().as_ref();
        let i = Cbor::Int;
        let cose = Cbor::Map(vec![
            (i(1), i(2)),
            (i(3), i(-7)),
            (i(-1), i(1)),
            (i(-2), Cbor::Bytes(p[1..33].to_vec())),
            (i(-3), Cbor::Bytes(p[33..].to_vec())),
        ]);
        let id_len = u16::try_from(self.id.len()).unwrap().to_be_bytes();
        let attested = [&[0u8; 16][..], &id_len, &self.id, &cbor::encode(&cose)].concat();
        let att = cbor::encode(&Cbor::Map(vec![
            (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
            (Cbor::Text("attStmt".into()), Cbor::Map(vec![])),
            (
                Cbor::Text("authData".into()),
                Cbor::Bytes(self.data(FLAGS | AT, &attested)),
            ),
        ]));
        let user = BASE64URL_NOPAD
            .decode(options["user"]["id"].as_str().unwrap().as_bytes())
            .unwrap();
        assert_eq!(options["user"]["name"], name);
        (user, client("webauthn.create", options), att)
    }

    fn get(&mut self, options: &Value) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        self.counter += 1;
        let cd = client("webauthn.get", options);
        let ad = self.data(FLAGS, &[]);
        let hash = ring::digest::digest(&ring::digest::SHA256, &cd);
        let msg = [&ad[..], hash.as_ref()].concat();
        let sig = self.key.sign(&SystemRandom::new(), &msg).unwrap();
        (cd, ad, sig.as_ref().to_vec())
    }
}

fn client(kind: &str, options: &Value) -> Vec<u8> {
    let challenge = &options["challenge"];
    serde_json::to_vec(&json!({"type": kind, "challenge": challenge, "origin": ORIGIN})).unwrap()
}

/// A desk with Ada and Bob; answers the desk, Ada's id and an enrolment link for her.
fn desk() -> (tempfile::TempDir, Desk, String, String, Arc<Sessions>) {
    let dir = tempfile::tempdir().unwrap();
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let mut people = People::load(dir.path(), keys.clone()).unwrap();
    let ada = people.add("Ada", false, NOW).unwrap();
    people.add("Bob", false, NOW).unwrap();
    let link = people.create_enrolment(&ada, NOW).unwrap().to_string();
    let sessions = Arc::new(Sessions::default());
    let rp = RelyingParty::new("ide.test", 8443);
    let desk = Desk::new(rp, dir.path(), keys, Arc::clone(&sessions));
    (dir, desk, ada, link, sessions)
}

/// The people store as the desk sees it.
fn stored(desk: &Desk) -> People {
    desk.people().unwrap().2
}

fn register(
    desk: &Desk,
    a: &Authenticator,
    options: &Value,
    name: &str,
) -> Result<Who, IdentityError> {
    register_at(desk, a, options, name, NOW)
}

fn register_at(
    desk: &Desk,
    a: &Authenticator,
    options: &Value,
    name: &str,
    now: u64,
) -> Result<Who, IdentityError> {
    let (user, cd, att) = a.create(options, name);
    let b = |x: &[u8]| BASE64URL_NOPAD.encode(x);
    let page = json!({"user": b(&user), "clientDataJSON": b(&cd), "attestationObject": b(&att),
                      "transports": ["internal"], "name": "Laptop"});
    desk.register_json(&page, now, &|_, _, _| true)
        .map(|(who, label)| {
            assert_eq!(label, credential_label(&a.id));
            who
        })
}

fn sign_in(desk: &Desk, a: &mut Authenticator) -> Result<(Who, Zeroizing<String>), IdentityError> {
    sign_in_at(desk, a, NOW)
}

fn sign_in_at(
    desk: &Desk,
    a: &mut Authenticator,
    now: u64,
) -> Result<(Who, Zeroizing<String>), IdentityError> {
    let options = desk.sign_in_options("192.0.2.1", now).unwrap();
    let (cd, ad, sig) = a.get(&options);
    let b = |x: &[u8]| BASE64URL_NOPAD.encode(x);
    let page = json!({"id": b(&a.id), "clientDataJSON": b(&cd), "authenticatorData": b(&ad),
                      "signature": b(&sig), "userHandle": null});
    desk.sign_in_json(&page, now).map(|(who, cookie, label)| {
        assert_eq!(label, credential_label(&a.id));
        (who, cookie)
    })
}

/// AK-10, AK-11, AK-13: an enrolment link lets Ada register once; the passkey signs her in with a
/// strong session; a second passkey can be added from that session, the first is excluded.
#[test]
fn an_enrolment_link_registers_a_passkey_that_signs_in() {
    let (_dir, desk, ada, link, sessions) = desk();
    let mut key = Authenticator::new(0xa1);
    let (who, options) = desk
        .registration_options(Registrant::Enrolment(&link), NOW)
        .unwrap();
    assert_eq!(who.id, ada);
    assert!(
        desk.registration_options(Registrant::Enrolment(&link), NOW)
            .is_err()
    );
    assert_eq!(register(&desk, &key, &options, "Ada").unwrap().id, ada);

    let (who, cookie) = sign_in(&desk, &mut key).unwrap();
    assert_eq!(who.actor(), format!("person:{ada} (Ada)"));
    let session = sessions.check(&cookie, NOW).unwrap();
    assert_eq!(session.method, Method::Passkey(key.id.clone()));
    assert!(session.strong(NOW));

    let (_, options) = desk
        .registration_options(Registrant::Session(&cookie), NOW)
        .unwrap();
    let excluded = &options["excludeCredentials"][0]["id"];
    assert_eq!(excluded, &json!(BASE64URL_NOPAD.encode(&key.id)));
    assert!(register(&desk, &Authenticator::new(0xa2), &options, "Ada").is_ok());
    assert_eq!(stored(&desk).get(&ada).unwrap().passkeys.len(), 2);

    // A person and a link another writer added after the desk started are seen.
    let mut elsewhere = People::load(&desk.dir, desk.keys.clone()).unwrap();
    let cy = elsewhere.add("Cy", false, NOW).unwrap();
    let cy_link = elsewhere.create_enrolment(&cy, NOW).unwrap();
    let (who, options) = desk
        .registration_options(Registrant::Enrolment(&cy_link), NOW)
        .unwrap();
    assert_eq!(who.name, "Cy");
    assert!(register(&desk, &Authenticator::new(0xa3), &options, "Cy").is_ok());
    assert_eq!(stored(&desk).get(&ada).unwrap().passkeys.len(), 2);

    let label = credential_label(&key.id);
    assert_eq!(label.len(), "passkey:".len() + 16);
    assert!(!label.contains(&HEXLOWER.encode(&key.id)[..16]));
    assert_eq!(desk.sign_out(&cookie, NOW).unwrap().id, ada);
    assert!(sessions.check(&cookie, NOW).is_none());
    assert!(desk.sign_out(&cookie, NOW).is_none());
}

/// AK-10: options need a live session or a link; a challenge is bound to its person and used once;
/// a credential id registers only once.
#[test]
fn registration_is_bound_to_its_person_and_challenge() {
    let (_dir, desk, ada, link, sessions) = desk();
    assert!(
        desk.registration_options(Registrant::Session("nope"), NOW)
            .is_err()
    );
    let bob = stored(&desk).people[1].id.clone();
    let bob_cookie = sessions.create(&bob, Method::Owner, NOW).unwrap();
    let (_, for_bob) = desk
        .registration_options(Registrant::Session(&bob_cookie), NOW)
        .unwrap();
    let key = Authenticator::new(0xb1);
    // Bob's challenge presented with Ada's handle.
    let (_, cd, att) = key.create(&for_bob, "Bob");
    let ada_handle = HEXLOWER
        .decode(stored(&desk).get(&ada).unwrap().handle.as_bytes())
        .unwrap();
    let swapped = Registration {
        user: &ada_handle,
        client_data_json: &cd,
        attestation_object: &att,
        transports: &[],
        name: "Stolen",
    };
    assert!(desk.register(&swapped, NOW, &|_, _, _| true).is_err());
    // The challenge is gone after the refused attempt.
    assert!(register(&desk, &key, &for_bob, "Bob").is_err());

    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&link), NOW)
        .unwrap();
    assert!(register(&desk, &key, &options, "Ada").is_ok());
    let (_, again) = desk
        .registration_options(Registrant::Session(&bob_cookie), NOW)
        .unwrap();
    assert!(register(&desk, &key, &again, "Bob").is_err());
    assert!(stored(&desk).get(&ada).unwrap().passkeys.len() == 1);
    assert!(stored(&desk).get(&bob).unwrap().passkeys.is_empty());
}

/// AK-41: a passkey sign-in or the owner credential of the last 10 minutes lets a session register
/// another passkey; an older one is refused until the person signs in again, and a session of an
/// identity provider always is.
#[test]
fn another_passkey_needs_a_passkey_sign_in_of_the_last_ten_minutes() {
    let (_dir, desk, ada, link, sessions) = desk();
    let mut key = Authenticator::new(0xe1);
    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&link), NOW)
        .unwrap();
    register(&desk, &key, &options, "Ada").unwrap();
    let (_, cookie) = sign_in(&desk, &mut key).unwrap();
    let ask = |cookie: &str, now| desk.registration_options(Registrant::Session(cookie), now);

    assert!(ask(&cookie, NOW + 599).is_ok());
    let refused = ask(&cookie, NOW + 600).unwrap_err().to_string();
    assert!(refused.contains("the last 10 minutes"), "{refused}");
    // The session itself lives on: only registering asks for a new sign-in.
    assert!(
        sessions
            .check(&cookie, NOW + 600)
            .unwrap()
            .strong(NOW + 600)
    );
    let (_, again) = sign_in_at(&desk, &mut key, NOW + 601).unwrap();
    let (_, options) = ask(&again, NOW + 602).unwrap();
    let second = Authenticator::new(0xe2);
    register_at(&desk, &second, &options, "Ada", NOW + 603).unwrap();

    let owner = sessions.create(&ada, Method::Owner, NOW).unwrap();
    assert!(ask(&owner, NOW + 599).is_ok());
    assert!(ask(&owner, NOW + 600).is_err());
    let provider = Method::Oidc("corp".into());
    let provider = sessions.create(&ada, provider, NOW).unwrap();
    assert!(ask(&provider, NOW).is_err());
    assert_eq!(stored(&desk).get(&ada).unwrap().passkeys.len(), 2);
}

/// AK-44: a registration completes only while the session that started it is live, whatever other
/// sessions the person has; one started with an administrator's code does not hang on a session.
#[test]
fn a_registration_ends_with_the_session_that_started_it() {
    let (_dir, desk, ada, link, sessions) = desk();
    let session = || sessions.create(&ada, Method::Owner, NOW).unwrap();
    let ask = |cookie: &str, now| {
        let who = Registrant::Session(cookie);
        desk.registration_options(who, now).unwrap().1
    };
    let recorded = std::cell::Cell::new(0);
    let refused = |a: &Authenticator, options: &Value, now| {
        let (user, cd, att) = a.create(options, "Ada");
        let r = Registration {
            user: &user,
            client_data_json: &cd,
            attestation_object: &att,
            transports: &[],
            name: "Late",
        };
        let record = |_: &Who, _: &str, _: &str| {
            recorded.set(recorded.get() + 1);
            true
        };
        let e = desk.register(&r, now, &record).unwrap_err().to_string();
        assert!(e.contains("is over"), "{e}");
    };
    let key = Authenticator::new(0xe5);

    let signed_out = session();
    let options = ask(&signed_out, NOW);
    let other = session();
    assert_eq!(desk.sign_out(&signed_out, NOW).unwrap().id, ada);
    refused(&key, &options, NOW + 1);
    assert!(sessions.check(&other, NOW + 1).is_some(), "another session");
    // The refused attempt used the challenge up.
    assert!(register(&desk, &key, &options, "Ada").is_err());

    let options = ask(&other, NOW + 1);
    let by_code = desk
        .registration_options(Registrant::Enrolment(&link), NOW + 1)
        .unwrap()
        .1;
    assert_eq!(sessions.end_person(&ada, None), 1);
    refused(&key, &options, NOW + 2);

    let live = session();
    let options = ask(&live, NOW + 2);
    assert_eq!(recorded.get(), 0, "no `ok` record");
    assert!(stored(&desk).get(&ada).unwrap().passkeys.is_empty());

    register_at(&desk, &key, &options, "Ada", NOW + 3).unwrap();
    let second = Authenticator::new(0xe6);
    register_at(&desk, &second, &by_code, "Ada", NOW + 3).unwrap();
    assert_eq!(stored(&desk).get(&ada).unwrap().passkeys.len(), 2);
}

/// AK-42: nobody is locked out. A person without a passkey, refused with a provider's session,
/// gets the first one with an administrator's code; so does a person whose only passkey is marked
/// as possibly copied.
#[test]
fn a_person_without_a_usable_passkey_enrols_with_a_code() {
    let (_dir, desk, ada, link, sessions) = desk();
    let provider = Method::Oidc("corp".into());
    let cookie = sessions.create(&ada, provider, NOW).unwrap();
    assert!(
        desk.registration_options(Registrant::Session(&cookie), NOW)
            .is_err()
    );
    let mut first = Authenticator::new(0xf1);
    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&link), NOW)
        .unwrap();
    register(&desk, &first, &options, "Ada").unwrap();
    first.counter = 6;
    sign_in(&desk, &mut first).unwrap();

    first.counter = 3;
    assert!(sign_in(&desk, &mut first).is_err());
    first.counter = 50;
    assert!(sign_in(&desk, &mut first).is_err(), "marked");
    let code = stored(&desk).create_enrolment(&ada, NOW).unwrap();
    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&code), NOW)
        .unwrap();
    let mut second = Authenticator::new(0xf2);
    register(&desk, &second, &options, "Ada").unwrap();
    let (who, cookie) = sign_in(&desk, &mut second).unwrap();
    assert_eq!(who.id, ada);
    assert!(sessions.check(&cookie, NOW).unwrap().may_register(NOW));
}

/// AK-12: a counter that does not increase refuses the sign-in and marks the passkey, which then
/// refuses every later sign-in; no session is created.
#[test]
fn a_copied_passkey_is_marked_and_refused() {
    let (_dir, desk, _ada, link, _sessions) = desk();
    let mut key = Authenticator::new(0xc1);
    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&link), NOW)
        .unwrap();
    register(&desk, &key, &options, "Ada").unwrap();
    key.counter = 6;
    sign_in(&desk, &mut key).unwrap();
    key.counter = 3;
    assert!(sign_in(&desk, &mut key).is_err());
    key.counter = 50;
    let refused = sign_in(&desk, &mut key).unwrap_err();
    assert!(refused.to_string().contains("possibly copied"), "{refused}");
}

/// AK-13 (behaviour 25): more than 10 sign-in starts a minute from one address are refused; an
/// unknown credential is refused without a session.
#[test]
fn sign_in_starts_are_limited_and_unknown_keys_refused() {
    let (_dir, desk, _ada, _link, _sessions) = desk();
    let mut stranger = Authenticator::new(0xd1);
    assert!(sign_in(&desk, &mut stranger).is_err());
    assert!(
        desk.sign_in_json(&json!({"id": "not base64!"}), NOW)
            .is_err()
    );
    assert!(
        desk.register_json(&json!({"user": "AAAA"}), NOW, &|_, _, _| true)
            .is_err()
    );
    for _ in 1..10 {
        desk.sign_in_options("192.0.2.9", NOW).unwrap();
    }
    desk.sign_in_options("192.0.2.9", NOW).unwrap();
    assert!(desk.sign_in_options("192.0.2.9", NOW).is_err());
    assert!(desk.sign_in_options("192.0.2.9", NOW + 61).is_ok());
}

/// Behaviours 13 and 32: the entry is written before the passkey is stored; without it the passkey
/// is not kept and cannot sign in, and a passkey that cannot be stored is recorded as `failed`.
#[test]
fn no_passkey_is_stored_without_its_audit_entry() {
    let (dir, desk, ada, link, sessions) = desk();
    let mut key = Authenticator::new(0xe1);
    let b = |x: &[u8]| BASE64URL_NOPAD.encode(x);
    let page = |key: &Authenticator, options: &Value| {
        let (user, cd, att) = key.create(options, "Ada");
        json!({"user": b(&user), "clientDataJSON": b(&cd), "attestationObject": b(&att)})
    };
    let on_disk = || {
        let people = People::load(dir.path(), desk.keys.clone()).unwrap();
        people.get(&ada).unwrap().passkeys.len()
    };
    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&link), NOW)
        .unwrap();
    let refused = desk.register_json(&page(&key, &options), NOW, &|_, _, _| false);
    let refused = refused.unwrap_err();
    assert!(matches!(refused, IdentityError::Io(_)), "{refused}");
    assert_eq!(on_disk(), 0);
    assert!(sign_in(&desk, &mut key).is_err());

    // The entry comes first: when it is written, the passkey is not on disk yet.
    let cookie = sessions.create(&ada, Method::Owner, NOW).unwrap();
    let (_, options) = desk
        .registration_options(Registrant::Session(&cookie), NOW)
        .unwrap();
    let entries = std::cell::RefCell::new(Vec::new());
    let record = |who: &Who, label: &str, outcome: &str| {
        entries
            .borrow_mut()
            .push(format!("{} {label} {outcome} stored={}", who.id, on_disk()));
        true
    };
    desk.register_json(&page(&key, &options), NOW, &record)
        .unwrap();
    let label = credential_label(&key.id);
    assert_eq!(*entries.borrow(), [format!("{ada} {label} ok stored=0")]);
    assert_eq!(on_disk(), 1);
    assert!(sign_in(&desk, &mut key).is_ok());

    // The store cannot be written after the entry: a second entry says so.
    let (_, options) = desk
        .registration_options(Registrant::Session(&cookie), NOW)
        .unwrap();
    let (file, aside) = (dir.path().join("people.bin"), dir.path().join("aside"));
    let second = Authenticator::new(0xe2);
    let outcomes = std::cell::RefCell::new(Vec::new());
    let blocks = |_: &Who, _: &str, outcome: &str| {
        if outcome == "ok" {
            std::fs::rename(&file, &aside).unwrap();
            std::fs::create_dir_all(file.join("in the way")).unwrap();
        }
        outcomes.borrow_mut().push(outcome.to_owned());
        true
    };
    assert!(
        desk.register_json(&page(&second, &options), NOW, &blocks)
            .is_err()
    );
    std::fs::remove_dir_all(&file).unwrap();
    std::fs::rename(&aside, &file).unwrap();
    assert_eq!(*outcomes.borrow(), ["ok", "failed"]);
    assert_eq!(on_disk(), 1);
}

/// The answer of `a` to `options`, as the page sends it.
fn answer(a: &mut Authenticator, options: &Value) -> Value {
    let (cd, ad, sig) = a.get(options);
    let b = |x: &[u8]| BASE64URL_NOPAD.encode(x);
    json!({"id": b(&a.id), "clientDataJSON": b(&cd), "authenticatorData": b(&ad),
           "signature": b(&sig)})
}

/// `SPEC-0323` AK-80: only a new answer of the person's own passkey, asked for by this sign-in and
/// for this room, releases it.
#[test]
fn a_release_needs_a_new_answer_for_this_sign_in_and_room() {
    let (_dir, desk, ada, link, sessions) = desk();
    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&link), NOW)
        .unwrap();
    let mut a = Authenticator::new(1);
    register(&desk, &a, &options, "Ada").unwrap();
    let carol = stored(&desk).add("Carol", false, NOW).unwrap();
    let code = stored(&desk).create_enrolment(&carol, NOW).unwrap();
    let (_, options) = desk
        .registration_options(Registrant::Enrolment(&code), NOW)
        .unwrap();
    let mut b = Authenticator::new(2);
    register(&desk, &b, &options, "Carol").unwrap();

    let (_, cookie) = sign_in(&desk, &mut a).unwrap();
    let laptop = SessionRef::of(&cookie);
    let (_, phone_cookie) = sign_in(&desk, &mut a).unwrap();
    let phone = SessionRef::of(&phone_cookie);
    let ask = |s: &SessionRef, room: &str| desk.release_options(s, room, NOW).unwrap();
    let check = |s: &SessionRef, room: &str, v: &Value, now: u64| {
        desk.release_json(s, room, v, now)
            .map_err(|e| e.to_string())
    };
    let why = |r: Result<(Who, String), String>, what: &str| {
        let e = r.unwrap_err();
        assert!(e.contains(what), "{e}");
    };

    let good = answer(&mut a, &ask(&laptop, "r1"));
    let (who, label) = check(&laptop, "r1", &good, NOW).unwrap();
    assert_eq!((who.id, label), (ada.clone(), credential_label(&a.id)));
    why(check(&laptop, "r1", &good, NOW), "unknown or was used");

    // Of another sign-in of hers, for another room; both are used up by the attempt.
    let other = "another ceremony";
    let v = answer(&mut a, &ask(&phone, "r1"));
    why(check(&laptop, "r1", &v, NOW), other);
    why(check(&phone, "r1", &v, NOW), "unknown or was used");
    let v = answer(&mut a, &ask(&laptop, "r2"));
    why(check(&laptop, "r1", &v, NOW), other);
    // The sign-in ceremony releases nothing, and a release signs nobody in.
    let v = answer(&mut a, &desk.sign_in_options("192.0.2.9", NOW).unwrap());
    why(check(&laptop, "r1", &v, NOW), other);
    let v = answer(&mut a, &ask(&laptop, "r1"));
    let e = desk.sign_in_json(&v, NOW).unwrap_err().to_string();
    assert!(e.contains(other), "{e}");
    // Too late, and another person's passkey.
    let v = answer(&mut a, &ask(&laptop, "r1"));
    why(check(&laptop, "r1", &v, NOW + 300), "the challenge expired");
    let v = answer(&mut b, &ask(&laptop, "r1"));
    why(check(&laptop, "r1", &v, NOW), "belongs to another person");

    // A sign-in without a passkey, and one that ended while the browser asked.
    let weak = sessions
        .create(&ada, Method::Oidc("corp".into()), NOW)
        .unwrap();
    assert!(
        desk.release_options(&SessionRef::of(&weak), "r1", NOW)
            .is_err()
    );
    let v = answer(&mut a, &ask(&phone, "r1"));
    assert!(sessions.end(&phone_cookie));
    why(check(&phone, "r1", &v, NOW), "the sign-in is over");
    assert!(desk.release_options(&phone, "r1", NOW).is_err());

    // Asking without end is refused; the other challenges of the server are safe from it.
    let asked = (0..20)
        .filter(|_| desk.release_options(&laptop, "r1", NOW).is_ok())
        .count();
    assert!(asked < 10, "{asked}");
}
