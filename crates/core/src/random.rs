//! Random values from the operating system's source: session ids and bridge tokens
//! (`SPEC-0368` behaviours 15 and 20).

/// `N` random bytes. Panics when the system's random source is not available: without it no
/// secret or id can be made safely.
pub fn bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the system's random source is not available");
    b
}

/// A new random UUID version 4, lower-case with hyphens.
pub fn uuid_v4() -> String {
    let mut b = bytes::<16>();
    b[6] = 0x40 | (b[6] & 0x0f);
    b[8] = 0x80 | (b[8] & 0x3f);
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// `N` random bytes as `2 * N` lower-case hex digits (a token of 32 bytes is 64 digits).
pub fn hex<const N: usize>() -> String {
    bytes::<N>().iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn uuids_and_tokens_have_their_form() {
        let u = super::uuid_v4();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
        assert!(matches!(&u[19..20], "8" | "9" | "a" | "b"), "{u}");
        assert_ne!(u, super::uuid_v4());
        let t = super::hex::<32>();
        assert_eq!(t.len(), 64);
        assert!(t.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}
