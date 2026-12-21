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
