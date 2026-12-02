//! The primitives of the vault (`SPEC-0353` behaviour 5): XChaCha20-Poly1305 with random 192-bit
//! nonces, HKDF-SHA-256 for the derived keys, HMAC-SHA-256 over the file.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use data_encoding::HEXLOWER;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::{EntryMeta, Keys, StoredEntry, VaultError, VaultFile};

const WRAP_INFO: &[u8] = b"idecraft-vault/v1/wrap"; // rebrand:keep (key derivation label of existing vaults)
const MAC_INFO: &[u8] = b"idecraft-vault/v1/mac"; // rebrand:keep (key derivation label of existing vaults)
const AUDIT_INFO: &[u8] = b"idecraft-vault/v1/audit"; // rebrand:keep (key derivation label of existing vaults)

/// `N` bytes from the operating system's random source.
pub(crate) fn random<const N: usize>() -> Result<[u8; N], VaultError> {
    let mut out = [0u8; N];
    getrandom::fill(&mut out)
        .map_err(|e| VaultError::Io(format!("the system's random source failed: {e}")))?;
    Ok(out)
}

/// A key derived from the vault key for `info`.
fn derive(keys: &Keys, info: &[u8]) -> Zeroizing<[u8; 32]> {
    let hk = Hkdf::<Sha256>::new(Some(&keys.vault_id), keys.vk.as_ref());
    let mut out = Zeroizing::new([0u8; 32]);
    // 32 bytes are always within HKDF-SHA-256's limit.
    let _ = hk.expand(info, out.as_mut());
    out
}

/// The key of the audit log's MACs (behaviour 20).
pub(crate) fn audit_key(keys: &Keys) -> Zeroizing<[u8; 32]> {
    derive(keys, AUDIT_INFO)
}

/// HMAC-SHA-256 of `parts` under `key`, hex.
pub(crate) fn mac_hex(key: &[u8], parts: &[&[u8]]) -> String {
    let mut mac =
        <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).expect("HMAC takes any key length");
    for p in parts {
        mac.update(p);
    }
    HEXLOWER.encode(&mac.finalize().into_bytes())
}

/// Whether `tag` (hex) is the HMAC of `parts`, compared in constant time.
pub(crate) fn mac_ok(key: &[u8], parts: &[&[u8]], tag: &str) -> bool {
    let Ok(tag) = HEXLOWER.decode(tag.as_bytes()) else {
        return false;
    };
    let mut mac =
        <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).expect("HMAC takes any key length");
    for p in parts {
        mac.update(p);
    }
    mac.verify_slice(&tag).is_ok()
}

fn aad(keys: &Keys, meta: &EntryMeta, field: &str) -> Vec<u8> {
    format!(
        "idecraft-vault/v1|{}|{}|{}|{field}", // rebrand:keep (associated data of existing vaults)
        HEXLOWER.encode(&keys.vault_id),
        meta.handle,
        meta.version
    )
    .into_bytes()
}

fn seal(key: &[u8; 32], msg: &[u8], aad: &[u8]) -> Result<(String, String), VaultError> {
    let nonce = random::<24>()?;
    let ct = seal_with_nonce(key, nonce, msg, aad)?;
    Ok((HEXLOWER.encode(&nonce), HEXLOWER.encode(&ct)))
}

/// Ciphertext and tag of `msg` under `key` and `nonce`; the nonce must never repeat for a key.
fn seal_with_nonce(
    key: &[u8; 32],
    nonce: [u8; 24],
    msg: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, VaultError> {
    XChaCha20Poly1305::new(&Key::from(*key))
        .encrypt(&XNonce::from(nonce), Payload { msg, aad })
        .map_err(|_| VaultError::Io("encryption failed".into()))
}

fn open(
    key: &[u8; 32],
    nonce: &str,
    ct: &str,
    aad: &[u8],
) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let bad =
        || VaultError::Corrupt("an entry does not decrypt; the vault file was changed".into());
    let nonce = HEXLOWER.decode(nonce.as_bytes()).map_err(|_| bad())?;
    let ct = HEXLOWER.decode(ct.as_bytes()).map_err(|_| bad())?;
    let nonce = XNonce::try_from(&nonce[..]).map_err(|_| bad())?;
    XChaCha20Poly1305::new(&Key::from(*key))
        .decrypt(&nonce, Payload { msg: &ct, aad })
        .map(Zeroizing::new)
        .map_err(|_| bad())
}

/// `value` encrypted under a new data key, the data key wrapped by the vault key.
pub(crate) fn seal_entry(
    keys: &Keys,
    meta: EntryMeta,
    value: &str,
) -> Result<StoredEntry, VaultError> {
    let dk = Zeroizing::new(random::<32>()?);
    let wrap = derive(keys, WRAP_INFO);
    let (key_nonce, key) = seal(&wrap, dk.as_ref(), &aad(keys, &meta, "key"))?;
    let (value_nonce, value) = seal(&dk, value.as_bytes(), &aad(keys, &meta, "value"))?;
    Ok(StoredEntry {
        meta,
        key_nonce,
        key,
        value_nonce,
        value,
    })
}

/// The value of `entry`.
pub(crate) fn open_entry(
    keys: &Keys,
    entry: &StoredEntry,
) -> Result<Zeroizing<String>, VaultError> {
    let wrap = derive(keys, WRAP_INFO);
    let dk_bytes = open(
        &wrap,
        &entry.key_nonce,
        &entry.key,
        &aad(keys, &entry.meta, "key"),
    )?;
    if dk_bytes.len() != 32 {
        return Err(VaultError::Corrupt(
            "an entry's data key is malformed".into(),
        ));
    }
    let mut dk = Zeroizing::new([0u8; 32]);
    dk.copy_from_slice(&dk_bytes);
    let plain = open(
        &dk,
        &entry.value_nonce,
        &entry.value,
        &aad(keys, &entry.meta, "value"),
    )?;
    String::from_utf8(plain.to_vec())
        .map(Zeroizing::new)
        .map_err(|_| VaultError::Corrupt("an entry's value is not UTF-8".into()))
}

fn file_bytes(file: &VaultFile) -> Result<Vec<u8>, VaultError> {
    let mut unsigned = file.clone();
    unsigned.mac = String::new();
    serde_json::to_vec(&unsigned).map_err(|e| VaultError::Io(e.to_string()))
}

/// The MAC of `file` (behaviour 5).
pub(crate) fn file_mac(keys: &Keys, file: &VaultFile) -> Result<String, VaultError> {
    Ok(mac_hex(
        derive(keys, MAC_INFO).as_ref(),
        &[&file_bytes(file)?],
    ))
}

/// Refuses a file whose vault id, format or MAC does not fit the key (behaviour 6).
pub(crate) fn verify_file(keys: &Keys, file: &VaultFile) -> Result<(), VaultError> {
    if file.format != crate::FORMAT {
        return Err(VaultError::Corrupt(format!(
            "the vault file has format {}, this Ferris IDEA reads {}",
            file.format,
            crate::FORMAT
        )));
    }
    if file.vault_id != HEXLOWER.encode(&keys.vault_id) {
        return Err(VaultError::Corrupt(
            "the vault file belongs to another key".into(),
        ));
    }
    if !mac_ok(
        derive(keys, MAC_INFO).as_ref(),
        &[&file_bytes(file)?],
        &file.mac,
    ) {
        return Err(VaultError::Corrupt(
            "the vault file's authentication failed; it was changed outside Ferris IDEA".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        HEXLOWER.decode(s.as_bytes()).unwrap()
    }

    /// Known answer of XChaCha20-Poly1305: the AEAD test vector of
    /// draft-irtf-cfrg-xchacha-03, appendix A.3.1
    /// (<https://datatracker.ietf.org/doc/html/draft-irtf-cfrg-xchacha-03#appendix-A.3.1>).
    /// Guards the cipher across updates of `chacha20poly1305`.
    #[test]
    fn xchacha20_poly1305_matches_the_published_test_vector() {
        let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you only one \
tip for the future, sunscreen would be it.";
        let aad = hex("50515253c0c1c2c3c4c5c6c7");
        let key: [u8; 32] = hex("808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f")
            .try_into()
            .unwrap();
        let nonce: [u8; 24] = hex("404142434445464748494a4b4c4d4e4f5051525354555657")
            .try_into()
            .unwrap();
        let expected = format!(
            "{}{}",
            "bd6d179d3e83d43b9576579493c0e939572a1700252bfaccbed2902c21396cbb\
             731c7f1b0b4aa6440bf3a82f4eda7e39ae64c6708c54c216cb96b72e1213b452\
             2f8c9ba40db5d945b11b69b982c1bb9e3f3fac2bc369488f76b2383565d3fff9\
             21f9664c97637da9768812f615c68b13b52e",
            // The tag.
            "c0875924c1c7987947deafd8780acf49"
        );

        let sealed = seal_with_nonce(&key, nonce, plaintext, &aad).unwrap();
        assert_eq!(HEXLOWER.encode(&sealed), expected);

        let opened = open(&key, &HEXLOWER.encode(&nonce), &expected, &aad).unwrap();
        assert_eq!(opened.as_slice(), plaintext);

        // A changed tag, other associated data or a short nonce do not open.
        let mut tampered = expected.clone();
        tampered.replace_range(expected.len() - 2.., "48");
        assert!(open(&key, &HEXLOWER.encode(&nonce), &tampered, &aad).is_err());
        assert!(open(&key, &HEXLOWER.encode(&nonce), &expected, b"other").is_err());
        assert!(open(&key, &HEXLOWER.encode(&nonce[..23]), &expected, &aad).is_err());
    }

    /// An entry sealed by chacha20poly1305 0.10.1 (before the update to 0.11) with a test key and
    /// a dummy value still opens: the entry format of existing vaults is unchanged.
    #[test]
    fn an_entry_sealed_before_the_0_11_update_still_opens() {
        let keys = Keys {
            vk: Zeroizing::new([0x11; 32]),
            vault_id: [0x22; 16],
            counter: 0,
        };
        let stored: StoredEntry = serde_json::from_str(
            r#"{"handle":"vlt_aaaaaaaaaaaaaaaaaaaaaaaaaa","name":"fixture","kind":"password","scope":{"projects":["/work/shop"],"uses":["database"],"hosts":["db.example:5432"]},"created_by":{"session":"s1","client":"test-client"},"created_at":1700000000,"expires_at":null,"seen_by_agent":true,"version":1,"key_nonce":"ae5d8a23860930c9b11da42a9d266268dc2930a42defbcae","key":"30799b618c5d4895399091d7f6e3b964391c13b6bfc3974ce0782941026d285df305c3275d6b8b6d631ba11644b2df68","value_nonce":"f54f7d302ba3c91dfc962651ac95569256cb7caa4806ec1a","value":"676df7a0b38e41f02a1fd22bbea042832505d7a0a0431161153a6c86b0f6ec97a027c2fe80544af8"}"#,
        )
        .unwrap();
        assert_eq!(
            open_entry(&keys, &stored).unwrap().as_str(),
            "dummy-fixture-0123456789"
        );

        // Bound to its metadata: another version is refused.
        let mut moved = stored.clone();
        moved.meta.version = 2;
        assert!(open_entry(&keys, &moved).is_err());

        // And a fresh entry round-trips.
        let fresh = seal_entry(&keys, stored.meta.clone(), "dummy-fresh-0123456789").unwrap();
        assert_eq!(
            open_entry(&keys, &fresh).unwrap().as_str(),
            "dummy-fresh-0123456789"
        );
    }

    /// Known answers of HMAC-SHA-256: RFC 4231, section 4, test cases 1, 2, 6 and 7
    /// (<https://www.rfc-editor.org/rfc/rfc4231#section-4>); 6 and 7 use a key longer than the
    /// block size. Guards the file and audit MACs across updates of `hmac` and `sha2`.
    #[test]
    fn hmac_sha256_matches_rfc_4231() {
        let long_key = [0xaa_u8; 131];
        let cases: [(&[u8], &[u8], &str); 4] = [
            (
                &[0x0b; 20],
                b"Hi There",
                "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
            ),
            (
                b"Jefe",
                b"what do ya want for nothing?",
                "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
            ),
            (
                &long_key,
                b"Test Using Larger Than Block-Size Key - Hash Key First",
                "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
            ),
            (
                &long_key,
                b"This is a test using a larger than block-size key and a larger than block-size \
data. The key needs to be hashed before being used by the HMAC algorithm.",
                "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2",
            ),
        ];
        for (key, data, expected) in cases {
            assert_eq!(mac_hex(key, &[data]), expected);
            assert!(mac_ok(key, &[data], expected));
            // Split input gives the same MAC as one part.
            let (a, b) = data.split_at(data.len() / 2);
            assert_eq!(mac_hex(key, &[a, b]), expected);
        }
        // A changed tag, a short tag or non-hex are refused.
        let (key, data, good) = cases[0];
        let mut bad = good.to_owned();
        bad.replace_range(good.len() - 2.., "f8");
        assert!(!mac_ok(key, &[data], &bad));
        assert!(!mac_ok(key, &[data], &good[..32]));
        assert!(!mac_ok(key, &[data], "not hex"));
    }

    /// Known answer of HKDF-SHA-256: RFC 5869, appendix A.1, test case 1
    /// (<https://www.rfc-editor.org/rfc/rfc5869#appendix-A.1>). Guards the derived vault keys
    /// across updates of `hkdf` and `sha2`.
    #[test]
    fn hkdf_sha256_matches_rfc_5869() {
        let hk = Hkdf::<Sha256>::new(Some(&hex("000102030405060708090a0b0c")), &[0x0b; 22]);
        let mut okm = [0u8; 42];
        hk.expand(&hex("f0f1f2f3f4f5f6f7f8f9"), &mut okm).unwrap();
        assert_eq!(
            HEXLOWER.encode(&okm),
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
        );
    }

    /// The MAC key and a file MAC of a fixture vault (test key, vault id), computed independently
    /// of this crate with Python's `hmac`/`hashlib` (HKDF per RFC 5869): MACs that vaults wrote
    /// before the update to hmac 0.13 / hkdf 0.13 still verify.
    #[test]
    fn a_mac_written_before_the_0_13_update_still_verifies() {
        let keys = Keys {
            vk: Zeroizing::new([0x11; 32]),
            vault_id: [0x22; 16],
            counter: 0,
        };
        let mac_key = derive(&keys, MAC_INFO);
        assert_eq!(
            HEXLOWER.encode(mac_key.as_ref()),
            "5c3e9cc46959040e13247748d3511a70aaca8ab65aedfab936be9610f7d431b1"
        );
        let bytes: &[u8] = br#"{"format":1,"fixture":"vault file bytes"}"#;
        let stored = "0acc97db54e57b0b4b83273da10a055c8fa085f5c00d83adc13a88e2b35b3046";
        assert!(mac_ok(mac_key.as_ref(), &[bytes], stored));
        assert_eq!(mac_hex(mac_key.as_ref(), &[bytes]), stored);
    }
}
