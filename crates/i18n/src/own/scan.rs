//! Reads the outline of an own language's file before the parser of `fluent-syntax` sees it
//! (`SPEC-0369` behaviour 32): the characters, how deep braces and brackets nest, and where each
//! message begins. That parser is recursive and has no limit of its own, so nothing reaches it
//! that this module did not count first.

use super::{MAX_DEPTH, MAX_MESSAGES, Refused};
use std::time::Instant;

/// When the check has to be done.
#[derive(Clone, Copy)]
pub(super) struct Clock(pub(super) Option<Instant>);

impl Clock {
    pub(super) fn ask(self) -> Result<(), Refused> {
        match self.0 {
            Some(end) if Instant::now() >= end => Err(Refused::TooSlow),
            _ => Ok(()),
        }
    }
}

/// Whether an own language may not hold `c` (behaviour 32): what nobody sees, or what changes the
/// order of the letters around it.
pub(super) fn refused_char(c: char) -> bool {
    match c {
        '\n' | '\t' | ' '..='~' | '\u{a0}' | '\u{202f}' | '\u{3000}' => false,
        // Assigned, and no format characters, but nobody sees them: fillers, the grapheme joiner,
        // variation selectors, the blank Braille pattern, a note without a head.
        '\u{34f}'
        | '\u{115f}'
        | '\u{1160}'
        | '\u{17b4}'
        | '\u{17b5}'
        | '\u{180b}'..='\u{180f}'
        | '\u{2800}'
        | '\u{3164}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{ffa0}'
        | '\u{16fe4}'
        | '\u{1d159}'
        | '\u{e0100}'..='\u{e01ef}' => true,
        c if c.is_alphanumeric() => false,
        c => {
            let c = c as u32;
            let after = MARKS_AND_SIGNS.partition_point(|(from, _)| *from <= c);
            after
                .checked_sub(1)
                .and_then(|i| MARKS_AND_SIGNS.get(i))
                .is_none_or(|(_, to)| c > *to)
        }
    }
}

/// From and to of every mark, punctuation mark and symbol above ASCII (the categories M, P and S of
/// Unicode 15.0, as Python's `unicodedata` gives them); letters and digits between them are left in.
/// What is in none of these categories is a control or format character, a separator, private or
/// unassigned. A sign newer than this table is refused until the table is renewed.
#[rustfmt::skip]
const MARKS_AND_SIGNS: &[(u32, u32)] = &[
    (0xa1, 0xac), (0xae, 0x375), (0x37e, 0x37e), (0x384, 0x387), (0x3f6, 0x489), (0x55a, 0x58f),
    (0x591, 0x5c6), (0x5f3, 0x5f4), (0x606, 0x61b), (0x61d, 0x6d4), (0x6de, 0x70d),
    (0x740, 0x74a), (0x7eb, 0x7f9), (0x7fd, 0x82d), (0x830, 0x83e), (0x859, 0x85b),
    (0x85e, 0x85e), (0x888, 0x888), (0x898, 0x8e1), (0x8ea, 0x970), (0x9bc, 0x9bc),
    (0x9cd, 0x9cd), (0x9f2, 0x9fe), (0xa3c, 0xa3c), (0xa4d, 0xa4d), (0xa76, 0xa76),
    (0xabc, 0xabc), (0xacd, 0xacd), (0xaf0, 0xaf1), (0xafd, 0xaff), (0xb3c, 0xb3c),
    (0xb4d, 0xb4d), (0xb55, 0xb55), (0xb70, 0xb70), (0xbcd, 0xbcd), (0xbf3, 0xbfa),
    (0xc3c, 0xc3c), (0xc4d, 0xc4d), (0xc77, 0xc84), (0xcbc, 0xcbc), (0xccd, 0xccd),
    (0xd3b, 0xd3c), (0xd4d, 0xd4f), (0xd79, 0xd79), (0xdca, 0xdca), (0xdf4, 0xdf4),
    (0xe3f, 0xe5b), (0xeba, 0xeba), (0xec8, 0xece), (0xf01, 0xf3f), (0xf84, 0xf87),
    (0xfbe, 0xfcc), (0xfce, 0xfda), (0x1037, 0x109f), (0x10fb, 0x10fb), (0x135d, 0x1368),
    (0x1390, 0x1399), (0x1400, 0x166e), (0x169b, 0x169c), (0x16eb, 0x16ed), (0x1714, 0x1715),
    (0x1734, 0x1736), (0x17b4, 0x17dd), (0x1800, 0x180d), (0x180f, 0x180f), (0x1939, 0x193b),
    (0x1940, 0x1940), (0x1944, 0x1945), (0x19de, 0x19ff), (0x1a1e, 0x1a1f), (0x1a60, 0x1a7c),
    (0x1a7f, 0x1a7f), (0x1aa0, 0x1aad), (0x1ab0, 0x1acb), (0x1b34, 0x1b44), (0x1b5a, 0x1b7e),
    (0x1baa, 0x1bf3), (0x1bfc, 0x1c37), (0x1c3b, 0x1c3f), (0x1c7e, 0x1c7f), (0x1cc0, 0x1cc7),
    (0x1cd0, 0x1cf9), (0x1dc0, 0x1dff), (0x1fbd, 0x1fc1), (0x1fcd, 0x1fcf), (0x1fdd, 0x1fef),
    (0x1ffd, 0x1ffe), (0x2010, 0x2027), (0x2030, 0x205e), (0x207a, 0x20c0), (0x20d0, 0x20f0),
    (0x2100, 0x218b), (0x2190, 0x2426), (0x2440, 0x244a), (0x249c, 0x2b73), (0x2b76, 0x2b95),
    (0x2b97, 0x2cf1), (0x2cf9, 0x2cff), (0x2d70, 0x2d70), (0x2d7f, 0x2d7f), (0x2e00, 0x2e5d),
    (0x2e80, 0x2e99), (0x2e9b, 0x2ef3), (0x2f00, 0x2fd5), (0x2ff0, 0x2ffb), (0x3001, 0x303f),
    (0x3099, 0x30fb), (0x3190, 0x31e3), (0x3200, 0x321e), (0x322a, 0x4dff), (0xa490, 0xa4c6),
    (0xa4fe, 0xa60f), (0xa66f, 0xa6f7), (0xa700, 0xa78a), (0xa806, 0xa82c), (0xa836, 0xa839),
    (0xa874, 0xa877), (0xa8c4, 0xa8c4), (0xa8ce, 0xa8cf), (0xa8e0, 0xa953), (0xa95f, 0xa95f),
    (0xa9b3, 0xa9cd), (0xa9de, 0xa9df), (0xaa5c, 0xaac1), (0xaade, 0xaaf6), (0xab5b, 0xab6b),
    (0xabeb, 0xabed), (0xfb29, 0xfb29), (0xfbb2, 0xfbc2), (0xfd3e, 0xfd4f), (0xfdcf, 0xfdcf),
    (0xfdfc, 0xfe19), (0xfe20, 0xfe52), (0xfe54, 0xfe66), (0xfe68, 0xfe6b), (0xff01, 0xff65),
    (0xffe0, 0xffe6), (0xffe8, 0xffee), (0xfffc, 0xfffd), (0x10100, 0x10102), (0x10137, 0x1018e),
    (0x10190, 0x1019c), (0x101a0, 0x101a0), (0x101d0, 0x101fd), (0x102e0, 0x102e0),
    (0x1039f, 0x1039f), (0x103d0, 0x103d0), (0x1056f, 0x1056f), (0x10857, 0x10878),
    (0x1091f, 0x1091f), (0x1093f, 0x1093f), (0x10a38, 0x10a3a), (0x10a3f, 0x10a3f),
    (0x10a50, 0x10a58), (0x10a7f, 0x10a7f), (0x10ac8, 0x10ae6), (0x10af0, 0x10af6),
    (0x10b39, 0x10b3f), (0x10b99, 0x10b9c), (0x10ead, 0x10ead), (0x10efd, 0x10eff),
    (0x10f46, 0x10f59), (0x10f82, 0x10f89), (0x11046, 0x1104d), (0x11070, 0x11070),
    (0x1107f, 0x110bc), (0x110be, 0x110c1), (0x11133, 0x11134), (0x11140, 0x11143),
    (0x11173, 0x11175), (0x111c0, 0x111df), (0x11235, 0x1123d), (0x112a9, 0x112a9),
    (0x112e9, 0x112ea), (0x1133b, 0x1133c), (0x1134d, 0x1134d), (0x11366, 0x1136c),
    (0x11370, 0x11374), (0x11442, 0x1145b), (0x1145d, 0x1145e), (0x114c2, 0x114c6),
    (0x115bf, 0x115d7), (0x1163f, 0x11643), (0x11660, 0x1166c), (0x116b6, 0x116b9),
    (0x1172b, 0x1172b), (0x1173c, 0x1173f), (0x11839, 0x1183b), (0x1193d, 0x11946),
    (0x119e0, 0x119e2), (0x11a33, 0x11a47), (0x11a98, 0x11aa2), (0x11b00, 0x11b09),
    (0x11c3f, 0x11c45), (0x11c70, 0x11c71), (0x11d42, 0x11d45), (0x11d97, 0x11d97),
    (0x11ef7, 0x11ef8), (0x11f41, 0x11f4f), (0x11fd5, 0x11ff1), (0x11fff, 0x11fff),
    (0x12470, 0x12474), (0x12ff1, 0x12ff2), (0x13440, 0x13455), (0x16a6e, 0x16a6f),
    (0x16af0, 0x16af5), (0x16b30, 0x16b45), (0x16e97, 0x16e9a), (0x16fe2, 0x16fe4),
    (0x1bc9c, 0x1bc9f), (0x1cf00, 0x1cf2d), (0x1cf30, 0x1cf46), (0x1cf50, 0x1cfc3),
    (0x1d000, 0x1d0f5), (0x1d100, 0x1d126), (0x1d129, 0x1d172), (0x1d17b, 0x1d1ea),
    (0x1d200, 0x1d245), (0x1d300, 0x1d356), (0x1d6c1, 0x1d7c3), (0x1d800, 0x1da8b),
    (0x1da9b, 0x1da9f), (0x1daa1, 0x1daaf), (0x1e130, 0x1e136), (0x1e14f, 0x1e14f),
    (0x1e2ae, 0x1e2ae), (0x1e2ec, 0x1e2ef), (0x1e2ff, 0x1e2ff), (0x1e4ec, 0x1e4ef),
    (0x1e8d0, 0x1e8d6), (0x1e944, 0x1e94a), (0x1e95e, 0x1e95f), (0x1ecac, 0x1ecb0),
    (0x1ed2e, 0x1ed2e), (0x1eef0, 0x1eef1), (0x1f000, 0x1f02b), (0x1f030, 0x1f093),
    (0x1f0a0, 0x1f0ae), (0x1f0b1, 0x1f0bf), (0x1f0c1, 0x1f0cf), (0x1f0d1, 0x1f0f5),
    (0x1f10d, 0x1f1ad), (0x1f1e6, 0x1f202), (0x1f210, 0x1f23b), (0x1f240, 0x1f248),
    (0x1f250, 0x1f251), (0x1f260, 0x1f265), (0x1f300, 0x1f6d7), (0x1f6dc, 0x1f6ec),
    (0x1f6f0, 0x1f6fc), (0x1f700, 0x1f776), (0x1f77b, 0x1f7d9), (0x1f7e0, 0x1f7eb),
    (0x1f7f0, 0x1f7f0), (0x1f800, 0x1f80b), (0x1f810, 0x1f847), (0x1f850, 0x1f859),
    (0x1f860, 0x1f887), (0x1f890, 0x1f8ad), (0x1f8b0, 0x1f8b1), (0x1f900, 0x1fa53),
    (0x1fa60, 0x1fa6d), (0x1fa70, 0x1fa7c), (0x1fa80, 0x1fa88), (0x1fa90, 0x1fabd),
    (0x1fabf, 0x1fac5), (0x1face, 0x1fadb), (0x1fae0, 0x1fae8), (0x1faf0, 0x1faf8),
    (0x1fb00, 0x1fb92), (0x1fb94, 0x1fbca), (0xe0100, 0xe01ef),
];

/// The text of a file: UTF-8, without the byte order mark, lines ended by a line feed alone.
pub(super) fn text_of(bytes: &[u8], clock: Clock) -> Result<String, Refused> {
    let text = std::str::from_utf8(bytes).map_err(|e| Refused::NotUtf8 {
        line: 1 + count_lines(&bytes[..e.valid_up_to()]),
    })?;
    let text = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .replace("\r\n", "\n");
    for (i, line) in text.split('\n').enumerate() {
        if i % 256 == 0 {
            clock.ask()?;
        }
        if let Some(c) = line.chars().find(|c| refused_char(*c)) {
            return Err(Refused::Character { line: i + 1, c });
        }
    }
    Ok(text)
}

pub(super) fn count_lines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|b| **b == b'\n').count()
}

/// One message or term as it stands in the file.
pub(super) struct Raw<'s> {
    /// The line its id stands in, from 1.
    pub(super) line: usize,
    /// The comment lines right above it.
    pub(super) comments: Vec<&'s str>,
    /// From the id to its last character.
    pub(super) text: &'s str,
}

/// Where the scanner stands inside a placeable.
enum Frame {
    /// An expression, with the brackets open in it.
    Expression(usize),
    /// The variants after `->`: ordinary text, in which a quotation mark begins nothing.
    Variants,
}

/// The messages and terms of `src`. Every line that begins with a letter, `-` or `#` has to stand
/// outside all braces: the parser starts again there after an error, so this count holds for it
/// whatever the file says.
pub(super) fn scan(src: &str, clock: Clock) -> Result<Vec<Raw<'_>>, Refused> {
    let mut out: Vec<Raw<'_>> = Vec::new();
    let mut comments: Vec<&str> = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    // The message being read: its line, and where it begins and ends.
    let mut open: Option<(usize, usize, usize)> = None;
    let mut at = 0;
    for (i, line) in src.split_inclusive('\n').enumerate() {
        let number = i + 1;
        if i % 256 == 0 {
            clock.ask()?;
        }
        let begin = at;
        at += line.len();
        let bare = line.trim_end_matches('\n');
        let first = bare.bytes().next();
        let starts = first.is_some_and(|b| b.is_ascii_alphabetic() || b == b'-');
        if starts || first == Some(b'#') {
            if !frames.is_empty() {
                return Err(Refused::Syntax { line: number });
            }
            if let Some((line, from, to)) = open.take() {
                push(&mut out, line, &mut comments, &src[from..to])?;
            }
            if !starts {
                comments.push(bare);
                continue;
            }
            open = Some((number, begin, begin));
        } else if bare.trim().is_empty() {
            if open.is_none() {
                comments.clear();
            }
            continue;
        } else if open.is_none() || (frames.is_empty() && first != Some(b' ')) {
            return Err(Refused::Syntax { line: number });
        }
        nesting(bare, number, &mut frames)?;
        if let Some((_, _, to)) = &mut open {
            *to = begin + bare.trim_end().len();
        }
    }
    if let Some((line, from, to)) = open {
        if !frames.is_empty() {
            return Err(Refused::Syntax { line });
        }
        push(&mut out, line, &mut comments, &src[from..to])?;
    }
    Ok(out)
}

fn push<'s>(
    out: &mut Vec<Raw<'s>>,
    line: usize,
    comments: &mut Vec<&'s str>,
    text: &'s str,
) -> Result<(), Refused> {
    if out.len() == MAX_MESSAGES {
        return Err(Refused::TooManyMessages);
    }
    out.push(Raw {
        line,
        comments: std::mem::take(comments),
        text,
    });
    Ok(())
}

/// Follows the braces and brackets of one line.
fn nesting(line: &str, number: usize, frames: &mut Vec<Frame>) -> Result<(), Refused> {
    let syntax = Refused::Syntax { line: number };
    let bytes = line.as_bytes();
    let mut i = 0;
    while let Some(b) = bytes.get(i) {
        i += 1;
        match (b, frames.last_mut()) {
            (b'{', _) => {
                if frames.len() == MAX_DEPTH {
                    return Err(Refused::TooDeep { line: number });
                }
                frames.push(Frame::Expression(0));
            }
            (b'}', None | Some(Frame::Expression(1..))) => return Err(syntax),
            (b'}', _) => {
                frames.pop();
            }
            (b'"', Some(Frame::Expression(_))) => loop {
                match bytes.get(i) {
                    Some(b'"') => {
                        i += 1;
                        break;
                    }
                    Some(b'\\') => i += 2,
                    Some(_) => i += 1,
                    None => return Err(syntax),
                }
            },
            // Calls nest without a brace, and the parser recurses for each.
            (b'(', Some(Frame::Expression(open))) => {
                if *open == MAX_DEPTH {
                    return Err(Refused::TooDeep { line: number });
                }
                *open += 1;
            }
            (b')', Some(Frame::Expression(open))) => match open.checked_sub(1) {
                Some(n) => *open = n,
                None => return Err(syntax),
            },
            (b'-', Some(frame @ Frame::Expression(_))) if bytes.get(i) == Some(&b'>') => {
                *frame = Frame::Variants;
                i += 1;
            }
            _ => {}
        }
    }
    Ok(())
}
