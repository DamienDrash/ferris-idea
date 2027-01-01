use std::time::{Duration, Instant};
use std::{fs, io::Cursor};

use image::{ImageFormat, Rgba, RgbaImage};

use super::*;

fn svg(inside: &str) -> String {
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' \
         width='100' height='50'>{inside}</svg>"
    )
}

const RED: &str = "<rect width='50' height='50' fill='red'/>";

fn drawn(inside: &str) -> (Pixels, usize) {
    let svg = Svg::read(&svg(inside)).unwrap();
    (svg.draw(100).unwrap(), svg.left_out())
}

fn refused(inside: &str) -> SvgFault {
    let began = Instant::now();
    let fault = match Svg::read(&svg(inside)) {
        Err(fault) => fault,
        Ok(svg) => svg.draw(1000).unwrap_err(),
    };
    // Minutes and gigabytes if it was tried; a wide bound, since the computer may be busy.
    assert!(
        began.elapsed() < Duration::from_secs(60),
        "{:?}",
        began.elapsed()
    );
    fault
}

#[test]
fn a_drawing_is_painted_in_the_size_asked_for() {
    let svg = Svg::read(&svg(RED)).unwrap();
    assert_eq!((svg.size(), svg.left_out()), ((100., 50.), 0));
    let pixels = svg.draw(20).unwrap();
    assert_eq!((pixels.width, pixels.height), (20, 10));
    assert_eq!(pixels.rgba[..4], [255, 0, 0, 255]);
    assert_eq!(pixels.rgba[4 * 19..4 * 20], [0, 0, 0, 0]);
    let largest = svg.draw(u32::MAX).unwrap();
    assert_eq!(
        (largest.width, largest.height),
        (SVG_MAX_SIDE, SVG_MAX_SIDE / 2)
    );
}

fn data_url(image: RgbaImage) -> String {
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).unwrap();
    let hex: String = png.get_ref().iter().map(|b| format!("%{b:02x}")).collect();
    format!("data:image/png,{hex}")
}

// SPEC-0394/AK-8
#[test]
fn nothing_runs_and_no_reference_leaves_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("blue.png");
    RgbaImage::from_pixel(9, 9, Rgba([0, 0, 255, 255]))
        .save(&file)
        .unwrap();
    let sheet = dir.path().join("a.css");
    fs::write(&sheet, "rect { fill: blue }").unwrap();
    let (file, sheet) = (file.display(), sheet.display());
    let image = |href: &str| format!("<image width='100' height='50' xlink:href='{href}'/>");
    let hostile = [
        "<script>document.documentElement.remove()</script>".to_owned(),
        format!("<style>@import url('{sheet}'); @font-face {{ src: url('file://{sheet}') }}</style>"),
        "<foreignObject width='100' height='50'><p xmlns='http://www.w3.org/1999/xhtml'>x</p></foreignObject>".to_owned(),
        "<animate attributeName='x' to='9' dur='1s'/><a href='https://example.org'/>".to_owned(),
        image(&file.to_string()),
        image(&format!("file://{file}")),
        image("https://example.org/a.png"),
        image("blue.png"),
        image("data:image/svg+xml,%3Csvg xmlns='x'/%3E").replace("xmlns='x'", "xmlns=%22x%22"),
        format!("<use xlink:href='{file}#a'/><rect width='0' height='9' fill='url({file}#a)'/>"),
    ]
    .concat();
    let red = RED.replace("/>", " onload='alert(1)' onclick='alert(1)'/>");
    let (plain, none) = drawn(RED);
    let (pixels, left_out) = drawn(&format!("{red}{hostile}"));
    assert!(pixels == plain);
    assert_eq!((none, left_out), (0, 5));

    // An external entity may be declared; one that is used is no text of this file.
    let doctype = |used: &str| {
        let head = format!("<!DOCTYPE svg [<!ENTITY e SYSTEM 'file://{file}'>]>");
        head + &svg(&format!("{RED}{used}"))
    };
    assert!(Svg::read(&doctype("")).unwrap().draw(100).unwrap() == plain);
    assert!(matches!(
        Svg::read(&doctype("<text>&e;</text>")),
        Err(SvgFault::NotXml(1))
    ));
}

#[test]
fn a_picture_inside_the_file_is_drawn_within_the_limits() {
    let image = |url: &str| format!("<image width='50' height='50' xlink:href='{url}'/>");
    let red = data_url(RgbaImage::from_pixel(2, 2, Rgba([255, 0, 0, 255])));
    let (pixels, left_out) = drawn(&image(&red));
    assert_eq!(
        (pixels.rgba[..4].to_vec(), left_out),
        (vec![255, 0, 0, 255], 0)
    );
    // Its header claims 60,000 x 60,000 pixels.
    let mark = "%49%48%44%52";
    let at = red.find(mark).unwrap() + mark.len();
    let claims = "%00%00%ea%60";
    let large = format!("{}{claims}{claims}{}", &red[..at], &red[at + 24..]);
    assert_eq!(drawn(&image(&large)).1, 1);
    // One of a million pixels, drawn a hundred times.
    let once = image(&data_url(RgbaImage::new(1000, 1000))).replace("<image", "<image id='i'");
    let many = format!(
        "<defs>{once}</defs>{}",
        "<use xlink:href='#i'/>".repeat(100)
    );
    let svg = Svg::read(&svg(&many)).unwrap();
    assert!(svg.left_out() >= 60 || svg.draw(100) == Err(SvgFault::TooMuchWork));
}

/// Ten definitions, each of which holds the one before ten times.
fn tenfold(first: &str, step: impl Fn(usize) -> String) -> String {
    let steps: String = (1..10).map(step).collect();
    format!("<defs>{first}{steps}</defs>")
}

// SPEC-0394/AK-9
#[test]
fn repetitions_are_counted_before_they_are_made() {
    let use_all = |i: usize| {
        let inside = format!("<use xlink:href='#s{}'/>", i - 1).repeat(10);
        format!("<g id='s{i}'>{inside}</g>")
    };
    let uses = tenfold("<g id='s0'><rect width='9' height='9'/></g>", use_all);
    assert_eq!(
        refused(&format!("{uses}<use xlink:href='#s9'/>")),
        SvgFault::TooManyElements
    );

    for (tag, property) in [
        ("pattern", "fill"),
        ("mask", "mask"),
        ("clipPath", "clip-path"),
        ("marker", "marker-mid"),
    ] {
        let shape = |i: usize| {
            let path = format!("<path d='M0 0L5 5L9 9L5 0z' {property}='url(#s{i})'/>");
            path.repeat(10)
        };
        let step = |i| {
            format!(
                "<{tag} id='s{i}' width='9' height='9'>{}</{tag}>",
                shape(i - 1)
            )
        };
        let first = format!("<{tag} id='s0' width='9' height='9'>{RED}</{tag}>");
        let steps = tenfold(&first, step);
        let all = format!("{steps}{}", shape(9));
        assert_eq!(refused(&all), SvgFault::TooManyElements, "{tag}");
        // The same said by a style sheet and by a `style`.
        let class = all.replace(&format!("{property}='url(#s9)'"), "class='c'");
        let sheet = format!("<style>.c {{ {property}: url(\"#s9\") }}</style>{class}");
        assert_eq!(refused(&sheet), SvgFault::TooManyElements, "{tag}");
        let style = all.replace(
            &format!("{property}='url(#s9)'"),
            &format!("style='{property}: url(#s9)'"),
        );
        assert_eq!(refused(&style), SvgFault::TooManyElements, "{tag}");
    }

    let vertices = "1 1 ".repeat(200_000);
    let marker = "<marker id='m'><rect width='9' height='9'/><rect/></marker>";
    let path = format!("{marker}<path marker-mid='url(#m)' d='M0 0 {vertices}'/>");
    assert_eq!(refused(&path), SvgFault::TooManyElements);
    let letters = format!(
        "<text id='t'>{}</text><use xlink:href='#t'/>",
        "x".repeat(60_000)
    );
    assert_eq!(refused(&letters), SvgFault::TooManyElements);
}

// SPEC-0394/AK-9
#[test]
fn what_refers_to_itself_ends() {
    for own in [
        "<g id='a'><use xlink:href='#a'/></g>",
        "<pattern id='a' width='9' height='9'><rect width='9' height='9' fill='url(#a)'/></pattern><rect width='9' height='9' fill='url(#a)'/>",
        "<mask id='a'><rect width='9' height='9' mask='url(#a)'/></mask><rect width='9' height='9' mask='url(#a)'/>",
        "<marker id='a'><path d='M0 0L9 9' marker-end='url(#a)'/></marker><path d='M0 0L9 9' marker-end='url(#a)'/>",
        "<filter id='a'><feImage xlink:href='#b'/></filter><rect id='b' width='9' height='9' filter='url(#a)'/>",
    ] {
        if let Ok(svg) = Svg::read(&svg(own)) {
            let _ = svg.draw(100);
        }
    }
}

// SPEC-0394/AK-9
#[test]
fn more_to_paint_than_the_limit_is_refused() {
    let whole = "<rect width='100' height='50' opacity='.5'/>";
    let filter = "<filter id='f'><feGaussianBlur stdDeviation='3'/></filter>";
    let filtered = whole
        .replace("opacity", "filter='url(#f)' opacity")
        .repeat(3000);
    assert_eq!(
        refused(&format!("{filter}{filtered}")),
        SvgFault::TooMuchWork
    );
    assert_eq!(refused(&whole.repeat(20_000)), SvgFault::TooMuchWork);
    let kernel = "1 ".repeat(100 * 100);
    let convolve = format!(
        "<filter id='f'><feConvolveMatrix order='100' kernelMatrix='{kernel}'/></filter>\
         <rect width='100' height='50' filter='url(#f)'/>"
    );
    assert_eq!(refused(&convolve), SvgFault::TooMuchWork);
    // Layers within layers are held all at once.
    let nested = "<g opacity='.5'>".repeat(200) + whole + whole + &"</g>".repeat(200);
    let nested = nested.replace("'.5'>", "'.5'><rect width='100' height='50'/>");
    assert_eq!(
        Svg::read(&svg(&nested)).unwrap().draw(4000),
        Err(SvgFault::TooMuchWork)
    );
    let tile = "<pattern id='p' width='100000' height='100000' patternUnits='userSpaceOnUse'>\
                <rect width='9' height='9'/></pattern><rect width='9' height='9' fill='url(#p)'/>";
    assert_eq!(refused(tile), SvgFault::TooMuchWork);
}

// SPEC-0394/AK-9
#[test]
fn a_drawing_a_million_units_wide_is_painted_small() {
    let wide = svg(RED).replace("width='100'", "width='1000000'");
    let pixels = Svg::read(&wide).unwrap().draw(100_000).unwrap();
    assert_eq!((pixels.width, pixels.height), (SVG_MAX_SIDE, 1));
}

#[test]
fn size_depth_and_number_have_limits() {
    let deep = |n: usize| "<g>".repeat(n) + RED + &"</g>".repeat(n);
    assert_eq!(refused(&deep(100_000)), SvgFault::TooDeep);
    Svg::read(&svg(&deep(SVG_MAX_DEPTH - 2))).unwrap();
    assert_eq!(
        refused(&"<g/>".repeat(SVG_MAX_ELEMENTS)),
        SvgFault::TooManyElements
    );
    assert_eq!(refused(&" ".repeat(SVG_MAX_BYTES)), SvgFault::TooLarge);
}

#[test]
fn a_fault_in_the_text_names_its_line() {
    let fault = |text: &str| Svg::read(text).unwrap_err();
    assert_eq!(fault("<svg>\n<g>\n</svg>"), SvgFault::NotXml(3));
    // Cut off: the line where the text ends.
    assert_eq!(fault("<svg>\n<g"), SvgFault::NotXml(2));
    assert_eq!(fault("<svg>\n<g/>\n\n"), SvgFault::NotXml(2));
    assert_eq!(fault("<html/>"), SvgFault::NotSvg);
    assert!(matches!(fault(""), SvgFault::NotXml(_)));
    let whole = svg(RED);
    for end in 0..whole.len() {
        assert!(Svg::read(&whole[..end]).is_err());
    }
}
