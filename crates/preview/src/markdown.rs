//! The document a Markdown file is shown as (`SPEC-0394` behaviours 7, 10 to 12 and 22), from the reader and
//! the links the phone's preview uses too. Reading the document reads no picture: the view asks for
//! those of [`MarkdownView::pictures`] one by one.

use std::ops::Range;
use std::path::Path;

use ferris_idea_core::file_ops::stays_inside;
use ferris_idea_languages::LanguageId;
pub use ferris_idea_languages::markdown_doc::MarkdownAlign;
use ferris_idea_languages::markdown_doc::{MarkdownContent, read_markdown};
use ferris_idea_languages::markdown_links::{
    MarkdownLinks, MarkdownPart, code_language, heading_line, shorten,
};
pub use ferris_idea_languages::markdown_links::{MarkdownRefusal, MarkdownTarget};
pub use ferris_idea_languages::markdown_text::MarkdownError;
use ferris_idea_languages::markdown_text::{MarkdownStyle, MarkdownText};

use crate::picture::{
    PICTURE_MAX_BYTES_IN_DOCUMENT, PictureFault, Pixels, decode_picture, read_inside,
};
use crate::svg::{Svg, SvgFault};

/// Pictures of a document that are drawn; the others stay links.
pub const MARKDOWN_MAX_PICTURES: usize = 200;
/// The pictures a document shows.
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// A Markdown file as a document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownView {
    /// Its blocks in reading order.
    pub blocks: Vec<ViewBlock>,
    /// Whether the document is longer than what is shown.
    pub cut: bool,
}

/// One block and its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewBlock {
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
    pub content: ViewContent,
}

/// What a block shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewContent {
    /// A heading of level 1 to 6.
    Heading(u8, ViewText),
    /// Running text.
    Paragraph(ViewText),
    /// A picture of the project.
    Picture {
        /// Its path in the project.
        path: String,
        /// Its description.
        description: String,
        /// Where a click on it leads, when it stands in a link.
        link: Option<MarkdownTarget>,
    },
    /// Code.
    Code {
        /// The name it has in the file.
        name: Option<String>,
        /// The language that colours it, and whether it is TSX.
        language: Option<(LanguageId, bool)>,
        /// The code.
        text: String,
    },
    /// A table; every row has a cell per column.
    Table {
        /// The alignment of each column.
        columns: Vec<MarkdownAlign>,
        /// The header.
        header: Vec<ViewText>,
        /// The rows.
        rows: Vec<Vec<ViewText>>,
    },
    /// Raw HTML, as its source.
    Html(String),
    /// A rule.
    Rule,
}

/// Text with the styles of its parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewText {
    /// The text.
    pub text: String,
    /// Styled byte ranges of it, outer before inner.
    pub spans: Vec<(Range<usize>, ViewStyle)>,
}

/// The style of a part of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewStyle {
    /// Strong.
    Bold,
    /// Emphasis.
    Italic,
    /// Struck through.
    Strike,
    /// Code.
    Code,
    /// A link.
    Link(MarkdownTarget),
    /// The description of a picture that is not drawn; one from the web leads
    /// [`MarkdownTarget::Outside`] and was not loaded.
    Picture(MarkdownTarget),
}

/// Reads `text`, the file at `path` of the project at `root`.
pub fn read(root: &Path, path: &str, text: &str) -> Result<MarkdownView, MarkdownError> {
    let mut doc = read_markdown(text)?;
    let place = |path: &str| {
        let full = root.join(path);
        stays_inside(root, &full).is_ok().then_some(full)
    };
    let links = MarkdownLinks::new(&doc.blocks, path, &place);
    let mut reader = Reader { links, pictures: 0 };
    let mut blocks = Vec::with_capacity(doc.blocks.len());
    for block in &mut doc.blocks {
        let cut = shorten(&mut block.content);
        let (mut marker, mut task) = (block.marker.take(), block.task);
        for content in reader.contents(&block.content) {
            blocks.push(ViewBlock {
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
    Ok(MarkdownView {
        blocks,
        cut: doc.cut,
    })
}

/// The line of the heading with GitHub's name `name` in `text`, for a link from another file.
pub fn line_of_heading(text: &str, name: &str) -> Option<u32> {
    heading_line(&read_markdown(text).ok()?.blocks, name)
}

struct Reader<'a> {
    links: MarkdownLinks<'a>,
    /// Pictures so far.
    pictures: usize,
}

impl Reader<'_> {
    fn text(&self, text: &MarkdownText, range: Range<usize>) -> ViewText {
        let spans = text.spans.iter().filter_map(|(r, style)| {
            let (from, to) = (r.start.max(range.start), r.end.min(range.end));
            if from >= to {
                return None;
            }
            let style = match style {
                MarkdownStyle::Bold => ViewStyle::Bold,
                MarkdownStyle::Italic => ViewStyle::Italic,
                MarkdownStyle::Strike => ViewStyle::Strike,
                MarkdownStyle::Code => ViewStyle::Code,
                MarkdownStyle::Link(to) => ViewStyle::Link(self.links.target(to)),
                MarkdownStyle::Image(to) => ViewStyle::Picture(self.links.target(to)),
            };
            Some((from - range.start..to - range.start, style))
        });
        ViewText {
            spans: spans.collect(),
            text: text.text[range].to_owned(),
        }
    }

    fn whole(&self, text: &MarkdownText) -> ViewText {
        self.text(text, 0..text.text.len())
    }

    fn contents(&mut self, content: &MarkdownContent) -> Vec<ViewContent> {
        let cells = |row: &Vec<MarkdownText>| row.iter().map(|c| self.whole(c)).collect();
        vec![match content {
            MarkdownContent::Heading(level, text) => ViewContent::Heading(*level, self.whole(text)),
            MarkdownContent::Paragraph(text) => {
                let parts = self.links.parts(text, &PICTURES);
                let new = |p: &&MarkdownPart| matches!(p, MarkdownPart::Image { .. });
                let new = parts.iter().filter(new).count();
                if self.pictures + new > MARKDOWN_MAX_PICTURES {
                    return vec![ViewContent::Paragraph(self.whole(text))];
                }
                self.pictures += new;
                let part = |part| match part {
                    MarkdownPart::Text(range) => ViewContent::Paragraph(self.text(text, range)),
                    MarkdownPart::Image {
                        path,
                        description,
                        link,
                    } => ViewContent::Picture {
                        path,
                        description,
                        link,
                    },
                };
                return parts.into_iter().map(part).collect();
            }
            MarkdownContent::Code(name, text) => ViewContent::Code {
                name: name.clone(),
                language: name.as_deref().and_then(code_language),
                text: text.clone(),
            },
            MarkdownContent::Table(table) => ViewContent::Table {
                columns: table.columns.clone(),
                header: cells(&table.header),
                rows: table.rows.iter().map(cells).collect(),
            },
            MarkdownContent::Html(text) => ViewContent::Html(text.clone()),
            MarkdownContent::Rule => ViewContent::Rule,
        }]
    }
}

impl MarkdownView {
    /// The pictures to draw, by their paths in the project; none until they are `allowed`, which in a
    /// project in safe mode takes the button **Show Pictures** (behaviour 22).
    pub fn pictures(&self, allowed: bool) -> impl Iterator<Item = &str> {
        let blocks = if allowed { &self.blocks[..] } else { &[] };
        blocks.iter().filter_map(|b| match &b.content {
            ViewContent::Picture { path, .. } => Some(path.as_str()),
            _ => None,
        })
    }

    /// The block that shows line `line`, and how far into it the line is, from 0 to 1.
    pub fn at_line(&self, line: u32) -> Option<(usize, f32)> {
        let after = self.blocks.partition_point(|b| b.line <= line);
        let Some(last) = after.checked_sub(1) else {
            return (!self.blocks.is_empty()).then_some((0, 0.));
        };
        let from = self.blocks[last].line;
        // Several blocks can come from one line; the first of them stands at its top.
        let first = self.blocks.partition_point(|b| b.line < from);
        let Some(next) = self.blocks.get(after) else {
            return Some((first, 0.));
        };
        let part = (line - from) as f32 / (next.line - from) as f32;
        let far = part * (after - first) as f32;
        let whole = (far as usize).min(last - first);
        Some((first + whole, far - whole as f32))
    }

    /// The line at `far` (0 to 1) into the block `index`: the way back from [`Self::at_line`].
    pub fn line_at(&self, index: usize, far: f32) -> Option<u32> {
        let from = self.blocks.get(index)?.line;
        let first = self.blocks.partition_point(|b| b.line < from);
        let after = self.blocks.partition_point(|b| b.line <= from);
        let Some(next) = self.blocks.get(after) else {
            return Some(from);
        };
        let part = ((index - first) as f32 + far.clamp(0., 1.)) / (after - first) as f32;
        let lines = part * (next.line - from) as f32;
        // Rounding must not lose the line a step of `at_line` came from.
        Some(from + (lines + 1e-3) as u32)
    }
}

/// Why a picture of a document is not drawn.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DocumentPictureFault {
    /// A picture.
    #[error(transparent)]
    Picture(#[from] PictureFault),
    /// An SVG.
    #[error(transparent)]
    Svg(#[from] SvgFault),
}

/// A picture of a document.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentPicture {
    /// Its pixels.
    pub pixels: Pixels,
    /// Its own width and height, which it is not drawn larger than.
    pub size: (f32, f32),
}

/// Reads and draws the picture `path` of the project `root`; an SVG with at most `side` pixels on its
/// longer side.
pub fn picture(
    root: &Path,
    path: &str,
    side: u32,
) -> Result<DocumentPicture, DocumentPictureFault> {
    let bytes = read_inside(root, Path::new(path), PICTURE_MAX_BYTES_IN_DOCUMENT)?;
    if !path.to_ascii_lowercase().ends_with(".svg") {
        let pixels = decode_picture(&bytes)?.pixels;
        let size = (pixels.width as f32, pixels.height as f32);
        return Ok(DocumentPicture { pixels, size });
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| SvgFault::NotXml(1))?;
    let svg = Svg::read(text)?;
    Ok(DocumentPicture {
        pixels: svg.draw(side)?,
        size: svg.size(),
    })
}

#[cfg(test)]
#[path = "markdown_tests.rs"]
mod tests;
