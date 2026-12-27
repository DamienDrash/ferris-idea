//! `SPEC-0385` AK-48: what a changed journal, a cut-off end and a second writer do.

use std::sync::Arc;

use super::*;
use crate::MemoryProvider;

const K: &str = "room-journal:a";

struct Fixture {
    _dir: tempfile::TempDir,
    keys: KeyRing,
    path: PathBuf,
}

fn fixture(lines: &[&str]) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let path = dir.path().join("journal.jsonl");
    Log::create(&keys, &path, K, lines).unwrap();
    Fixture {
        _dir: dir,
        keys,
        path,
    }
}

impl Fixture {
    fn read(&self) -> Result<(Vec<String>, u64), IdentityError> {
        let mut out = Vec::new();
        let (_, torn) = Log::open(&self.keys, &self.path, K, &mut |l| {
            out.push(String::from_utf8(l.to_vec()).unwrap());
        })?;
        Ok((out, torn))
    }

    /// The header with record 0, and every other record.
    fn parts(&self) -> (Vec<u8>, Vec<Vec<u8>>) {
        let bytes = std::fs::read(&self.path).unwrap();
        let body = at_rest::split(&bytes).unwrap().1.len();
        let mut at = frame(&bytes, bytes.len() - body).unwrap().after;
        let head = bytes[..at].to_vec();
        let mut records = Vec::new();
        while let Some(f) = frame(&bytes, at) {
            records.push(bytes[at..f.after].to_vec());
            at = f.after;
        }
        (head, records)
    }

    fn put(&self, head: &[u8], records: &[&[u8]]) {
        std::fs::write(&self.path, [head, &records.concat()].concat()).unwrap();
    }
}

#[test]
fn a_changed_moved_removed_doubled_or_foreign_record_is_refused() {
    let f = fixture(&["one", "two", "three", "four"]);
    let (head, r) = f.parts();
    let r: Vec<&[u8]> = r.iter().map(|r| &r[..]).collect();
    assert_eq!(f.read().unwrap().0, ["one", "two", "three", "four"]);

    let mut flipped = r[1].to_vec();
    *flipped.last_mut().unwrap() ^= 1;
    let mut renumbered = r[2].to_vec();
    renumbered[4..12].copy_from_slice(&2u64.to_be_bytes());
    // A copy that went on by itself, as a restored backup does: same key, same place.
    let mut copy = Log::open(&f.keys, &f.path, K, &mut |_| {}).unwrap().0;
    f.put(&head, &r[..3]);
    copy.append(&f.keys, &["other"]).unwrap();
    copy.append(&f.keys, &["more"]).unwrap();
    let other = f.parts().1;
    let stranger = fixture(&["one", "two", "three", "four"]);
    let foreign = stranger.parts().1;

    for (what, records) in [
        ("flipped", vec![r[0], &flipped, r[2], r[3]]),
        ("moved", vec![r[1], r[0], r[2], r[3]]),
        ("removed", vec![r[0], r[2], r[3]]),
        ("removed and renumbered", vec![r[0], &renumbered, r[3]]),
        ("last but one removed", vec![r[0], r[1], r[3]]),
        ("doubled", vec![r[0], r[1], r[2], r[3], r[3]]),
        ("a branch's record", vec![r[0], r[1], r[2], r[3], &other[4]]),
        ("foreign", vec![r[0], &foreign[1], r[2], r[3]]),
    ] {
        f.put(&head, &records);
        let before = std::fs::read(&f.path).unwrap();
        if what == "a branch's record" {
            // Alone at the end it is no different from a write that was cut off: it is dropped.
            assert_eq!(f.read().unwrap().0.len(), 4, "{what}");
            continue;
        }
        let e = f.read().expect_err(what);
        assert!(matches!(e, IdentityError::Corrupt(_)), "{what}: {e}");
        assert_eq!(std::fs::read(&f.path).unwrap(), before, "{what}");
    }

    // Another header, record 0 changed, another kind, another key.
    let (other_head, _) = stranger.parts();
    f.put(&other_head, &r);
    f.read().unwrap_err();
    let mut first = head.clone();
    *first.last_mut().unwrap() ^= 1;
    f.put(&first, &[]);
    f.read().unwrap_err();
    f.put(&head, &r);
    assert!(Log::open(&f.keys, &f.path, "room-journal:b", &mut |_| {}).is_err());
    let e = Log::open(&stranger.keys, &f.path, K, &mut |_| {})
        .err()
        .unwrap();
    assert!(matches!(e, IdentityError::KeyStore(_)), "{e}");
}

/// At whatever byte the last write was cut off, the records before it are there and the next one
/// follows them.
#[test]
fn a_cut_off_end_is_dropped_and_written_over() {
    let f = fixture(&["one", "two"]);
    let (head, r) = f.parts();
    let whole = std::fs::read(&f.path).unwrap();
    for cut in head.len()..whole.len() {
        std::fs::write(&f.path, &whole[..cut]).unwrap();
        let (left, torn) = f.read().unwrap();
        let full = usize::from(cut >= head.len() + r[0].len());
        assert_eq!(left.len(), full, "cut at {cut}");
        assert_eq!(torn as usize, cut - head.len() - full * r[0].len());
        let mut log = Log::open(&f.keys, &f.path, K, &mut |_| {}).unwrap().0;
        log.append(&f.keys, &["after"]).unwrap();
        let (now, torn) = f.read().unwrap();
        assert_eq!((now.len(), torn), (full + 1, 0));
        assert_eq!(now.last().unwrap(), "after");
    }
    // Zeros in place of the last record: a file that grew before its data was written.
    let mut zeros = whole.clone();
    let from = whole.len() - r[1].len();
    zeros[from..].fill(0);
    std::fs::write(&f.path, zeros).unwrap();
    assert_eq!(f.read().unwrap().0, ["one"]);
}

/// A second process writes, and the file is replaced by a rekey, between two appends of the first.
#[test]
fn a_writer_goes_on_after_another_one() {
    let f = fixture(&[]);
    let open = || Log::open(&f.keys, &f.path, K, &mut |_| {}).unwrap().0;
    let (mut a, mut b) = (open(), open());
    a.append(&f.keys, &["a1", "a2"]).unwrap();
    b.append(&f.keys, &["b1"]).unwrap();
    a.append(&f.keys, &["a3"]).unwrap();
    let key = a.key.clone();
    Log::rekey(&f.keys, &f.path, K).unwrap();
    a.append(&f.keys, &["a4"]).unwrap();
    assert_ne!(*key, *a.key, "it goes on under the new data key");
    b.append(&f.keys, &["b2"]).unwrap();
    assert_eq!(f.read().unwrap().0, ["a1", "a2", "b1", "a3", "a4", "b2"]);
    // Two equal lines are two different ciphertexts.
    a.append(&f.keys, &["same", "same"]).unwrap();
    let r = f.parts().1;
    assert_ne!(r[6][12..], r[7][12..]);
}
