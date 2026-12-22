//! `SPEC-0385` AK-8 and the people store's rollback check (AK-21).

use std::sync::Arc;

use serde_json::{Map, json};

use super::*;
use crate::MemoryProvider;

const NOW: u64 = 1_900_000_000;

fn identity(sub: &str, email: &str, verified: bool, claims: serde_json::Value) -> Identity {
    let mut c: Map<String, Value> = claims.as_object().cloned().unwrap_or_default();
    c.insert("sub".into(), json!(sub));
    Identity {
        iss: "https://issuer.test".into(),
        sub: sub.into(),
        name: None,
        email: Some(email.into()),
        email_verified: verified,
        claims: c,
    }
}

fn store() -> (tempfile::TempDir, KeyRing) {
    (
        tempfile::tempdir().unwrap(),
        KeyRing::new(Arc::new(MemoryProvider::default())),
    )
}

#[test]
fn rules_admit_exactly_whom_they_name() {
    let ada = identity(
        "s-ada",
        "ada@Corp.test",
        true,
        json!({"tid": "t1", "groups": ["dev", "ops"]}),
    );
    let unverified = identity("s-eve", "eve@corp.test", false, json!({"tid": "t1"}));
    let other_tenant = identity("s-mal", "mal@corp.test", true, json!({"tid": "t2"}));
    let domains = Rule::EmailDomains {
        domains: vec!["corp.test".into()],
        tenant: Some(("tid".into(), "t1".into())),
    };
    assert!(domains.admits(&ada));
    assert!(!domains.admits(&unverified));
    assert!(!domains.admits(&other_tenant));
    assert!(Rule::Subjects(vec!["s-ada".into()]).admits(&ada));
    assert!(!Rule::Subjects(vec!["s-ada".into()]).admits(&other_tenant));
    assert!(
        Rule::Claim {
            name: "groups".into(),
            value: "ops".into()
        }
        .admits(&ada)
    );
    assert!(
        !Rule::Claim {
            name: "groups".into(),
            value: "admin".into()
        }
        .admits(&ada)
    );
    assert!(
        !Rule::Claim {
            name: "tid".into(),
            value: "t1".into()
        }
        .admits(&other_tenant)
    );
}

#[test]
fn admission_creates_records_only_for_admitted_people() {
    let (dir, keys) = store();
    let mut people = People::load(dir.path(), keys.clone()).unwrap();
    let ada = identity("s-ada", "ada@corp.test", true, json!({}));
    let err = people.admit(&ada, &[], NOW).unwrap_err();
    assert!(err.to_string().contains("no membership rule"), "{err}");
    assert!(people.people.is_empty() && !dir.path().join("people.bin").exists());

    let rules = [Rule::Subjects(vec!["s-ada".into()])];
    let id = people.admit(&ada, &rules, NOW).unwrap();
    assert!(id.starts_with("prs_") && id.len() == 30, "{id}");
    assert_eq!(
        people.admit(&ada, &rules, NOW + 1).unwrap(),
        id,
        "same identity, same person"
    );
    assert_eq!(people.people.len(), 1);
    let reloaded = People::load(dir.path(), keys.clone()).unwrap();
    assert_eq!(reloaded.get(&id).unwrap().name, "ada@corp.test");
    let bytes = std::fs::read(dir.path().join("people.bin")).unwrap();
    assert!(
        !bytes.windows(8).any(|w| w == b"corp.tes"),
        "encrypted at rest"
    );

    people.remove(&id, NOW + 2).unwrap();
    assert!(
        people
            .admit(&ada, &rules, NOW + 3)
            .unwrap_err()
            .to_string()
            .contains("removed")
    );
}

#[test]
fn passkeys_belong_to_one_active_person_and_old_stores_are_refused() {
    let (dir, keys) = store();
    let mut people = People::load(dir.path(), keys.clone()).unwrap();
    let id = people.add("Ada", true, NOW).unwrap();
    let old = std::fs::read(dir.path().join("people.bin")).unwrap();
    let cred = Credential {
        id: vec![5; 16],
        alg: -7,
        key: vec![4; 65],
        counter: 0,
        backup_eligible: true,
        backed_up: false,
    };
    let p = people.people.iter_mut().find(|p| p.id == id).unwrap();
    p.passkeys
        .push(Passkey::new(&cred, "laptop", &["usb".into()], NOW));
    people.save().unwrap();
    assert!(people.credential_taken(&[5; 16]));
    assert_eq!(
        people
            .by_credential(&[5; 16])
            .unwrap()
            .1
            .credential()
            .unwrap(),
        cred
    );
    people
        .update_passkey(&id, &[5; 16], |k| k.cloned = true)
        .unwrap();
    assert!(People::load(dir.path(), keys.clone()).unwrap().people[0].passkeys[0].cloned);
    people.remove(&id, NOW).unwrap();
    assert!(
        people.by_credential(&[5; 16]).is_none(),
        "a removed person signs in with nothing"
    );

    std::fs::write(dir.path().join("people.bin"), old).unwrap();
    assert!(matches!(
        People::load(dir.path(), keys),
        Err(IdentityError::Rollback(_))
    ));
}

#[test]
fn enrolment_links_work_once_for_their_person_and_for_a_day() {
    let (dir, keys) = store();
    let mut people = People::load(dir.path(), keys.clone()).unwrap();
    let ada = people.add("Ada", false, NOW).unwrap();
    let bob = people.add("Bob", false, NOW).unwrap();
    assert!(people.create_enrolment("prs_nobody", NOW).is_err());

    let link = people.create_enrolment(&ada, NOW).unwrap();
    assert_eq!(link.len(), 43);
    let bytes = std::fs::read(dir.path().join("people.bin")).unwrap();
    assert!(!bytes.windows(16).any(|w| w == &link.as_bytes()[..16]));
    let reloaded = People::load(dir.path(), keys.clone()).unwrap();
    assert_eq!(reloaded.enrolments.len(), 1);
    assert_ne!(
        reloaded.enrolments[0].digest, *link,
        "only the digest is kept"
    );
    assert_eq!(
        people.use_enrolment(&link, NOW + 10).unwrap(),
        ada,
        "it names only its person"
    );
    let used = people
        .use_enrolment(&link, NOW + 11)
        .unwrap_err()
        .to_string();
    assert!(used.contains("unknown or was used"), "{used}");

    let late = people.create_enrolment(&bob, NOW).unwrap();
    let err = people
        .use_enrolment(&late, NOW + ENROLMENT_SECONDS)
        .unwrap_err()
        .to_string();
    assert!(err.contains("expired"), "{err}");
    assert!(
        people.use_enrolment(&late, NOW).is_err(),
        "an expired link is gone too"
    );

    let removed = people.create_enrolment(&bob, NOW).unwrap();
    people.remove(&bob, NOW).unwrap();
    assert!(people.use_enrolment(&removed, NOW).is_err());
    assert!(people.use_enrolment("made-up", NOW).is_err());
}

#[test]
fn a_marked_passkey_refuses_every_later_sign_in() {
    let (dir, keys) = store();
    let mut people = People::load(dir.path(), keys).unwrap();
    let id = people.add("Ada", false, NOW).unwrap();
    let cred = Credential {
        id: vec![7; 16],
        alg: -8,
        key: vec![1; 32],
        counter: 3,
        backup_eligible: false,
        backed_up: false,
    };
    people.people[0]
        .passkeys
        .push(Passkey::new(&cred, "key", &[], NOW));
    assert!(
        people.sign_in_credential(&[8; 16]).is_err(),
        "unknown passkey"
    );
    let (p, c) = people.sign_in_credential(&[7; 16]).unwrap();
    assert_eq!((p.id.as_str(), c.counter), (id.as_str(), 3));

    people
        .record_sign_in(&id, &[7; 16], &Ok(9), NOW + 5)
        .unwrap();
    assert_eq!(people.people[0].passkeys[0].counter, 9);
    assert_eq!(people.people[0].passkeys[0].last_used, NOW + 5);
    let other = SignInRefused {
        error: IdentityError::Refused("x".into()),
        cloned: false,
    };
    people
        .record_sign_in(&id, &[7; 16], &Err(other), NOW)
        .unwrap();
    assert!(!people.people[0].passkeys[0].cloned);
    let cloned = SignInRefused {
        error: IdentityError::Refused("x".into()),
        cloned: true,
    };
    people
        .record_sign_in(&id, &[7; 16], &Err(cloned), NOW)
        .unwrap();
    let err = people.sign_in_credential(&[7; 16]).unwrap_err().to_string();
    assert!(err.contains("possibly copied"), "{err}");

    people.remove_passkey(&id, &[7; 16], NOW).unwrap();
    assert!(people.sign_in_credential(&[7; 16]).is_err());
    assert!(people.remove_passkey(&id, &[7; 16], NOW).is_err());
}

/// SPEC-0385 behaviour 28: a rule change takes effect at the next sign-in, also for someone who has
/// a record; a provider's name is stored without control characters and not longer than 128.
#[test]
fn someone_the_rules_no_longer_admit_is_refused() {
    let (dir, keys) = store();
    let mut people = People::load(dir.path(), keys).unwrap();
    let ada = identity("s-ada", "ada@corp.test", true, json!({"groups": ["ide"]}));
    let group = |value: &str| {
        [Rule::Claim {
            name: "groups".into(),
            value: value.into(),
        }]
    };
    let id = people.admit(&ada, &group("ide"), NOW).unwrap();
    for rules in [&group("admins")[..], &[]] {
        let err = people.admit(&ada, rules, NOW + 1).unwrap_err().to_string();
        assert!(err.contains("no membership rule"), "{err}");
    }
    assert_eq!(people.admit(&ada, &group("ide"), NOW + 2).unwrap(), id);

    let mut eve = identity("s-eve", "eve@corp.test", true, json!({"groups": ["ide"]}));
    eve.name = Some(format!("Eve\n{}", "x".repeat(200)));
    let id = people.admit(&eve, &group("ide"), NOW).unwrap();
    let name = &people.get(&id).unwrap().name;
    assert!(
        name.starts_with("Evex") && name.chars().count() == 128,
        "{name}"
    );
}
