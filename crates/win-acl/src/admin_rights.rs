//! Who may change a program that Ferris IDEA is about to trust (`SPEC-0353` v13 behaviour 12h step 3): the
//! decision on an owner and an access list that `program.rs` has read. Plain code, tested on every
//! system.

/// The accounts that may change the system's programs: SYSTEM, the administrators and
/// `NT SERVICE\TrustedInstaller`.
const TRUSTED: [&str; 3] = [
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
];

/// `ACCESS_ALLOWED_ACE_TYPE` and `ACCESS_DENIED_ACE_TYPE` of `winnt.h`.
pub(crate) const ALLOWED: u8 = 0;
const DENIED: u8 = 1;
/// `INHERIT_ONLY_ACE` of `winnt.h`: the entry holds for what is made inside, not for the folder.
const INHERIT_ONLY: u8 = 0x8;
/// All that anybody may have: `FILE_GENERIC_READ | FILE_GENERIC_EXECUTE`, and `GENERIC_READ` and
/// `GENERIC_EXECUTE` as they are written before they are mapped. Every other bit can change something.
const READ_AND_RUN: u32 = 0x0012_00A9 | 0x8000_0000 | 0x2000_0000;

/// One entry of an access list.
pub(crate) struct Entry {
    pub(crate) kind: u8,
    pub(crate) flags: u8,
    pub(crate) mask: u32,
    /// The SID as text; empty for a kind that is neither allowed nor denied.
    pub(crate) sid: String,
}

/// A SID in its text form `S-1-…`, or `None` when `bytes` is none.
pub(crate) fn sid_text(bytes: &[u8]) -> Option<String> {
    let (&[revision, count], rest) = bytes.split_first_chunk::<2>()?;
    let (authority, parts) = rest.split_first_chunk::<6>()?;
    if parts.len() != usize::from(count) * 4 {
        return None;
    }
    let authority = authority.iter().fold(0u64, |n, b| n << 8 | u64::from(*b));
    let mut text = format!("S-{revision}-{authority}");
    for part in parts.as_chunks::<4>().0 {
        text.push_str(&format!("-{}", u32::from_le_bytes(*part)));
    }
    Some(text)
}

/// Why somebody other than [`TRUSTED`] can change what has this owner and access list (`None`: no
/// list, which allows everybody everything), or `None` when nobody can.
pub(crate) fn who_else_may_change(owner: &str, entries: Option<&[Entry]>) -> Option<String> {
    // The owner may always write a new list.
    if !TRUSTED.contains(&owner) {
        return Some(format!("it belongs to {owner}"));
    }
    let Some(entries) = entries else {
        return Some("it has no access list".into());
    };
    entries.iter().find_map(|e| {
        if e.kind == DENIED || e.flags & INHERIT_ONLY != 0 {
            return None;
        }
        if e.kind != ALLOWED {
            return Some("its access list has an entry of an unknown kind".into());
        }
        (e.mask & !READ_AND_RUN != 0 && !TRUSTED.contains(&e.sid.as_str()))
            .then(|| format!("{} may change it", e.sid))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEM: &str = TRUSTED[0];
    const INSTALLER: &str = TRUSTED[2];
    const USERS: &str = "S-1-5-32-545";
    const SOMEBODY: &str = "S-1-5-21-1-2-3-1001";
    const FULL: u32 = 0x001F_01FF;

    fn entry(kind: u8, flags: u8, mask: u32, sid: &str) -> Entry {
        Entry {
            kind,
            flags,
            mask,
            sid: sid.into(),
        }
    }

    #[test]
    fn a_sid_is_written_as_windows_writes_it() {
        let users = [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 0x21, 2, 0, 0];
        assert_eq!(sid_text(&users).as_deref(), Some(USERS));
        assert_eq!(sid_text(&users[..15]), None);
        assert_eq!(sid_text(&[1]), None);
    }

    /// The list of `C:\Program Files` on Windows 11, read on 2026-12-25.
    #[test]
    fn the_program_folder_of_windows_is_the_administrators_alone() {
        let list = [
            entry(0, 0, FULL, INSTALLER),
            entry(0, 0x0A, FULL, INSTALLER),
            entry(0, 0, 0x0013_01BF, SYSTEM),
            entry(0, 0, 0x0013_01BF, TRUSTED[1]),
            entry(0, 0, 0x0012_00A9, USERS),
            entry(0, 0x0B, 0xA000_0000, USERS),
            // CREATOR OWNER, for what is made inside only.
            entry(0, 0x0B, 0x1000_0000, "S-1-3-0"),
            entry(0, 0, 0x0012_00A9, "S-1-15-2-1"),
        ];
        assert_eq!(who_else_may_change(INSTALLER, Some(&list)), None);
        assert_eq!(who_else_may_change(SYSTEM, Some(&[])), None);
    }

    #[test]
    fn anybody_elses_right_to_change_it_is_named() {
        // Every single right beyond reading and running: write, append, attributes, delete a child,
        // delete, a new list, a new owner, all generic rights but reading and running.
        for mask in [
            0x2,
            0x4,
            0x10,
            0x40,
            0x100,
            0x1_0000,
            0x4_0000,
            0x8_0000,
            0x200_0000,
            0x1000_0000,
            0x4000_0000,
        ] {
            let list = [
                entry(0, 0, FULL, SYSTEM),
                entry(0, 0, 0x0012_00A9 | mask, USERS),
            ];
            let why = who_else_may_change(SYSTEM, Some(&list)).unwrap();
            assert!(why.contains(USERS), "{mask:x}: {why}");
        }
    }

    #[test]
    fn another_owner_no_list_and_an_unknown_entry_are_no_yes() {
        let fine = [entry(0, 0, FULL, SYSTEM)];
        let why = who_else_may_change(SOMEBODY, Some(&fine)).unwrap();
        assert!(why.contains(SOMEBODY), "{why}");
        assert!(who_else_may_change(SYSTEM, None).is_some());
        // An entry with a condition (type 9) is not read, so it is not trusted.
        assert!(who_else_may_change(SYSTEM, Some(&[entry(9, 0, 1, "")])).is_some());
        // A denial takes rights away only.
        assert_eq!(
            who_else_may_change(SYSTEM, Some(&[entry(1, 0, FULL, USERS)])),
            None
        );
    }
}
