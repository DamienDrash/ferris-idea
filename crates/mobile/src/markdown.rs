//! The Markdown preview of a local project (`SPEC-0326` v13 behaviours 76 to 80): the blocks of
//! `ferris-idea-languages`' Markdown reader for the apps' native views, with every address resolved
//! before the app sees it. Nothing here makes a request. Offsets are UTF-16 code units.

use std::collections::HashMap;
use std::ops::Range;

use ferris_idea_languages::LanguageId;
use ferris_idea_languages::markdown_doc::{MarkdownBlock as Block, MarkdownContent, read_markdown};
use ferris_idea_languages::markdown_text::{
    MarkdownStyle as Style, MarkdownText as Text, on_deep_stack,
};

use crate::highlight::highlighted;
use crate::{HighlightRun, LocalProject, MobileError};

/// Code coloured per document; the rest is plain.
const HIGHLIGHT_MAX: usize = 256 << 10;
/// Of one block at most this much is shown (behaviour 78): a view lays a block out as a whole.
const BLOCK_CHARS: usize = 20_000;
const CODE_BYTES: usize = 100_000;
const CODE_LINES: usize = 1000;
const TABLE_ROWS: usize = 200;
const TABLE_CELLS: usize = 4000;
/// A longer address is refused.
const ADDRESS_MAX: usize = 2000;

/// A Markdown file as a document.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MarkdownPreview {
    /// The blocks in reading order.
    pub blocks: Vec<MarkdownBlock>,
    /// Whether the document is longer than what is shown.
    pub cut: bool,
}

/// One block and its place.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MarkdownBlock {
    /// Its line in the file, from 1.
    pub line: u32,
    /// Quotes around it.
    pub quote: u32,
    /// Lists around it.
    pub indent: u32,
    /// `•` or `3.` when it begins a list item.
    pub marker: Option<String>,
    /// Whether the task is done, when the list item is a task.
    pub task: Option<bool>,
    /// Whether the block is longer than what is shown of it.
    pub cut: bool,
    /// What it shows.
    pub content: MarkdownBlockContent,
}

/// What a block shows.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum MarkdownBlockContent {
    /// A heading of level 1 to 6.
    Heading {
        /// 1 to 6.
        level: u8,
        /// Its text.
        text: MarkdownText,
    },
    /// Running text; empty for a list item without any.
    Paragraph {
        /// The text.
        text: MarkdownText,
    },
    /// Code, coloured when its language is known.
    Code {
        /// The language as the file names it.
        language: Option<String>,
        /// The code.
        text: String,
        /// Its colours.
        runs: Vec<HighlightRun>,
    },
    /// A table; every row has a cell for every column.
    Table {
        /// The alignment of each column.
        columns: Vec<MarkdownAlign>,
        /// The header.
        header: Vec<MarkdownText>,
        /// The rows.
        rows: Vec<MarkdownRow>,
    },
    /// An image of the project, for `LocalProject::markdown_image`.
    Image {
        /// Its path in the project.
        path: String,
        /// Its description, for the screen reader and when it cannot be shown.
        description: String,
        /// Where a tap on it leads, when it is a link.
        link: Option<MarkdownLink>,
    },
    /// Raw HTML as its source text.
    Html {
        /// The source.
        text: String,
    },
    /// A horizontal rule.
    Rule,
}

/// A row of a table.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MarkdownRow {
    /// Its cells.
    pub cells: Vec<MarkdownText>,
}

/// How a table column is aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MarkdownAlign {
    /// Left.
    Left,
    /// Centred.
    Center,
    /// Right.
    Right,
}

/// Text without its markers and the styles of its parts.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct MarkdownText {
    /// The text.
    pub text: String,
    /// Its styled parts, outer before inner.
    pub spans: Vec<MarkdownSpan>,
}

/// A styled part of a text, in UTF-16 code units.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MarkdownSpan {
    /// Start offset.
    pub start: u32,
    /// Length.
    pub length: u32,
    /// Its style.
    pub style: MarkdownStyle,
}

/// The style of a part of a text.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum MarkdownStyle {
    /// Strong emphasis.
    Bold,
    /// Emphasis.
    Italic,
    /// Struck through.
    Strike,
    /// Inline code.
    Code,
    /// A link, or an image the preview does not show.
    Link {
        /// Where it leads.
        link: MarkdownLink,
    },
}

/// Where a link leads (behaviour 79).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum MarkdownLink {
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
    /// Outside the app: shown whole before it opens, and opened only when the person says so.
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
        reason: String,
    },
}

/// The lines of the headings by their names, as GitHub makes them.
type Headings = HashMap<String, u32>;

fn headings(blocks: &[Block]) -> Headings {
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
fn web_host(rest: &str) -> Result<String, &'static str> {
    let rest = rest.strip_prefix("//").ok_or("the address has no host")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return Err("a name before the host can pass one address off as another");
    }
    // `%` in a host is decoded by a browser and could hide any of the above.
    if authority.contains('%') {
        return Err("the host is written with escapes");
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    if host.is_empty() {
        return Err("the address has no host");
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

struct Resolver<'a> {
    project: &'a LocalProject,
    folder: &'a str,
    headings: Headings,
}

impl Resolver<'_> {
    fn link(&self, address: &str) -> MarkdownLink {
        self.checked(address)
            .unwrap_or_else(|reason| MarkdownLink::Refused {
                address: address
                    .chars()
                    .filter(|c| !hidden(*c))
                    .take(ADDRESS_MAX)
                    .collect(),
                reason: reason.to_owned(),
            })
    }

    fn checked(&self, address: &str) -> Result<MarkdownLink, &'static str> {
        if address.len() > ADDRESS_MAX {
            return Err("the address is too long");
        }
        if address.chars().any(hidden) {
            return Err("the address has invisible characters");
        }
        if let Some(scheme) = scheme(address) {
            if address.contains(char::is_whitespace) || address.contains('\\') {
                return Err("the address has a space or a backslash");
            }
            let host = match scheme.as_str() {
                "http" | "https" => Some(web_host(&address[scheme.len() + 1..])?),
                "mailto" => None,
                _ => return Err("only web and mail addresses are opened"),
            };
            return Ok(MarkdownLink::Outside {
                address: address.to_owned(),
                unusual_host: host
                    .as_deref()
                    .is_some_and(|h| !h.is_ascii() || h.split('.').any(|p| p.starts_with("xn--"))),
                host,
            });
        }
        if address.starts_with("//") {
            return Err("only web and mail addresses are opened");
        }
        let (path, heading) = match address.split_once('#') {
            Some((path, heading)) => (path, Some(heading)),
            None => (address, None),
        };
        let decoded = |t: &str| percent_decoded(t).ok_or("the address is not UTF-8");
        let heading = heading.map(decoded).transpose()?;
        if path.is_empty() {
            let name = heading.unwrap_or_default();
            // `#` and `#top` are the beginning.
            let line = match self.headings.get(&name.to_lowercase()) {
                Some(line) => *line,
                None if name.is_empty() || name == "top" => 1,
                None => return Err("the document has no such heading"),
            };
            return Ok(MarkdownLink::Heading { line });
        }
        let (path, folder) = self.file(path)?;
        if folder {
            return Err("this is a folder; open it in Project");
        }
        Ok(MarkdownLink::File {
            path,
            heading: heading.filter(|h| !h.is_empty()),
        })
    }

    /// The project path of a file or folder that is there, and whether it is a folder.
    fn file(&self, address: &str) -> Result<(String, bool), &'static str> {
        let path = address.split('?').next().unwrap_or_default();
        let path = percent_decoded(path).ok_or("the address is not UTF-8")?;
        let path = project_path(self.folder, &path).ok_or("the path leaves the project")?;
        let full = self
            .project
            .resolve(&path)
            .map_err(|_| "the path leaves the project or goes through a link")?;
        if !full.exists() {
            return Err("the project has no such file");
        }
        Ok((path, full.is_dir()))
    }

    /// The path of an image the preview shows as a block.
    fn image(&self, address: &str) -> Option<String> {
        if address.len() > ADDRESS_MAX || address.chars().any(hidden) || scheme(address).is_some() {
            return None;
        }
        let (path, folder) = self.file(address.split('#').next()?).ok()?;
        let ending = path.rsplit_once('.')?.1.to_ascii_lowercase();
        matches!(ending.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp")
            .then_some(path)
            .filter(|_| !folder)
    }

    /// The part `range` of `text` for the app.
    fn text(&self, text: &Text, range: Range<usize>) -> MarkdownText {
        let units = |at: usize| text.text[range.start..at].encode_utf16().count() as u32;
        let spans = text
            .spans
            .iter()
            .filter_map(|(r, style)| {
                let (from, to) = (r.start.max(range.start), r.end.min(range.end));
                if from >= to {
                    return None;
                }
                let style = match style {
                    Style::Bold => MarkdownStyle::Bold,
                    Style::Italic => MarkdownStyle::Italic,
                    Style::Strike => MarkdownStyle::Strike,
                    Style::Code => MarkdownStyle::Code,
                    // A linked badge from the web leads where its link leads.
                    Style::Image(_) if link_around(text, r).is_some() => return None,
                    Style::Link(to) | Style::Image(to) => MarkdownStyle::Link {
                        link: self.link(to),
                    },
                };
                let start = units(from);
                Some(MarkdownSpan {
                    start,
                    length: units(to) - start,
                    style,
                })
            })
            .collect();
        MarkdownText {
            text: text.text[range.clone()].to_owned(),
            spans,
        }
    }

    fn whole(&self, text: &Text) -> MarkdownText {
        self.text(text, 0..text.text.len())
    }

    /// A paragraph, with each image of the project between its parts as a block of its own.
    fn paragraph(&self, text: &Text) -> Vec<MarkdownBlockContent> {
        let mut out = Vec::new();
        let mut at = 0;
        let part = |range: Range<usize>, out: &mut Vec<_>| {
            let source = &text.text[range.clone()];
            let from = range.start + (source.len() - source.trim_start().len());
            let to = from + source.trim().len();
            if from < to {
                out.push(MarkdownBlockContent::Paragraph {
                    text: self.text(text, from..to),
                });
            }
        };
        for (range, style) in &text.spans {
            if let Style::Image(address) = style
                && range.start >= at
                && let Some(path) = self.image(address)
            {
                part(at..range.start, &mut out);
                out.push(MarkdownBlockContent::Image {
                    path,
                    description: text.text[range.clone()].to_owned(),
                    link: link_around(text, range).map(|to| self.link(to)),
                });
                at = range.end;
            }
        }
        part(at..text.text.len(), &mut out);
        if out.is_empty() {
            out.push(MarkdownBlockContent::Paragraph {
                text: MarkdownText::default(),
            });
        }
        out
    }
}

/// The address of the link `range` lies in.
fn link_around<'t>(text: &'t Text, range: &Range<usize>) -> Option<&'t str> {
    text.spans.iter().find_map(|(r, style)| match style {
        Style::Link(to) if r.start <= range.start && range.end <= r.end => Some(to.as_str()),
        _ => None,
    })
}

/// The language a code block names (`py`, `Python`, `rust`), and whether it is TSX.
fn code_language(name: &str) -> Option<(LanguageId, bool)> {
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

/// Shortens what is too long for one view; whether it did.
fn shorten(content: &mut MarkdownContent) -> bool {
    let short = |t: &mut Text| {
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

/// What the app shows for `block`: one content, or a paragraph and the images in it.
fn contents(block: &Block, resolver: &Resolver, coloured: &mut usize) -> Vec<MarkdownBlockContent> {
    vec![match &block.content {
        MarkdownContent::Heading(level, text) => MarkdownBlockContent::Heading {
            level: *level,
            text: resolver.whole(text),
        },
        MarkdownContent::Paragraph(text) => return resolver.paragraph(text),
        MarkdownContent::Code(language, text) => {
            let known = language.as_deref().and_then(code_language);
            let runs = match known {
                Some((language, tsx)) if *coloured + text.len() <= HIGHLIGHT_MAX => {
                    *coloured += text.len();
                    // The other grammars' parser is the same C code.
                    on_deep_stack(|| highlighted(language, tsx, text)).unwrap_or_default()
                }
                _ => Vec::new(),
            };
            MarkdownBlockContent::Code {
                language: language.clone(),
                text: text.clone(),
                runs,
            }
        }
        MarkdownContent::Table(table) => MarkdownBlockContent::Table {
            columns: table
                .columns
                .iter()
                .map(|a| {
                    use ferris_idea_languages::markdown_doc::MarkdownAlign as Align;
                    match a {
                        Align::Left => MarkdownAlign::Left,
                        Align::Center => MarkdownAlign::Center,
                        Align::Right => MarkdownAlign::Right,
                    }
                })
                .collect(),
            header: table.header.iter().map(|c| resolver.whole(c)).collect(),
            rows: table
                .rows
                .iter()
                .map(|row| MarkdownRow {
                    cells: row.iter().map(|c| resolver.whole(c)).collect(),
                })
                .collect(),
        },
        MarkdownContent::Html(text) => MarkdownBlockContent::Html { text: text.clone() },
        MarkdownContent::Rule => MarkdownBlockContent::Rule,
    }]
}

#[uniffi::export]
impl LocalProject {
    /// `text`, the file at `path` as the editor has it, as a document (behaviours 76 to 80).
    pub fn markdown(&self, path: String, text: String) -> Result<MarkdownPreview, MobileError> {
        let path = Self::normal(&path);
        self.resolve(&path)?;
        let mut doc = read_markdown(&text)
            .map_err(|e| MobileError::Local(format!("{path} has no preview: {e}")))?;
        let resolver = Resolver {
            project: self,
            folder: path.rsplit_once('/').map_or("", |(folder, _)| folder),
            headings: headings(&doc.blocks),
        };
        let mut blocks = Vec::with_capacity(doc.blocks.len());
        let mut coloured = 0;
        for block in &mut doc.blocks {
            let cut = shorten(&mut block.content);
            let (mut marker, mut task) = (block.marker.clone(), block.task);
            for content in contents(block, &resolver, &mut coloured) {
                blocks.push(MarkdownBlock {
                    line: block.line,
                    quote: block.quote,
                    indent: block.indent,
                    marker: marker.take(),
                    task: task.take(),
                    cut,
                    content,
                });
            }
        }
        Ok(MarkdownPreview {
            blocks,
            cut: doc.cut,
        })
    }

    /// The line of a heading in the Markdown file at `path`, for a link that names one.
    pub fn markdown_heading(&self, path: String, heading: String) -> Option<u32> {
        let (_, text) = self.read_text(&path).ok()?;
        let doc = read_markdown(&text).ok()?;
        headings(&doc.blocks).get(&heading.to_lowercase()).copied()
    }
}
