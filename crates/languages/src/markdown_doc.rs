//! A Markdown file as a document to show (`SPEC-0326` v13 behaviours 76 to 78): headings, text with
//! its styles, lists, task lists, quotes, tables, code and rules, read with the grammars the
//! editor highlights with. Raw HTML is handed out as its source text; nothing is run or loaded.

use std::ops::Range;

use tree_sitter::Node;

use crate::markdown_text::{
    MARKDOWN_MAX_BYTES, MAX_DEPTH, MarkdownError, MarkdownText, TextReader, child, children,
    destination, label, on_deep_stack, parse, parser,
};

/// Blocks and table rows shown at most; the document says that it was cut.
pub const MARKDOWN_MAX_BLOCKS: usize = 5000;
/// Columns of a table shown at most.
pub const MARKDOWN_MAX_COLUMNS: usize = 64;
/// A document: its blocks in reading order, lists and quotes as each block's depth.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownDoc {
    /// The blocks.
    pub blocks: Vec<MarkdownBlock>,
    /// Whether blocks past [`MARKDOWN_MAX_BLOCKS`] or columns past [`MARKDOWN_MAX_COLUMNS`] are missing.
    pub cut: bool,
}

/// One block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownBlock {
    /// Its line in the file, from 1.
    pub line: u32,
    /// Block quotes around it.
    pub quote: u32,
    /// Lists around it.
    pub indent: u32,
    /// `•` or `3.` when it is the first block of a list item.
    pub marker: Option<String>,
    /// Whether the task is done, when the list item is a task.
    pub task: Option<bool>,
    /// What it shows.
    pub content: MarkdownContent,
}

/// What a block shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownContent {
    /// A heading of level 1 to 6.
    Heading(u8, MarkdownText),
    /// Running text.
    Paragraph(MarkdownText),
    /// Code with the first word of its info string.
    Code(Option<String>, String),
    /// A table.
    Table(MarkdownTable),
    /// Raw HTML, as its source text.
    Html(String),
    /// A horizontal rule.
    Rule,
}

/// A table; every row has as many cells as there are columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownTable {
    /// The alignment of each column.
    pub columns: Vec<MarkdownAlign>,
    /// The header cells.
    pub header: Vec<MarkdownText>,
    /// The rows.
    pub rows: Vec<Vec<MarkdownText>>,
}

/// How a table column is aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkdownAlign {
    /// Left, also when the file does not say.
    Left,
    /// Centred.
    Center,
    /// Right.
    Right,
}

/// Reads `text`.
pub fn read_markdown(text: &str) -> Result<MarkdownDoc, MarkdownError> {
    if text.len() > MARKDOWN_MAX_BYTES {
        return Err(MarkdownError::TooLarge);
    }
    on_deep_stack(|| read(text)).unwrap_or(Err(MarkdownError::TooSlow))
}

fn read(text: &str) -> Result<MarkdownDoc, MarkdownError> {
    let texts = TextReader::new();
    // The block grammar ends a block at a line's end.
    let text = format!("{}\n", text.replace("\r\n", "\n"));
    let tree = parse(
        &mut parser(tree_sitter_md::LANGUAGE.into()),
        &text,
        texts.limit,
    )?;
    let mut reader = Reader {
        text: &text,
        texts,
        doc: MarkdownDoc::default(),
        rows: 0,
    };
    reader.definitions(tree.root_node(), 0);
    reader.blocks(tree.root_node(), Place::default())?;
    Ok(reader.doc)
}

/// Where a block stands. The marker and task go to the first block of the item.
#[derive(Clone, Default)]
struct Place {
    depth: u32,
    quote: u32,
    indent: u32,
    marker: Option<String>,
    task: Option<bool>,
}

struct Reader<'a> {
    text: &'a str,
    texts: TextReader,
    doc: MarkdownDoc,
    /// Table rows so far.
    rows: usize,
}

impl Reader<'_> {
    /// The source of `node` without the markers of the quotes and lists around it.
    fn source(&self, node: Node) -> String {
        fn continuations(node: Node, out: &mut Vec<Range<usize>>) {
            for c in children(node) {
                if c.kind() == "block_continuation" {
                    out.push(c.byte_range());
                } else if c.kind() == "inline" {
                    continuations(c, out);
                }
            }
        }
        let mut left_out = Vec::new();
        continuations(node, &mut left_out);
        let (mut out, mut at) = (String::new(), node.start_byte());
        for r in left_out {
            out.push_str(&self.text[at..r.start.max(at)]);
            at = r.end.max(at);
        }
        out.push_str(&self.text[at..node.end_byte().max(at)]);
        out
    }

    fn definitions(&mut self, node: Node, depth: u32) {
        for c in children(node) {
            if c.kind() == "link_reference_definition" {
                if let (Some(name), Some(to)) =
                    (child(c, "link_label"), child(c, "link_destination"))
                {
                    let to = destination(&self.text[to.byte_range()]);
                    // The first definition of a label counts.
                    self.texts
                        .links
                        .entry(label(&self.source(name)))
                        .or_insert(to);
                }
            } else if depth < MAX_DEPTH
                && matches!(c.kind(), "section" | "block_quote" | "list" | "list_item")
            {
                self.definitions(c, depth + 1);
            }
        }
    }

    fn push(&mut self, node: Node, place: &mut Place, content: MarkdownContent) {
        if self.doc.blocks.len() + self.rows >= MARKDOWN_MAX_BLOCKS {
            self.doc.cut = true;
            return;
        }
        self.add(node, place, content);
    }

    fn add(&mut self, node: Node, place: &mut Place, content: MarkdownContent) {
        self.doc.blocks.push(MarkdownBlock {
            line: node.start_position().row as u32 + 1,
            quote: place.quote,
            indent: place.indent,
            marker: place.marker.take(),
            task: place.task.take(),
            content,
        });
    }

    fn blocks(&mut self, node: Node, mut place: Place) -> Result<(), MarkdownError> {
        for c in children(node) {
            if self.doc.cut && self.doc.blocks.len() + self.rows >= MARKDOWN_MAX_BLOCKS {
                break;
            }
            if place.depth >= MAX_DEPTH && matches!(c.kind(), "block_quote" | "list") {
                let source = self.source(c).trim_end().to_owned();
                self.push(c, &mut place, MarkdownContent::Code(None, source));
                continue;
            }
            match c.kind() {
                "section" => {
                    // The first block of the section keeps the marker of the item around it.
                    let inner = Place {
                        marker: place.marker.take(),
                        task: place.task.take(),
                        ..place.clone()
                    };
                    self.blocks(c, inner)?;
                }
                "block_quote" => {
                    let inner = Place {
                        depth: place.depth + 1,
                        quote: place.quote + 1,
                        marker: place.marker.take(),
                        task: place.task.take(),
                        ..place.clone()
                    };
                    self.blocks(c, inner)?;
                }
                "list" => {
                    // An item that begins with a list keeps its own marker on a line of its own.
                    if place.marker.is_some() {
                        self.push(
                            c,
                            &mut place,
                            MarkdownContent::Paragraph(MarkdownText::default()),
                        );
                    }
                    self.list(c, &place)?;
                }
                "atx_heading" | "setext_heading" => {
                    let level = children(c).iter().find_map(|m| match m.kind() {
                        "setext_h1_underline" => Some(1),
                        "setext_h2_underline" => Some(2),
                        kind => kind
                            .strip_prefix("atx_h")?
                            .strip_suffix("_marker")?
                            .parse()
                            .ok(),
                    });
                    let text = match c.child_by_field_name("heading_content") {
                        Some(n) => self.texts.read(&self.source(n))?,
                        None => MarkdownText::default(),
                    };
                    self.push(
                        c,
                        &mut place,
                        MarkdownContent::Heading(level.unwrap_or(1), text),
                    );
                }
                "paragraph" => {
                    let text = self.texts.read(&self.source(c))?;
                    self.push(c, &mut place, MarkdownContent::Paragraph(text));
                }
                "fenced_code_block" => {
                    let language = child(c, "info_string")
                        .map(|i| self.text[i.byte_range()].to_owned())
                        .and_then(|i| {
                            let word = i.split([' ', '\t', ',', '{']).next()?.to_owned();
                            (!word.is_empty()).then_some(word)
                        });
                    let code = child(c, "code_fence_content").map(|n| self.source(n));
                    let mut code = code.unwrap_or_default();
                    if code.ends_with('\n') {
                        code.pop();
                    }
                    self.push(c, &mut place, MarkdownContent::Code(language, code));
                }
                "indented_code_block" => {
                    // Not every line's indentation is a continuation: all go to the first's column.
                    let source = &self.text[c.byte_range()];
                    let spaces = source.len() - source.trim_start_matches(' ').len();
                    let column = c.start_position().column + spaces.min(4);
                    let around = |ch: char| matches!(ch, ' ' | '\t' | '>');
                    let lines = source.trim_end().lines().enumerate().map(|(i, l)| {
                        let most = if i == 0 { spaces.min(4) } else { column };
                        &l[l.chars().take(most).take_while(|ch| around(*ch)).count()..]
                    });
                    let code = MarkdownContent::Code(None, lines.collect::<Vec<_>>().join("\n"));
                    self.push(c, &mut place, code);
                }
                "minus_metadata" | "plus_metadata" => {
                    let source = self.source(c);
                    let mut lines: Vec<&str> = source.trim().lines().skip(1).collect();
                    lines.pop();
                    let language = if c.kind() == "minus_metadata" {
                        "yaml"
                    } else {
                        "toml"
                    };
                    let content =
                        MarkdownContent::Code(Some(language.to_owned()), lines.join("\n"));
                    self.push(c, &mut place, content);
                }
                "html_block" => {
                    let source = self.source(c).trim_end().to_owned();
                    let start = source.trim_start();
                    // A comment is not part of the document.
                    let comment = start.starts_with("<!--")
                        && start.find("-->").is_none_or(|i| i + 3 == start.len());
                    if !comment {
                        self.push(c, &mut place, MarkdownContent::Html(source));
                    }
                }
                "pipe_table" => self.table(c, &mut place)?,
                "thematic_break" => self.push(c, &mut place, MarkdownContent::Rule),
                _ => {}
            }
        }
        // An item without any content still has its marker.
        if place.marker.is_some() {
            self.push(
                node,
                &mut place,
                MarkdownContent::Paragraph(MarkdownText::default()),
            );
        }
        Ok(())
    }

    fn list(&mut self, list: Node, around: &Place) -> Result<(), MarkdownError> {
        let mut number: Option<u64> = None;
        for item in children(list) {
            if item.kind() != "list_item" {
                continue;
            }
            let mut marker = "•".to_owned();
            let mut task = None;
            for m in children(item) {
                match m.kind() {
                    "list_marker_dot" | "list_marker_parenthesis" => {
                        let source = self.text[m.byte_range()].trim();
                        let end = &source[source.len() - 1..];
                        // Counted from the first item's number, as every Markdown viewer does.
                        let n = match number {
                            Some(n) => n + 1,
                            None => source[..source.len() - 1].parse().unwrap_or(1),
                        };
                        number = Some(n);
                        marker = format!("{n}{end}");
                    }
                    "task_list_marker_checked" => task = Some(true),
                    "task_list_marker_unchecked" => task = Some(false),
                    _ => {}
                }
            }
            let place = Place {
                depth: around.depth + 1,
                quote: around.quote,
                indent: around.indent + 1,
                marker: Some(marker),
                task,
            };
            self.blocks(item, place)?;
        }
        Ok(())
    }

    fn table(&mut self, table: Node, place: &mut Place) -> Result<(), MarkdownError> {
        let (mut columns, mut header, mut rows) = (Vec::new(), Vec::new(), Vec::new());
        for row in children(table) {
            match row.kind() {
                "pipe_table_delimiter_row" => {
                    columns = children(row)
                        .into_iter()
                        .take(MARKDOWN_MAX_COLUMNS)
                        .map(|c| {
                            let left = child(c, "pipe_table_align_left").is_some();
                            let right = child(c, "pipe_table_align_right").is_some();
                            match (left, right) {
                                (true, true) => MarkdownAlign::Center,
                                (false, true) => MarkdownAlign::Right,
                                _ => MarkdownAlign::Left,
                            }
                        })
                        .collect();
                }
                "pipe_table_header" | "pipe_table_row" => {
                    if self.doc.blocks.len() + self.rows >= MARKDOWN_MAX_BLOCKS {
                        self.doc.cut = true;
                        break;
                    }
                    self.rows += 1;
                    let source = children(row);
                    self.doc.cut |= source.len() > MARKDOWN_MAX_COLUMNS;
                    let mut cells = Vec::new();
                    for cell in source.into_iter().take(MARKDOWN_MAX_COLUMNS) {
                        // `\|` is a pipe, also in inline code.
                        let source = self.text[cell.byte_range()].trim().replace("\\|", "|");
                        cells.push(self.texts.read(&source)?);
                    }
                    if row.kind() == "pipe_table_header" {
                        header = cells;
                    } else {
                        rows.push(cells);
                    }
                }
                _ => {}
            }
        }
        for row in rows.iter_mut().chain([&mut header]) {
            row.resize(columns.len(), MarkdownText::default());
        }
        let shown = MarkdownTable {
            columns,
            header,
            rows,
        };
        self.add(table, place, MarkdownContent::Table(shown));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown_text::tests::flat;

    fn blocks(text: &str) -> Vec<MarkdownBlock> {
        read_markdown(text).unwrap().blocks
    }

    /// The document as one line per block: depth, marker, content.
    fn outline(text: &str) -> Vec<String> {
        blocks(text)
            .iter()
            .map(|b| {
                let place = format!(
                    "{}{}",
                    ">".repeat(b.quote as usize),
                    "-".repeat(b.indent as usize)
                );
                let marker = b.marker.as_deref().unwrap_or("");
                let task = match b.task {
                    Some(true) => "[x]",
                    Some(false) => "[ ]",
                    None => "",
                };
                let content = match &b.content {
                    MarkdownContent::Heading(n, t) => format!("h{n} {}", flat(t)),
                    MarkdownContent::Paragraph(t) => format!("p {}", flat(t)),
                    MarkdownContent::Code(l, t) => {
                        format!("code({}) {t}", l.as_deref().unwrap_or(""))
                    }
                    MarkdownContent::Table(t) => {
                        format!("table {}x{}", t.rows.len(), t.columns.len())
                    }
                    MarkdownContent::Html(t) => format!("html {t}"),
                    MarkdownContent::Rule => "rule".into(),
                };
                format!("{place}{marker}{task} {content}")
                    .trim_start()
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn blocks_come_in_order_with_their_place() {
        let source = "---\ntitle: x\n---\n\n# One\n\nTwo\n---\n\nfirst\nsecond\n\n- a\n  more\n\n  ```py\n  x = 1\n\n    y\n  ```\n  - b\n- [x] done\n- [ ] open\n\n3. three\n7. four\n\n> quoted\n> text\n>\n> - in it\n\n***\n\n    indented\n      code\n\n    end\n";
        assert_eq!(
            outline(source),
            [
                "code(yaml) title: x",
                "h1 One",
                "h2 Two",
                "p first second",
                "-• p a more",
                "- code(py) x = 1\n\n  y",
                "--• p b",
                "-•[x] p done",
                "-•[ ] p open",
                "-3. p three",
                "-4. p four",
                "> p quoted text",
                ">-• p in it",
                "rule",
                "code() indented\n  code\n\nend",
            ]
        );
        assert_eq!(blocks(source)[1].line, 5);
        assert_eq!(outline(&source.replace('\n', "\r\n")), outline(source));
    }

    #[test]
    fn a_table_has_a_cell_for_every_column() {
        let source = "| a | b | c |\n|:--|:-:|--:|\n| **1** | `x\\|y` |\n| 1 | 2 | 3 | 4 |\n";
        let MarkdownContent::Table(t) = &blocks(source)[0].content else {
            panic!("no table")
        };
        assert_eq!(
            t.columns,
            [
                MarkdownAlign::Left,
                MarkdownAlign::Center,
                MarkdownAlign::Right
            ]
        );
        let row = |r: &Vec<MarkdownText>| r.iter().map(flat).collect::<Vec<_>>();
        assert_eq!(row(&t.header), ["a", "b", "c"]);
        assert_eq!(row(&t.rows[0]), ["1 [bold:1]", "x|y [code:x|y]", ""]);
        assert_eq!(row(&t.rows[1]), ["1", "2", "3"]);
    }

    #[test]
    fn raw_html_stays_source() {
        assert_eq!(
            outline(
                "<script>\nalert(1)\n</script>\n\n<!-- note -->\n\n<img src=\"https://t.example/p.gif\">\n"
            ),
            [
                "html <script>\nalert(1)\n</script>",
                "html <img src=\"https://t.example/p.gif\">"
            ]
        );
    }

    #[test]
    fn limits_hold() {
        assert_eq!(
            read_markdown(&"x".repeat(MARKDOWN_MAX_BYTES + 1)),
            Err(MarkdownError::TooLarge)
        );
        let doc = read_markdown(&"a\n\n".repeat(MARKDOWN_MAX_BLOCKS + 5)).unwrap();
        assert!(doc.cut && doc.blocks.len() == MARKDOWN_MAX_BLOCKS);
        let doc = read_markdown(&format!(
            "|a|\n|-|\n{}",
            "|b|\n".repeat(MARKDOWN_MAX_BLOCKS + 5)
        ))
        .unwrap();
        assert!(doc.cut && doc.blocks.len() == 1);
        // Nested deeper than is shown: the rest is there as its source.
        let deep = blocks(&format!("{} end\n", ">".repeat(200)));
        assert!(matches!(&deep[0].content, MarkdownContent::Code(None, t) if t.contains("end")));
        let deep = blocks(&format!("{}x{}\n", "*a ".repeat(3000), " b*".repeat(3000)));
        assert!(!deep.is_empty());
    }

    #[test]
    fn hostile_texts_end() {
        for part in [
            "[", "![", "*a_ ", "`", "<", "&", "> - ", "|", "[a](", "~~*", "$`", "\\",
        ] {
            // An answer or `TooSlow`, never a hang or a panic.
            for text in [
                part.repeat(10_000 / part.len()),
                format!("{part}\n").repeat(1000),
            ] {
                let _ = read_markdown(&text);
            }
        }
    }

    /// Every document of the repository is read, and nothing of its words is lost to an error.
    #[test]
    fn the_repository_s_documents_are_read() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut stack = vec![root.join("docs"), root.join("README.md")];
        let mut read_files = 0;
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            } else if path.extension().is_some_and(|e| e == "md") {
                let whole = std::fs::read_to_string(&path).unwrap();
                let mut text = &whole[..];
                if text.len() > MARKDOWN_MAX_BYTES {
                    // Refused as a whole; its lines up to the limit are read like the others.
                    println!("over the size limit, read in part: {path:?}");
                    assert_eq!(read_markdown(text), Err(MarkdownError::TooLarge));
                    let end = text.as_bytes()[..MARKDOWN_MAX_BYTES]
                        .iter()
                        .rposition(|b| *b == b'\n');
                    text = &text[..end.unwrap()];
                }
                let doc = read_markdown(text).unwrap_or_else(|e| panic!("{path:?}: {e}"));
                assert!(!doc.blocks.is_empty(), "{path:?}");
                read_files += 1;
            }
        }
        assert!(read_files > 100);
    }
}
