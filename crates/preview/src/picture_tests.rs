use std::fs;

use image::codecs::gif::GifEncoder;
use image::{Frame, Rgba, RgbaImage};

use super::*;

/// A picture that is red at the top left and else half-transparent blue.
fn image(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| match (x, y) {
        (0, 0) => Rgba([255, 0, 0, 255]),
        _ => Rgba([0, 0, 255, 128]),
    })
}

fn encoded(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
    let image = image::DynamicImage::from(image(width, height));
    let image = match format {
        ImageFormat::Jpeg => image.into_rgb8().into(),
        _ => image,
    };
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, format).unwrap();
    out.into_inner()
}

const ALL: [(ImageFormat, PictureKind); 4] = [
    (ImageFormat::Png, PictureKind::Png),
    (ImageFormat::Jpeg, PictureKind::Jpeg),
    (ImageFormat::Gif, PictureKind::Gif),
    (ImageFormat::WebP, PictureKind::WebP),
];

// SPEC-0394/AK-1
#[test]
fn a_picture_is_known_by_its_bytes_and_decoded() {
    for (format, kind) in ALL {
        let bytes = encoded(format, 5, 3);
        let info = picture_info(&bytes).unwrap();
        assert_eq!((info.kind, info.width, info.height), (kind, 5, 3));
        let picture = decode_picture(&bytes).unwrap();
        let pixels = &picture.pixels;
        assert_eq!((pixels.width, pixels.height, pixels.rgba.len()), (5, 3, 60));
        assert!(!picture.animated, "{kind:?}");
    }
    let png = decode_picture(&encoded(ImageFormat::Png, 5, 3)).unwrap();
    assert_eq!(png.pixels.rgba[..8], [255, 0, 0, 255, 0, 0, 255, 128]);
}

/// The size in the header of `bytes` made `side` x `side`.
fn claiming(kind: PictureKind, bytes: &[u8], side: u32) -> Vec<u8> {
    let mut b = bytes.to_vec();
    match kind {
        PictureKind::Png => {
            b[16..20].copy_from_slice(&side.to_be_bytes());
            b[20..24].copy_from_slice(&side.to_be_bytes());
        }
        PictureKind::Gif => {
            b[6..8].copy_from_slice(&(side as u16).to_le_bytes());
            b[8..10].copy_from_slice(&(side as u16).to_le_bytes());
        }
        PictureKind::Jpeg => {
            let at = b.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
            b[at + 5..at + 7].copy_from_slice(&(side as u16).to_be_bytes());
            b[at + 7..at + 9].copy_from_slice(&(side as u16).to_be_bytes());
        }
        PictureKind::WebP => {
            let side = (side - 1).to_le_bytes();
            b = b"RIFF\x16\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0".to_vec();
            b.extend([side[0], side[1], side[2], side[0], side[1], side[2]]);
        }
    }
    b
}

// SPEC-0394/AK-7
#[test]
fn a_header_that_claims_too_much_is_refused_before_decoding() {
    for (format, kind) in ALL {
        let bytes = encoded(format, 4, 4);
        // As large as the kind can say; more than 40 million pixels at a permitted side, too.
        for side in [60_000, 10_000] {
            let bytes = claiming(kind, &bytes, side);
            let fault = PictureFault::TooManyPixels(side, side);
            assert_eq!(picture_info(&bytes), Err(fault.clone()), "{kind:?}");
            assert_eq!(decode_picture(&bytes), Err(fault));
        }
        // Within the limits, but not what the file holds: a fault or a picture, no crash.
        let _ = decode_picture(&claiming(kind, &bytes, 5));
    }
    let png = claiming(PictureKind::Png, &encoded(ImageFormat::Png, 4, 4), 100_000);
    assert_eq!(
        picture_info(&png),
        Err(PictureFault::TooManyPixels(100_000, 100_000))
    );
}

// SPEC-0394/AK-7
#[test]
fn a_file_cut_off_anywhere_is_a_fault_or_a_picture() {
    for (format, kind) in ALL {
        let bytes = encoded(format, 9, 7);
        for end in 0..bytes.len() {
            if let Ok(picture) = decode_picture(&bytes[..end]) {
                assert_eq!(picture.pixels.rgba.len(), 9 * 7 * 4, "{kind:?} {end}");
            }
        }
        // Too short for the size of any kind.
        assert_eq!(decode_picture(&bytes[..9]), Err(PictureFault::NotAPicture));
    }
    assert_eq!(
        decode_picture(b"BM not one of the four"),
        Err(PictureFault::NotAPicture)
    );
}

#[test]
fn of_an_animated_picture_the_first_frame_is_shown() {
    let mut gif = Vec::new();
    let mut encoder = GifEncoder::new(&mut gif);
    let blue = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 255, 255]));
    encoder.encode_frame(Frame::new(image(4, 4))).unwrap();
    encoder.encode_frame(Frame::new(blue)).unwrap();
    drop(encoder);
    let picture = decode_picture(&gif).unwrap();
    assert!(picture.animated);
    assert_eq!(picture.pixels.rgba[..3], [255, 0, 0]);

    let png = encoded(ImageFormat::Png, 4, 4);
    let mut animated = png[..33].to_vec();
    animated.extend(b"\0\0\0\x08acTL\0\0\0\x02\0\0\0\0\0\0\0\0");
    animated.extend(&png[33..]);
    let limits = Limits::default;
    assert!(is_animated(&animated, PictureKind::Png, limits()));
    assert!(!is_animated(&png, PictureKind::Png, limits()));
}

#[test]
fn a_file_is_read_only_inside_the_project_and_up_to_the_limit() {
    let outer = tempfile::tempdir().unwrap();
    let root = outer.path().join("project");
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(outer.path().join("secret.png"), "secret").unwrap();
    fs::write(root.join("docs/a.png"), "0123456789").unwrap();
    let read = |path: &str, max| read_inside(&root, Path::new(path), max);
    assert_eq!(read("docs/a.png", 10).unwrap(), b"0123456789");
    assert_eq!(read("docs/a.png", 9), Err(PictureFault::TooLarge(9)));
    assert_eq!(read("docs", 9), Err(PictureFault::NotAPicture));
    assert!(matches!(read("b.png", 9), Err(PictureFault::Unreadable(_))));
    let outside = Err(PictureFault::Outside);
    assert_eq!(read("../secret.png", 99), outside);
    let absolute = outer.path().join("secret.png");
    assert_eq!(read(absolute.to_str().unwrap(), 99), outside);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&absolute, root.join("link.png")).unwrap();
        std::os::unix::fs::symlink(outer.path(), root.join("up")).unwrap();
        assert_eq!(read("link.png", 99), outside);
        assert_eq!(read("up/secret.png", 99), outside);
    }
}
