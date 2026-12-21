//! PDF reports of the exports (`SPEC-0352` v9 behaviours 129–133): the tables of an
//! [`Export`] on A4 pages, written by Ferris IDEA itself as a PDF 1.4 file with the standard font
//! Helvetica in the WinAnsi encoding. The file holds text and lines only — no action, link, form,
//! embedded file, external reference, compression or encryption — and no time, so the same export
//! gives the same bytes. Text is written as escaped string literals, so ticket text cannot add an
//! operator (rule 12).

use super::export::{Export, Table};

/// The most pages one export may have (behaviour 129).
pub const MAX_PAGES: usize = 500;

const WIDTH: f32 = 595.0;
const HEIGHT: f32 = 842.0;
const MARGIN: f32 = 40.0;
const SIZE: f32 = 8.0;
const ROW: f32 = 11.0;
/// Below this the footer stands.
const BOTTOM: f32 = 50.0;

/// A written PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pdf {
    /// The file.
    pub bytes: Vec<u8>,
    /// Its pages.
    pub pages: usize,
    /// Characters outside WinAnsi written as `?` (behaviour 130).
    pub unshown: usize,
}

/// The WinAnsi byte of `c`; `None` outside it. Control characters become a space.
fn win_ansi(c: char) -> Option<u8> {
    let u = c as u32;
    match u {
        0x00..=0x1F | 0x7F => Some(b' '),
        0x20..=0x7E | 0xA0..=0xFF => Some(u as u8),
        _ => Some(match c {
            '€' => 0x80,
            '‚' => 0x82,
            'ƒ' => 0x83,
            '„' => 0x84,
            '…' => 0x85,
            '†' => 0x86,
            '‡' => 0x87,
            'ˆ' => 0x88,
            '‰' => 0x89,
            'Š' => 0x8A,
            '‹' => 0x8B,
            'Œ' => 0x8C,
            'Ž' => 0x8E,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '˜' => 0x98,
            '™' => 0x99,
            'š' => 0x9A,
            '›' => 0x9B,
            'œ' => 0x9C,
            'ž' => 0x9E,
            'Ÿ' => 0x9F,
            _ => return None,
        }),
    }
}

/// Helvetica's advance widths of the printable ASCII characters, in thousandths of the size.
const ASCII_WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
    278, // ' '..'/'
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // '0'..'9'
    278, 278, 584, 584, 584, 556, 1015, // ':'..'@'
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667,
    611, 722, 667, 944, 667, 667, 611, // 'A'..'Z'
    278, 278, 278, 469, 556, 333, // '['..'`'
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500,
    278, 556, 500, 722, 500, 500, 500, // 'a'..'z'
    334, 260, 334, 584, // '{'..'~'
];

/// The width of byte `b` in thousandths; above ASCII a generous width, so a cell never overflows.
fn byte_width(b: u8) -> u16 {
    match b {
        0x20..=0x7E => ASCII_WIDTHS[usize::from(b - 0x20)],
        0x85 | 0x89 | 0x8C | 0x97 | 0x99 | 0x9C | 0xC6 => 1000,
        _ => 722,
    }
}

/// The text of one line as WinAnsi bytes, with line breaks as spaces; counts what was not shown.
fn encode(text: &str, unshown: &mut usize) -> Vec<u8> {
    text.chars()
        .map(|c| {
            win_ansi(c).unwrap_or_else(|| {
                *unshown += 1;
                b'?'
            })
        })
        .collect()
}

fn width(bytes: &[u8], size: f32) -> f32 {
    bytes.iter().map(|&b| f32::from(byte_width(b))).sum::<f32>() * size / 1000.0
}

/// `bytes` cut to `max` points, ending in "…" when cut (behaviour 129).
fn fit(bytes: &[u8], max: f32, size: f32) -> Vec<u8> {
    if width(bytes, size) <= max {
        return bytes.to_vec();
    }
    let ellipsis = f32::from(byte_width(0x85)) * size / 1000.0;
    let mut out = Vec::new();
    let mut w = 0.0;
    for &b in bytes {
        let bw = f32::from(byte_width(b)) * size / 1000.0;
        if w + bw + ellipsis > max {
            break;
        }
        out.push(b);
        w += bw;
    }
    out.push(0x85);
    out
}

/// A PDF string literal of WinAnsi bytes: `\`, `(` and `)` escaped, bytes above ASCII in octal.
fn literal(bytes: &[u8]) -> String {
    let mut s = String::from("(");
    for &b in bytes {
        match b {
            b'\\' | b'(' | b')' => {
                s.push('\\');
                s.push(char::from(b));
            }
            0x20..=0x7E => s.push(char::from(b)),
            _ => s.push_str(&format!("\\{b:03o}")),
        }
    }
    s.push(')');
    s
}

/// One page's content operators.
#[derive(Default)]
struct Page {
    ops: String,
}

impl Page {
    fn text(&mut self, x: f32, y: f32, size: f32, bold: bool, bytes: &[u8]) {
        let font = if bold { "F2" } else { "F1" };
        self.ops.push_str(&format!(
            "BT /{font} {size} Tf {x:.1} {y:.1} Td {} Tj ET\n",
            literal(bytes)
        ));
    }

    fn rule(&mut self, y: f32) {
        self.ops.push_str(&format!(
            "0.5 w {MARGIN:.1} {y:.1} m {:.1} {y:.1} l S\n",
            WIDTH - MARGIN
        ));
    }
}

/// The columns' widths in points: in proportion to their longest text, at least a tenth each
/// (less when more than ten columns share the page).
fn columns(t: &Table) -> Vec<f32> {
    let n = t.headers.len().max(1);
    let mut longest: Vec<f32> = t
        .headers
        .iter()
        .map(|h| width(&encode(h, &mut 0), SIZE))
        .collect();
    for r in &t.rows {
        for (i, c) in r.iter().enumerate().take(n) {
            let w = width(&encode(c, &mut 0), SIZE);
            if let Some(l) = longest.get_mut(i) {
                *l = l.max(w);
            }
        }
    }
    let total: f32 = longest.iter().sum::<f32>().max(1.0);
    let least = (1.0 / 10.0f32).min(1.0 / n as f32);
    let shares: Vec<f32> = longest.iter().map(|l| (l / total).max(least)).collect();
    let sum: f32 = shares.iter().sum();
    let room = WIDTH - 2.0 * MARGIN;
    shares.iter().map(|s| s / sum * room).collect()
}

/// Lays the export out on pages (behaviour 129).
fn layout(e: &Export, unshown: &mut usize) -> Vec<Page> {
    let mut title_unshown = 0;
    let title = encode(&e.title, &mut title_unshown);
    let context: Vec<String> = e.context.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    let context = encode(&context.join(" · "), &mut title_unshown);
    *unshown += title_unshown;
    let room = WIDTH - 2.0 * MARGIN;
    let new_page = || {
        let mut p = Page::default();
        p.text(
            MARGIN,
            HEIGHT - MARGIN - 12.0,
            12.0,
            true,
            &fit(&title, room, 12.0),
        );
        p.text(
            MARGIN,
            HEIGHT - MARGIN - 26.0,
            SIZE,
            false,
            &fit(&context, room, SIZE),
        );
        p.rule(HEIGHT - MARGIN - 32.0);
        (p, HEIGHT - MARGIN - 48.0)
    };
    let mut pages = Vec::new();
    let (mut page, mut y) = new_page();
    for t in &e.tables {
        let widths = columns(t);
        let header = |page: &mut Page, y: f32| {
            let mut x = MARGIN;
            for (h, w) in t.headers.iter().zip(&widths) {
                page.text(x, y, SIZE, true, &fit(&encode(h, &mut 0), w - 4.0, SIZE));
                x += w;
            }
            page.rule(y - 3.0);
        };
        // A table's name, its header and one row stay together.
        if y - 3.0 * ROW < BOTTOM {
            pages.push(std::mem::take(&mut page));
            (page, y) = new_page();
        }
        page.text(
            MARGIN,
            y,
            10.0,
            true,
            &fit(&encode(&t.name, unshown), room, 10.0),
        );
        y -= ROW + 4.0;
        header(&mut page, y);
        y -= ROW + 2.0;
        if t.rows.is_empty() {
            page.text(MARGIN, y, SIZE, false, b"No rows.");
            y -= ROW;
        }
        for r in &t.rows {
            if y < BOTTOM {
                pages.push(std::mem::take(&mut page));
                (page, y) = new_page();
                header(&mut page, y);
                y -= ROW + 2.0;
            }
            let mut x = MARGIN;
            for (c, w) in r.iter().zip(&widths) {
                page.text(x, y, SIZE, false, &fit(&encode(c, unshown), w - 4.0, SIZE));
                x += w;
            }
            y -= ROW;
        }
        y -= ROW;
    }
    pages.push(page);
    pages
}

/// The PDF of `e` (behaviours 129, 130); refused above [`MAX_PAGES`] pages with their number.
pub fn pdf(e: &Export) -> Result<Pdf, String> {
    let mut unshown = 0;
    let mut pages = layout(e, &mut unshown);
    let n = pages.len();
    if n > MAX_PAGES {
        return Err(format!(
            "the PDF would need {n} pages; an export has at most {MAX_PAGES}"
        ));
    }
    for (i, p) in pages.iter_mut().enumerate() {
        let footer = format!("Page {} of {n}", i + 1);
        p.text(MARGIN, 25.0, SIZE, false, footer.as_bytes());
        if i + 1 == n && unshown > 0 {
            let note = format!(
                "{unshown} character{} could not be shown",
                if unshown == 1 { "" } else { "s" }
            );
            p.text(WIDTH / 2.0, 25.0, SIZE, false, note.as_bytes());
        }
    }
    // Objects: 1 catalog, 2 pages, 3 and 4 the fonts, 5 the information, then a page and its
    // content per page.
    let mut objects: Vec<String> = Vec::new();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 6 + 2 * i)).collect();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {n} >>",
        kids.join(" ")
    ));
    for base in ["Helvetica", "Helvetica-Bold"] {
        objects.push(format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>"
        ));
    }
    objects.push(format!(
        "<< /Title {} /Producer (Ferris IDEA) >>",
        literal(&encode(&e.title, &mut 0))
    ));
    for (i, p) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {WIDTH:.0} {HEIGHT:.0}] \
             /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
            7 + 2 * i
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{}endstream",
            p.ops.len(),
            p.ops
        ));
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    Ok(Pdf {
        bytes: out,
        pages: n,
        unshown,
    })
}

/// `bytes` in standard Base64 with padding (RFC 4648), for `board_export` (behaviour 132).
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_as_rfc_4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn literals_escape_what_would_end_them() {
        assert_eq!(literal(b"a(b)c\\d"), "(a\\(b\\)c\\\\d)");
        assert_eq!(literal(&[0x85, b'x']), "(\\205x)");
        let mut n = 0;
        assert_eq!(
            encode("é€\u{4e2d}\nx", &mut n),
            [0xE9, 0x80, b'?', b' ', b'x']
        );
        assert_eq!(n, 1);
    }

    #[test]
    fn a_long_cell_is_cut_with_an_ellipsis() {
        let cut = fit(&[b'W'; 100], 50.0, SIZE);
        assert_eq!(cut.last(), Some(&0x85));
        assert!(width(&cut, SIZE) <= 50.0);
        assert_eq!(fit(b"ok", 50.0, SIZE), b"ok");
    }
}
