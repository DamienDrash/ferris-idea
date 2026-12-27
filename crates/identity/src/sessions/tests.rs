//! `SPEC-0385` AK-14 to AK-18 (the session side; closing live connections is the caller's).

use super::*;

const NOW: u64 = 1_900_000_000;

#[test]
fn cookies_are_hashed_fresh_and_limited() {
    let s = Sessions::default();
    let c = s.create("prs_a", Method::Oidc("corp".into()), NOW).unwrap();
    assert_eq!(c.len(), 43);
    assert_eq!(
        set_cookie(&c),
        format!(
            "__Host-ferris-sid={}; Secure; HttpOnly; SameSite=Strict; Path=/",
            *c
        )
    );
    assert!(
        !s.live
            .lock()
            .unwrap()
            .keys()
            .any(|k| k.contains(c.as_str())),
        "only the hash is kept"
    );
    let again = s.create("prs_a", Method::Oidc("corp".into()), NOW).unwrap();
    assert_ne!(*c, *again, "a sign-in makes a new id");

    assert!(s.check(&c, NOW + IDLE_SECONDS - 1).is_some());
    assert!(
        s.check(&c, NOW + 2 * IDLE_SECONDS - 2).is_some(),
        "activity keeps it alive"
    );
    assert!(s.check(&c, NOW + 3 * IDLE_SECONDS).is_none(), "idle limit");
    let mut t = NOW;
    let long = s.create("prs_b", Method::Owner, t).unwrap();
    while t + IDLE_SECONDS / 2 < NOW + ABSOLUTE_SECONDS {
        t += IDLE_SECONDS / 2;
        assert!(s.check(&long, t).is_some());
    }
    assert!(
        s.check(&long, NOW + ABSOLUTE_SECONDS).is_none(),
        "absolute limit"
    );
    assert!(s.check("made-up", NOW).is_none());

    let first = s.create("prs_c", Method::Owner, NOW).unwrap();
    for i in 1..PER_PERSON as u64 {
        s.create("prs_c", Method::Owner, NOW + i).unwrap();
    }
    assert!(s.check(&first, NOW + 20).is_some());
    s.create("prs_c", Method::Owner, NOW + 30).unwrap();
    assert!(
        s.check(&first, NOW + 31).is_none(),
        "the 17th ends the oldest"
    );
}

#[test]
fn ending_by_sign_out_person_and_passkey() {
    let s = Sessions::default();
    let a1 = s.create("prs_a", Method::Passkey(vec![1]), NOW).unwrap();
    let a2 = s.create("prs_a", Method::Passkey(vec![2]), NOW).unwrap();
    let a3 = s.create("prs_a", Method::Oidc("corp".into()), NOW).unwrap();
    let b = s.create("prs_b", Method::Passkey(vec![1]), NOW).unwrap();
    assert!(s.end(&a3));
    assert!(!s.end(&a3));
    assert_eq!(s.end_person("prs_a", Some(&[1])), 1);
    assert!(s.check(&a1, NOW).is_none() && s.check(&a2, NOW).is_some());
    assert!(
        s.check(&b, NOW).is_some(),
        "another person's passkey session stays"
    );
    assert_eq!(s.end_person("prs_a", None), 1);
    assert!(s.check(&a2, NOW).is_none());
}

#[test]
fn a_person_may_while_one_of_their_sessions_does() {
    let s = Sessions::default();
    assert!(!s.may("prs_a", "view", NOW));
    s.create("prs_a", Method::Oidc("corp".into()), NOW).unwrap();
    assert!(s.may("prs_a", "view", NOW) && !s.may("prs_a", "run", NOW));
    let strong = s.create("prs_a", Method::Passkey(vec![1]), NOW).unwrap();
    assert!(s.may("prs_a", "run", NOW) && !s.may("prs_b", "run", NOW));
    s.end(&strong);
    assert!(!s.may("prs_a", "run", NOW));
}

#[test]
fn runner_and_admin_need_a_recent_passkey_sign_in() {
    let s = Sessions::default();
    let oidc = s
        .check(
            &s.create("p", Method::Oidc("corp".into()), NOW).unwrap(),
            NOW,
        )
        .unwrap();
    let pk = s
        .check(&s.create("p", Method::Passkey(vec![9]), NOW).unwrap(), NOW)
        .unwrap();
    let owner = s
        .check(&s.create("p", Method::Owner, NOW).unwrap(), NOW)
        .unwrap();
    for role in ["viewer", "commenter", "editor"] {
        assert_eq!(oidc.cap_role(role, NOW), role);
    }
    assert_eq!(oidc.cap_role("runner", NOW), "editor");
    assert_eq!(oidc.cap_role("admin", NOW), "editor");
    assert_eq!(pk.cap_role("admin", NOW), "admin");
    assert_eq!(
        pk.cap_role("runner", NOW + STRONG_SECONDS),
        "editor",
        "strong for 12 hours"
    );
    assert_eq!(owner.cap_role("admin", NOW + STRONG_SECONDS), "admin");
    for right in ["run", "debug", "agents", "ports", "admin"] {
        let err = oidc.check_right(right, NOW).unwrap_err().to_string();
        assert!(
            err.contains("not_granted") && err.contains("passkey"),
            "{err}"
        );
        pk.check_right(right, NOW).unwrap();
    }
    for right in ["view", "edit", "vcs-write"] {
        oidc.check_right(right, NOW).unwrap();
    }
}

#[test]
fn sign_in_starts_are_limited_per_address() {
    let s = Sessions::default();
    for i in 0..STARTS_PER_MINUTE as u64 {
        s.allow_start("192.0.2.1", NOW + i).unwrap();
    }
    assert!(s.allow_start("192.0.2.1", NOW + 20).is_err());
    s.allow_start("192.0.2.2", NOW + 20).unwrap();
    s.allow_start("192.0.2.1", NOW + 61).unwrap();
}

/// Behaviours 21, 22: a live connection learns that its session is over; asking does not extend
/// the session, using the connection does, and never past the absolute limit.
#[test]
fn a_connection_keeps_its_session_only_by_using_it() {
    let s = Sessions::default();
    let c = s.create("prs_a", Method::Passkey(vec![1]), NOW).unwrap();
    let r = SessionRef::of(&c);
    assert!(s.keeps(&r, false, NOW + IDLE_SECONDS - 1));
    assert!(!s.keeps(&r, false, NOW + IDLE_SECONDS), "asking is no use");
    let c = s.create("prs_a", Method::Passkey(vec![1]), NOW).unwrap();
    let r = SessionRef::of(&c);
    let mut t = NOW;
    while t + IDLE_SECONDS / 2 < NOW + ABSOLUTE_SECONDS {
        t += IDLE_SECONDS / 2;
        assert!(s.keeps(&r, true, t));
    }
    assert!(!s.keeps(&r, true, NOW + ABSOLUTE_SECONDS));
    let c = s.create("prs_a", Method::Passkey(vec![1]), NOW).unwrap();
    let r = SessionRef::of(&c);
    assert!(s.end(&c));
    assert!(!s.keeps(&r, true, NOW));
}

/// SPEC-0385 behaviours 21, 25: a shorter idle limit holds and a longer one is not possible; only
/// the first start over the rate limit is told apart.
#[test]
fn the_idle_limit_can_only_be_shortened_and_one_start_over_the_limit_is_told() {
    for (asked, holds) in [(5, 5), (IDLE_SECONDS * 2, IDLE_SECONDS)] {
        let sessions = Sessions::with_idle(asked);
        let cookie = sessions.create("prs_a", Method::Owner, 100).unwrap();
        let session = SessionRef::of(&cookie);
        assert!(sessions.keeps(&session, false, 99 + holds));
        assert!(!sessions.keeps(&session, false, 100 + holds));
    }
    let sessions = Sessions::default();
    let told: Vec<bool> = (0..STARTS_PER_MINUTE + 4)
        .map(|_| {
            let _ = sessions.allow_start("192.0.2.1", 100);
            sessions.newly_limited("192.0.2.1")
        })
        .collect();
    let first = told.iter().position(|t| *t);
    assert_eq!(first, Some(STARTS_PER_MINUTE));
    assert_eq!(told.iter().filter(|t| **t).count(), 1);
}
