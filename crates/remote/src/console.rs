//! Text a host program printed. Most programs print UTF-8; some Windows programs (`wsl.exe`
//! above all) print UTF-16LE even into a pipe, which read as UTF-8 shows a NUL byte after every
//! letter (Windows VM run of 2026-12-03, `SPEC-0321` behaviour 11). Those are decoded as UTF-16.

/// `bytes` as text: UTF-16LE when they start with its byte order mark or look like it (a NUL
/// in at least half of the odd positions and none in the even ones, so `"T\0h\0e\0"`), else
/// UTF-8, invalid sequences replaced.
pub fn console_text(bytes: &[u8]) -> String {
    let (utf16, body) = match bytes {
        [0xFF, 0xFE, rest @ ..] => (true, rest),
        _ => (looks_utf16le(bytes), bytes),
    };
    if !utf16 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let units: Vec<u16> = body
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)]))
        .collect();
    String::from_utf16_lossy(&units)
}

fn looks_utf16le(bytes: &[u8]) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    let odd_nul = bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count();
    let even_nul = bytes.iter().step_by(2).filter(|b| **b == 0).count();
    let odd = bytes.len() / 2;
    even_nul == 0 && odd_nul * 2 >= odd
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16le(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn wsl_output_in_utf16_is_decoded() {
        let text = "The Windows Subsystem for Linux is not installed.\r\n";
        assert_eq!(console_text(&utf16le(text)), text);
        let mut bom = vec![0xFF, 0xFE];
        bom.extend(utf16le("Ubuntu\r\nDebian\r\n"));
        assert_eq!(console_text(&bom), "Ubuntu\r\nDebian\r\n");
        // Letters outside ASCII survive (a distribution name, a German message).
        assert_eq!(console_text(&utf16le("Größe: Ü")), "Größe: Ü");
    }

    #[test]
    fn utf8_stays_utf8() {
        assert_eq!(console_text(b"Linux aarch64\n"), "Linux aarch64\n");
        assert_eq!(console_text("Größe".as_bytes()), "Größe");
        assert_eq!(console_text(b""), "");
        assert_eq!(console_text(b"ok"), "ok");
        // Binary output with NULs here and there is not taken for UTF-16.
        assert_eq!(console_text(b"\0a\0b"), "\0a\0b");
        // A byte order mark decides even for an odd length (the last byte stands alone).
        assert_eq!(console_text(b"\xff\xfeX"), "X");
    }
}
