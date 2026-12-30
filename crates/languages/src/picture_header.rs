//! The kind and size of a picture from its first bytes, before anything decodes it (`SPEC-0326` v13
//! behaviour 80, `SPEC-0394` behaviours 17 and 18).

/// The kinds a preview shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureKind {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF.
    Gif,
    /// WebP.
    WebP,
}

impl PictureKind {
    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Gif => "GIF",
            Self::WebP => "WebP",
        }
    }
}

/// Kind, width and height from the header of a PNG, JPEG, GIF or WebP picture; `None` for anything
/// else.
pub fn picture_header(b: &[u8]) -> Option<(PictureKind, u32, u32)> {
    let be16 = |at: usize| {
        Some(u32::from(u16::from_be_bytes(
            b.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let le16 = |at: usize| {
        Some(u32::from(u16::from_le_bytes(
            b.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let be32 = |at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let le24 = |at: usize| Some(le16(at)? | u32::from(*b.get(at + 2)?) << 16);
    let (kind, (width, height)) =
        if b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16)? == b"IHDR" {
            (PictureKind::Png, (be32(16)?, be32(20)?))
        } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
            (PictureKind::Gif, (le16(6)?, le16(8)?))
        } else if b.starts_with(b"RIFF") && b.get(8..12)? == b"WEBP" {
            let size = match b.get(12..16)? {
                b"VP8 " if b.get(23..26)? == b"\x9d\x01\x2a" => {
                    (le16(26)? & 0x3fff, le16(28)? & 0x3fff)
                }
                b"VP8L" if *b.get(20)? == 0x2f => {
                    let bits = le16(21)? | le16(23)? << 16;
                    ((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1)
                }
                b"VP8X" => (le24(24)? + 1, le24(27)? + 1),
                _ => return None,
            };
            (PictureKind::WebP, size)
        } else if b.starts_with(b"\xff\xd8\xff") {
            // The segments up to the frame header, which has the size.
            let mut at = 2;
            let size = loop {
                if *b.get(at)? != 0xff {
                    return None;
                }
                match *b.get(at + 1)? {
                    0xff => at += 1,
                    0x01 | 0xd0..=0xd7 => at += 2,
                    0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                        break (be16(at + 7)?, be16(at + 5)?);
                    }
                    0xd9 | 0xda => return None,
                    _ => at += 2 + be16(at + 2)? as usize,
                }
            };
            (PictureKind::Jpeg, size)
        } else {
            return None;
        };
    (width > 0 && height > 0).then_some((kind, width, height))
}
