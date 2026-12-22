//! `SPEC-0385` AK-10, AK-11, AK-12 with a software authenticator (ES256 and EdDSA keys made by
//! `ring` at run time).

use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, Ed25519KeyPair, KeyPair};

use super::*;

const NOW: u64 = 1_900_000_000;
const ADA: &[u8] = b"ada-handle-16byt";
const EVE: &[u8] = b"eve-handle-16byt";

fn rp() -> RelyingParty {
    RelyingParty::new("ide.test", 8443)
}

enum Key {
    Es(EcdsaKeyPair),
    Ed(Ed25519KeyPair),
}

struct Authenticator {
    key: Key,
    id: Vec<u8>,
    counter: u32,
}

fn b64(b: &[u8]) -> String {
    BASE64URL_NOPAD.encode(b)
}

impl Authenticator {
    fn es256() -> Self {
        let rng = SystemRandom::new();
        let doc = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let k =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, doc.as_ref(), &rng).unwrap();
        Self {
            key: Key::Es(k),
            id: vec![0xe5; 32],
            counter: 0,
        }
    }
    fn eddsa() -> Self {
        let doc = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let k = Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap();
        Self {
            key: Key::Ed(k),
            id: vec![0xed; 20],
            counter: 5,
        }
    }
    fn cose(&self) -> Cbor {
        let i = Cbor::Int;
        match &self.key {
            Key::Es(k) => {
                let p = k.public_key().as_ref();
                Cbor::Map(vec![
                    (i(1), i(2)),
                    (i(3), i(-7)),
                    (i(-1), i(1)),
                    (i(-2), Cbor::Bytes(p[1..33].to_vec())),
                    (i(-3), Cbor::Bytes(p[33..].to_vec())),
                ])
            }
            Key::Ed(k) => Cbor::Map(vec![
                (i(1), i(1)),
                (i(3), i(-8)),
                (i(-1), i(6)),
                (i(-2), Cbor::Bytes(k.public_key().as_ref().to_vec())),
            ]),
        }
    }
    fn sign(&self, msg: &[u8]) -> Vec<u8> {
        match &self.key {
            Key::Es(k) => k.sign(&SystemRandom::new(), msg).unwrap().as_ref().to_vec(),
            Key::Ed(k) => k.sign(msg).as_ref().to_vec(),
        }
    }
}

fn auth_data(rp_id: &str, flags: u8, counter: u32, attested: &[u8]) -> Vec<u8> {
    let h = ring::digest::digest(&ring::digest::SHA256, rp_id.as_bytes());
    [h.as_ref(), &[flags], &counter.to_be_bytes(), attested].concat()
}

fn attested(a: &Authenticator, key: &Cbor) -> Vec<u8> {
    [
        &[0u8; 16][..],
        &(a.id.len() as u16).to_be_bytes(),
        &a.id,
        &cbor::encode(key),
    ]
    .concat()
}

fn att_object(fmt: &str, data: Vec<u8>) -> Vec<u8> {
    cbor::encode(&Cbor::Map(vec![
        (Cbor::Text("fmt".into()), Cbor::Text(fmt.into())),
        (Cbor::Text("attStmt".into()), Cbor::Map(vec![])),
        (Cbor::Text("authData".into()), Cbor::Bytes(data)),
    ]))
}

fn client(kind: &str, challenge: &str, origin: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({"type": kind, "challenge": challenge, "origin": origin})).unwrap()
}

fn challenge_of(options: &Value) -> String {
    options["challenge"].as_str().unwrap().to_owned()
}

fn register(c: &Challenges, a: &Authenticator) -> Result<Credential, IdentityError> {
    let ch = challenge_of(
        &c.registration_options(&rp(), ADA, "ada", &[], None, NOW)
            .unwrap(),
    );
    let data = auth_data(
        "ide.test",
        UP | UV | AT | BE,
        a.counter,
        &attested(a, &a.cose()),
    );
    let cd = client("webauthn.create", &ch, "https://ide.test:8443");
    verify_registration(
        &rp(),
        c,
        ADA,
        &cd,
        &att_object("none", data),
        |_| false,
        |_| true,
        NOW,
    )
}

#[test]
fn a_software_authenticator_registers_and_signs_in() {
    for mut a in [Authenticator::es256(), Authenticator::eddsa()] {
        let c = Challenges::default();
        let opts = c
            .registration_options(&rp(), ADA, "ada", &[vec![1; 16]], None, NOW)
            .unwrap();
        assert_eq!(
            opts["authenticatorSelection"]["userVerification"],
            "required"
        );
        assert_eq!(opts["authenticatorSelection"]["residentKey"], "required");
        assert_eq!(opts["attestation"], "none");
        assert_eq!(opts["user"]["id"], b64(ADA));
        let mut cred = register(&c, &a).unwrap();
        assert_eq!(cred.id, a.id);
        assert!(cred.backup_eligible && !cred.backed_up);

        for _ in 0..2 {
            a.counter += 1;
            let ch = challenge_of(&c.sign_in_options(&rp(), NOW).unwrap());
            let cd = client("webauthn.get", &ch, "https://ide.test:8443");
            let ad = auth_data("ide.test", UP | UV, a.counter, &[]);
            let digest = ring::digest::digest(&ring::digest::SHA256, &cd);
            let sig = a.sign(&[&ad[..], digest.as_ref()].concat());
            let counter =
                verify_sign_in(&rp(), &c, &cred, ADA, &cd, &ad, &sig, Some(ADA), NOW).unwrap();
            assert_eq!(counter, a.counter);
            cred.counter = counter;
        }
    }
}

#[test]
fn each_registration_check_refuses_its_counter_example() {
    let a = Authenticator::es256();
    let ok_data = || auth_data("ide.test", UP | UV | AT, 0, &attested(&a, &a.cose()));
    let mut wrong_alg = a.cose();
    if let Cbor::Map(m) = &mut wrong_alg {
        m[1].1 = Cbor::Int(-35);
    }
    let mut off_curve = a.cose();
    if let Cbor::Map(m) = &mut off_curve {
        m[3].1 = Cbor::Bytes(vec![1; 32]);
        m[4].1 = Cbor::Bytes(vec![1; 32]);
    }
    let i = Cbor::Int;
    let rsa = |n: Vec<u8>| {
        Cbor::Map(vec![
            (i(1), i(3)),
            (i(3), i(-257)),
            (i(-1), Cbor::Bytes(n)),
            (i(-2), Cbor::Bytes(vec![1, 0, 1])),
        ])
    };
    let rsa_2047 = rsa([&[0x7f][..], &[0xc1; 255]].concat());
    let cases: Vec<(&str, Vec<u8>, &str, &str, &str)> = vec![
        (
            "type",
            ok_data(),
            "none",
            "webauthn.get",
            "https://ide.test:8443",
        ),
        (
            "origin",
            ok_data(),
            "none",
            "webauthn.create",
            "https://evil.test:8443",
        ),
        (
            "origin",
            ok_data(),
            "none",
            "webauthn.create",
            "https://ide.test",
        ),
        (
            "relying party",
            auth_data("evil.test", UP | UV | AT, 0, &attested(&a, &a.cose())),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "presence",
            auth_data("ide.test", UV | AT, 0, &attested(&a, &a.cose())),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "verification",
            auth_data("ide.test", UP | AT, 0, &attested(&a, &a.cose())),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "credential flag",
            auth_data("ide.test", UP | UV, 0, &attested(&a, &a.cose())),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "extensions",
            auth_data("ide.test", UP | UV | AT | ED, 0, &attested(&a, &a.cose())),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "backup flags",
            auth_data("ide.test", UP | UV | AT | BS, 0, &attested(&a, &a.cose())),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "attestation `none`",
            ok_data(),
            "packed",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "COSE",
            auth_data("ide.test", UP | UV | AT, 0, &attested(&a, &wrong_alg)),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "COSE",
            auth_data("ide.test", UP | UV | AT, 0, &attested(&a, &off_curve)),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "COSE",
            auth_data("ide.test", UP | UV | AT, 0, &attested(&a, &rsa_2047)),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
        (
            "follow",
            [ok_data(), vec![0]].concat(),
            "none",
            "webauthn.create",
            "https://ide.test:8443",
        ),
    ];
    for (why, data, fmt, kind, origin) in cases {
        let c = Challenges::default();
        let ch = challenge_of(
            &c.registration_options(&rp(), ADA, "ada", &[], None, NOW)
                .unwrap(),
        );
        let cd = client(kind, &ch, origin);
        let err = verify_registration(
            &rp(),
            &c,
            ADA,
            &cd,
            &att_object(fmt, data),
            |_| false,
            |_| true,
            NOW,
        )
        .unwrap_err();
        assert!(err.to_string().contains(why), "{why}: {err}");
    }
    // Framed ceremonies, a taken id and a short id.
    let c = Challenges::default();
    for extra in [
        json!({"crossOrigin": true}),
        json!({"topOrigin": "https://ide.test:8443"}),
    ] {
        let ch = challenge_of(
            &c.registration_options(&rp(), ADA, "ada", &[], None, NOW)
                .unwrap(),
        );
        let mut cd: Value =
            serde_json::from_slice(&client("webauthn.create", &ch, "https://ide.test:8443"))
                .unwrap();
        cd.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let cd = serde_json::to_vec(&cd).unwrap();
        let err = verify_registration(
            &rp(),
            &c,
            ADA,
            &cd,
            &att_object("none", ok_data()),
            |_| false,
            |_| true,
            NOW,
        );
        assert!(err.unwrap_err().to_string().contains("frame"));
    }
    let ch = challenge_of(
        &c.registration_options(&rp(), ADA, "ada", &[], None, NOW)
            .unwrap(),
    );
    let cd = client("webauthn.create", &ch, "https://ide.test:8443");
    let err = verify_registration(
        &rp(),
        &c,
        ADA,
        &cd,
        &att_object("none", ok_data()),
        |id| id == a.id,
        |_| true,
        NOW,
    );
    assert!(err.unwrap_err().to_string().contains("registered already"));
    let short = Authenticator {
        id: vec![1; 15],
        ..Authenticator::es256()
    };
    assert!(
        register(&c, &short)
            .unwrap_err()
            .to_string()
            .contains("length")
    );
}

#[test]
fn challenges_are_single_use_short_lived_and_bound() {
    let a = Authenticator::es256();
    let c = Challenges::default();
    let data = || {
        att_object(
            "none",
            auth_data("ide.test", UP | UV | AT, 0, &attested(&a, &a.cose())),
        )
    };
    let reg = |ch: &str, handle: &[u8], at: u64| {
        let cd = client("webauthn.create", ch, "https://ide.test:8443");
        verify_registration(&rp(), &c, handle, &cd, &data(), |_| false, |_| true, at)
    };
    let ch = challenge_of(
        &c.registration_options(&rp(), ADA, "ada", &[], None, NOW)
            .unwrap(),
    );
    reg(&ch, ADA, NOW).unwrap();
    assert!(
        reg(&ch, ADA, NOW)
            .unwrap_err()
            .to_string()
            .contains("was used")
    );
    let ch = challenge_of(
        &c.registration_options(&rp(), ADA, "ada", &[], None, NOW)
            .unwrap(),
    );
    assert!(
        reg(&ch, ADA, NOW + CHALLENGE_SECONDS)
            .unwrap_err()
            .to_string()
            .contains("expired")
    );
    let ch = challenge_of(
        &c.registration_options(&rp(), ADA, "ada", &[], None, NOW)
            .unwrap(),
    );
    assert!(
        reg(&ch, EVE, NOW)
            .unwrap_err()
            .to_string()
            .contains("another ceremony or person")
    );
    let ch = challenge_of(&c.sign_in_options(&rp(), NOW).unwrap());
    assert!(
        reg(&ch, ADA, NOW)
            .unwrap_err()
            .to_string()
            .contains("another ceremony")
    );
}

#[test]
fn sign_in_checks_and_the_counter() {
    let a = Authenticator::es256();
    let c = Challenges::default();
    let cred = register(&c, &a).unwrap();
    let attempt = |counter: u32,
                   rp_id: &str,
                   flags: u8,
                   handle: Option<&[u8]>,
                   tamper: bool,
                   stored: &Credential| {
        let ch = challenge_of(&c.sign_in_options(&rp(), NOW).unwrap());
        let cd = client("webauthn.get", &ch, "https://ide.test:8443");
        let ad = auth_data(rp_id, flags, counter, &[]);
        let digest = ring::digest::digest(&ring::digest::SHA256, &cd);
        let mut sig = a.sign(&[&ad[..], digest.as_ref()].concat());
        if tamper {
            let last = sig.len() - 1;
            sig[last] ^= 1;
        }
        verify_sign_in(&rp(), &c, stored, ADA, &cd, &ad, &sig, handle, NOW)
    };
    assert_eq!(
        attempt(0, "ide.test", UP | UV, Some(ADA), false, &cred),
        Ok(0),
        "zero on both sides"
    );
    for (why, r) in [
        (
            "signature",
            attempt(1, "ide.test", UP | UV, None, true, &cred),
        ),
        (
            "another person",
            attempt(1, "ide.test", UP | UV, Some(EVE), false, &cred),
        ),
        (
            "verification",
            attempt(1, "ide.test", UP, None, false, &cred),
        ),
        (
            "relying party",
            attempt(1, "evil.test", UP | UV, None, false, &cred),
        ),
        (
            "credential flag",
            attempt(1, "ide.test", UP | UV | AT, None, false, &cred),
        ),
    ] {
        let e = r.unwrap_err();
        assert!(
            !e.cloned && e.error.to_string().contains(why),
            "{why}: {e:?}"
        );
    }
    let used = Credential {
        counter: 7,
        ..cred.clone()
    };
    assert_eq!(attempt(8, "ide.test", UP | UV, None, false, &used), Ok(8));
    for counter in [7, 3, 0] {
        let e = attempt(counter, "ide.test", UP | UV, None, false, &used).unwrap_err();
        assert!(e.cloned, "{counter}: {e:?}");
    }
    // Another passkey's key does not verify this one's signature.
    let other = Credential {
        key: register(&c, &Authenticator::es256()).unwrap().key,
        ..cred
    };
    assert!(attempt(1, "ide.test", UP | UV, None, false, &other).is_err());
}
