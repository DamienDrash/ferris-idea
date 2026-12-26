//! The audit log (`SPEC-0385` behaviours 31–38): segments of sealed lines, each line the record
//! encrypted with XChaCha20-Poly1305 under the segment's data key and chained to the one before
//! by SHA-256. A sealed `head` file after every append and an anchor in the key store find a log
//! that was cut off or rolled back; a head kept elsewhere proves the log up to it unchanged.
//! Retention (behaviour 39) removes old segments only after a sealed record names them.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use data_encoding::{BASE64URL_NOPAD, HEXLOWER};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{IdentityError, KeyRing, at_rest, io, private, random};

/// A segment grows to at most this many bytes.
pub const SEGMENT_BYTES: u64 = 64 * 1024 * 1024;
/// The anchor follows at least every this many records…
pub const ANCHOR_RECORDS: u64 = 100;
/// …and at least every this many seconds while records are written.
pub const ANCHOR_SECONDS: u64 = 600;
/// The longest field of a record, in bytes.
pub const FIELD_BYTES: usize = 1024;
const ANCHOR_ITEM: &str = "audit-anchor";
/// The shortest and longest retention in days (behaviour 39).
pub const RETENTION_DAYS: std::ops::RangeInclusive<u64> = 30..=3650;
/// The default retention in days (PO-STATUS question 58 d).
pub const DEFAULT_RETENTION_DAYS: u64 = 365;
const RETENTION_ACTION: &str = "audit.retention";
/// The first record of a log started after a finding (behaviour 38).
pub const BROKEN_ACTION: &str = "audit.broken";

fn retention_target(last_segment: u64, seq: u64, hash: &str) -> String {
    format!("segments 1-{last_segment}; seq {seq}; hash {hash}")
}

/// One record (behaviour 32). Never content, secrets, tokens or key material.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    /// From 1, set when appended.
    pub seq: u64,
    /// Unix seconds, set when appended.
    pub time: u64,
    /// Who acted: `person:<id> (<name>)`, `owner`, `device:…`, `ssh:<user>`, `agent:…`, `system`.
    pub actor: String,
    /// What was done, for example `signin.passkey`.
    pub action: String,
    /// On what.
    pub target: String,
    /// `ok` or a refusal code.
    pub outcome: String,
    /// The source address, empty when there is none.
    pub address: String,
}

/// The newest record's place in the chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Head {
    /// Its sequence number.
    pub seq: u64,
    /// Its hash, hex.
    pub hash: String,
    /// Its segment.
    pub segment: u64,
}

/// Where verification found the log changed (behaviour 36).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The segment, 0 when the finding is about the log as a whole.
    pub segment: u64,
    /// The sequence number where the log differs.
    pub seq: u64,
    /// What was found.
    pub what: String,
}

/// The result of a verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verification {
    /// No finding.
    pub intact: bool,
    /// The last record that verified.
    pub head: Option<Head>,
    /// The first finding.
    pub finding: Option<Finding>,
    /// With an expected head: whether the log still holds it unchanged.
    pub expected_head_found: Option<bool>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SegmentHeader {
    kind: String,
    format: u32,
    segment: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    seq: u64,
    prev: String,
    nonce: String,
    ct: String,
}

struct State {
    head: Head,
    segment_day: u64,
    segment_bytes: u64,
    key: Zeroizing<[u8; 32]>,
    since_anchor: u64,
    anchored_at: u64,
}

/// An audit log open for appending.
pub struct AuditLog {
    dir: PathBuf,
    keys: KeyRing,
    state: Mutex<Option<State>>,
}

fn zero_hash() -> String {
    "0".repeat(64)
}

fn segment_path(dir: &Path, n: u64) -> PathBuf {
    dir.join(format!("audit-{n}.log"))
}

fn key_path(dir: &Path, n: u64) -> PathBuf {
    dir.join(format!("audit-{n}.key"))
}

fn aad(segment: u64, seq: u64, prev: &str) -> Vec<u8> {
    format!("ferris-idea-audit/1|{segment}|{seq}|{prev}").into_bytes()
}

fn hash(prev: &str, line: &[u8]) -> String {
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    ctx.update(&HEXLOWER.decode(prev.as_bytes()).unwrap_or_default());
    ctx.update(line);
    HEXLOWER.encode(ctx.finish().as_ref())
}

fn clip(mut s: String) -> String {
    if s.len() > FIELD_BYTES {
        let mut end = FIELD_BYTES - 3;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
        s.push('…');
    }
    s
}

fn segment_key(keys: &KeyRing, dir: &Path, n: u64) -> Result<Zeroizing<[u8; 32]>, IdentityError> {
    let plain = at_rest::read(keys, &key_path(dir, n), "audit-key", false)?
        .ok_or_else(|| IdentityError::Corrupt(format!("the key of segment {n} is missing")))?;
    let key: [u8; 32] = plain[..]
        .try_into()
        .map_err(|_| IdentityError::Corrupt(format!("the key of segment {n} is damaged")))?;
    Ok(Zeroizing::new(key))
}

fn segments(dir: &Path) -> Result<Vec<u64>, IdentityError> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(out);
    };
    for e in entries {
        let name = e.map_err(io)?.file_name();
        let name = name.to_string_lossy();
        if let Some(n) = name
            .strip_prefix("audit-")
            .and_then(|r| r.strip_suffix(".log"))
            .and_then(|n| n.parse().ok())
        {
            out.push(n);
        }
    }
    out.sort_unstable();
    Ok(out)
}

fn read_head(keys: &KeyRing, dir: &Path) -> Result<Option<Head>, IdentityError> {
    match at_rest::read(keys, &dir.join("head"), "audit-head", false)? {
        None => Ok(None),
        Some(b) => serde_json::from_slice(&b)
            .map(Some)
            .map_err(|_| IdentityError::Corrupt("the head file is damaged".into())),
    }
}

fn read_anchor(keys: &KeyRing) -> Result<Option<Head>, IdentityError> {
    match keys.item(ANCHOR_ITEM)? {
        None => Ok(None),
        Some(b) => serde_json::from_slice(&b)
            .map(Some)
            .map_err(|_| IdentityError::KeyStore("the audit anchor is damaged".into())),
    }
}

/// Verifies the log in `dir` (behaviours 36, 37). Never repairs anything.
pub fn verify(
    keys: &KeyRing,
    dir: &Path,
    expected: Option<&Head>,
) -> Result<Verification, IdentityError> {
    let anchor = read_anchor(keys)?;
    let mut v = Verification {
        intact: true,
        head: None,
        finding: None,
        expected_head_found: expected.map(|_| false),
    };
    let mut prev = zero_hash();
    let mut seq = 0u64;
    let found = |v: &mut Verification, segment, seq, what: String| {
        if v.finding.is_none() {
            v.intact = false;
            v.finding = Some(Finding { segment, seq, what });
        }
    };
    let check = |v: &mut Verification, h: &Head| {
        if let Some(e) = expected.filter(|e| e.seq == h.seq) {
            v.expected_head_found = Some(e.hash == h.hash);
        }
    };
    let all = segments(dir)?;
    let first = all.first().copied().unwrap_or(1);
    // Segments before `first` count as removed only when a retention record names exactly them
    // and the place where the chain goes on (behaviour 39).
    let mut boundary: Option<String> = None;
    let mut confirmed = first == 1;
    'segments: for (i, n) in all.into_iter().enumerate() {
        if n != first + i as u64 {
            found(
                &mut v,
                first + i as u64,
                seq + 1,
                format!("segment {} is missing", first + i as u64),
            );
            break;
        }
        let key = match segment_key(keys, dir, n) {
            Ok(k) => k,
            Err(e) => {
                found(&mut v, n, seq + 1, e.to_string());
                break;
            }
        };
        let text = std::fs::read(segment_path(dir, n)).map_err(io)?;
        let mut lines = text.split(|b| *b == b'\n').filter(|l| !l.is_empty());
        let header: Option<SegmentHeader> =
            lines.next().and_then(|l| serde_json::from_slice(l).ok());
        if !header.is_some_and(|h| h.kind == "audit-segment" && h.format == 1 && h.segment == n) {
            found(&mut v, n, seq + 1, "the segment header was changed".into());
            break;
        }
        for line in lines {
            let opened = serde_json::from_slice::<Line>(line).ok().and_then(|l| {
                let nonce = HEXLOWER.decode(l.nonce.as_bytes()).ok()?;
                let ct = BASE64URL_NOPAD.decode(l.ct.as_bytes()).ok()?;
                let pt = XChaCha20Poly1305::new(&Key::from(*key))
                    .decrypt(
                        &XNonce::try_from(nonce.get(..24)?).ok()?,
                        Payload {
                            msg: &ct,
                            aad: &aad(n, l.seq, &l.prev),
                        },
                    )
                    .ok()?;
                let r: Record = serde_json::from_slice(&pt).ok()?;
                (r.seq == l.seq).then_some((l, r))
            });
            if let Some((l, _)) = opened.as_ref().filter(|_| !confirmed && boundary.is_none()) {
                seq = l.seq.saturating_sub(1);
                prev = l.prev.clone();
                boundary = Some(retention_target(first - 1, seq, &prev));
            }
            let want = seq + 1;
            let what = match opened.as_ref().map(|(l, _)| l) {
                None => Some("a line was changed (it does not open)".to_string()),
                Some(l) if l.seq != want => Some(format!(
                    "sequence number {} where {want} belongs: lines were removed, moved or doubled",
                    l.seq
                )),
                Some(l) if l.prev != prev => {
                    Some("the chain breaks: a line was moved or replaced".into())
                }
                _ => None,
            };
            if let Some(what) = what {
                found(&mut v, n, want, what);
                break 'segments;
            }
            if let Some((_, r)) = &opened {
                confirmed |= r.action == RETENTION_ACTION && boundary.as_ref() == Some(&r.target);
            }
            prev = hash(&prev, line);
            seq = want;
            let h = Head {
                seq,
                hash: prev.clone(),
                segment: n,
            };
            check(&mut v, &h);
            if anchor
                .as_ref()
                .is_some_and(|a| a.seq == seq && a.hash != prev)
            {
                found(
                    &mut v,
                    n,
                    seq,
                    "the record differs from the anchor in the key store".into(),
                );
                break 'segments;
            }
            v.head = Some(h);
        }
    }
    if v.intact && !confirmed {
        found(
            &mut v,
            1,
            1,
            format!(
                "segments 1 to {} are missing and no retention record names them",
                first - 1
            ),
        );
    }
    if v.intact {
        let last = v.head.as_ref().map_or(0, |h| h.seq);
        match read_head(keys, dir) {
            Err(e) => found(&mut v, 0, last, e.to_string()),
            Ok(None) if last > 0 => found(&mut v, 0, last, "the head file is missing".into()),
            Ok(Some(h)) if Some(&h) != v.head.as_ref() => found(
                &mut v,
                h.segment,
                last + 1,
                format!(
                    "the log ends at {last} but its head file says {}: cut off",
                    h.seq
                ),
            ),
            _ => {}
        }
        if let Some(a) = anchor.filter(|a| a.seq > last) {
            found(
                &mut v,
                a.segment,
                last + 1,
                format!(
                    "the log ends at {last} but the key store's anchor says {}: cut off or rolled back",
                    a.seq
                ),
            );
        }
    }
    Ok(v)
}

fn open_line(key: &[u8; 32], segment: u64, l: &Line) -> Result<Record, IdentityError> {
    let nonce = HEXLOWER.decode(l.nonce.as_bytes()).unwrap_or_default();
    let ct = BASE64URL_NOPAD.decode(l.ct.as_bytes()).unwrap_or_default();
    let pt = nonce
        .get(..24)
        .and_then(|nonce| XNonce::try_from(nonce).ok())
        .and_then(|nonce| {
            XChaCha20Poly1305::new(&Key::from(*key))
                .decrypt(
                    &nonce,
                    Payload {
                        msg: &ct,
                        aad: &aad(segment, l.seq, &l.prev),
                    },
                )
                .ok()
        })
        .map(Zeroizing::new)
        .ok_or_else(|| IdentityError::Corrupt("an audit line does not open".into()))?;
    serde_json::from_slice(&pt)
        .map_err(|_| IdentityError::Corrupt("an audit record is damaged".into()))
}

impl AuditLog {
    /// The log in `dir`; opening for appending happens at the first record and verifies the log
    /// first: a log with a finding is not continued (behaviour 38).
    pub fn new(dir: impl Into<PathBuf>, keys: KeyRing) -> Self {
        Self {
            dir: dir.into(),
            keys,
            state: Mutex::new(None),
        }
    }

    fn start_segment(&self, n: u64, prev: Head, now: u64) -> Result<State, IdentityError> {
        private::create_dir_all(&self.dir).map_err(io)?;
        let key = random::<32>()?;
        at_rest::write(
            &self.keys,
            &key_path(&self.dir, n),
            "audit-key",
            false,
            key.as_ref(),
        )?;
        let header = SegmentHeader {
            kind: "audit-segment".into(),
            format: 1,
            segment: n,
        };
        let mut line = serde_json::to_vec(&header).map_err(|e| IdentityError::Io(e.to_string()))?;
        line.push(b'\n');
        let mut f = private::append(&segment_path(&self.dir, n)).map_err(io)?;
        f.write_all(&line).and_then(|_| f.sync_all()).map_err(io)?;
        Ok(State {
            head: Head { segment: n, ..prev },
            segment_day: now / 86_400,
            segment_bytes: line.len() as u64,
            key,
            since_anchor: 0,
            anchored_at: now,
        })
    }

    fn load(&self, now: u64) -> Result<State, IdentityError> {
        let v = verify(&self.keys, &self.dir, None)?;
        if let Some(f) = v.finding {
            return self.restart(&f, now);
        }
        let last = segments(&self.dir)?.last().copied();
        match (v.head, last) {
            (Some(h), Some(n)) => {
                let bytes = std::fs::metadata(segment_path(&self.dir, n))
                    .map_err(io)?
                    .len();
                let day = std::fs::metadata(segment_path(&self.dir, n))
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(now, |d| d.as_secs());
                Ok(State {
                    key: segment_key(&self.keys, &self.dir, n)?,
                    head: h,
                    segment_day: day / 86_400,
                    segment_bytes: bytes,
                    since_anchor: 0,
                    anchored_at: now,
                })
            }
            (None, Some(n)) => Ok(State {
                key: segment_key(&self.keys, &self.dir, n)?,
                head: Head {
                    seq: 0,
                    hash: zero_hash(),
                    segment: n,
                },
                segment_day: now / 86_400,
                segment_bytes: std::fs::metadata(segment_path(&self.dir, n))
                    .map_err(io)?
                    .len(),
                since_anchor: 0,
                anchored_at: now,
            }),
            (_, None) => self.start_segment(
                1,
                Head {
                    seq: 0,
                    hash: zero_hash(),
                    segment: 0,
                },
                now,
            ),
        }
    }

    /// A log with a finding is not continued (behaviour 38): it moves aside, whole, to
    /// `<log>-broken-<now>` beside it, where nothing removes it, and a new log starts whose first
    /// record, `audit.broken`, names the finding and that folder. The anchor moves to it at once.
    fn restart(&self, f: &Finding, now: u64) -> Result<State, IdentityError> {
        let name = self
            .dir
            .file_name()
            .map_or_else(|| "audit".into(), |n| n.to_string_lossy().into_owned());
        let aside = self.dir.with_file_name(format!("{name}-broken-{now}"));
        std::fs::rename(&self.dir, &aside).map_err(io)?;
        let zero = Head {
            seq: 0,
            hash: zero_hash(),
            segment: 0,
        };
        let mut st = self.start_segment(1, zero, now)?;
        let record = Record {
            actor: "system".into(),
            action: BROKEN_ACTION.into(),
            target: format!(
                "segment {}, record {}: {}; the old log is kept in {}",
                f.segment,
                f.seq,
                f.what,
                aside.file_name().unwrap_or_default().to_string_lossy()
            ),
            outcome: "found".into(),
            ..Record::default()
        };
        let head = self.write(&mut st, record, now)?;
        let text = serde_json::to_vec(&head).map_err(|e| IdentityError::Io(e.to_string()))?;
        self.keys.put_item(ANCHOR_ITEM, &text)?;
        st.since_anchor = 0;
        st.anchored_at = now;
        Ok(st)
    }

    /// The folders of logs that were moved aside after a finding, oldest first.
    pub fn broken(&self) -> Vec<PathBuf> {
        let (Some(parent), Some(name)) = (self.dir.parent(), self.dir.file_name()) else {
            return Vec::new();
        };
        let prefix = format!("{}-broken-", name.to_string_lossy());
        let mut out: Vec<PathBuf> = std::fs::read_dir(parent)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
            .map(|e| e.path())
            .collect();
        out.sort();
        out
    }

    /// Appends `record` at `now` (Unix seconds) and answers the new head (behaviours 33–35).
    pub fn append(&self, record: Record, now: u64) -> Result<Head, IdentityError> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        // Another process of the same state folder may append too (a device action of the
        // command line beside a running listener): one writer at a time, and a log the other one
        // wrote to since is read again, so no sequence number is given twice.
        let _writer = self.writer_lock()?;
        let mut st = match guard.take() {
            Some(st) if !self.written_elsewhere(&st) => st,
            _ => self.load(now)?,
        };
        // A failed write leaves no state behind: the next record verifies the log again.
        let head = self.write(&mut st, record, now)?;
        *guard = Some(st);
        Ok(head)
    }

    /// The lock beside the log's folder, held while a record is written; beside it, not in it,
    /// because a log with a finding moves aside whole (behaviour 38).
    pub(crate) fn writer_lock(&self) -> Result<std::fs::File, IdentityError> {
        let mut name = self.dir.file_name().unwrap_or_default().to_os_string();
        name.push(".lock");
        let path = self.dir.with_file_name(name);
        if let Some(parent) = path.parent() {
            private::create_dir_all(parent).map_err(io)?;
        }
        let file = private::append(&path).map_err(io)?;
        file.lock().map_err(io)?;
        Ok(file)
    }

    /// Whether the log on disk is no longer where `st` left it.
    fn written_elsewhere(&self, st: &State) -> bool {
        let last = segments(&self.dir).ok().and_then(|s| s.last().copied());
        let bytes = std::fs::metadata(segment_path(&self.dir, st.head.segment)).map(|m| m.len());
        last != Some(st.head.segment) || bytes.ok() != Some(st.segment_bytes)
    }

    fn write(&self, st: &mut State, mut record: Record, now: u64) -> Result<Head, IdentityError> {
        if st.segment_bytes >= SEGMENT_BYTES || now / 86_400 != st.segment_day {
            let next = st.head.segment + 1;
            let mut fresh = self.start_segment(next, st.head.clone(), now)?;
            fresh.since_anchor = st.since_anchor;
            fresh.anchored_at = st.anchored_at;
            *st = fresh;
        }
        let n = st.head.segment;
        record.seq = st.head.seq + 1;
        record.time = now;
        for f in [
            &mut record.actor,
            &mut record.action,
            &mut record.target,
            &mut record.outcome,
            &mut record.address,
        ] {
            *f = clip(std::mem::take(f));
        }
        let plain = Zeroizing::new(
            serde_json::to_vec(&record).map_err(|e| IdentityError::Io(e.to_string()))?,
        );
        let nonce = random::<24>()?;
        let ct = XChaCha20Poly1305::new(&Key::from(*st.key))
            .encrypt(
                &XNonce::from(*nonce),
                Payload {
                    msg: &plain,
                    aad: &aad(n, record.seq, &st.head.hash),
                },
            )
            .map_err(|_| IdentityError::Io("encryption failed".into()))?;
        let line = Line {
            seq: record.seq,
            prev: st.head.hash.clone(),
            nonce: HEXLOWER.encode(nonce.as_ref()),
            ct: BASE64URL_NOPAD.encode(&ct),
        };
        let line = serde_json::to_vec(&line).map_err(|e| IdentityError::Io(e.to_string()))?;
        let mut f = private::append(&segment_path(&self.dir, n)).map_err(io)?;
        f.write_all(&[&line[..], b"\n"].concat())
            .and_then(|_| f.sync_all())
            .map_err(io)?;
        st.head = Head {
            seq: record.seq,
            hash: hash(&st.head.hash, &line),
            segment: n,
        };
        st.segment_bytes += line.len() as u64 + 1;
        st.since_anchor += 1;
        let head = st.head.clone();
        let text = serde_json::to_vec(&head).map_err(|e| IdentityError::Io(e.to_string()))?;
        at_rest::write(
            &self.keys,
            &self.dir.join("head"),
            "audit-head",
            false,
            &text,
        )?;
        if st.since_anchor >= ANCHOR_RECORDS || now >= st.anchored_at + ANCHOR_SECONDS {
            self.keys.put_item(ANCHOR_ITEM, &text)?;
            st.since_anchor = 0;
            st.anchored_at = now;
        }
        Ok(head)
    }

    /// Stores the head as the anchor now: at a clean shutdown and after a key rotation
    /// (behaviour 35).
    pub fn anchor(&self) -> Result<(), IdentityError> {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let head = match guard.as_ref() {
            Some(st) => Some(st.head.clone()),
            None => read_head(&self.keys, &self.dir)?,
        };
        match head.filter(|h| h.seq > 0) {
            Some(h) => {
                let text = serde_json::to_vec(&h).map_err(|e| IdentityError::Io(e.to_string()))?;
                self.keys.put_item(ANCHOR_ITEM, &text)
            }
            None => Ok(()),
        }
    }

    /// Removes the oldest segments whose last record is older than `days` (behaviour 39): first a
    /// record names them and where the chain goes on, then they go. The segment in use stays.
    /// Answers the removed segment numbers.
    pub fn retain(&self, days: u64, now: u64) -> Result<Vec<u64>, IdentityError> {
        if !RETENTION_DAYS.contains(&days) {
            return Err(IdentityError::Refused(format!(
                "the audit retention must be 30 to 3650 days, not {days}"
            )));
        }
        let all = segments(&self.dir)?;
        let cutoff = now.saturating_sub(days * 86_400);
        let mut gone: Vec<(u64, u64, String)> = Vec::new();
        for n in all.iter().copied().take(all.len().saturating_sub(1)) {
            let key = segment_key(&self.keys, &self.dir, n)?;
            let text = std::fs::read(segment_path(&self.dir, n)).map_err(io)?;
            let lines: Vec<&[u8]> = text
                .split(|b| *b == b'\n')
                .filter(|l| !l.is_empty())
                .collect();
            let Some(line) = lines.get(1..).and_then(|records| records.last()).copied() else {
                break;
            };
            let l: Line = serde_json::from_slice(line)
                .map_err(|_| IdentityError::Corrupt("an audit line is damaged".into()))?;
            let r = open_line(&key, n, &l)?;
            if r.time >= cutoff {
                break;
            }
            gone.push((n, l.seq, hash(&l.prev, line)));
        }
        let Some((last, seq, h)) = gone.last().cloned() else {
            return Ok(Vec::new());
        };
        let record = Record {
            actor: "system".into(),
            action: RETENTION_ACTION.into(),
            target: retention_target(last, seq, &h),
            outcome: "ok".into(),
            ..Record::default()
        };
        self.append(record, now)?;
        let removed: Vec<u64> = gone.iter().map(|g| g.0).collect();
        for n in &removed {
            std::fs::remove_file(segment_path(&self.dir, *n)).map_err(io)?;
            std::fs::remove_file(key_path(&self.dir, *n)).map_err(io)?;
        }
        Ok(removed)
    }

    /// Every record, oldest first, for queries; stops at the first line that does not open.
    pub fn records(&self) -> Result<Vec<Record>, IdentityError> {
        let mut out = Vec::new();
        for n in segments(&self.dir)? {
            let key = segment_key(&self.keys, &self.dir, n)?;
            let text = std::fs::read(segment_path(&self.dir, n)).map_err(io)?;
            for line in text
                .split(|b| *b == b'\n')
                .filter(|l| !l.is_empty())
                .skip(1)
            {
                let l: Line = serde_json::from_slice(line)
                    .map_err(|_| IdentityError::Corrupt("an audit line is damaged".into()))?;
                out.push(open_line(&key, n, &l)?);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
