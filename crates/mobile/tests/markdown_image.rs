//! The images of a Markdown preview (`SPEC-0326` v13 AK-73).

use std::fs;

use ferris_idea_mobile::{MARKDOWN_IMAGE_MAX_BYTES, open_local_project};

/// A PNG's header with this size; enough for the core, which never decodes.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    b.extend(width.to_be_bytes());
    b.extend(height.to_be_bytes());
    b
}

#[test]
fn ak73_only_a_real_image_within_the_limits_is_handed_out() {
    let dir = tempfile::tempdir().unwrap();
    let img = dir.path().join("demo/docs/img");
    fs::create_dir_all(&img).unwrap();
    fs::write(dir.path().join("secret.png"), png(1, 1)).unwrap();
    fs::write(img.join("ok.png"), png(20, 10)).unwrap();
    let p = open_local_project(
        dir.path().join("demo").to_string_lossy().into_owned(),
        dir.path().join("state").to_string_lossy().into_owned(),
    )
    .unwrap();
    let image = |name: &str| p.markdown_image(format!("docs/img/{name}"));
    assert_eq!(image("ok.png").unwrap(), png(20, 10));
    let jpeg = b"\xff\xd8\xff\xe0\0\x04ab\xff\xc2\0\x11\x08\0\x0a\0\x14".to_vec();
    let webp = |kind: &[u8], rest: &[u8]| [b"RIFF\0\0\0\0WEBP", kind, b"\0\0\0\0", rest].concat();
    for (name, bytes, good) in [
        ("a.jpg", jpeg, true),
        ("a.gif", b"GIF89a\x14\0\x0a\0".to_vec(), true),
        (
            "x.webp",
            webp(b"VP8X", &[0, 0, 0, 0, 19, 0, 0, 9, 0, 0]),
            true,
        ),
        ("l.webp", webp(b"VP8L", &[0x2f, 19, 0x40, 2, 0]), true),
        (
            "huge.webp",
            webp(b"VP8X", &[0, 0, 0, 0, 255, 255, 0, 255, 255, 0]),
            false,
        ),
        ("huge.png", png(40_000, 40_000), false),
        ("empty.png", png(0, 10), false),
        ("html.png", b"<html>".to_vec(), false),
        ("cut.png", b"\x89PNG\r\n\x1a\n".to_vec(), false),
        ("loop.jpg", b"\xff\xd8\xff\xe0\0\0".to_vec(), false),
        (
            "large.png",
            [png(1, 1), vec![0; MARKDOWN_IMAGE_MAX_BYTES as usize]].concat(),
            false,
        ),
    ] {
        fs::write(img.join(name), bytes).unwrap();
        assert_eq!(image(name).is_ok(), good, "{name}: {:?}", image(name).err());
    }
    assert!(image("../../../secret.png").is_err());
    assert!(image("").is_err());
}
