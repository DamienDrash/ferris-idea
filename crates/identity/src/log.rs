//! A protected file that grows at its end (`SPEC-0385` behaviour 46a), for the journal of a room:
//! the header of [`crate::at_rest`], then one sealed record per entry. A record's nonce is random,
//! since a torn end is written again and a backup may go on beside its original; its number and
//! the tag of the record before are bound, so no record is changed, moved, left out or taken from
//! another file unnoticed. Rotation rewraps the header and leaves the records alone.
//!
//! A record: its length (u32, big endian), its number (u64), the nonce, the ciphertext with tag.
//! Record 0 is empty and is written together with the header.

use std::io::Read;
use std::path::{Path, PathBuf};

use chacha20poly1305::XNonce;
use chacha20poly1305::aead::{Aead, Payload};
use data_encoding::HEXLOWER;
use zeroize::Zeroizing;

use crate::at_rest::{self, Header, cipher, corrupt, fresh, unwrap_key, with_header};
use crate::{IdentityError, KeyRing, io, private, random};

/// What the kinds of protected logs begin with.
pub const KIND: &str = "room-journal:";
const TAG: usize = 16;
const NONCE: usize = 24;
/// Number, nonce and tag of an empty record.
const LEAST: usize = 8 + NONCE + TAG;
/// The most one record holds.
const MOST: usize = 1 << 30;

/// Whether a protected file of `kind` is a log.
pub fn is_log(kind: &str) -> bool {
    kind.starts_with(KIND)
}

/// A log open for appending: where it ends and what the next record continues.
pub struct Log {
    path: PathBuf,
    header: Header,
    /// The header as it lies in the file: another one means the file was replaced.
    head: Vec<u8>,
    key: Zeroizing<[u8; 32]>,
    next: u64,
    prev: [u8; TAG],
    end: u64,
}

/// A whole record as it lies in the file.
struct Frame<'a> {
    number: u64,
    nonce: &'a [u8],
    ct: &'a [u8],
    after: usize,
}

fn frame(bytes: &[u8], at: usize) -> Option<Frame<'_>> {
    let rest = bytes.get(at..)?;
    let len = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
    if !(LEAST..=MOST).contains(&len) {
        return None;
    }
    let body = rest.get(4..4 + len)?;
    Some(Frame {
        number: u64::from_be_bytes(body[..8].try_into().ok()?),
        nonce: &body[8..8 + NONCE],
        ct: &body[8 + NONCE..],
        after: at + 4 + len,
    })
}

fn tag_of(ct: &[u8]) -> [u8; TAG] {
    let mut tag = [0; TAG];
    tag.copy_from_slice(&ct[ct.len() - TAG..]);
    tag
}

fn aad(h: &Header, number: u64, prev: &[u8; TAG]) -> Vec<u8> {
    format!(
        "ferris-idea-at-rest-log/1|{}|{}|{}|{number}|{}",
        h.kind,
        h.file,
        h.nonce,
        HEXLOWER.encode(prev)
    )
    .into_bytes()
}

impl Log {
    /// Writes the log `path` anew with `lines`, in place of what is there.
    pub fn create<L: AsRef<[u8]>>(
        keys: &KeyRing,
        path: &Path,
        kind: &str,
        lines: impl IntoIterator<Item = L>,
    ) -> Result<Self, IdentityError> {
        let (header, key) = fresh(keys, kind, 0)?;
        let head = with_header(&header, &[])?;
        let mut log = Self {
            path: path.to_path_buf(),
            header,
            end: head.len() as u64,
            head,
            key,
            next: 0,
            prev: [0; TAG],
        };
        let mut bytes = log.head.clone();
        log.seal(&[], &mut bytes)?;
        for line in lines {
            log.seal(line.as_ref(), &mut bytes)?;
        }
        private::replace(path, &bytes).map_err(io)?;
        log.end = bytes.len() as u64;
        Ok(log)
    }

    /// Opens the log `path`, handing every line to `each`. Answers how many bytes of records cut
    /// off while they were written lie at its end; they go with the next append.
    pub fn open(
        keys: &KeyRing,
        path: &Path,
        kind: &str,
        each: &mut dyn FnMut(&[u8]),
    ) -> Result<(Self, u64), IdentityError> {
        let bytes = private::read(path)
            .map_err(io)?
            .ok_or_else(|| corrupt("the journal is missing"))?;
        let (header, body) = at_rest::split(&bytes)?;
        if header.kind != kind {
            return Err(corrupt("the kind"));
        }
        let key = unwrap_key(keys, &header)?;
        let head = bytes[..bytes.len() - body.len()].to_vec();
        let mut log = Self {
            path: path.to_path_buf(),
            header,
            end: head.len() as u64,
            head,
            key,
            next: 0,
            prev: [0; TAG],
        };
        let torn = log.read_on(&bytes, 0, each)?;
        // Record 0 came with the header in one step: without it the header itself was changed.
        if log.next == 0 {
            return Err(corrupt("the first record"));
        }
        Ok((log, torn))
    }

    /// The log `path` under a new data key, with the same lines.
    pub fn rekey(keys: &KeyRing, path: &Path, kind: &str) -> Result<(), IdentityError> {
        let mut lines: Vec<Zeroizing<Vec<u8>>> = Vec::new();
        Self::open(keys, path, kind, &mut |l| {
            lines.push(Zeroizing::new(l.to_vec()));
        })?;
        Self::create(keys, path, kind, lines.iter().map(|l| &l[..])).map(drop)
    }

    fn seal(&mut self, line: &[u8], out: &mut Vec<u8>) -> Result<(), IdentityError> {
        if line.len() > MOST - LEAST {
            return Err(IdentityError::Io("a journal entry is too large".into()));
        }
        let nonce = random::<NONCE>()?;
        let ct = cipher(&self.key)
            .encrypt(
                &XNonce::from(*nonce),
                Payload {
                    msg: line,
                    aad: &aad(&self.header, self.next, &self.prev),
                },
            )
            .map_err(|_| IdentityError::Io("encryption failed".into()))?;
        out.extend_from_slice(&((8 + NONCE + ct.len()) as u32).to_be_bytes());
        out.extend_from_slice(&self.next.to_be_bytes());
        out.extend_from_slice(nonce.as_ref());
        out.extend_from_slice(&ct);
        self.prev = tag_of(&ct);
        self.next += 1;
        Ok(())
    }

    fn unseal(&self, f: &Frame<'_>, prev: &[u8; TAG]) -> Option<Zeroizing<Vec<u8>>> {
        cipher(&self.key)
            .decrypt(
                &XNonce::try_from(f.nonce).ok()?,
                Payload {
                    msg: f.ct,
                    aad: &aad(&self.header, f.number, prev),
                },
            )
            .ok()
            .map(Zeroizing::new)
    }

    /// Reads on from where this log ends in `bytes`, which begin at the file's place `from`.
    /// What does not open at the end is a write that was cut off; when a later record still opens,
    /// or a whole record has another number than its place, the file was changed.
    fn read_on(
        &mut self,
        bytes: &[u8],
        from: u64,
        each: &mut dyn FnMut(&[u8]),
    ) -> Result<u64, IdentityError> {
        let mut at = (self.end - from) as usize;
        while let Some(f) = frame(bytes, at) {
            if f.number != self.next {
                return Err(corrupt(&format!("journal record {}", self.next)));
            }
            let Some(line) = self.unseal(&f, &self.prev) else {
                let mut before = f;
                while let Some(later) = frame(bytes, before.after) {
                    if self.unseal(&later, &tag_of(before.ct)).is_some() {
                        return Err(corrupt(&format!("journal record {}", self.next)));
                    }
                    before = later;
                }
                break;
            };
            if self.next > 0 {
                each(&line);
            }
            self.prev = tag_of(f.ct);
            self.next += 1;
            at = f.after;
        }
        self.end = from + at as u64;
        Ok((bytes.len() - at) as u64)
    }

    /// Writes `lines` at the end. Another process may have gone on with the file or replaced it
    /// since: then what is new is read first. The caller holds the room's lock.
    pub fn append<L: AsRef<[u8]>>(
        &mut self,
        keys: &KeyRing,
        lines: &[L],
    ) -> Result<(), IdentityError> {
        let mut f = private::open(&self.path).map_err(io)?;
        let mut head = vec![0; self.head.len()];
        let same = f.read_exact(&mut head).is_ok() && head == self.head;
        let len = f.metadata().map_err(io)?.len();
        if !same || len < self.end {
            *self = Self::open(keys, &self.path, &self.header.kind, &mut |_| {})?.0;
        } else if len > self.end {
            let mut new = Vec::new();
            std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(self.end)).map_err(io)?;
            f.read_to_end(&mut new).map_err(io)?;
            self.read_on(&new, self.end, &mut |_| {})?;
        }
        let (next, prev) = (self.next, self.prev);
        let mut bytes = Vec::new();
        let written = lines
            .iter()
            .try_for_each(|l| self.seal(l.as_ref(), &mut bytes))
            .and_then(|()| private::write_at_end(&mut f, self.end, &bytes).map_err(io));
        match written {
            Ok(()) => self.end += bytes.len() as u64,
            Err(_) => (self.next, self.prev) = (next, prev),
        }
        written
    }
}

#[cfg(test)]
mod tests;
