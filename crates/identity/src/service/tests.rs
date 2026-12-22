//! `SPEC-0385` AK-30: what the MCP tools read and do, and what they never show.

use std::sync::Arc;

use super::*;
use crate::MemoryProvider;
use crate::people::Passkey;
use crate::sessions::Method;

const DAY: u64 = 86_400;
const NOW: u64 = 1_000 * DAY;

fn passkey(id: &str, cloned: bool) -> Passkey {
    Passkey {
        id: id.into(),
        alg: -7,
        key: "04".into(),
        counter: 0,
        backup: (false, false),
        name: "marker-passkey-name".into(),
        created: NOW,
        last_used: NOW,
        cloned,
        transports: Vec::new(),
    }
}

fn setup() -> (tempfile::TempDir, Identity, Arc<Sessions>) {
    let dir = tempfile::tempdir().unwrap();
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let root = dir.path().join("identity");
    let mut people = People::load(&root, keys.clone()).unwrap();
    let ada = people.add("Ada Marker", true, NOW).unwrap();
    let bob = people.add("Bob Marker", false, NOW).unwrap();
    let gone = people.add("Gone Marker", false, NOW).unwrap();
    for (person, keys) in [
        (&ada, vec![passkey("aa01", false), passkey("aa02", true)]),
        (&bob, vec![passkey("bb01", false)]),
        (&gone, vec![passkey("cc01", true)]),
    ] {
        let p = people.people.iter_mut().find(|p| &p.id == person).unwrap();
        p.passkeys = keys;
    }
    people.remove(&gone, NOW).unwrap();
    people.save().unwrap();
    let sessions = Arc::new(Sessions::default());
    sessions
        .create(&ada, Method::Passkey(vec![0xaa, 1]), NOW)
        .unwrap();
    sessions
        .create(&bob, Method::Oidc("corp".into()), NOW)
        .unwrap();
    sessions
        .create(&bob, Method::Oidc("corp".into()), NOW)
        .unwrap();
    let identity = Identity::new(&root, keys, sessions.clone());
    (dir, identity, sessions)
}

#[test]
fn the_status_counts_and_names_no_one() {
    let (_dir, id, _sessions) = setup();
    id.set_providers(vec![ProviderInfo {
        id: "corp".into(),
        issuer: "https://idp.test".into(),
        state: "ready".into(),
        last_discovery: Some(NOW),
    }]);
    id.record("agent:test", "mcp.identity_status", "", "ok", NOW)
        .unwrap();
    assert!(id.verify(None, NOW).unwrap().intact);
    let s = id.status(NOW).unwrap();
    assert_eq!(
        (s.people, s.passkeys, s.passkeys_possibly_cloned),
        (2, 3, 1)
    );
    assert_eq!(s.sessions.get("oidc"), Some(&2));
    assert_eq!(s.sessions.get("passkey"), Some(&1));
    assert_eq!(
        (s.kek_version, s.kek_age_days, s.last_rotation),
        (1, 0, None)
    );
    assert!(s.audit.as_ref().is_some_and(|(t, v)| *t == NOW && v.intact));
    let text = serde_json::to_string(&s).unwrap();
    for secret in [
        "prs_",
        "Marker",
        "aa01",
        "aa02",
        "bb01",
        "marker-passkey-name",
    ] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    assert!(text.contains("https://idp.test"));
    let later = id.status(NOW + 3 * DAY).unwrap();
    assert_eq!(later.kek_age_days, 3);
    assert!(
        later.sessions.is_empty(),
        "sessions past their limits are not counted"
    );
}

#[test]
fn queries_filter_newest_first_and_stop_at_the_limit() {
    let (_dir, id, _sessions) = setup();
    for (i, (actor, action, outcome)) in [
        ("person:a", "signin.passkey", "ok"),
        ("person:b", "signin.oidc", "refused"),
        ("agent:x", "mcp.audit_query", "ok"),
        ("person:a", "signout", "ok"),
    ]
    .into_iter()
    .enumerate()
    {
        id.record(actor, action, "t", outcome, NOW + i as u64)
            .unwrap();
    }
    let seqs = |q: Query| -> Vec<u64> { id.query(&q).unwrap().iter().map(|r| r.seq).collect() };
    assert_eq!(seqs(Query::default()), [4, 3, 2, 1]);
    let signin = || Some("signin.".to_string());
    assert_eq!(
        seqs(Query {
            action: signin(),
            ..Query::default()
        }),
        [2, 1]
    );
    assert_eq!(
        seqs(Query {
            action: Some("signin".into()),
            ..Query::default()
        }),
        Vec::<u64>::new()
    );
    assert_eq!(
        seqs(Query {
            actor: Some("person:a".into()),
            ..Query::default()
        }),
        [4, 1]
    );
    assert_eq!(
        seqs(Query {
            outcome: Some("refused".into()),
            ..Query::default()
        }),
        [2]
    );
    assert_eq!(
        seqs(Query {
            since: Some(NOW + 1),
            until: Some(NOW + 2),
            ..Query::default()
        }),
        [3, 2]
    );
    assert_eq!(
        seqs(Query {
            limit: Some(1),
            ..Query::default()
        }),
        [4]
    );
    for i in 0..QUERY_LIMIT as u64 {
        id.record("system", "x", "", "ok", NOW + 10 + i).unwrap();
    }
    assert_eq!(
        seqs(Query {
            limit: Some(10_000),
            ..Query::default()
        })
        .len(),
        QUERY_LIMIT
    );
}

#[test]
fn a_rotation_on_request_is_counted_and_the_data_still_opens() {
    let (_dir, id, _sessions) = setup();
    id.record("system", "x", "", "ok", NOW).unwrap();
    assert_eq!(id.rotate(NOW + DAY).unwrap(), 2);
    let s = id.status(NOW + 2 * DAY).unwrap();
    assert_eq!(
        (s.kek_version, s.kek_age_days, s.last_rotation),
        (2, 1, Some(NOW + DAY))
    );
    assert_eq!(s.people, 2);
    id.record("system", "y", "", "ok", NOW + 2 * DAY).unwrap();
    assert!(id.verify(None, NOW + 2 * DAY).unwrap().intact);
}

/// SPEC-0385 AK-37 (behaviours 16, 17, 22): the sessions of a passkey marked as copied, of a person
/// who is removed, lost a passkey or is no longer an administrator end with the next review,
/// whoever changed the store; the others stay. A store that cannot be read ends them all.
#[test]
fn a_change_of_the_people_store_ends_the_sessions_it_no_longer_carries() {
    let (dir, id, sessions) = setup();
    let root = dir.path().join("identity");
    let people = || People::load(&root, id.keys.clone()).unwrap();
    let of = |name: &str| {
        let people = people();
        let p = people.people.iter().find(|p| p.name.starts_with(name));
        p.unwrap().id.clone()
    };
    let (ada, bob) = (of("Ada"), of("Bob"));
    sessions.retain(|_| false);
    let at = |who: &str, method: Method, at: u64| sessions.create(who, method, at).unwrap();
    let sign_in = |who: &str, method: Method| at(who, method, NOW);
    let live = |cookie: &str| {
        id.review_sessions();
        sessions.check(cookie, NOW).is_some()
    };
    let key = |n: u8| Method::Passkey(vec![0xaa, n]);
    let mut store = people();
    let aa03 = passkey("aa03", false);
    let p = store.people.iter_mut().find(|p| p.id == ada).unwrap();
    p.passkeys.push(aa03);
    store.save().unwrap();

    let (one, three) = (sign_in(&ada, key(1)), sign_in(&ada, key(3)));
    let copied = sign_in(&ada, key(2));
    let bobs = sign_in(&bob, Method::Oidc("corp".into()));
    assert!(live(&one) && live(&three) && live(&bobs));
    assert!(!live(&copied), "marked as copied");

    people().remove_passkey(&ada, &[0xaa, 1], NOW).unwrap();
    assert!(!live(&one));
    assert!(!live(&three), "the lost device may hold it");
    assert!(live(&bobs));
    let three = at(&ada, key(3), NOW + 1);
    assert!(live(&three));

    people().set_admin(&ada, true, NOW + 1).unwrap();
    assert!(live(&three));
    people().set_admin(&ada, false, NOW + 1).unwrap();
    assert!(!live(&three), "no longer an administrator");
    let again = at(&ada, key(3), NOW + 2);
    assert!(live(&again));

    people().remove(&bob, NOW).unwrap();
    assert!(!live(&bobs));
    assert!(live(&again));

    std::fs::write(root.join("people.bin"), b"damaged").unwrap();
    assert!(!live(&again));
}

/// AK-33: a person and their code are recorded before they exist, without the code; without the
/// entry nothing changes; the code works once, for its person, and only for its time.
#[test]
fn people_and_codes_are_made_only_with_their_audit_entry() {
    let (_dir, id, _sessions) = setup();
    let entries = std::cell::RefCell::new(Vec::new());
    let count = || id.people().unwrap().people.len();
    let record = |target: &str, outcome: &str| {
        let line = format!("{target} {outcome} {}", count());
        entries.borrow_mut().push(line);
        true
    };
    let unwritable = |_: &str, _: &str| false;
    let before = count();
    assert!(id.add_person("Cy", NOW, &unwritable).is_err());
    assert_eq!(count(), before);
    for name in ["", "  ", "Cy\u{1b}[2J", "a\nb", &"x".repeat(129)] {
        assert!(id.add_person(name, NOW, &record).is_err(), "{name:?}");
    }
    assert!(entries.borrow().is_empty());
    let cy = id.add_person(" Cy ", NOW, &record).unwrap();
    let target = format!("person:{cy} (Cy)");
    assert_eq!(*entries.borrow(), [format!("{target} ok {before}")]);
    assert!(!id.people().unwrap().get(&cy).unwrap().admin);

    let codes = || id.people().unwrap().enrolments.len();
    assert!(id.enrolment(&cy, 60, NOW, &unwritable).is_err());
    assert!(id.enrolment("prs_nobody", 60, NOW, &record).is_err());
    assert_eq!(codes(), 0);
    let code = id.enrolment(&cy, 60, NOW, &record).unwrap();
    let late = id.enrolment(&cy, 60, NOW, &record).unwrap();
    assert!(!entries.borrow().join("\n").contains(code.as_str()));
    let mut people = id.people().unwrap();
    assert_eq!(people.use_enrolment(&code, NOW + 59).unwrap(), cy);
    assert!(people.use_enrolment(&code, NOW + 59).is_err());
    assert!(people.use_enrolment(&late, NOW + 60).is_err());

    // A code nobody could be shown is taken back, recorded or not.
    let lost = id.enrolment(&cy, 60, NOW, &record).unwrap();
    id.withdraw_enrolment(&lost, NOW, &unwritable).unwrap();
    assert_eq!(codes(), 0);
}

/// AK-40: a passkey and a person are removed with their entry first, and also without it; the only
/// usable passkey goes only when that is said.
#[test]
fn a_passkey_or_person_is_removed_and_the_only_passkey_not_by_accident() {
    let (_dir, id, _sessions) = setup();
    let entries = std::cell::RefCell::new(Vec::new());
    let keys = |who: &str| id.people().unwrap().get(who).unwrap().passkeys.len();
    let of = |name: &str| {
        let people = id.people().unwrap();
        let p = people.people.iter().find(|p| p.name.starts_with(name));
        p.unwrap().clone()
    };
    let (ada, bob) = (of("Ada"), of("Bob"));
    let record = |target: &str, outcome: &str| {
        let line = format!("{target} {outcome} {}", keys(&ada.id));
        entries.borrow_mut().push(line);
        true
    };
    let unwritable = |_: &str, _: &str| false;
    let remove = |who: &str, label: &str, last: bool| {
        let done = id.remove_passkey(who, label, last, NOW, &record);
        done.map(|(_, left)| left).map_err(|e| e.to_string())
    };
    let (good, copied) = (ada.passkeys[0].label(), ada.passkeys[1].label());
    // The other one is marked as copied and lets nobody in.
    assert!(remove(&ada.id, &good, false).unwrap_err().contains("only"));
    assert!(remove(&bob.id, &good, true).is_err(), "not Bob's");
    assert!(remove("prs_nobody", &good, true).is_err());
    assert!(entries.borrow().is_empty());
    assert_eq!(remove(&ada.id, &copied, false), Ok(true));
    let target = format!("person:{} (Ada Marker)", ada.id);
    assert_eq!(*entries.borrow(), [format!("{target} {copied} ok 2")]);
    assert_eq!(remove(&ada.id, &good, true), Ok(false));
    assert_eq!(keys(&ada.id), 0);

    let gone = id.remove_person(&bob.id, NOW, &unwritable).unwrap();
    assert_eq!(gone.id, bob.id);
    assert!(!of("Bob").active);
    assert!(id.remove_person(&bob.id, NOW, &record).is_err());
}
