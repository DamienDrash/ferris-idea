//! The Markdown preview of a local project (`SPEC-0326` v13 behaviours 76 to 80): the blocks of
//! `ferris-idea-languages`' Markdown reader for the apps' native views, with every address resolved
//! before the app sees it. Nothing here makes a request. Offsets are UTF-16 code units.

use std::ops::Range;

use ferris_idea_languages::LanguageId;
use ferris_idea_languages::markdown_doc::{MarkdownBlock as Block, MarkdownContent, read_markdown};
use ferris_idea_languages::markdown_links::{
    MarkdownLinks as Links, MarkdownPart, MarkdownTarget, heading_line, shorten,
};
use ferris_idea_languages::markdown_text::{
    MarkdownStyle as Style, MarkdownText as Text, on_deep_stack,
};

use crate::highlight::highlighted;
use crate::{HighlightRun, LocalProject, MobileError};

/// Code coloured per document; the rest is plain.
const HIGHLIGHT_MAX: usize = 256 << 10;
/// The images the app's decoder is meant for (behaviour 80).
const IMAGES: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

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

/// The addresses of a document as the shared reader resolves them, in the app's types.
struct Resolver<'a> {
    links: Links<'a>,
}

fn for_the_app(target: MarkdownTarget) -> MarkdownLink {
    match target {
        MarkdownTarget::Heading { line } => MarkdownLink::Heading { line },
        MarkdownTarget::File { path, heading } => MarkdownLink::File { path, heading },
        MarkdownTarget::Outside {
            address,
            host,
            unusual_host,
        } => MarkdownLink::Outside {
            address,
            host,
            unusual_host,
        },
        MarkdownTarget::Refused { address, reason } => MarkdownLink::Refused {
            address,
            reason: reason.to_string(),
        },
    }
}

impl Resolver<'_> {
    fn link(&self, address: &str) -> MarkdownLink {
        for_the_app(self.links.target(address))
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
                    Style::Image(_) if text.link_around(r).is_some() => return None,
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
        let part = |part| match part {
            MarkdownPart::Text(range) => MarkdownBlockContent::Paragraph {
                text: self.text(text, range),
            },
            MarkdownPart::Image {
                path,
                description,
                link,
            } => MarkdownBlockContent::Image {
                path,
                description,
                link: link.map(for_the_app),
            },
        };
        let parts = self.links.parts(text, &IMAGES);
        parts.into_iter().map(part).collect()
    }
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
        let place = |path: &str| self.resolve(path).ok();
        let resolver = Resolver {
            links: Links::new(&doc.blocks, &path, &place),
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
        heading_line(&doc.blocks, &heading)
    }
}
