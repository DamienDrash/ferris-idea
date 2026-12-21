//! `SPEC-0385` AK-2, AK-3, AK-4: the key set's rules, signatures of a local test issuer and of
//! RFC 7515 appendix A.2, and every refused algorithm and header.

use serde_json::json;

use super::*;
use crate::testing::{TestKey, b64};

/// The public modulus of RFC 7515 appendix A.2 (its exponent is 65537).
const RFC7515_A2_N: &str = "\
    ofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd_wWJcyQoTbji9k0l8W26mPddxHmfHQp-Vaw-4qPCJrcS2mJPMEzP1Pt\
    0Bm4d4QlL-yRT-SFd2lZS-pCgNMsD1W_YpRPEwOWvG6b32690r2jZ47soMZo9wGzjb_7OMg0LOL-bSf63kpaSHSX\
    ndS5z5rexMdbBYUsLA9e-KXBdQOS-UTo7WTBEMa2R2CapHg665xsmtdVMTBQY4uDZlxvb3qCo5ZwKh9kG4LT6_I5\
    IhlJH7aGhyxXFvUK-DWNmoudF8NAco9_h9iaGNj8q2ethFkMLs91kzk2PAcDTW9gb54h4FRWyuXpoQ";
/// The RS256 example JWS of RFC 7515 appendix A.2.
const RFC7515_A2_JWS: &str = "\
    eyJhbGciOiJSUzI1NiJ9.eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFtcGx\
    lLmNvbS9pc19yb290Ijp0cnVlfQ.cC4hiUPoj9Eetdgtv3hF80EGrhuB__dzERat0XF9g2VtQgr9PJbu3XOiZj5R\
    Zmh7AAuHIm4Bh-0Qc_lF5YKt_O8W2Fp5jujGbds9uJdbF9CUAr7t1dnZcAcQjbKBYNX4BAynRFdiuB--f_nZLgrn\
    byTyWzO75vRK5h6xBArLIARNPvkSjtQBMHlb1L07Qe7K0GarZRmB_eSN9383LcOLn6_dO--xi12jzDwusC-eOkHW\
    EsqtFZESc6BfI7noOPqvhJ1phCnvWh6IeYI2w9QOYEUipUTI8np6LbgGY9Fs98rqVt5AXLIhWkWywlVmtVrBp0ig\
    cN_IoypGlUPQGe77Rw";

fn set(keys: &[serde_json::Value]) -> Vec<Jwk> {
    parse_jwks(json!({ "keys": keys }).to_string().as_bytes()).unwrap()
}

#[test]
fn the_rfc_7515_rs256_example_verifies_and_a_changed_byte_does_not() {
    let keys = set(&[json!({"kty":"RSA","n":RFC7515_A2_N,"e":"AQAB"})]);
    assert_eq!(keys.len(), 1);
    let jws = parse(RFC7515_A2_JWS).unwrap();
    assert_eq!(jws.alg, Alg::Rs256);
    jws.verify(&jws.key(&keys).unwrap().key).unwrap();
    assert!(String::from_utf8_lossy(&jws.payload).contains("\"joe\""));

    let (input, sig) = RFC7515_A2_JWS.rsplit_once('.').unwrap();
    let mut bad = BASE64URL_NOPAD.decode(sig.as_bytes()).unwrap();
    bad[10] ^= 1;
    let tampered = format!("{input}.{}", b64(&bad));
    assert!(parse(&tampered).unwrap().verify(&keys[0].key).is_err());
    // The same signature claimed as PS256 does not verify either.
    let ps = format!("{}.{}", b64(br#"{"alg":"PS256"}"#), &RFC7515_A2_JWS[21..]);
    assert!(parse(&ps).unwrap().verify(&keys[0].key).is_err());
}

#[test]
fn tokens_of_a_local_issuer_verify_and_every_changed_part_fails() {
    for key in [TestKey::es256(), TestKey::eddsa()] {
        let other = if key.alg() == "ES256" {
            TestKey::es256()
        } else {
            TestKey::eddsa()
        };
        let keys = set(&[key.jwk("k1"), other.jwk("k2")]);
        let header = json!({"alg": key.alg(), "kid": "k1", "typ": "JWT"});
        let token = key.jws(&header, &json!({"sub": "ada", "nonce": "n"}));
        let jws = parse(&token).unwrap();
        jws.verify(&jws.key(&keys).unwrap().key).unwrap();

        let parts: Vec<&str> = token.split('.').collect();
        let other_claims = b64(json!({"sub": "eve", "nonce": "n"}).to_string().as_bytes());
        let other_header = b64(json!({"alg": key.alg(), "kid": "k1"})
            .to_string()
            .as_bytes());
        for changed in [
            format!("{}.{}.{}", parts[0], other_claims, parts[2]),
            format!("{}.{}.{}", other_header, parts[1], parts[2]),
            format!("{}.{}.{}", parts[0], parts[1], b64(&key.sign(b"other"))),
        ] {
            let jws = parse(&changed).unwrap();
            assert!(
                jws.verify(&jws.key(&keys).unwrap().key).is_err(),
                "{changed}"
            );
        }
        // Another key of the same type does not verify it.
        assert!(jws.verify(&keys[1].key).is_err());
    }
}

#[test]
fn refused_algorithms_and_headers() {
    let key = TestKey::es256();
    let claims = json!({"sub": "ada"});
    let signed = |h: serde_json::Value| key.jws(&h, &claims);
    for alg in ["none", "HS256", "HS512", "RS512", "ES384", "", "es256"] {
        let err = parse(&signed(json!({ "alg": alg }))).unwrap_err();
        assert!(err.to_string().contains("not accepted"), "{alg}: {err}");
    }
    let unsigned = format!("{}.{}.", b64(br#"{"alg":"none"}"#), b64(b"{}"));
    assert!(parse(&unsigned).is_err());
    for name in ["crit", "jku", "x5u", "jwk", "x5c"] {
        let err = parse(&signed(json!({"alg": "ES256", name: ["x"]}))).unwrap_err();
        assert!(err.to_string().contains(name), "{err}");
    }
    assert!(parse(&signed(json!({"alg": "ES256", "typ": "at+jwt"}))).is_err());
    assert!(parse(&signed(json!({"alg": "ES256", "kid": 7}))).is_err());
    assert!(
        parse(&format!("{}=", signed(json!({"alg": "ES256"})))).is_err(),
        "padding"
    );
    assert!(parse("a.b").is_err());
    assert!(parse(&"a".repeat(MAX_TOKEN + 1)).is_err());

    // HS256 with the public key's bytes as the secret never reaches a key.
    let keys = set(&[key.jwk("k1")]);
    let hs = format!(
        "{}.{}.{}",
        b64(br#"{"alg":"HS256","kid":"k1"}"#),
        b64(b"{}"),
        b64(&[0; 32])
    );
    assert!(parse(&hs).is_err());
    // An Ed25519 token naming an EC key's kid finds no fitting key, and the EC key refuses it.
    let ed = parse(&TestKey::eddsa().jws(&json!({"alg": "EdDSA", "kid": "k1"}), &claims)).unwrap();
    assert!(ed.key(&keys).is_err());
    assert!(ed.verify(&keys[0].key).is_err());
    // Without a kid the key must be the only one of its type.
    let two = set(&[key.jwk("a"), TestKey::es256().jwk("b")]);
    let no_kid = parse(&signed(json!({"alg": "ES256"}))).unwrap();
    assert!(no_kid.key(&two).is_err());
    no_kid.verify(&no_kid.key(&keys).unwrap().key).unwrap();
}

#[test]
fn the_key_set_keeps_only_public_signing_keys_of_allowed_kinds() {
    let es = TestKey::es256().jwk("ec");
    let short_n = b64(&[0xc1; 128]);
    let long_n = b64(&[0xc1; 1025]);
    let n_2047 = b64(&[&[0x7f][..], &[0xc1; 255]].concat());
    let n_leading_zero = b64(&[&[0][..], &[0xc1; 256]].concat());
    let keys = set(&[
        es.clone(),
        TestKey::eddsa().jwk("ed"),
        json!({"kty":"RSA","kid":"rsa","n":RFC7515_A2_N,"e":"AQAB"}),
        json!({"kty":"RSA","kid":"short","n":short_n,"e":"AQAB"}),
        json!({"kty":"RSA","kid":"long","n":long_n,"e":"AQAB"}),
        json!({"kty":"RSA","kid":"2047","n":n_2047,"e":"AQAB"}),
        json!({"kty":"RSA","kid":"zero","n":n_leading_zero,"e":"AQAB"}),
        json!({"kty":"EC","kid":"off","crv":"P-256","x":b64(&[1; 32]),"y":b64(&[1; 32])}),
        json!({"kty":"RSA","kid":"e3","n":RFC7515_A2_N,"e":"Aw"}),
        json!({"kty":"RSA","kid":"enc","use":"enc","n":RFC7515_A2_N,"e":"AQAB"}),
        json!({"kty":"EC","kid":"p384","crv":"P-384","x":"AA","y":"AA"}),
        json!({"kty":"OKP","kid":"x25519","crv":"X25519","x":b64(&[1; 32])}),
        json!({"kty":"oct","kid":"hmac"}),
    ]);
    let kids: Vec<_> = keys.iter().map(|k| k.kid.clone().unwrap()).collect();
    assert_eq!(kids, ["ec", "ed", "rsa"]);

    let mut private = es.clone();
    private["d"] = json!(b64(&[1; 32]));
    let err = parse_jwks(json!({"keys": [es, private]}).to_string().as_bytes()).unwrap_err();
    assert!(err.to_string().contains("private"), "{err}");
    assert!(parse_jwks(b"{}").is_err());
    assert!(parse_jwks(&vec![b' '; MAX_JWKS + 1]).is_err());
    let many: Vec<_> = (0..33)
        .map(|i| TestKey::eddsa().jwk(&i.to_string()))
        .collect();
    assert!(parse_jwks(json!({ "keys": many }).to_string().as_bytes()).is_err());
    assert!(
        rsa_modulus_ok(&[&[0x80][..], &[0; 255]].concat()),
        "exactly 2048 bits"
    );
    assert!(!rsa_modulus_ok(&[]));
}
