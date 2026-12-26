//! An Ed25519 key held in memory for one SSH signature (`SPEC-0353` v11 behaviour 12h): it reads
//! the OpenSSH private key format (`PROTOCOL.key` of OpenSSH), answers the two requests of the agent
//! protocol (draft-miller-ssh-agent) a Git command needs, and forgets the key after the signature.

use std::sync::Mutex;

use data_encoding::BASE64;
use ed25519_dalek::{Signer, SigningKey};
use zeroize::Zeroizing;

use crate::VaultError;

const KIND: &[u8] = b"ssh-ed25519";
const MAGIC: &[u8] = b"openssh-key-v1\0";
const BEGIN: &str = "-----BEGIN OPENSSH PRIVATE KEY-----";
const END: &str = "-----END OPENSSH PRIVATE KEY-----";

const REQUEST_IDENTITIES: u8 = 11;
const IDENTITIES_ANSWER: u8 = 12;
const SIGN_REQUEST: u8 = 13;
const SIGN_RESPONSE: u8 = 14;

/// The key of one Git command.
pub(crate) struct OwnKey {
    public: [u8; 32],
    /// The seed until the one signature or [`OwnKey::wipe`]. It lies in one place of the heap from
    /// the start, so moving this around leaves no copy of it behind; dropping it wipes that place.
    seed: Mutex<Option<Zeroizing<Vec<u8>>>>,
}

impl OwnKey {
    /// Reads an unencrypted Ed25519 key in the OpenSSH format; anything else is refused.
    pub(crate) fn from_openssh(text: &str) -> Result<Self, VaultError> {
        let refuse = |m: &str| VaultError::Refused(m.into());
        let kind = || {
            refuse(
                "only an Ed25519 key in the OpenSSH format (ssh-keygen -t ed25519) goes to SSH on this system; Git was not started",
            )
        };
        let damaged = || refuse("the SSH key in the vault is damaged; Git was not started");
        let body = text
            .trim()
            .strip_prefix(BEGIN)
            .and_then(|t| t.strip_suffix(END))
            .ok_or_else(kind)?;
        // Room for all of it at once: a list that grows leaves its former places unwiped.
        let mut joined = Zeroizing::new(Vec::with_capacity(body.len()));
        joined.extend(body.bytes().filter(|b| !b.is_ascii_whitespace()));
        let bytes = Zeroizing::new(BASE64.decode(&joined).map_err(|_| damaged())?);
        let mut at = bytes.strip_prefix(MAGIC).ok_or_else(damaged)?;
        let (cipher, kdf) = (take(&mut at), take(&mut at));
        if cipher != Some(b"none") || kdf != Some(b"none") {
            return Err(refuse(
                "the SSH key in the vault has a passphrase, which nobody can type here; store the key without one",
            ));
        }
        let _options = take(&mut at).ok_or_else(damaged)?;
        if number(&mut at) != Some(1) {
            return Err(damaged());
        }
        let _public = take(&mut at).ok_or_else(damaged)?;
        let mut at = take(&mut at).ok_or_else(damaged)?;
        let check = (number(&mut at), number(&mut at));
        if check.0.is_none() || check.0 != check.1 {
            return Err(damaged());
        }
        if take(&mut at).ok_or_else(damaged)? != KIND {
            return Err(kind());
        }
        let public: [u8; 32] = take(&mut at)
            .and_then(|p| p.try_into().ok())
            .ok_or_else(damaged)?;
        // The seed, then the public half again.
        let pair: &[u8; 64] = take(&mut at)
            .and_then(|p| p.try_into().ok())
            .ok_or_else(damaged)?;
        // Refuses a pair whose public half is not the one of its seed: signing with such a pair
        // could give the seed away.
        let signing = SigningKey::from_keypair_bytes(pair).map_err(|_| damaged())?;
        if signing.verifying_key().to_bytes() != public {
            return Err(damaged());
        }
        Ok(Self {
            public,
            seed: Mutex::new(Some(Zeroizing::new(pair[..32].to_vec()))),
        })
    }

    /// The public key as a line of a `.pub` file.
    pub(crate) fn public_line(&self) -> String {
        format!("ssh-ed25519 {} vault", BASE64.encode(&blob(&self.public)))
    }

    /// Wipes the private half where it lies.
    pub(crate) fn wipe(&self) {
        *self.lock() = None;
    }

    #[cfg(test)]
    pub(crate) fn is_wiped(&self) -> bool {
        self.lock().is_none()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Zeroizing<Vec<u8>>>> {
        self.seed.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The answer to a request of the agent protocol: the key list, or the one signature with this
    /// key, after which the private half is gone. `None` is a failure answer.
    pub(crate) fn answer(&self, request: &[u8]) -> Option<Vec<u8>> {
        match *request.first()? {
            REQUEST_IDENTITIES => {
                let mut out = vec![IDENTITIES_ANSWER, 0, 0, 0, 1];
                put(&mut out, &blob(&self.public));
                put(&mut out, b"vault");
                Some(out)
            }
            SIGN_REQUEST => {
                let (key, data) = sign_request_parts(request)?;
                if key != blob(&self.public) {
                    return None;
                }
                let mut seed = self.lock();
                // The signing key is wiped at the end of this statement, the seed right after it.
                let signature =
                    SigningKey::from_bytes(seed.as_deref()?.as_slice().try_into().ok()?)
                        .sign(data)
                        .to_bytes();
                *seed = None;
                let mut inner = Vec::new();
                put(&mut inner, KIND);
                put(&mut inner, &signature);
                let mut out = vec![SIGN_RESPONSE];
                put(&mut out, &inner);
                Some(out)
            }
            _ => None,
        }
    }
}

/// Whether `data` is what an SSH client signs to log in with the key `key` (RFC 4252 section 7), or
/// its form bound to the host's key (`publickey-hostbound-v00@openssh.com` in OpenSSH's `PROTOCOL`):
/// nothing else is signed, so no signature of a file, a commit or another protocol leaves the relay.
pub(crate) fn is_login(data: &[u8], key: &[u8]) -> bool {
    const USERAUTH_REQUEST: u8 = 50;
    let mut at = data;
    let parse = || -> Option<bool> {
        let session = take(&mut at)?;
        let (kind, rest) = at.split_first()?;
        at = rest;
        let _user = take(&mut at)?;
        let service = take(&mut at)?;
        let method = take(&mut at)?;
        let (signed, rest) = at.split_first()?;
        at = rest;
        let algorithm = take(&mut at)?;
        let same_key = take(&mut at)? == key;
        let bound = method == b"publickey-hostbound-v00@openssh.com";
        if bound {
            take(&mut at).filter(|host_key| !host_key.is_empty())?;
        }
        Some(
            !session.is_empty()
                && *kind == USERAUTH_REQUEST
                && service == b"ssh-connection"
                && (bound || method == b"publickey")
                && *signed == 1
                && !algorithm.is_empty()
                && same_key
                && at.is_empty(),
        )
    };
    let mut parse = parse;
    parse().unwrap_or(false)
}

/// The key and the data a signature request of the agent protocol names.
pub(crate) fn sign_request_parts(request: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut at = request.strip_prefix(&[SIGN_REQUEST])?;
    Some((take(&mut at)?, take(&mut at)?))
}

/// The key of a line of a `.pub` file, as SSH writes it on the wire.
pub(crate) fn key_of_line(line: &str) -> Option<Vec<u8>> {
    BASE64
        .decode(line.split(' ').nth(1)?.trim().as_bytes())
        .ok()
}

/// The public key as SSH writes it on the wire.
pub(crate) fn blob(public: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, KIND);
    put(&mut out, public);
    out
}

/// Appends `bytes` as a string of SSH: its length, then the bytes. Only for short values.
pub(crate) fn put(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_be_bytes());
    out.extend(bytes);
}

/// Takes a number off the front of `at`.
fn number(at: &mut &[u8]) -> Option<u32> {
    let (head, rest) = at.split_first_chunk::<4>()?;
    *at = rest;
    Some(u32::from_be_bytes(*head))
}

/// Takes a string of SSH off the front of `at`.
fn take<'a>(at: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = number(at)? as usize;
    let (head, rest) = at.split_at_checked(len)?;
    *at = rest;
    Some(head)
}

/// A key made for the tests from a fixed seed, never one of a person.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    const SEED: [u8; 32] = [7; 32];
    /// The public half of [`SEED`].
    pub(crate) static TEST_PUBLIC: std::sync::LazyLock<[u8; 32]> =
        std::sync::LazyLock::new(|| SigningKey::from_bytes(&SEED).verifying_key().to_bytes());

    /// The key as `ssh-keygen` writes it, with `cipher`, the kind `kind` and the check number `b`
    /// beside the first one, 1.
    pub(crate) fn text_with(cipher: &[u8], kind: &[u8], b: u32, public: &[u8; 32]) -> String {
        let mut private = Vec::new();
        private.extend(1u32.to_be_bytes());
        private.extend(b.to_be_bytes());
        put(&mut private, kind);
        put(&mut private, public);
        put(&mut private, &[&SEED[..], &public[..]].concat());
        put(&mut private, b"comment");
        private.extend(1u8..=3);
        let mut out = MAGIC.to_vec();
        put(&mut out, cipher);
        put(&mut out, cipher);
        put(&mut out, b"");
        out.extend(1u32.to_be_bytes());
        put(&mut out, &blob(public));
        put(&mut out, &private);
        format!("{BEGIN}\n{}\n{END}\n", BASE64.encode(&out))
    }

    pub(crate) fn key_text() -> String {
        text_with(b"none", KIND, 1, &TEST_PUBLIC)
    }

    /// What a client signs to log in with the test key.
    pub(crate) fn login(service: &[u8], method: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        put(&mut out, b"session");
        out.push(50);
        put(&mut out, b"git");
        put(&mut out, service);
        put(&mut out, method);
        out.push(1);
        put(&mut out, KIND);
        put(&mut out, &blob(&TEST_PUBLIC));
        out
    }

    /// Whether `answer` is a signature answer over `data` with the test key.
    pub(crate) fn verifies(answer: &[u8], data: &[u8]) -> bool {
        let Some((&SIGN_RESPONSE, mut at)) = answer.split_first() else {
            return false;
        };
        let mut inner = take(&mut at).unwrap();
        assert_eq!(take(&mut inner).unwrap(), KIND);
        let signature = ed25519_dalek::Signature::from_slice(take(&mut inner).unwrap()).unwrap();
        ed25519_dalek::VerifyingKey::from_bytes(&TEST_PUBLIC)
            .unwrap()
            .verify_strict(data, &signature)
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{TEST_PUBLIC, key_text, login, text_with};
    use super::*;

    /// SPEC-0353 v11 AK-17: another kind, a passphrase and a damaged key are refused with the reason.
    #[test]
    fn only_a_whole_ed25519_key_is_taken() {
        assert!(OwnKey::from_openssh(&key_text()).is_ok());
        let why = |text: &str| OwnKey::from_openssh(text).err().unwrap().to_string();
        let rsa = key_text().replace("OPENSSH", "RSA");
        assert!(why(&rsa).contains("Ed25519"));
        assert!(why(&text_with(b"none", b"ssh-rsa", 1, &TEST_PUBLIC)).contains("Ed25519"));
        assert!(why(&text_with(b"aes256-ctr", KIND, 1, &TEST_PUBLIC)).contains("passphrase"));
        assert!(why(&text_with(b"none", KIND, 2, &TEST_PUBLIC)).contains("damaged"));
        // A public half of another key beside the seed.
        assert!(why(&text_with(b"none", KIND, 1, &[9; 32])).contains("damaged"));
        // Cut off at every place: refused, never a panic.
        let whole = key_text();
        let body = whole.lines().nth(1).unwrap();
        for end in (0..body.len()).step_by(4) {
            let cut = format!("{BEGIN}\n{}\n{END}", &body[..end]);
            assert!(OwnKey::from_openssh(&cut).is_err(), "{end}");
        }
    }

    /// SPEC-0353 v12 AK-17: only a login with this key is signed, in both of its forms.
    #[test]
    fn only_a_login_with_this_key_is_a_login() {
        const PLAIN: &[u8] = b"publickey";
        let key = blob(&TEST_PUBLIC);
        let plain = login(b"ssh-connection", PLAIN);
        assert!(is_login(&plain, &key));
        let mut bound = login(b"ssh-connection", b"publickey-hostbound-v00@openssh.com");
        assert!(!is_login(&bound, &key), "without the host's key");
        put(&mut bound, b"host key");
        assert!(is_login(&bound, &key));
        assert!(!is_login(&plain, &blob(&[9; 32])), "another key");
        assert!(!is_login(&login(b"ssh-userauth", PLAIN), &key));
        assert!(!is_login(&login(b"ssh-connection", b"hostbased"), &key));
        assert!(
            !is_login(&[&plain[..], b"x"].concat(), &key),
            "more behind it"
        );
        assert!(!is_login(b"SSHSIG\0\0\0\x04file", &key));
        for end in 0..plain.len() {
            assert!(!is_login(&plain[..end], &key), "{end}");
        }
    }

    /// The seed stays in the place it was first written to, so wiping that place is enough.
    #[test]
    fn the_seed_does_not_move_with_the_key() {
        let place = |k: &OwnKey| k.lock().as_ref().map(|s| s.as_ptr());
        let own = OwnKey::from_openssh(&key_text()).unwrap();
        let before = place(&own);
        let own = Box::new(own);
        assert!(before.is_some() && place(&own) == before);
    }

    /// A request for another key, or a cut one, gets no signature and leaves the key.
    #[test]
    fn a_request_for_another_key_gets_nothing() {
        let own = OwnKey::from_openssh(&key_text()).unwrap();
        let mut other = vec![SIGN_REQUEST];
        put(&mut other, &blob(&[9; 32]));
        put(&mut other, b"data");
        assert!(own.answer(&other).is_none());
        assert!(own.answer(&[SIGN_REQUEST, 0, 0, 0, 9]).is_none());
        assert!(own.answer(&[]).is_none());
        assert!(!own.is_wiped());
        own.wipe();
        assert!(own.is_wiped());
    }
}
