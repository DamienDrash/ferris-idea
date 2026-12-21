//! Encryption at rest (`SPEC-0385` behaviours 41–48): every protected file has its own data key,
//! wrapped with XChaCha20-Poly1305 under a versioned key-encryption key; the body is sealed in
//! chunks of 64 KiB (STREAM: chunk number and a final flag in the nonce), so a cut-off, reordered,
//! appended or changed chunk fails. Rotation rewraps the data keys and leaves the bodies alone.
//!
//! Layout: `FIAR\x01`, the header length (u32, big endian), the header as JSON, then per chunk
//! its length (u32) and its ciphertext with tag.

use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use data_encoding::HEXLOWER;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{IdentityError, KeyRing, io, private, random};

const MAGIC: &[u8; 5] = b"FIAR\x01";
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
const MAX_HEADER: usize = 4096;
const ALG: &str = "xchacha20poly1305";
const JOURNAL: &str = "rotation.json";

/// The KEK is rotated when it is this many days old (behaviour 44).
pub const ROTATE_DAYS: u64 = 90;

/// The header of a protected file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    /// What the file holds (`people`, `audit-segment`, …).
    pub kind: String,
    /// Format version, 1.
    pub format: u32,
    /// The algorithm, `xchacha20poly1305`.
    pub alg: String,
    /// 16 random bytes, hex.
    pub file: String,
    /// The KEK version the data key is wrapped under.
    pub kek: u32,
    /// The wrapping nonce, hex.
    pub wrap_nonce: String,
    /// The wrapped data key with its tag, hex.
    pub wrapped: String,
    /// The 19 random leading bytes of every chunk nonce, hex.
    pub nonce: String,
    /// The write counter (behaviour 47); 0 where it is not used.
    pub counter: u64,
}

fn corrupt(what: &str) -> IdentityError {
    IdentityError::Corrupt(format!(
        "{what}: the file was changed, cut off or is not ours"
    ))
}

fn wrap_aad(h: &Header) -> Vec<u8> {
    format!("ferris-idea-at-rest/1|{}|{}|{}", h.kind, h.file, h.kek).into_bytes()
}

fn body_aad(h: &Header) -> Vec<u8> {
    format!(
        "ferris-idea-at-rest/1|{}|{}|{}|{}",
        h.kind, h.file, h.counter, h.nonce
    )
    .into_bytes()
}

fn chunk_nonce(prefix: &[u8], index: u32, last: bool) -> XNonce {
    let mut n = [0u8; 24];
    n[..19].copy_from_slice(prefix);
    n[19..23].copy_from_slice(&index.to_be_bytes());
    n[23] = u8::from(last);
    XNonce::from(n)
}

fn cipher(key: &[u8; 32]) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(&Key::from(*key))
}

fn unwrap_key(keys: &KeyRing, h: &Header) -> Result<Zeroizing<[u8; 32]>, IdentityError> {
    let kek = keys.kek(h.kek)?;
    let nonce = HEXLOWER
        .decode(h.wrap_nonce.as_bytes())
        .map_err(|_| corrupt("header"))?;
    let wrapped = HEXLOWER
        .decode(h.wrapped.as_bytes())
        .map_err(|_| corrupt("header"))?;
    let nonce = XNonce::try_from(&nonce[..]).map_err(|_| corrupt("header"))?;
    let dk = cipher(&kek)
        .decrypt(
            &nonce,
            Payload {
                msg: &wrapped,
                aad: &wrap_aad(h),
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| corrupt("the data key"))?;
    let key: [u8; 32] = dk[..].try_into().map_err(|_| corrupt("the data key"))?;
    Ok(Zeroizing::new(key))
}

fn wrap_key(keys: &KeyRing, h: &mut Header, dk: &[u8; 32]) -> Result<(), IdentityError> {
    let (version, kek) = keys.current()?;
    h.kek = version;
    let nonce = random::<24>()?;
    let ct = cipher(&kek)
        .encrypt(
            &XNonce::from(*nonce),
            Payload {
                msg: dk,
                aad: &wrap_aad(h),
            },
        )
        .map_err(|_| IdentityError::Io("encryption failed".into()))?;
    h.wrap_nonce = HEXLOWER.encode(nonce.as_ref());
    h.wrapped = HEXLOWER.encode(&ct);
    Ok(())
}

fn with_header(h: &Header, body: &[u8]) -> Result<Vec<u8>, IdentityError> {
    let header = serde_json::to_vec(h).map_err(|e| IdentityError::Io(e.to_string()))?;
    let mut out = Vec::with_capacity(9 + header.len() + body.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(header.len() as u32).to_be_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(body);
    Ok(out)
}

/// The header and the body of a protected file's bytes.
pub fn split(bytes: &[u8]) -> Result<(Header, &[u8]), IdentityError> {
    let rest = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| corrupt("the start"))?;
    let len = rest.get(..4).ok_or_else(|| corrupt("the header"))?;
    let len = u32::from_be_bytes(len.try_into().map_err(|_| corrupt("the header"))?) as usize;
    if len > MAX_HEADER || rest.len() < 4 + len {
        return Err(corrupt("the header"));
    }
    let h: Header = serde_json::from_slice(&rest[4..4 + len]).map_err(|_| corrupt("the header"))?;
    if h.format != 1 || h.alg != ALG || h.file.len() != 32 || h.nonce.len() != 38 {
        return Err(corrupt("the header"));
    }
    Ok((h, &rest[4 + len..]))
}

/// `plaintext` sealed as a file of `kind` under a new data key and the current KEK.
pub fn seal(
    keys: &KeyRing,
    kind: &str,
    counter: u64,
    plaintext: &[u8],
) -> Result<Vec<u8>, IdentityError> {
    let dk = random::<32>()?;
    let mut h = Header {
        kind: kind.into(),
        format: 1,
        alg: ALG.into(),
        file: HEXLOWER.encode(random::<16>()?.as_ref()),
        kek: 0,
        wrap_nonce: String::new(),
        wrapped: String::new(),
        nonce: HEXLOWER.encode(random::<19>()?.as_ref()),
        counter,
    };
    wrap_key(keys, &mut h, &dk)?;
    let prefix = HEXLOWER
        .decode(h.nonce.as_bytes())
        .map_err(|_| corrupt("header"))?;
    let aad = body_aad(&h);
    let c = cipher(&dk);
    let chunks: Vec<&[u8]> = if plaintext.is_empty() {
        vec![&[]]
    } else {
        plaintext.chunks(CHUNK).collect()
    };
    let mut body = Vec::with_capacity(plaintext.len() + chunks.len() * (TAG + 4));
    for (i, chunk) in chunks.iter().enumerate() {
        let index = u32::try_from(i).map_err(|_| IdentityError::Io("file too large".into()))?;
        let nonce = chunk_nonce(&prefix, index, i + 1 == chunks.len());
        let ct = c
            .encrypt(
                &nonce,
                Payload {
                    msg: chunk,
                    aad: &aad,
                },
            )
            .map_err(|_| IdentityError::Io("encryption failed".into()))?;
        body.extend_from_slice(&(ct.len() as u32).to_be_bytes());
        body.extend_from_slice(&ct);
    }
    with_header(&h, &body)
}

/// The plaintext of a protected file of `kind`, with its header.
pub fn open(
    keys: &KeyRing,
    kind: &str,
    bytes: &[u8],
) -> Result<(Header, Zeroizing<Vec<u8>>), IdentityError> {
    let (h, mut body) = split(bytes)?;
    if h.kind != kind {
        return Err(corrupt("the kind"));
    }
    let dk = unwrap_key(keys, &h)?;
    let prefix = HEXLOWER
        .decode(h.nonce.as_bytes())
        .map_err(|_| corrupt("header"))?;
    let aad = body_aad(&h);
    let c = cipher(&dk);
    let mut out = Zeroizing::new(Vec::with_capacity(body.len()));
    let mut index: u32 = 0;
    loop {
        let len = body.get(..4).ok_or_else(|| corrupt("a chunk"))?;
        let len = u32::from_be_bytes(len.try_into().map_err(|_| corrupt("a chunk"))?) as usize;
        if !(TAG..=CHUNK + TAG).contains(&len) || body.len() < 4 + len {
            return Err(corrupt("a chunk"));
        }
        let ct = &body[4..4 + len];
        body = &body[4 + len..];
        let last = body.is_empty();
        let pt = c
            .decrypt(
                &chunk_nonce(&prefix, index, last),
                Payload { msg: ct, aad: &aad },
            )
            .map(Zeroizing::new)
            .map_err(|_| corrupt(&format!("chunk {index}")))?;
        out.extend_from_slice(&pt);
        if last {
            return Ok((h, out));
        }
        index = index.checked_add(1).ok_or_else(|| corrupt("a chunk"))?;
    }
}

/// The same file with its data key wrapped under the current KEK; the body is unchanged.
pub fn rewrap(keys: &KeyRing, bytes: &[u8]) -> Result<Vec<u8>, IdentityError> {
    let (mut h, body) = split(bytes)?;
    let dk = unwrap_key(keys, &h)?;
    wrap_key(keys, &mut h, &dk)?;
    with_header(&h, body)
}

/// Writes `plaintext` to `path` as a protected file. With `monotonic`, its counter is one above
/// the highest the key store has seen for `kind`, and the key store keeps it (behaviour 47).
pub fn write(
    keys: &KeyRing,
    path: &Path,
    kind: &str,
    monotonic: bool,
    plaintext: &[u8],
) -> Result<(), IdentityError> {
    let counter = if monotonic {
        keys.counter(kind)? + 1
    } else {
        0
    };
    private::replace(path, &seal(keys, kind, counter, plaintext)?).map_err(io)?;
    if monotonic {
        keys.raise_counter(kind, counter)?;
    }
    Ok(())
}

/// The plaintext of the protected file `path` (`None` when it does not exist). With `monotonic`,
/// a file older than the key store's counter is refused (behaviour 47).
pub fn read(
    keys: &KeyRing,
    path: &Path,
    kind: &str,
    monotonic: bool,
) -> Result<Option<Zeroizing<Vec<u8>>>, IdentityError> {
    let Some(bytes) = private::read(path).map_err(io)? else {
        // A store its key store has seen cannot have vanished on its own (behaviour 47).
        if monotonic && keys.counter(kind)? > 0 {
            return Err(IdentityError::Rollback(format!(
                "{} is missing although its key store has seen it; removed, or restored from a \
                 backup?",
                path.display()
            )));
        }
        return Ok(None);
    };
    let (h, plain) = open(keys, kind, &bytes)?;
    if monotonic {
        if h.counter < keys.counter(kind)? {
            return Err(IdentityError::Rollback(format!(
                "{} is older than its key; restored from a backup?",
                path.display()
            )));
        }
        keys.raise_counter(kind, h.counter)?;
    }
    Ok(Some(plain))
}

#[derive(Serialize, Deserialize)]
struct Journal {
    from: u32,
    to: u32,
}

fn protected_files(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), IdentityError> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Ok(());
    };
    for e in entries {
        let e = e.map_err(io)?;
        let t = e.file_type().map_err(io)?;
        if t.is_dir() {
            protected_files(&e.path(), out)?;
        } else if t.is_file() {
            let mut head = [0u8; 5];
            let n = std::io::Read::read(&mut std::fs::File::open(e.path()).map_err(io)?, &mut head)
                .map_err(io)?;
            if n == 5 && &head == MAGIC {
                out.push(e.path());
            }
        }
    }
    Ok(())
}

/// Rotates the KEK (behaviour 44): creates the next version, rewraps every protected file below
/// `root`, then deletes the old version. A journal in `root` lets the next call finish a rotation
/// that was cut short. Answers the new version.
pub fn rotate(keys: &KeyRing, root: &Path) -> Result<u32, IdentityError> {
    if !keys.makes_keys() {
        return Err(IdentityError::Refused(format!(
            "{} cannot make keys; the administrator supplies the next one",
            keys.provider_name()
        )));
    }
    let journal = root.join(JOURNAL);
    let job = match private::read(&journal).map_err(io)? {
        Some(b) => serde_json::from_slice(&b).map_err(|_| corrupt("the rotation journal"))?,
        None => {
            let (from, _) = keys.current()?;
            let job = Journal { from, to: from + 1 };
            let text = serde_json::to_vec(&job).map_err(|e| IdentityError::Io(e.to_string()))?;
            private::replace(&journal, &text).map_err(io)?;
            job
        }
    };
    keys.create(job.to)?;
    keys.set_current(job.to)?;
    let mut files = Vec::new();
    protected_files(root, &mut files)?;
    for f in files {
        let bytes = std::fs::read(&f).map_err(io)?;
        if split(&bytes)?.0.kek != job.to {
            private::replace(&f, &rewrap(keys, &bytes)?).map_err(io)?;
        }
    }
    keys.delete(job.from)?;
    std::fs::remove_file(&journal).map_err(io)?;
    Ok(job.to)
}

/// What [`maintain`] did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Upkeep {
    /// The KEK version in use afterwards.
    pub version: u32,
    /// Whether a rotation ran (a due one, or one cut short before).
    pub rotated: bool,
    /// Files rewrapped from an older KEK to the current one.
    pub rewrapped: usize,
    /// The KEK is due, but the provider waits for the administrator's next key.
    pub waiting_for_key: bool,
}

/// The upkeep at a start and once a day (behaviour 44): finishes a rotation cut short, moves files
/// still under an older KEK to the current one (the systemd provider's next key), and rotates when
/// the current KEK is [`ROTATE_DAYS`] old and the provider makes keys.
pub fn maintain(keys: &KeyRing, root: &Path, now: u64) -> Result<Upkeep, IdentityError> {
    if root.join(JOURNAL).exists() {
        let version = rotate(keys, root)?;
        keys.created(version, now)?;
        return Ok(Upkeep {
            version,
            rotated: true,
            rewrapped: 0,
            waiting_for_key: false,
        });
    }
    let (current, _) = keys.current()?;
    let mut files = Vec::new();
    protected_files(root, &mut files)?;
    let mut rewrapped = 0;
    for f in files {
        let bytes = std::fs::read(&f).map_err(io)?;
        if split(&bytes)?.0.kek != current {
            private::replace(&f, &rewrap(keys, &bytes)?).map_err(io)?;
            rewrapped += 1;
        }
    }
    let due = now >= keys.created(current, now)? + ROTATE_DAYS * 86_400;
    if due && keys.makes_keys() {
        let version = rotate(keys, root)?;
        keys.created(version, now)?;
        return Ok(Upkeep {
            version,
            rotated: true,
            rewrapped,
            waiting_for_key: false,
        });
    }
    Ok(Upkeep {
        version: current,
        rotated: false,
        rewrapped,
        waiting_for_key: due,
    })
}

/// Re-encrypts every protected file below `root` under a new data key (behaviour 45), keeping
/// its kind and counter; only on request. Answers how many files it rewrote.
pub fn rekey(keys: &KeyRing, root: &Path) -> Result<usize, IdentityError> {
    let mut files = Vec::new();
    protected_files(root, &mut files)?;
    for f in &files {
        let bytes = std::fs::read(f).map_err(io)?;
        let kind = split(&bytes)?.0.kind;
        let (h, plain) = open(keys, &kind, &bytes)?;
        private::replace(f, &seal(keys, &h.kind, h.counter, &plain)?).map_err(io)?;
    }
    Ok(files.len())
}

#[cfg(test)]
mod tests;
