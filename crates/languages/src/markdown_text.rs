//! The running text of a Markdown file (`SPEC-0326` v13 behaviours 76 to 78): a paragraph, heading
//! or table cell without its markers, with the styles of its parts, read with the grammar
//! `tree-sitter-md` has for them. Nothing is run or loaded.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::ops::{ControlFlow, Range};
use std::time::{Duration, Instant};

use ferris_idea_core::thread_cpu;
use tree_sitter::{Language, Node, ParseOptions, Parser, Tree};

/// A larger text gets no preview.
pub const MARKDOWN_MAX_BYTES: usize = 1 << 20;
/// Lists and quotes nested deeper, and styles nested deeper, are shown as their source text.
pub(crate) const MAX_DEPTH: u32 = 32;
/// A longer paragraph is shown with its markers.
const INLINE_MAX: usize = 40_000;
/// The parser's C code calls itself once for each open bracket and the like when it drops a
/// reading, so the threads of an app (512 KiB on iOS) or a test are too small for a hostile text.
const STACK: usize = 64 << 20;
/// A longer web address in the text is no link; it also bounds how far one is looked for.
const ADDRESS_MAX: usize = 2000;
/// A text built to be slow to read ends here: processor time of the reading thread, so that a busy
/// computer does not refuse a text that is fine.
const TIME_LIMIT: Duration = Duration::from_secs(5);
/// Nobody waits longer than this for a text, however little processor time its thread gets.
const WAIT_LIMIT: Duration = Duration::from_secs(60);

/// Why a text has no preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MarkdownError {
    /// Over [`MARKDOWN_MAX_BYTES`].
    #[error("the text is larger than {MARKDOWN_MAX_BYTES} bytes")]
    TooLarge,
    /// Not read within the time limit.
    #[error("the text takes too long to read as Markdown")]
    TooSlow,
}

/// Text without its markers, and the styles of its parts, outer before inner.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownText {
    /// The text.
    pub text: String,
    /// Styled byte ranges of `text`.
    pub spans: Vec<(Range<usize>, MarkdownStyle)>,
}

/// The style of a part of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownStyle {
    /// Strong emphasis.
    Bold,
    /// Emphasis.
    Italic,
    /// Struck through.
    Strike,
    /// Inline code.
    Code,
    /// A link to the address as the file has it.
    Link(String),
    /// The description of an image at the address as the file has it.
    Image(String),
}

/// Runs `work` on a thread whose stack is large enough for the parsers' own calls; `None` when the
/// system gives no thread.
pub fn on_deep_stack<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .name("markdown".into())
            .stack_size(STACK)
            .spawn_scoped(scope, work)
            .ok()?;
        match thread.join() {
            Ok(out) => Some(out),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

/// How long the thread that made it may read. It stays on that thread, whose time it counts.
#[derive(Clone, Copy)]
pub(crate) struct Limit {
    start: Instant,
    /// The thread's processor time at the start; without it, waiting counts too.
    used: Option<Duration>,
    time: Duration,
    wait: Duration,
    this_thread: PhantomData<*const ()>,
}

impl Limit {
    fn new(time: Duration, wait: Duration) -> Self {
        Self {
            start: Instant::now(),
            used: thread_cpu::used(),
            time,
            wait,
            this_thread: PhantomData,
        }
    }

    fn over(&self) -> bool {
        let waited = self.start.elapsed();
        // A thread uses no more processor time than passes, so its clock is mostly not asked.
        if waited <= self.time.min(self.wait) {
            return false;
        }
        let used = self.used.zip(thread_cpu::used());
        waited > self.wait || used.map_or(waited, |(from, to)| to.saturating_sub(from)) > self.time
    }
}

pub(crate) fn parser(language: Language) -> Parser {
    let mut parser = Parser::new();
    parser
        .set_language(&language)
        .expect("the Markdown grammar fits the parser");
    parser
}

pub(crate) fn parse(parser: &mut Parser, text: &str, limit: Limit) -> Result<Tree, MarkdownError> {
    let mut progress = |_: &tree_sitter::ParseState| {
        if limit.over() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let options = ParseOptions::new().progress_callback(&mut progress);
    let bytes = text.as_bytes();
    parser
        .parse_with_options(
            &mut |at, _| &bytes[at.min(bytes.len())..],
            None,
            Some(options),
        )
        .ok_or(MarkdownError::TooSlow)
}

/// Reads the texts of one document, together within one time limit.
pub struct TextReader {
    parser: Parser,
    pub(crate) limit: Limit,
    /// Link reference definitions by their label.
    pub links: HashMap<String, String>,
}

impl Default for TextReader {
    fn default() -> Self {
        Self::new()
    }
}

impl TextReader {
    /// A reader whose time starts now.
    pub fn new() -> Self {
        Self {
            parser: parser(tree_sitter_md::INLINE_LANGUAGE.into()),
            limit: Limit::new(TIME_LIMIT, WAIT_LIMIT),
            links: HashMap::new(),
        }
    }

    /// The text of `source`, one paragraph, without its markers. Call it on [`on_deep_stack`].
    pub fn read(&mut self, source: &str) -> Result<MarkdownText, MarkdownError> {
        // Spaces before a line of a paragraph and at its end are not part of it.
        let lines: Vec<&str> = source.trim().lines().map(str::trim_start).collect();
        let source = lines.join("\n");
        let mut out = MarkdownText::default();
        if source.len() <= INLINE_MAX
            && source.contains(['*', '_', '`', '[', '<', '&', '\\', '~', '\n'])
        {
            let tree = parse(&mut self.parser, &source, self.limit)?;
            let mut writer = Writer {
                source: &source,
                links: &self.links,
                out,
                striking: false,
            };
            writer.node(tree.root_node(), 0, false);
            out = writer.out;
        } else {
            plain(&mut out, &source, false);
        }
        Ok(out)
    }
}

pub(crate) fn children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

pub(crate) fn child<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    children(node).into_iter().find(|c| c.kind() == kind)
}

/// Labels are compared without case and with single spaces.
pub(crate) fn label(text: &str) -> String {
    let inner = text.trim().trim_start_matches('[').trim_end_matches(']');
    inner
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Writes a text without its markers.
struct Writer<'a> {
    source: &'a str,
    links: &'a HashMap<String, String>,
    out: MarkdownText,
    striking: bool,
}

impl Writer<'_> {
    fn slice(&self, node: Node) -> &str {
        &self.source[node.byte_range()]
    }

    /// Writes `node`'s own text and its children; `linked` inside a link, where none begins.
    fn node(&mut self, node: Node, depth: u32, linked: bool) {
        let source = self.source;
        let mut at = node.start_byte();
        for c in children(node) {
            // A node that holds no text of the document may start before the last one's end.
            plain(&mut self.out, &source[at..c.start_byte().max(at)], linked);
            at = c.end_byte().max(at);
            self.child(c, depth + 1, linked);
        }
        plain(&mut self.out, &source[at..node.end_byte().max(at)], linked);
    }

    fn child(&mut self, node: Node, depth: u32, linked: bool) {
        if depth > MAX_DEPTH {
            let text = self.slice(node).to_owned();
            self.out.text.push_str(&text);
            return;
        }
        match node.kind() {
            "emphasis" => self.styled(node, MarkdownStyle::Italic, depth, linked),
            "strong_emphasis" => self.styled(node, MarkdownStyle::Bold, depth, linked),
            // The grammar reads `~~a~~` as one within another.
            "strikethrough" if self.striking => self.node(node, depth, linked),
            "strikethrough" => self.styled(node, MarkdownStyle::Strike, depth, linked),
            "emphasis_delimiter" => {}
            "code_span" => {
                let source = self.slice(node).replace('\n', " ");
                let ticks = source.len() - source.trim_start_matches('`').len();
                let mut code = &source[ticks..source.len() - ticks];
                if code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty() {
                    code = &code[1..code.len() - 1];
                }
                self.span(MarkdownStyle::Code, |w| w.out.text.push_str(code));
            }
            "backslash_escape" => {
                let text = self.slice(node)[1..].to_owned();
                self.out.text.push_str(&text);
            }
            "hard_line_break" => self.out.text.push('\n'),
            "entity_reference" | "numeric_character_reference" => {
                let text = decoded(self.slice(node));
                self.out.text.push_str(&text);
            }
            "html_tag" => {
                let tag = self.slice(node).to_owned();
                let name = tag.trim_matches(['<', '>', '/', ' ']).to_ascii_lowercase();
                if name == "br" {
                    self.out.text.push('\n');
                } else if !tag.starts_with("<!--") {
                    self.out.text.push_str(&tag);
                }
            }
            "uri_autolink" | "email_autolink" => {
                let text = self.slice(node).trim_matches(['<', '>']).to_owned();
                let mail = node.kind() == "email_autolink";
                let to = if mail {
                    format!("mailto:{text}")
                } else {
                    text.clone()
                };
                self.link(MarkdownStyle::Link(to), linked, |w| {
                    w.out.text.push_str(&text)
                });
            }
            "inline_link"
            | "full_reference_link"
            | "collapsed_reference_link"
            | "shortcut_link" => self.linked(node, "link_text", MarkdownStyle::Link, depth, linked),
            "image" => {
                self.linked(
                    node,
                    "image_description",
                    MarkdownStyle::Image,
                    depth,
                    linked,
                );
            }
            // The text of a link nobody defined.
            "link_text" | "image_description" => self.node(node, depth, linked),
            // Formulas and what the grammar may add: the source.
            _ => {
                let text = self.slice(node).to_owned();
                plain(&mut self.out, &text, linked);
            }
        }
    }

    fn span(&mut self, style: MarkdownStyle, write: impl FnOnce(&mut Self)) {
        let (start, slot) = (self.out.text.len(), self.out.spans.len());
        write(self);
        let end = self.out.text.len();
        if start < end {
            self.out.spans.insert(slot, (start..end, style));
        }
    }

    fn styled(&mut self, node: Node, style: MarkdownStyle, depth: u32, linked: bool) {
        let before = self.striking;
        self.striking |= style == MarkdownStyle::Strike;
        self.span(style, |w| w.node(node, depth, linked));
        self.striking = before;
    }

    /// A link inside a link stays text; an image inside a link keeps its own address.
    fn link(&mut self, style: MarkdownStyle, linked: bool, write: impl FnOnce(&mut Self)) {
        if linked && matches!(style, MarkdownStyle::Link(_)) {
            write(self);
        } else {
            self.span(style, write);
        }
    }

    fn linked(
        &mut self,
        node: Node,
        text: &str,
        style: fn(String) -> MarkdownStyle,
        depth: u32,
        linked: bool,
    ) {
        let shown = child(node, text);
        let to = match child(node, "link_destination") {
            Some(to) => Some(destination(self.slice(to))),
            None if self.slice(node).ends_with("()") => Some(String::new()),
            None => {
                let name = child(node, "link_label").or(shown);
                name.and_then(|n| self.links.get(&label(self.slice(n))).cloned())
            }
        };
        match (to, shown) {
            (Some(to), Some(shown)) => {
                self.link(style(to), linked, |w| w.node(shown, depth, true));
            }
            // Without a description an image is named by its address.
            (Some(to), None) => {
                let name = to.clone();
                self.link(style(to), linked, |w| w.out.text.push_str(&name));
            }
            // A label nobody defined is text, brackets and all.
            (None, _) => self.node(node, depth, linked),
        }
    }
}

/// Appends running text: a line's end is a space, and a web address in it is a link.
fn plain(out: &mut MarkdownText, text: &str, linked: bool) {
    let start = out.text.len();
    out.text.push_str(&text.replace('\n', " "));
    if linked {
        return;
    }
    let mut at = start;
    while let Some(found) = out.text[at..].find("http") {
        let from = at + found;
        at = from + 4;
        let rest = &out.text[from..];
        let bounded = !out.text[..from].ends_with(|c: char| c.is_alphanumeric());
        let Some(host) = rest
            .strip_prefix("https://")
            .or_else(|| rest.strip_prefix("http://"))
        else {
            continue;
        };
        let scheme = rest.len() - host.len();
        let stop = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`');
        let end = host
            .char_indices()
            .take(ADDRESS_MAX)
            .find(|(_, c)| stop(*c))
            .map(|(i, _)| i)
            .or((host.len() <= ADDRESS_MAX).then_some(host.len()));
        let Some(end) = end else {
            // Not looked through again for each `http` in it.
            let seen: usize = host.chars().take(ADDRESS_MAX).map(char::len_utf8).sum();
            at = from + scheme + seen;
            continue;
        };
        let mut address = &rest[..scheme + end];
        loop {
            let shorter =
                address.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '_', '~']);
            let shorter = match shorter.strip_suffix(')') {
                Some(s) if shorter.matches('(').count() < shorter.matches(')').count() => s,
                _ => shorter,
            };
            if shorter.len() == address.len() {
                break;
            }
            address = shorter;
        }
        if bounded && address.len() > scheme {
            let address = address.to_owned();
            at = from + address.len();
            out.spans.push((from..at, MarkdownStyle::Link(address)));
        }
    }
}

/// The address of a link as the file means it: without `<>`, escapes and references resolved.
pub(crate) fn destination(source: &str) -> String {
    let inner = source
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(source);
    let mut out = String::with_capacity(inner.len());
    let mut rest = inner;
    while let Some(c) = rest.chars().next() {
        let mut used = c.len_utf8();
        if c == '\\' && rest[1..].starts_with(|n: char| n.is_ascii_punctuation()) {
            out.push_str(&rest[1..2]);
            used = 2;
        } else if c == '&'
            && let Some(end) = rest.bytes().take(12).position(|b| b == b';')
        {
            out.push_str(&decoded(&rest[..=end]));
            used = end + 1;
        } else {
            out.push(c);
        }
        rest = &rest[used..];
    }
    out
}

/// The character of `&amp;` or `&#38;`; a name not known here stays as it is written.
fn decoded(reference: &str) -> String {
    let body = reference.trim_start_matches('&').trim_end_matches(';');
    let number = body
        .strip_prefix('#')
        .map(|n| match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => n.parse(),
        });
    let c = match (number, body) {
        (Some(n), _) => n
            .ok()
            .and_then(char::from_u32)
            .filter(|c| !c.is_control())
            .unwrap_or('\u{fffd}'),
        (None, "amp") => '&',
        (None, "lt") => '<',
        (None, "gt") => '>',
        (None, "quot") => '"',
        (None, "apos") => '\'',
        (None, "nbsp") => '\u{a0}',
        (None, "copy") => '©',
        (None, "reg") => '®',
        (None, "trade") => '™',
        (None, "hellip") => '…',
        (None, "ndash") => '–',
        (None, "mdash") => '—',
        (None, "larr") => '←',
        (None, "rarr") => '→',
        (None, "times") => '×',
        (None, "middot") => '·',
        (None, "bull") => '•',
        (None, "euro") => '€',
        _ => return reference.to_owned(),
    };
    c.to_string()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A text with its styles as `[style:part]` after it.
    pub(crate) fn flat(t: &MarkdownText) -> String {
        let spans = t.spans.iter().map(|(r, s)| {
            let name = match s {
                MarkdownStyle::Link(to) => format!("link({to})"),
                MarkdownStyle::Image(to) => format!("image({to})"),
                other => format!("{other:?}").to_lowercase(),
            };
            format!(" [{name}:{}]", &t.text[r.clone()])
        });
        std::iter::once(t.text.clone()).chain(spans).collect()
    }

    fn text(source: &str) -> String {
        let mut reader = TextReader::new();
        reader.links.insert("ref".into(), "../c d.md".into());
        flat(&reader.read(source).unwrap())
    }

    #[test]
    fn a_text_loses_its_markers_and_keeps_its_styles() {
        for (source, want) in [
            ("a **b *c* d** e", "a b c d e [bold:b c d] [italic:c]"),
            (
                "__b__ _i_ ~~s~~ snake_case_name",
                "b i s snake_case_name [bold:b] [italic:i] [strike:s]",
            ),
            ("`` a`b `` and `c\nd`", "a`b and c d [code:a`b] [code:c d]"),
            (
                "\\*no\\* 2 * 3 &lt;b&gt; &#169; &nope;",
                "*no* 2 * 3 <b> © &nope;",
            ),
            ("one  \ntwo\\\nthree<br>four", "one\ntwo\nthree\nfour"),
            (
                "[t **b**](a/b.md \"title\")",
                "t b [link(a/b.md):t b] [bold:b]",
            ),
            (
                "[x][Ref], [ref][] and [ref]",
                "x, ref and ref [link(../c d.md):x] [link(../c d.md):ref] [link(../c d.md):ref]",
            ),
            ("a [note] and arr[0][1]", "a [note] and arr[0][1]"),
            (
                "![alt](i.png) ![](j.png)",
                "alt j.png [image(i.png):alt] [image(j.png):j.png]",
            ),
            (
                "[![badge](b.svg)](https://x.y)",
                "badge [link(https://x.y):badge] [image(b.svg):badge]",
            ),
            (
                "see (https://a.b/c_d_e), <me@x.y>.",
                "see (https://a.b/c_d_e), me@x.y. [link(https://a.b/c_d_e):https://a.b/c_d_e] [link(mailto:me@x.y):me@x.y]",
            ),
            (
                "a <b onclick=\"x()\">b</b> <!-- c -->d",
                "a <b onclick=\"x()\">b</b> d",
            ),
            ("costs $5 and $6 `x`", "costs $5 and $6 x [code:x]"),
        ] {
            assert_eq!(text(source), want, "{source}");
        }
    }

    #[test]
    fn an_address_is_looked_for_within_a_limit() {
        for text in [
            format!("https://a.b/{}", ")".repeat(300_000)),
            "http://".repeat(40_000),
        ] {
            let start = Instant::now();
            let mut out = MarkdownText::default();
            plain(&mut out, &text, false);
            // Only an address that ends within the limit is one.
            assert!(out.spans.len() <= 1 && start.elapsed() < TIME_LIMIT);
        }
    }

    /// Slow to read, on a stack of its own.
    fn slow_text() -> String {
        "*a_ ".repeat(INLINE_MAX / 4)
    }

    /// A thread that gets no processor time does not use up the limit; one that reads does.
    #[cfg(unix)]
    #[test]
    fn waiting_is_not_reading() {
        on_deep_stack(|| {
            let time = Duration::from_millis(100);
            let mut reader = TextReader::new();
            reader.limit = Limit::new(time, Duration::from_secs(3600));
            std::thread::sleep(3 * time);
            assert!(!reader.limit.over());

            let slow = slow_text();
            let mut readings = 0;
            while reader.read(&slow).is_ok() {
                readings += 1;
                assert!(readings < 100_000, "reading does not use up the limit");
            }
            assert!(reader.limit.over());
        })
        .unwrap();
    }

    /// A thread that hardly runs still gives up in the end.
    #[test]
    fn waiting_ends_too() {
        on_deep_stack(|| {
            let mut reader = TextReader::new();
            reader.limit = Limit::new(Duration::from_secs(3600), Duration::from_millis(10));
            std::thread::sleep(Duration::from_millis(20));
            assert_eq!(reader.read(&slow_text()), Err(MarkdownError::TooSlow));
        })
        .unwrap();
    }

    /// This overflowed the stack of a test's thread.
    #[test]
    fn a_deep_reading_has_a_stack_of_its_own() {
        let source = "[a](".repeat(INLINE_MAX / 4);
        let text = on_deep_stack(|| TextReader::new().read(&source)).unwrap();
        assert_eq!(text.unwrap().text.len(), INLINE_MAX);
    }
}
