//! `SPEC-0385` AK-19 and AK-20 (expected head): the chain verifies, and every kind of change is
//! found and named.

use std::sync::Arc;

use super::*;
use crate::{KeyProvider, MemoryProvider};

const DAY: u64 = 86_400;

fn rec(i: u64) -> Record {
    Record {
        actor: "person:prs_test (Ada)".into(),
        action: "signin.passkey".into(),
        target: format!("marker-target-{i}"),
        outcome: "ok".into(),
        address: "192.0.2.7".into(),
        ..Record::default()
    }
}

struct Fixture {
    dir: tempfile::TempDir,
    keys: KeyRing,
    provider: Arc<MemoryProvider>,
}

impl Fixture {
    fn new() -> Self {
        let provider = Arc::new(MemoryProvider::default());
        Self {
            dir: tempfile::tempdir().unwrap(),
            keys: KeyRing::new(provider.clone()),
            provider,
        }
    }
    fn path(&self) -> PathBuf {
        self.dir.path().join("audit")
    }
    fn log(&self) -> AuditLog {
        AuditLog::new(self.path(), self.keys.clone())
    }
    /// `n` records, a new segment each `per_day` records.
    fn fill(&self, log: &AuditLog, from: u64, n: u64, per_day: u64) -> Head {
        let mut head = None;
        for i in from..from + n {
            head = Some(
                log.append(rec(i), DAY * 100 + (i / per_day) * DAY + i)
                    .unwrap(),
            );
        }
        head.unwrap()
    }
    fn verify(&self) -> Verification {
        verify(&self.keys, &self.path(), None).unwrap()
    }
    fn lines(&self, n: u64) -> Vec<Vec<u8>> {
        std::fs::read(segment_path(&self.path(), n))
            .unwrap()
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .map(|l| l.to_vec())
            .collect()
    }
    fn write_lines(&self, n: u64, lines: &[Vec<u8>]) {
        let mut text = lines.join(&b'\n');
        text.push(b'\n');
        std::fs::write(segment_path(&self.path(), n), text).unwrap();
    }
}

fn finding(v: &Verification) -> &Finding {
    assert!(!v.intact, "{v:?}");
    v.finding.as_ref().unwrap()
}

#[test]
fn appends_across_segments_verify_and_stay_unreadable() {
    let f = Fixture::new();
    let log = f.log();
    let head = f.fill(&log, 0, 9, 3);
    assert_eq!((head.seq, head.segment), (9, 3));
    let v = f.verify();
    assert!(v.intact, "{v:?}");
    assert_eq!(v.head, Some(head));
    let records = log.records().unwrap();
    assert_eq!(records.len(), 9);
    assert_eq!(records[8].seq, 9);
    assert_eq!(records[4].target, "marker-target-4");
    for entry in std::fs::read_dir(f.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(!bytes.windows(13).any(|w| w == b"marker-target"));
        assert!(!bytes.windows(9).any(|w| w == b"192.0.2.7"));
    }
    // A second process continues the same chain.
    let again = f.log();
    assert_eq!(f.fill(&again, 9, 1, 3).seq, 10);
    assert!(f.verify().intact);
}

#[test]
fn a_changed_byte_is_found_where_it_is() {
    let f = Fixture::new();
    f.fill(&f.log(), 0, 6, 3);
    let mut lines = f.lines(2);
    let ct_at = lines[2].len() - 10;
    lines[2][ct_at] = if lines[2][ct_at] == b'A' { b'B' } else { b'A' };
    f.write_lines(2, &lines);
    let v = f.verify();
    assert_eq!(finding(&v).segment, 2);
    assert_eq!(finding(&v).seq, 5);
    assert!(finding(&v).what.contains("changed"), "{v:?}");
    // Behaviour 38: the broken log is not continued; it moves aside whole and a new log starts
    // whose first record names the finding.
    let log = f.log();
    log.append(rec(9), DAY * 200).unwrap();
    let aside = log.broken();
    assert_eq!(aside.len(), 1);
    assert!(
        aside[0].join("audit-2.log").exists(),
        "the evidence is kept"
    );
    let records = log.records().unwrap();
    assert_eq!(records[0].action, BROKEN_ACTION);
    assert!(
        records[0].target.contains("segment 2, record 5") && records[0].target.contains("broken"),
        "{:?}",
        records[0]
    );
    assert_eq!(records[1].target, "marker-target-9");
    assert!(f.verify().intact, "the new log verifies, anchor included");
    log.append(rec(10), DAY * 200 + 1).unwrap();
    assert_eq!(log.broken().len(), 1, "a sound log is not moved again");
}

#[test]
fn removed_swapped_and_doubled_lines_are_found() {
    let f = Fixture::new();
    f.fill(&f.log(), 0, 5, 100);
    let lines = f.lines(1);
    let saved = std::fs::read(segment_path(&f.path(), 1)).unwrap();
    for (what, edited, seq) in [
        ("removed", vec![0, 1, 2, 4, 5], 3),
        ("swapped", vec![0, 1, 3, 2, 4, 5], 2),
        ("doubled", vec![0, 1, 2, 2, 3, 4, 5], 3),
    ] {
        let picked: Vec<_> = edited.iter().map(|i| lines[*i].clone()).collect();
        f.write_lines(1, &picked);
        let v = f.verify();
        assert_eq!(finding(&v).seq, seq, "{what}: {v:?}");
        std::fs::write(segment_path(&f.path(), 1), &saved).unwrap();
    }
    assert!(f.verify().intact);
}

#[test]
fn a_missing_segment_and_a_cut_off_tail_are_found() {
    let f = Fixture::new();
    f.fill(&f.log(), 0, 6, 2);
    let mut lines = f.lines(3);
    lines.pop();
    f.write_lines(3, &lines);
    let v = f.verify();
    assert!(finding(&v).what.contains("cut off"), "{v:?}");
    assert_eq!(finding(&v).seq, 6);

    let g = Fixture::new();
    g.fill(&g.log(), 0, 6, 2);
    std::fs::remove_file(segment_path(&g.path(), 2)).unwrap();
    let v = g.verify();
    assert!(finding(&v).what.contains("segment 2 is missing"), "{v:?}");
}

#[test]
fn an_older_copy_of_the_whole_log_is_found_by_the_anchor() {
    let f = Fixture::new();
    let log = f.log();
    f.fill(&log, 0, 3, 1000);
    let copy = f.dir.path().join("copy");
    std::fs::create_dir(&copy).unwrap();
    for e in std::fs::read_dir(f.path()).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), copy.join(e.file_name())).unwrap();
    }
    f.fill(&log, 3, ANCHOR_RECORDS, 1000);
    std::fs::remove_dir_all(f.path()).unwrap();
    std::fs::rename(&copy, f.path()).unwrap();
    let v = f.verify();
    assert!(finding(&v).what.contains("anchor"), "{v:?}");
    assert_eq!(finding(&v).seq, 4);
}

#[test]
fn an_expected_head_survives_only_an_unchanged_log() {
    let f = Fixture::new();
    let log = f.log();
    let kept = f.fill(&log, 0, 3, 1000);
    f.fill(&log, 3, 4, 1000);
    let v = verify(&f.keys, &f.path(), Some(&kept)).unwrap();
    assert!(v.intact);
    assert_eq!(v.expected_head_found, Some(true));

    // Someone holding the key store rewrites the history: consistent, but not the kept head.
    std::fs::remove_dir_all(f.path()).unwrap();
    f.provider.delete(ANCHOR_ITEM).unwrap();
    let forged = f.log();
    for i in 0..7 {
        let mut r = rec(i);
        r.outcome = "refused".into();
        forged.append(r, DAY * 100 + i).unwrap();
    }
    let v = verify(&f.keys, &f.path(), Some(&kept)).unwrap();
    assert!(v.intact);
    assert_eq!(v.expected_head_found, Some(false));
}

#[test]
fn long_fields_are_clipped_and_the_anchor_follows() {
    let f = Fixture::new();
    let log = f.log();
    let mut r = rec(0);
    r.target = "é".repeat(FIELD_BYTES);
    log.append(r, DAY * 100).unwrap();
    let back = &log.records().unwrap()[0];
    assert!(back.target.len() <= FIELD_BYTES && back.target.ends_with('…'));
    assert!(f.keys.item(ANCHOR_ITEM).unwrap().is_none());
    log.anchor().unwrap();
    let anchor: Head = serde_json::from_slice(&f.keys.item(ANCHOR_ITEM).unwrap().unwrap()).unwrap();
    assert_eq!(anchor.seq, 1);
    log.append(rec(1), DAY * 100 + ANCHOR_SECONDS + 1).unwrap();
    let anchor: Head = serde_json::from_slice(&f.keys.item(ANCHOR_ITEM).unwrap().unwrap()).unwrap();
    assert_eq!(anchor.seq, 2, "ten minutes after the last anchor");
}

#[test]
fn a_rotation_keeps_the_log_verifiable() {
    let f = Fixture::new();
    let log = f.log();
    f.fill(&log, 0, 4, 2);
    assert_eq!(at_rest::rotate(&f.keys, &f.path(), &[]).unwrap(), 2);
    assert!(f.verify().intact);
    f.fill(&log, 4, 2, 2);
    assert!(f.verify().intact);
    assert_eq!(f.log().records().unwrap().len(), 6);
}

#[test]
fn retention_removes_old_segments_and_the_rest_verifies() {
    let f = Fixture::new();
    let log = f.log();
    f.fill(&log, 0, 8, 2); // segments 1-4, days 100-103
    let now = DAY * 100 + 3 * DAY + 40 * DAY;
    assert!(log.retain(29, now).is_err() && log.retain(3651, now).is_err());
    assert_eq!(
        log.retain(42, now).unwrap(),
        [1],
        "only day 100 is older than 42 days"
    );
    assert!(!segment_path(&f.path(), 1).exists() && !key_path(&f.path(), 1).exists());
    let v = f.verify();
    assert!(v.intact, "{v:?}");
    let last = log.records().unwrap().pop().unwrap();
    assert_eq!(last.action, "audit.retention");
    assert!(
        last.target.starts_with("segments 1-1; seq 2; hash "),
        "{}",
        last.target
    );
    assert_eq!(
        log.retain(42, now).unwrap(),
        Vec::<u64>::new(),
        "nothing more is old enough"
    );

    // A second run names everything removed so far; the segment in use always stays.
    assert_eq!(log.retain(30, now + 100 * DAY).unwrap(), [2, 3, 4]);
    let v = f.verify();
    assert!(v.intact, "{v:?}");
    log.append(rec(99), now + 100 * DAY).unwrap();
    assert!(f.verify().intact);
}

#[test]
fn segments_removed_without_a_retention_record_are_found() {
    let f = Fixture::new();
    f.fill(&f.log(), 0, 8, 2);
    for n in [1, 2] {
        std::fs::remove_file(segment_path(&f.path(), n)).unwrap();
    }
    let v = f.verify();
    assert!(
        finding(&v).what.contains("segments 1 to 2 are missing"),
        "{v:?}"
    );

    // A retention record for segment 1 does not cover the removal of segment 2 as well.
    let g = Fixture::new();
    let log = g.log();
    g.fill(&log, 0, 8, 2);
    log.retain(42, DAY * 143).unwrap();
    std::fs::remove_file(segment_path(&g.path(), 2)).unwrap();
    let v = g.verify();
    assert!(
        finding(&v).what.contains("segments 1 to 2 are missing"),
        "{v:?}"
    );
}

/// `SPEC-0385` behaviour 52: two writers of one log, as a listener and a device action of the
/// command line are, never give a sequence number twice; the log stays one intact chain.
#[test]
fn two_writers_of_one_log_keep_one_chain() {
    let f = Fixture::new();
    let (a, b) = (f.log(), f.log());
    a.append(rec(1), DAY).unwrap();
    b.append(rec(2), DAY).unwrap();
    let head = a.append(rec(3), DAY).unwrap();
    assert_eq!(head.seq, 3);
    b.append(rec(4), DAY).unwrap();
    let v = f.verify();
    assert!(v.intact, "{v:?}");
    assert_eq!(v.head.unwrap().seq, 4);
}
