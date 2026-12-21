//! NaCl `crypto_box` as KeePassXC's browser protocol uses it (`SPEC-0353` v10 behaviour 16b).
//!
//! **What it is:** `crypto_box_beforenm` (X25519, then HSalsa20 of the shared secret with a zero
//! input) and `crypto_box_easy` / `crypto_box_open_easy` (XSalsa20-Poly1305: the first 32 bytes
//! of the XSalsa20 key stream are the Poly1305 key, the rest encrypts; the 16-byte authenticator
//! comes first). It only composes RustCrypto's audited primitives: `curve25519-dalek` 5.1
//! (X25519), `salsa20` 0.11 (HSalsa20, XSalsa20), `poly1305` 0.9 and `subtle` 2.6 (the
//! authenticator compared in constant time). Keys and intermediate values are wiped on drop;
//! nonces come only from the operating system's random source ([`random_nonce`]).
//!
//! **Checked against:** NaCl's `tests/box.c` and `box.exp` (also libsodium's
//! `test/default/box.c`), byte for byte, with the keys of RFC 7748 section 6.1.
//!
//! **Why not `crypto_box`:** RustCrypto's `crypto_box` 0.9.1 pins `curve25519-dalek` 4, which
//! RUSTSEC-2026-0620 names, and `crypto_box` 0.10 and `crypto_secretbox` 0.2 exist only as
//! pre-releases (2026-12-14). This module goes as soon as a stable `crypto_box` on
//! `curve25519-dalek` 5.1 or newer exists (SPEC-0353 v10 open point, ROADMAP M19.15).

use curve25519_dalek::montgomery::MontgomeryPoint;
use poly1305::Poly1305;
use poly1305::universal_hash::KeyInit;
use salsa20::XSalsa20;
use salsa20::cipher::consts::U10;
use salsa20::cipher::{KeyIvInit, StreamCipher};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

/// The length of a nonce.
pub(crate) const NONCE: usize = 24;
/// The length of the authenticator in front of a sealed message.
const TAG: usize = 16;

/// A new nonce from the operating system's random source; 192 random bits never repeat in
/// practice, and every message takes a new one.
pub(crate) fn random_nonce() -> Result<[u8; NONCE], String> {
    let mut n = [0u8; NONCE];
    getrandom::fill(&mut n).map_err(|e| e.to_string())?;
    Ok(n)
}

/// A key pair; the secret half is wiped on drop.
pub(crate) struct KeyPair {
    secret: Zeroizing<[u8; 32]>,
    /// The public half.
    pub(crate) public: [u8; 32],
}

impl KeyPair {
    /// A new key pair from the operating system's random source.
    pub(crate) fn generate() -> Result<Self, String> {
        let mut secret = Zeroizing::new([0u8; 32]);
        getrandom::fill(secret.as_mut()).map_err(|e| e.to_string())?;
        Ok(Self::from_secret(secret))
    }

    fn from_secret(secret: Zeroizing<[u8; 32]>) -> Self {
        let public = MontgomeryPoint::mul_base_clamped(*secret).to_bytes();
        KeyPair { secret, public }
    }
}

/// The shared key of `crypto_box_beforenm`; wiped on drop.
pub(crate) struct SharedKey(Zeroizing<[u8; 32]>);

impl SharedKey {
    /// The key between `own` and the peer's public key. A low-order peer key, whose shared
    /// secret is all zero, is refused, as libsodium does.
    pub(crate) fn new(own: &KeyPair, peer: &[u8; 32]) -> Result<Self, String> {
        let shared = Zeroizing::new(MontgomeryPoint(*peer).mul_clamped(*own.secret));
        if bool::from(shared.0.ct_eq(&[0u8; 32])) {
            return Err("the peer's public key is not usable".into());
        }
        let mut key = salsa20::hsalsa::<U10>((&shared.0).into(), &[0u8; 16].into());
        let out = SharedKey(Zeroizing::new(key.into()));
        key.zeroize();
        Ok(out)
    }

    /// XORs the XSalsa20 key stream for `nonce` into `buf`.
    fn stream(&self, nonce: &[u8; NONCE], buf: &mut [u8]) {
        XSalsa20::new((&*self.0).into(), nonce.into()).apply_keystream(buf);
    }

    /// `crypto_box_easy`: the authenticator, then the encrypted message.
    pub(crate) fn seal(&self, nonce: &[u8; NONCE], message: &[u8]) -> Vec<u8> {
        let mut buf = Zeroizing::new(vec![0u8; 32 + message.len()]);
        buf[32..].copy_from_slice(message);
        self.stream(nonce, &mut buf);
        let tag =
            Poly1305::new((&buf[..32]).try_into().expect("32 bytes")).compute_unpadded(&buf[32..]);
        let mut out = Vec::with_capacity(TAG + message.len());
        out.extend_from_slice(&tag);
        out.extend_from_slice(&buf[32..]);
        out
    }

    /// `crypto_box_open_easy`: the message, or `None` when the authenticator does not match;
    /// nothing is decrypted before it matched.
    pub(crate) fn open(&self, nonce: &[u8; NONCE], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (tag, cipher) = sealed.split_at_checked(TAG)?;
        let mut key = Zeroizing::new([0u8; 32]);
        self.stream(nonce, key.as_mut());
        let expected =
            Poly1305::new(key.as_slice().try_into().expect("32 bytes")).compute_unpadded(cipher);
        if !bool::from(expected.as_slice().ct_eq(tag)) {
            return None;
        }
        let mut buf = Zeroizing::new(vec![0u8; 32 + cipher.len()]);
        buf[32..].copy_from_slice(cipher);
        self.stream(nonce, &mut buf);
        Some(Zeroizing::new(buf[32..].to_vec()))
    }
}

/// `sodium_increment`: the nonce as a little-endian number plus one, which KeePassXC answers
/// with.
pub(crate) fn increment(nonce: &[u8; NONCE]) -> [u8; NONCE] {
    let mut out = *nonce;
    for b in &mut out {
        *b = b.wrapping_add(1);
        if *b != 0 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> Vec<u8> {
        let clean: String = text.split_whitespace().collect();
        data_encoding::HEXLOWER.decode(clean.as_bytes()).unwrap()
    }

    fn pair(secret: &str) -> KeyPair {
        KeyPair::from_secret(Zeroizing::new(hex(secret).try_into().unwrap()))
    }

    /// NaCl's `tests/box.c` and `box.exp` (also libsodium's `test/default/box.c`); the keys are
    /// those of RFC 7748 section 6.1.
    #[test]
    fn the_box_matches_nacls_test_vector() {
        let alice = pair("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
        let bob = pair("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
        assert_eq!(
            alice.public.to_vec(),
            hex("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a")
        );
        assert_eq!(
            bob.public.to_vec(),
            hex("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f")
        );
        let nonce: [u8; NONCE] = hex("69696ee955b62b73cd62bda875fc73d68219e0036b7a0b37")
            .try_into()
            .unwrap();
        let message = hex(
            "be075fc53c81f2d5cf141316ebeb0c7b5228c52a4c62cbd44b66849b64244ffc
             e5ecbaaf33bd751a1ac728d45e6c61296cdc3c01233561f41db66cce314adb31
             0e3be8250c46f06dceea3a7fa1348057e2f6556ad6b1318a024a838f21af1fde
             048977eb48f59ffd4924ca1c60902e52f0a089bc76897040e082f93776384864
             5e0705",
        );
        let sealed = hex(
            "f3ffc7703f9400e52a7dfb4b3d3305d98e993b9f48681273c29650ba32fc76ce
             48332ea7164d96a4476fb8c531a1186ac0dfc17c98dce87b4da7f011ec48c972
             71d2c20f9b928fe2270d6fb863d51738b48eeee314a7cc8ab932164548e526ae
             90224368517acfeabd6bb3732bc0e9da99832b61ca01b6de56244a9e88d5f9b3
             7973f622a43d14a6599b1f654cb45a74e355a5",
        );

        let a = SharedKey::new(&alice, &bob.public).unwrap();
        assert_eq!(a.seal(&nonce, &message), sealed);
        let b = SharedKey::new(&bob, &alice.public).unwrap();
        assert_eq!(b.open(&nonce, &sealed).unwrap().to_vec(), message);
    }

    #[test]
    fn a_changed_box_a_wrong_nonce_or_key_and_low_order_keys_are_refused() {
        let alice = KeyPair::generate().unwrap();
        let bob = KeyPair::generate().unwrap();
        let eve = KeyPair::generate().unwrap();
        let nonce = random_nonce().unwrap();
        assert_ne!(nonce, random_nonce().unwrap());
        let sealed = SharedKey::new(&alice, &bob.public)
            .unwrap()
            .seal(&nonce, b"a message made for the test");
        let b = SharedKey::new(&bob, &alice.public).unwrap();
        assert!(b.open(&nonce, &sealed).is_some());
        for i in [0, 15, 16, sealed.len() - 1] {
            let mut changed = sealed.clone();
            changed[i] ^= 1;
            assert!(b.open(&nonce, &changed).is_none(), "byte {i}");
        }
        assert!(b.open(&increment(&nonce), &sealed).is_none());
        let wrong = SharedKey::new(&eve, &alice.public).unwrap();
        assert!(wrong.open(&nonce, &sealed).is_none());
        assert!(b.open(&nonce, &sealed[..TAG - 1]).is_none());
        assert!(b.open(&nonce, &sealed[..sealed.len() - 1]).is_none());
        // The all-zero point and other points of small order give the all-zero secret.
        let mut one = [0u8; 32];
        one[0] = 1;
        for low in [[0u8; 32], one] {
            assert!(SharedKey::new(&alice, &low).is_err());
        }
    }

    #[test]
    fn the_nonce_counts_up_little_endian() {
        let mut n = [0u8; NONCE];
        assert_eq!(increment(&n)[0], 1);
        n[0] = 0xff;
        n[1] = 0x01;
        let next = increment(&n);
        assert_eq!((next[0], next[1]), (0, 2));
        assert_eq!(increment(&[0xff; NONCE]), [0u8; NONCE]);
    }
}
