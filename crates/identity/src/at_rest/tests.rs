//! `SPEC-0385` AK-21: sealing, tampering, rotation with resumption, rollback.

use std::sync::Arc;

use super::*;
use crate::MemoryProvider;

fn ring() -> (KeyRing, Arc<MemoryProvider>) {
    let p = Arc::new(MemoryProvider::default());
    (KeyRing::new(p.clone()), p)
}

fn body_offset(bytes: &[u8]) -> usize {
    9 + u32::from_be_bytes(bytes[5..9].try_into().unwrap()) as usize
}

/// The chunks of a file's body as (start, end) ranges including their length prefix.
fn chunks(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut at = body_offset(bytes);
    let mut out = Vec::new();
    while at < bytes.len() {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        out.push((at, at + 4 + len));
        at += 4 + len;
    }
    out
}

#[test]
fn every_size_opens_and_no_plaintext_is_stored() {
    let (keys, _) = ring();
    for size in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 3 * CHUNK + 17] {
        let plain: Vec<u8> = (0..size).map(|i| b"marker-"[i % 7]).collect();
        let sealed = seal(&keys, "people", 0, &plain).unwrap();
        assert_eq!(chunks(&sealed).len(), size.div_ceil(CHUNK).max(1));
        if size >= 7 {
            assert!(!sealed.windows(7).any(|w| w == b"marker-"));
        }
        let (h, back) = open(&keys, "people", &sealed).unwrap();
        assert_eq!(&back[..], &plain[..]);
        assert_eq!((h.kek, h.kind.as_str()), (1, "people"));
    }
}

#[test]
fn a_changed_header_or_a_moved_key_fails() {
    let (keys, _) = ring();
    let a = seal(&keys, "people", 4, b"alpha").unwrap();
    let b = seal(&keys, "people", 4, b"bravo").unwrap();
    assert!(open(&keys, "audit-segment", &a).is_err(), "kind is bound");

    let (ha, body_a) = split(&a).unwrap();
    let (hb, _) = split(&b).unwrap();
    // The counter is part of every chunk's associated data.
    let raised = Header {
        counter: 5,
        ..ha.clone()
    };
    assert!(open(&keys, "people", &with_header(&raised, body_a).unwrap()).is_err());
    // B's wrapped key in A's header: the wrap is bound to B's file id.
    let moved = Header {
        wrapped: hb.wrapped.clone(),
        wrap_nonce: hb.wrap_nonce.clone(),
        ..ha.clone()
    };
    assert!(open(&keys, "people", &with_header(&moved, body_a).unwrap()).is_err());
    // B's whole header in front of A's body: another data key.
    assert!(open(&keys, "people", &with_header(&hb, body_a).unwrap()).is_err());
    // An unknown field or a second algorithm is refused.
    let mut text = serde_json::to_value(&ha).unwrap();
    text["alg"] = "aes-256-gcm".into();
    let bytes = with_header(&serde_json::from_value(text).unwrap(), body_a).unwrap();
    assert!(matches!(
        open(&keys, "people", &bytes),
        Err(IdentityError::Corrupt(_))
    ));
}

#[test]
fn a_changed_missing_extra_or_reordered_chunk_fails() {
    let (keys, _) = ring();
    let plain = vec![7u8; 3 * CHUNK + 5];
    let sealed = seal(&keys, "people", 0, &plain).unwrap();
    let c = chunks(&sealed);
    assert_eq!(c.len(), 4);
    let head = &sealed[..c[0].0];
    let part = |i: usize| &sealed[c[i].0..c[i].1];

    let mut flipped = sealed.clone();
    flipped[c[1].0 + 10] ^= 1;
    let cut_last = [head, part(0), part(1), part(2)].concat();
    let cut_middle = [head, part(0), part(2), part(3)].concat();
    let swapped = [head, part(0), part(2), part(1), part(3)].concat();
    let appended = [head, part(0), part(1), part(2), part(3), part(3)].concat();
    let half = sealed[..c[3].0 + 9].to_vec();
    for (what, bytes) in [
        ("flipped", flipped),
        ("cut last", cut_last),
        ("cut middle", cut_middle),
        ("swapped", swapped),
        ("appended", appended),
        ("half chunk", half),
    ] {
        assert!(open(&keys, "people", &bytes).is_err(), "{what}");
    }
}

#[test]
fn rotation_rewraps_every_file_and_deletes_the_old_key() {
    let dir = tempfile::tempdir().unwrap();
    let (keys, provider) = ring();
    let a = dir.path().join("people.bin");
    let b = dir.path().join("audit/audit-1.log");
    write(&keys, &a, "people", true, b"alpha").unwrap();
    write(&keys, &b, "audit-segment", false, b"bravo").unwrap();
    std::fs::write(dir.path().join("notes.txt"), b"not ours").unwrap();
    let body_before = split(&std::fs::read(&b).unwrap()).unwrap().1.to_vec();

    assert_eq!(rotate(&keys, dir.path(), &[]).unwrap(), 2);
    assert!(!provider.items().contains(&"kek-1".to_string()));
    assert!(provider.items().contains(&"kek-2".to_string()));
    assert!(!dir.path().join(JOURNAL).exists());
    let bytes = std::fs::read(&b).unwrap();
    let (h, body) = split(&bytes).unwrap();
    assert_eq!(h.kek, 2);
    assert_eq!(body, &body_before[..], "bodies are not re-encrypted");
    assert_eq!(
        &read(&keys, &a, "people", true).unwrap().unwrap()[..],
        b"alpha"
    );
    assert_eq!(
        &read(&keys, &b, "audit-segment", false).unwrap().unwrap()[..],
        b"bravo"
    );
    assert_eq!(
        std::fs::read(dir.path().join("notes.txt")).unwrap(),
        b"not ours"
    );
}

#[test]
fn a_rotation_cut_short_is_finished_by_the_next_call() {
    let dir = tempfile::tempdir().unwrap();
    let (keys, provider) = ring();
    let files: Vec<_> = (0..3).map(|i| dir.path().join(format!("f{i}"))).collect();
    for f in &files {
        write(&keys, f, "people", false, b"x").unwrap();
    }
    // The state after a crash while rewrapping: journal, new key current, one file done.
    private::replace(&dir.path().join(JOURNAL), br#"{"from":1,"to":2}"#).unwrap();
    keys.create(2).unwrap();
    keys.set_current(2).unwrap();
    let done = rewrap(&keys, &std::fs::read(&files[0]).unwrap()).unwrap();
    private::replace(&files[0], &done).unwrap();
    for f in &files {
        assert!(
            read(&keys, f, "people", false).is_ok(),
            "both keys still open every file"
        );
    }

    assert_eq!(rotate(&keys, dir.path(), &[]).unwrap(), 2);
    assert!(!provider.items().contains(&"kek-1".to_string()));
    for f in &files {
        assert_eq!(split(&std::fs::read(f).unwrap()).unwrap().0.kek, 2);
        assert_eq!(&read(&keys, f, "people", false).unwrap().unwrap()[..], b"x");
    }
}

#[test]
fn an_older_copy_of_a_monotonic_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (keys, _) = ring();
    let path = dir.path().join("people.bin");
    write(&keys, &path, "people", true, b"one").unwrap();
    let old = std::fs::read(&path).unwrap();
    write(&keys, &path, "people", true, b"two").unwrap();
    assert_eq!(
        &read(&keys, &path, "people", true).unwrap().unwrap()[..],
        b"two"
    );
    std::fs::write(&path, old).unwrap();
    let err = read(&keys, &path, "people", true).unwrap_err();
    assert!(matches!(err, IdentityError::Rollback(_)), "{err:?}");
    assert!(err.to_string().contains("restored from a backup"));
}

#[test]
fn missing_key_and_link_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (keys, _) = ring();
    let sealed = seal(&keys, "people", 0, b"x").unwrap();
    let (other, _) = ring();
    let err = open(&other, "people", &sealed).unwrap_err();
    assert!(matches!(err, IdentityError::KeyStore(_)), "{err:?}");
    #[cfg(unix)]
    {
        let target = dir.path().join("target");
        std::fs::write(&target, &sealed).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(read(&keys, &link, "people", false).is_err());
        assert!(write(&keys, &link, "people", false, b"y").is_err());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.path().join("sub/file");
        write(&keys, &path, "people", false, b"z").unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&dir.path().join("sub")), 0o700);
    }
}

use crate::KeyProvider;

/// A provider that cannot make keys, as the systemd credential provider.
struct Supplied(MemoryProvider);

impl KeyProvider for Supplied {
    fn name(&self) -> String {
        "supplied".into()
    }
    fn get(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, String> {
        self.0.get(item)
    }
    fn put(&self, item: &str, value: &[u8]) -> Result<(), String> {
        self.0.put(item, value)
    }
    fn delete(&self, item: &str) -> Result<(), String> {
        self.0.delete(item)
    }
    fn makes_keys(&self) -> bool {
        false
    }
}

const DAY: u64 = 86_400;

/// `SPEC-0385` AK-29: the KEK is rotated once it is 90 days old, not before, and files written
/// meanwhile still open.
#[test]
fn a_kek_is_rotated_when_it_is_ninety_days_old() {
    let (keys, _) = ring();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("people.bin");
    write(&keys, &file, "people", true, b"kept").unwrap();
    let start = 1_000 * DAY;
    let none = maintain(&keys, dir.path(), &[], start).unwrap();
    assert_eq!((none.version, none.rotated, none.rewrapped), (1, false, 0));
    assert!(
        !maintain(&keys, dir.path(), &[], start + 89 * DAY)
            .unwrap()
            .rotated
    );
    let due = maintain(&keys, dir.path(), &[], start + 90 * DAY).unwrap();
    assert_eq!((due.version, due.rotated), (2, true));
    assert!(keys.kek(1).is_err(), "the old KEK is gone");
    assert_eq!(split(&std::fs::read(&file).unwrap()).unwrap().0.kek, 2);
    assert!(
        !maintain(&keys, dir.path(), &[], start + 91 * DAY)
            .unwrap()
            .rotated
    );
    assert_eq!(keys.created(2, 0).unwrap(), start + 90 * DAY);
    let plain = read(&keys, &file, "people", true).unwrap().unwrap();
    assert_eq!(plain.as_slice(), b"kept");
}

/// AK-29: a provider that cannot make keys waits for the administrator's next key, then every
/// file moves to it; asking it to rotate is refused.
#[test]
fn a_supplied_key_is_waited_for_and_then_taken_up() {
    let provider = Arc::new(Supplied(MemoryProvider::default()));
    let keys = KeyRing::new(provider.clone());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("people.bin");
    write(&keys, &file, "people", true, b"kept").unwrap();
    maintain(&keys, dir.path(), &[], 0).unwrap();
    let waiting = maintain(&keys, dir.path(), &[], 100 * DAY).unwrap();
    assert!(waiting.waiting_for_key && !waiting.rotated, "{waiting:?}");
    let err = rotate(&keys, dir.path(), &[]).unwrap_err().to_string();
    assert!(err.contains("administrator"), "{err}");

    provider.put("kek-2", &[7; 32]).unwrap();
    provider.put("kek-current", b"2").unwrap();
    let taken = maintain(&keys, dir.path(), &[], 100 * DAY).unwrap();
    assert_eq!(
        (taken.version, taken.rewrapped, taken.waiting_for_key),
        (2, 1, false)
    );
    provider.delete("kek-1").unwrap();
    let plain = read(&keys, &file, "people", true).unwrap().unwrap();
    assert_eq!(plain.as_slice(), b"kept");
}

/// AK-29: a rekey gives every file a new data key and keeps its content, kind and counter.
#[test]
fn a_rekey_replaces_every_data_key() {
    let (keys, _) = ring();
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("people.bin");
    let b = dir.path().join("audit/audit-1.key");
    write(&keys, &a, "people", true, b"one").unwrap();
    write(&keys, &b, "audit-key", false, b"two").unwrap();
    let before = [std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap()];
    assert_eq!(rekey(&keys, dir.path(), &[]).unwrap(), 2);
    for (path, old) in [&a, &b].into_iter().zip(before) {
        let new = std::fs::read(path).unwrap();
        let (h_old, h_new) = (split(&old).unwrap().0, split(&new).unwrap().0);
        assert_ne!(h_old.wrapped, h_new.wrapped);
        assert_ne!(h_old.file, h_new.file);
        assert_eq!((h_old.kind, h_old.counter), (h_new.kind, h_new.counter));
    }
    assert_eq!(
        read(&keys, &a, "people", true).unwrap().unwrap().as_slice(),
        b"one"
    );
    assert_eq!(
        read(&keys, &b, "audit-key", false)
            .unwrap()
            .unwrap()
            .as_slice(),
        b"two"
    );
}

/// SPEC-0385 AK-54: the upkeep holds lock files in the folder it looks through. An empty one is not
/// read through a second handle, which Windows refuses (error 33); one that holds a protected file
/// is an error that names it, before the old key goes: it is never left out.
#[test]
fn a_locked_file_is_never_read_and_never_left_out() {
    let (keys, _) = ring();
    let dir = tempfile::tempdir().unwrap();
    write(&keys, &dir.path().join("people.bin"), "people", true, b"x").unwrap();
    let path = dir.path().join("audit.lock");
    let lock = private::lock(&path).unwrap();
    assert_eq!(maintain(&keys, dir.path(), &[], 0).unwrap().version, 1);
    assert_eq!(rotate(&keys, dir.path(), &[]).unwrap(), 2);
    std::io::Write::write_all(&mut &lock, &seal(&keys, "people", 0, b"y").unwrap()).unwrap();
    for refused in [
        maintain(&keys, dir.path(), &[], 0).map(drop),
        rotate(&keys, dir.path(), &[]).map(drop),
        rekey(&keys, dir.path(), &[]).map(drop),
    ] {
        let e = refused.unwrap_err().to_string();
        assert!(e.contains("audit.lock"), "{e}");
    }
    assert!(keys.kek(2).is_ok(), "the key of the locked file stays");
    drop(lock);
    maintain(&keys, dir.path(), &[], 0).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(*open(&keys, "people", &bytes).unwrap().1, b"y");
}

/// AK-29: a people store its key store has seen cannot simply vanish.
#[test]
fn a_removed_people_store_is_refused() {
    let (keys, _) = ring();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("people.bin");
    assert!(read(&keys, &file, "people", true).unwrap().is_none());
    write(&keys, &file, "people", true, b"x").unwrap();
    std::fs::remove_file(&file).unwrap();
    let err = read(&keys, &file, "people", true).unwrap_err();
    assert!(matches!(err, IdentityError::Rollback(_)), "{err}");
    assert!(
        read(&keys, &dir.path().join("other.bin"), "other", false)
            .unwrap()
            .is_none()
    );
}
