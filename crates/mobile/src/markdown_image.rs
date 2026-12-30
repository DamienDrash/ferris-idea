//! The images of a Markdown preview (`SPEC-0326` v13 behaviour 80): only files of the project, only
//! kinds the phone's decoder is meant for, checked for their size before anything decodes them.

use std::fs::{self, File};
use std::io::Read;

use ferris_idea_languages::picture_header::picture_header;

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
        let (_, width, height) = picture_header(&bytes)
            .ok_or_else(|| refused("not a PNG, JPEG, GIF or WebP image, or it is damaged"))?;
        if u64::from(width) * u64::from(height) > MARKDOWN_IMAGE_MAX_PIXELS {
            return Err(refused("the image has more than 40 million pixels"));
        }
        Ok(bytes)
    }
}
