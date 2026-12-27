//! The images of a Markdown preview (`SPEC-0326` v13 behaviour 80): only files of the project, only
//! kinds the phone's decoder is meant for, checked for their size before anything decodes them.

use std::fs::{self, File};
use std::io::Read;

use crate::local::io_error;
use crate::{LocalProject, MobileError};

/// The largest image the preview shows.
pub const MARKDOWN_IMAGE_MAX_BYTES: u64 = 10 << 20;
/// Its largest size in pixels.
pub const MARKDOWN_IMAGE_MAX_PIXELS: u64 = 40_000_000;
#[uniffi::export]
impl LocalProject {
    /// The bytes of an image of the project, checked for its kind and size (behaviour 80).
    pub fn markdown_image(&self, path: String) -> Result<Vec<u8>, MobileError> {
        let full = self.resolve(&path)?;
        let refused = |why: &str| MobileError::Local(format!("{path}: {why}"));
        let meta = fs::metadata(&full).map_err(|e| io_error(&full, &e))?;
        if !meta.is_file() {
            return Err(MobileError::NotAFile(path));
        }
        let mut bytes = Vec::new();
        // The limit holds for what is read, not for what the folder said before.
        File::open(&full)
            .and_then(|f| f.take(MARKDOWN_IMAGE_MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|e| io_error(&full, &e))?;
        if bytes.len() as u64 > MARKDOWN_IMAGE_MAX_BYTES {
            return Err(refused("the image is larger than 10 MB"));
        }
        let (width, height) = image_size(&bytes)
            .ok_or_else(|| refused("not a PNG, JPEG, GIF or WebP image, or it is damaged"))?;
        if u64::from(width) * u64::from(height) > MARKDOWN_IMAGE_MAX_PIXELS {
            return Err(refused("the image has more than 40 million pixels"));
        }
        Ok(bytes)
    }
}

/// Width and height from the header of a PNG, JPEG, GIF or WebP image; `None` for anything else.
fn image_size(b: &[u8]) -> Option<(u32, u32)> {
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
    let size = if b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16)? == b"IHDR" {
        (be32(16)?, be32(20)?)
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        (le16(6)?, le16(8)?)
    } else if b.starts_with(b"RIFF") && b.get(8..12)? == b"WEBP" {
        match b.get(12..16)? {
            b"VP8 " if b.get(23..26)? == b"\x9d\x01\x2a" => {
                (le16(26)? & 0x3fff, le16(28)? & 0x3fff)
            }
            b"VP8L" if *b.get(20)? == 0x2f => {
                let bits = le16(21)? | le16(23)? << 16;
                ((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1)
            }
            b"VP8X" => (le24(24)? + 1, le24(27)? + 1),
            _ => return None,
        }
    } else if b.starts_with(b"\xff\xd8\xff") {
        // The segments up to the frame header, which has the size.
        let mut at = 2;
        loop {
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
        }
    } else {
        return None;
    };
    (size.0 > 0 && size.1 > 0).then_some(size)
}
