//! Pictures of a preview (`SPEC-0394` behaviours 12, 17 and 18): read only from inside the project,
//! known by their first bytes, and checked for their size before anything decodes them.

use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use ferris_idea_core::file_properties::{self, Refusal};
use ferris_idea_languages::picture_header::{PictureKind, picture_header};
use image::{AnimationDecoder, ImageDecoder, ImageFormat, ImageReader, Limits};

/// The largest file shown inside a document.
pub const PICTURE_MAX_BYTES_IN_DOCUMENT: u64 = 10 << 20;
/// The largest file shown by itself.
pub const PICTURE_MAX_BYTES: u64 = 50 << 20;
/// The most pixels of a picture.
pub const PICTURE_MAX_PIXELS: u64 = 40_000_000;
/// The longest side of a picture in pixels.
pub const PICTURE_MAX_SIDE: u32 = 16_384;
/// What a decoder may allocate: the pixels of the largest picture with 16 bits a channel, and room
/// to work.
const DECODER_MAX_ALLOC: u64 = 400 << 20;

/// Why a picture is not shown.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PictureFault {
    /// The path leads out of the project.
    #[error("the picture is not inside the project")]
    Outside,
    /// Not there or not readable.
    #[error("the picture cannot be read: {0}")]
    Unreadable(String),
    /// More bytes than the limit given.
    #[error("the picture is larger than {0} bytes")]
    TooLarge(u64),
    /// None of the four kinds, or without a size.
    #[error("not a PNG, JPEG, GIF or WebP picture, or it is damaged")]
    NotAPicture,
    /// Over [`PICTURE_MAX_PIXELS`] or [`PICTURE_MAX_SIDE`].
    #[error("the picture has {0} x {1} pixels, which is more than the preview shows")]
    TooManyPixels(u32, u32),
    /// The header is good, what follows is not.
    #[error("the picture is damaged")]
    Damaged,
}

/// Pixels to draw: red, green, blue and alpha, a byte each, colours not multiplied by alpha.
#[derive(Clone, PartialEq, Eq)]
pub struct Pixels {
    /// Pixels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// `width * height * 4` bytes, from the top left.
    pub rgba: Vec<u8>,
}

impl Pixels {
    /// The same picture with a longer side of at most `side`.
    pub fn at_most(self, side: u32) -> Self {
        let longer = self.width.max(self.height);
        if longer <= side || side == 0 {
            return self;
        }
        let part = |length: u32| {
            let less = u64::from(length) * u64::from(side) / u64::from(longer);
            less.max(1) as u32
        };
        let (width, height) = (part(self.width), part(self.height));
        let Some(image) = image::RgbaImage::from_raw(self.width, self.height, self.rgba) else {
            let rgba = Vec::new();
            let (width, height) = (0, 0);
            return Self {
                width,
                height,
                rgba,
            };
        };
        Self {
            width,
            height,
            rgba: image::imageops::thumbnail(&image, width, height).into_raw(),
        }
    }

    /// As a window draws it: blue, green, red and alpha.
    pub fn into_frame(mut self) -> image::Frame {
        for pixel in self.rgba.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let image = image::RgbaImage::from_raw(self.width, self.height, self.rgba);
        image::Frame::new(image.unwrap_or_default())
    }
}

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pixels({} x {})", self.width, self.height)
    }
}

/// What is known of a picture without decoding it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureInfo {
    /// Its kind by its first bytes.
    pub kind: PictureKind,
    /// Its width in pixels, as its header has it.
    pub width: u32,
    /// Its height in pixels, as its header has it.
    pub height: u32,
}

/// Reads the file `path` of the project `root`, at most `max` bytes. The path with every link
/// resolved must lie below the project's folder.
pub fn read_inside(root: &Path, path: &Path, max: u64) -> Result<Vec<u8>, PictureFault> {
    let unreadable = |e: std::io::Error| PictureFault::Unreadable(e.to_string());
    let full = file_properties::resolve(root, path).map_err(|e| match e {
        Refusal::Missing(why) => PictureFault::Unreadable(why),
        _ => PictureFault::Outside,
    })?;
    // Before it is opened: opening a pipe would wait for its other end.
    if !full.metadata().map_err(unreadable)?.is_file() {
        return Err(PictureFault::NotAPicture);
    }
    let mut bytes = Vec::new();
    // The limit holds for what is read, not for what the folder said before.
    File::open(&full)
        .and_then(|f| f.take(max + 1).read_to_end(&mut bytes))
        .map_err(unreadable)?;
    if bytes.len() as u64 > max {
        return Err(PictureFault::TooLarge(max));
    }
    Ok(bytes)
}

/// The kind and size of the picture `bytes`, when it is within the limits.
pub fn picture_info(bytes: &[u8]) -> Result<PictureInfo, PictureFault> {
    let (kind, width, height) = picture_header(bytes).ok_or(PictureFault::NotAPicture)?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels > PICTURE_MAX_PIXELS || width.max(height) > PICTURE_MAX_SIDE {
        return Err(PictureFault::TooManyPixels(width, height));
    }
    Ok(PictureInfo {
        kind,
        width,
        height,
    })
}

/// A decoded picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The first frame, turned as a photo says it was held.
    pub pixels: Pixels,
    /// Whether there are more frames, which are not shown.
    pub animated: bool,
}

/// Decodes `bytes` within the limits of behaviour 18.
pub fn decode_picture(bytes: &[u8]) -> Result<Picture, PictureFault> {
    let info = picture_info(bytes)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(PICTURE_MAX_SIDE);
    limits.max_image_height = Some(PICTURE_MAX_SIDE);
    limits.max_alloc = Some(DECODER_MAX_ALLOC);
    let format = match info.kind {
        PictureKind::Png => ImageFormat::Png,
        PictureKind::Jpeg => ImageFormat::Jpeg,
        PictureKind::Gif => ImageFormat::Gif,
        PictureKind::WebP => ImageFormat::WebP,
    };
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().map_err(|_| PictureFault::Damaged)?;
    // The decoder reads a header of its own: it must agree before it gets to work.
    if decoder.dimensions() != (info.width, info.height) {
        return Err(PictureFault::Damaged);
    }
    let turned = decoder.orientation().ok();
    let mut image =
        image::DynamicImage::from_decoder(decoder).map_err(|_| PictureFault::Damaged)?;
    if let Some(turned) = turned {
        image.apply_orientation(turned);
    }
    let image = image.into_rgba8();
    Ok(Picture {
        pixels: Pixels {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        },
        animated: is_animated(bytes, info.kind, limits),
    })
}

fn is_animated(bytes: &[u8], kind: PictureKind, limits: Limits) -> bool {
    match kind {
        PictureKind::Jpeg => false,
        // The flag of the extended header.
        PictureKind::WebP => bytes.get(12..16) == Some(b"VP8X") && bytes[20] & 2 != 0,
        // The chunk that says so stands before the pixels.
        PictureKind::Png => {
            let mut at = 8;
            while let Some(head) = bytes.get(at..at + 8) {
                match &head[4..] {
                    b"acTL" => return true,
                    b"IDAT" => return false,
                    _ => {}
                }
                let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]);
                at = at.saturating_add(12).saturating_add(length as usize);
            }
            false
        }
        PictureKind::Gif => image::codecs::gif::GifDecoder::new(Cursor::new(bytes))
            .and_then(|mut d| d.set_limits(limits).map(|()| d))
            .is_ok_and(|d| d.into_frames().nth(1).is_some_and(|f| f.is_ok())),
    }
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
