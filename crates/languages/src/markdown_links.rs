//! Where the links and images of a Markdown file lead (`SPEC-0326` v13 behaviours 78 to 80,
//! `SPEC-0394` behaviours 11 and 12), for the phone's preview and the desktop's. Nothing here makes a
//! request or opens anything.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;

use crate::LanguageId;
use crate::markdown_doc::{MarkdownBlock, MarkdownContent};
use crate::markdown_text::{MarkdownStyle, MarkdownText};

/// Of one block at most this much is shown: a view lays a block out as a whole.
const BLOCK_CHARS: usize = 20_000;
const CODE_BYTES: usize = 100_000;
const CODE_LINES: usize = 1000;
const TABLE_ROWS: usize = 200;
const TABLE_CELLS: usize = 4000;
/// A longer address is refused.
const ADDRESS_MAX: usize = 2000;

/// Where a link leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownTarget {
    /// A heading of this document.
    Heading {
        /// Its line, as in [`MarkdownBlock::line`]; 1 is the beginning.
        line: u32,
    },
    /// A file of the project.
    File {
        /// Its path in the project.
        path: String,
        /// The heading in it.
        heading: Option<String>,
    },
    /// Outside the program: shown whole before it opens, and opened only when the person says so.
    Outside {
        /// The address, exactly as it is opened.
        address: String,
        /// The host of a web address; `None` for mail.
        host: Option<String>,
        /// Whether the host has letters outside ASCII, which can look like another host's.
        unusual_host: bool,
    },
    /// Not opened.
    Refused {
        /// The address as the file has it, without invisible characters.
        address: String,
        /// Why not.
        reason: MarkdownRefusal,
    },
}

/// Why an address is not opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MarkdownRefusal {
    /// Over 2000 bytes.
    #[error("the address is too long")]
    TooLong,
    /// Control characters or some that cannot be seen.
    #[error("the address has invisible characters")]
    Invisible,
    /// White space or a backslash in an address with a scheme.
    #[error("the address has a space or a backslash")]
    Space,
    /// Another scheme than `http`, `https` and `mailto`.
    #[error("only web and mail addresses are opened")]
    Scheme,
    /// A web address without a host.
    #[error("the address has no host")]
    NoHost,
    /// `name@` before the host.
    #[error("a name before the host can pass one address off as another")]
    NameBeforeHost,
    /// `%` in the host.
    #[error("the host is written with escapes")]
    EscapedHost,
    /// Escapes that are no text.
    #[error("the address is not UTF-8")]
    NotText,
    /// `#name` without such a heading.
    #[error("the document has no such heading")]
    NoHeading,
    /// A folder of the project.
    #[error("this is a folder; open it in Project")]
    Folder,
    /// `..` past the project's folder.
    #[error("the path leaves the project")]
    LeavesProject,
    /// The project does not hand out this path.
    #[error("the path leaves the project or goes through a link")]
    NotInside,
    /// Nothing is there.
    #[error("the project has no such file")]
    NoFile,
}

use MarkdownRefusal as Refusal;

/// A part of a paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownPart {
    /// This range of its text.
    Text(Range<usize>),
    /// An image of the project.
    Image {
        /// Its path in the project.
        path: String,
        /// Its description.
        description: String,
        /// Where a link around it leads.
        link: Option<MarkdownTarget>,
    },
}

impl MarkdownText {
    /// The address of the link the styled `range` lies in.
    pub fn link_around(&self, range: &Range<usize>) -> Option<&str> {
        self.spans.iter().find_map(|(r, style)| match style {
            MarkdownStyle::Link(to) if r.start <= range.start && range.end <= r.end => {
                Some(to.as_str())
            }
            _ => None,
        })
    }
}

/// The line of the heading with GitHub's name `name`.
pub fn heading_line(blocks: &[MarkdownBlock], name: &str) -> Option<u32> {
    headings(blocks).get(&name.to_lowercase()).copied()
}

/// The lines of the headings by their names, as GitHub makes them.
type Headings = HashMap<String, u32>;

fn headings(blocks: &[MarkdownBlock]) -> Headings {
    let mut out = Headings::new();
    for b in blocks {
        if let MarkdownContent::Heading(_, text) = &b.content {
            let name = heading_name(&text.text);
            // A name given before gets a number.
            let mut own = name.clone();
            let mut n = 0u32;
            while out.contains_key(&own) {
                n += 1;
                own = format!("{name}-{n}");
            }
            out.insert(own, b.line);
        }
    }
    out
}

/// GitHub's name of a heading: lower case, spaces as `-`, no other punctuation than `-` and `_`.
fn heading_name(text: &str) -> String {
    text.trim()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether `c` cannot be seen or changes the order of what is around it.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// `%20` and the like resolved; `None` when that is not UTF-8.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(bytes.len()), 0);
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).ok()
}

/// The scheme of `address`, in lower case, when it has one.
fn scheme(address: &str) -> Option<String> {
    let (scheme, _) = address.split_once(':')?;
    let mut chars = scheme.chars();
    (chars.next()?.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
    .then(|| scheme.to_ascii_lowercase())
}

/// The host of a web address, or why it is refused.
fn web_host(rest: &str) -> Result<String, Refusal> {
    let rest = rest.strip_prefix("//").ok_or(Refusal::NoHost)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Err(Refusal::NameBeforeHost);
    }
    // `%` in a host is decoded by a browser and could hide any of the above.
    if authority.contains('%') {
        return Err(Refusal::EscapedHost);
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    if host.is_empty() {
        return Err(Refusal::NoHost);
    }
    Ok(host.to_lowercase())
}

/// The project path `target` means in a file of `folder`; `None` when it leaves the project.
fn project_path(folder: &str, target: &str) -> Option<String> {
    let base = if target.starts_with('/') { "" } else { folder };
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The place on this computer of a path in the project, or `None` when the project does not hand it
/// out. The file need not be there.
pub type Place<'a> = &'a dyn Fn(&str) -> Option<PathBuf>;

/// The addresses of one document.
pub struct MarkdownLinks<'a> {
    folder: String,
    headings: Headings,
    place: Place<'a>,
}

impl<'a> MarkdownLinks<'a> {
    /// For the document `blocks`, the file at `path` in the project.
    pub fn new(blocks: &[MarkdownBlock], path: &str, place: Place<'a>) -> Self {
        Self {
            folder: path.rsplit_once('/').map_or("", |(f, _)| f).to_owned(),
            headings: headings(blocks),
            place,
        }
    }

    /// Where `address` leads.
    pub fn target(&self, address: &str) -> MarkdownTarget {
        self.checked(address)
            .unwrap_or_else(|reason| MarkdownTarget::Refused {
                address: address
                    .chars()
                    .filter(|c| !hidden(*c))
                    .take(ADDRESS_MAX)
                    .collect(),
                reason,
            })
    }

    fn checked(&self, address: &str) -> Result<MarkdownTarget, Refusal> {
        if address.len() > ADDRESS_MAX {
            return Err(Refusal::TooLong);
        }
        if address.chars().any(hidden) {
            return Err(Refusal::Invisible);
        }
        if let Some(scheme) = scheme(address) {
            if address.contains(char::is_whitespace) || address.contains('\\') {
                return Err(Refusal::Space);
            }
            let host = match scheme.as_str() {
                "http" | "https" => Some(web_host(&address[scheme.len() + 1..])?),
                "mailto" => None,
                _ => return Err(Refusal::Scheme),
            };
            return Ok(MarkdownTarget::Outside {
                address: address.to_owned(),
                unusual_host: host
                    .as_deref()
                    .is_some_and(|h| !h.is_ascii() || h.split('.').any(|p| p.starts_with("xn--"))),
                host,
            });
        }
        if address.starts_with("//") {
            return Err(Refusal::Scheme);
        }
        let (path, heading) = match address.split_once('#') {
            Some((path, heading)) => (path, Some(heading)),
            None => (address, None),
        };
        let decoded = |t: &str| percent_decoded(t).ok_or(Refusal::NotText);
        let heading = heading.map(decoded).transpose()?;
        if path.is_empty() {
            let name = heading.unwrap_or_default();
            // `#` and `#top` are the beginning.
            let line = match self.headings.get(&name.to_lowercase()) {
                Some(line) => *line,
                None if name.is_empty() || name == "top" => 1,
                None => return Err(Refusal::NoHeading),
            };
            return Ok(MarkdownTarget::Heading { line });
        }
        let (path, folder) = self.file(path)?;
        if folder {
            return Err(Refusal::Folder);
        }
        Ok(MarkdownTarget::File {
            path,
            heading: heading.filter(|h| !h.is_empty()),
        })
    }

    /// The project path of a file or folder that is there, and whether it is a folder.
    fn file(&self, address: &str) -> Result<(String, bool), Refusal> {
        let path = address.split('?').next().unwrap_or_default();
        let path = percent_decoded(path).ok_or(Refusal::NotText)?;
        let path = project_path(&self.folder, &path).ok_or(Refusal::LeavesProject)?;
        let full = (self.place)(&path).ok_or(Refusal::NotInside)?;
        if !full.exists() {
            return Err(Refusal::NoFile);
        }
        Ok((path, full.is_dir()))
    }

    /// The path of an image of the project whose name ends in one of `endings`.
    pub fn image(&self, address: &str, endings: &[&str]) -> Option<String> {
        if address.len() > ADDRESS_MAX || address.chars().any(hidden) || scheme(address).is_some() {
            return None;
        }
        let (path, folder) = self.file(address.split('#').next()?).ok()?;
        let ending = path.rsplit_once('.')?.1.to_ascii_lowercase();
        (!folder && endings.contains(&ending.as_str())).then_some(path)
    }

    /// The parts of a paragraph: each image of the project by itself, and the text between them.
    pub fn parts(&self, text: &MarkdownText, endings: &[&str]) -> Vec<MarkdownPart> {
        let mut out = Vec::new();
        let mut at = 0;
        let part = |range: Range<usize>, out: &mut Vec<_>| {
            let source = &text.text[range.clone()];
            let from = range.start + (source.len() - source.trim_start().len());
            let to = from + source.trim().len();
            if from < to {
                out.push(MarkdownPart::Text(from..to));
            }
        };
        for (range, style) in &text.spans {
            if let MarkdownStyle::Image(address) = style
                && range.start >= at
                && let Some(path) = self.image(address, endings)
            {
                part(at..range.start, &mut out);
                out.push(MarkdownPart::Image {
                    path,
                    description: text.text[range.clone()].to_owned(),
                    link: text.link_around(range).map(|to| self.target(to)),
                });
                at = range.end;
            }
        }
        part(at..text.text.len(), &mut out);
        if out.is_empty() {
            out.push(MarkdownPart::Text(0..0));
        }
        out
    }
}

/// The language a code block names (`py`, `Python`, `rust`), and whether it is TSX.
pub fn code_language(name: &str) -> Option<(LanguageId, bool)> {
    let name = name.to_ascii_lowercase();
    let language = LanguageId::from_lsp_id(&name)
        .or_else(|| LanguageId::detect_by_name(std::path::Path::new(&format!("x.{name}"))))
        .or(match name.as_str() {
            "shell" | "console" => Some(LanguageId::Shell),
            "c++" => Some(LanguageId::Cpp),
            "postgresql" | "mysql" | "sqlite" => Some(LanguageId::Sql),
            _ => None,
        })?;
    Some((language, name == "tsx"))
}

/// Shortens what is too long for one view (behaviour 78); whether it did.
pub fn shorten(content: &mut MarkdownContent) -> bool {
    let short = |t: &mut MarkdownText| {
        let end = t.text.char_indices().nth(BLOCK_CHARS).map(|(at, _)| at);
        if let Some(end) = end {
            t.text.truncate(end);
            t.spans.retain_mut(|(r, _)| {
                r.end = r.end.min(end);
                r.start < r.end
            });
        }
        end.is_some()
    };
    let source = |t: &mut String| {
        let line = t.match_indices('\n').nth(CODE_LINES - 1).map(|(at, _)| at);
        let mut end = line.unwrap_or(t.len()).min(CODE_BYTES);
        while !t.is_char_boundary(end) {
            end -= 1;
        }
        let cut = end < t.len();
        t.truncate(end);
        cut
    };
    match content {
        MarkdownContent::Heading(_, t) | MarkdownContent::Paragraph(t) => short(t),
        MarkdownContent::Code(_, t) | MarkdownContent::Html(t) => source(t),
        MarkdownContent::Table(t) => {
            let rows = TABLE_ROWS.min(TABLE_CELLS / t.columns.len().max(1));
            let mut cut = t.rows.len() > rows;
            t.rows.truncate(rows);
            for cell in t.header.iter_mut().chain(t.rows.iter_mut().flatten()) {
                cut |= short(cell);
            }
            cut
        }
        MarkdownContent::Rule => false,
    }
}
