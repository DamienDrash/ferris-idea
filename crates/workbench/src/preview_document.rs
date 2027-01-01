//! A Markdown file as the preview draws it (`SPEC-0394` behaviours 10 to 12): the blocks of
//! [`ferris_idea_preview::markdown`], its links in reading order and the colours of its code.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use ferris_idea_i18n::t;
use ferris_idea_languages::LanguageId;
use ferris_idea_languages::syntax::SyntaxDocument;
use ferris_idea_preview::markdown::{
    self, MarkdownAlign, MarkdownError, MarkdownRefusal, MarkdownTarget, MarkdownView, ViewBlock,
    ViewContent, ViewStyle, ViewText,
};
use gpui::{
    AnyElement, ClickEvent, Context, FontStyle, FontWeight, HighlightStyle, SharedString,
    StrikethroughStyle, div, prelude::*, px,
};

use super::pictures::not_loaded;
use super::{Mark, PreviewPane, Shown, Stop, width_of};
use crate::code_preview::{ExcerptLine, styled_line};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// A link of the document.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Link {
    /// The block it stands in.
    pub block: usize,
    /// Its words.
    pub words: String,
    /// Where it leads.
    pub target: MarkdownTarget,
}

/// A document ready to be drawn.
#[derive(Default)]
pub(super) struct Document {
    pub view: MarkdownView,
    /// The links in reading order.
    pub links: Vec<Link>,
    /// The lines of each block of code with their colours.
    code: HashMap<usize, Vec<ExcerptLine>>,
}

/// The texts of a block in reading order.
fn texts(block: &ViewBlock) -> Vec<&ViewText> {
    match &block.content {
        ViewContent::Heading(_, text) | ViewContent::Paragraph(text) => vec![text],
        ViewContent::Table { header, rows, .. } => {
            header.iter().chain(rows.iter().flatten()).collect()
        }
        _ => Vec::new(),
    }
}

/// The links of a text in reading order: also a picture that is not drawn and leads somewhere, unless it
/// stands in a link.
fn links_of(text: &ViewText) -> Vec<(&Range<usize>, &MarkdownTarget)> {
    let around = |inner: &Range<usize>| {
        text.spans.iter().any(|(r, style)| {
            matches!(style, ViewStyle::Link(_)) && r.start <= inner.start && inner.end <= r.end
        })
    };
    let spans = text.spans.iter().filter_map(|(range, style)| match style {
        ViewStyle::Link(target) => Some((range, target)),
        ViewStyle::Picture(target) => {
            let leads = !matches!(target, MarkdownTarget::Refused { .. });
            (leads && !around(range)).then_some((range, target))
        }
        _ => None,
    });
    let mut links: Vec<_> = spans.collect();
    links.sort_by_key(|(range, _)| range.start);
    links
}

/// Why a picture inside a text is not drawn.
fn left_out(target: &MarkdownTarget) -> String {
    match target {
        MarkdownTarget::Outside { .. } => t!("preview-picture-web"),
        MarkdownTarget::Refused { reason, .. } => refusal(*reason),
        _ => t!("preview-picture-not-here"),
    }
}

/// The lines of `text` with the colours of `language`.
fn coloured(text: &str, language: Option<(LanguageId, bool)>) -> Vec<ExcerptLine> {
    let spans = language
        .and_then(|(language, tsx)| SyntaxDocument::new(language, tsx, text).ok())
        .map(|doc| doc.highlight())
        .unwrap_or_default();
    let mut lines: Vec<ExcerptLine> = Vec::new();
    let mut starts = Vec::new();
    let mut at = 0;
    for (n, line) in text.trim_end_matches('\n').split('\n').enumerate() {
        starts.push(at);
        at += line.chars().count() + 1;
        lines.push(ExcerptLine {
            number: n + 1,
            text: line.trim_end_matches('\r').to_owned(),
            current: false,
            spans: Vec::new(),
            mark: None,
        });
    }
    for span in spans {
        let first = starts.partition_point(|s| *s <= span.start).max(1) - 1;
        for (line, start) in lines.iter_mut().zip(&starts).skip(first) {
            if *start >= span.end {
                break;
            }
            let long = line.text.chars().count();
            let from = span.start.saturating_sub(*start).min(long);
            let to = (span.end - start).min(long);
            if from < to {
                line.spans.push((from..to, span.kind.clone()));
            }
        }
    }
    lines
}

impl Document {
    /// Reads `text`, the file at `path` of the project at `root`; not on the window's thread.
    pub fn read(root: &Path, path: &str, text: &str) -> Result<Self, MarkdownError> {
        let view = markdown::read(root, path, text)?;
        let mut links = Vec::new();
        let mut code = HashMap::new();
        for (block, b) in view.blocks.iter().enumerate() {
            if let ViewContent::Picture {
                path,
                description,
                link: Some(target),
            } = &b.content
            {
                let named = Some(description).filter(|d| !d.is_empty());
                links.push(Link {
                    block,
                    words: named.unwrap_or(path).clone(),
                    target: target.clone(),
                });
            }
            for text in texts(b) {
                links.extend(links_of(text).into_iter().map(|(range, target)| Link {
                    block,
                    words: text.text[range.clone()].to_owned(),
                    target: target.clone(),
                }));
            }
            if let ViewContent::Code { language, text, .. } = &b.content {
                code.insert(block, coloured(text, *language));
            }
        }
        Ok(Self { view, links, code })
    }

    /// The blocks that `new` replaces, and by how many: those that look different.
    pub fn changed(&self, new: &Self) -> (Range<usize>, usize) {
        let same = |(a, b): &(&ViewBlock, &ViewBlock)| {
            a.content == b.content
                && (a.indent, a.quote, a.cut) == (b.indent, b.quote, b.cut)
                && (&a.marker, a.task) == (&b.marker, b.task)
        };
        let (old, new) = (&self.view.blocks, &new.view.blocks);
        let before = old.iter().zip(new).take_while(same).count();
        // The first part of a paragraph draws all of it.
        let first = first_part(old, before).min(first_part(new, before));
        let ends = old[before..].iter().rev().zip(new[before..].iter().rev());
        let after = ends.take_while(same).count();
        (first..old.len() - after, new.len() - after - first)
    }

    /// The part that shows line `line`, from 1.
    pub fn mark(&self, line: u32) -> Option<Mark> {
        let (block, far) = self.view.at_line(line)?;
        let block = first_part(&self.view.blocks, block);
        let b = &self.view.blocks[block];
        let ViewContent::Table { rows, .. } = &b.content else {
            let row = None;
            return Some(Mark { block, row, far });
        };
        // The header, the line of dashes, then a line for each row.
        let row = (line.saturating_sub(b.line + 1) as usize).min(rows.len());
        let far = row as f32 / (rows.len() + 1) as f32;
        let row = Some(row);
        Some(Mark { block, row, far })
    }
}

/// The space between two words.
const SPACE: f32 = 4.;

/// Whether block `n` goes on with the paragraph of the one before: the reader makes a part of its own of
/// each picture in a paragraph and of the text around it, and only those share a line.
fn goes_on(blocks: &[ViewBlock], n: usize) -> bool {
    let part = |b: &&ViewBlock| {
        matches!(
            b.content,
            ViewContent::Paragraph(_) | ViewContent::Picture { .. }
        )
    };
    let before = n.checked_sub(1).and_then(|n| blocks.get(n)).filter(part);
    let this = blocks.get(n).filter(part);
    before.zip(this).is_some_and(|(a, b)| a.line == b.line)
}

/// The first part of the paragraph of block `n`, which stands for all of them.
fn first_part(blocks: &[ViewBlock], mut n: usize) -> usize {
    while goes_on(blocks, n) {
        n -= 1;
    }
    n
}

/// The styles that hold at one place of a text.
#[derive(Clone, Copy, Default, PartialEq)]
struct Look {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    picture: bool,
    /// The link, counted within its text.
    link: Option<usize>,
}

/// `text` in pieces of one look each.
fn pieces(text: &ViewText) -> Vec<(Range<usize>, Look)> {
    let ends = text.spans.iter().flat_map(|(r, _)| [r.start, r.end]);
    let mut cuts: Vec<usize> = ends.chain([0, text.text.len()]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let links = links_of(text);
    let look = |from: usize, to: usize| {
        let inside = |(r, _): &(&Range<usize>, _)| r.start <= from && to <= r.end;
        let mut look = Look {
            link: links.iter().position(inside),
            ..Look::default()
        };
        for (range, style) in &text.spans {
            let here = range.start <= from && to <= range.end;
            match style {
                ViewStyle::Bold => look.bold |= here,
                ViewStyle::Italic => look.italic |= here,
                ViewStyle::Strike => look.strike |= here,
                ViewStyle::Code => look.code |= here,
                ViewStyle::Picture(_) => look.picture |= here,
                ViewStyle::Link(_) => {}
            }
        }
        look
    };
    let pairs = cuts.windows(2);
    pairs.map(|w| (w[0]..w[1], look(w[0], w[1]))).collect()
}

/// A table while its rows are drawn.
struct Table<'a> {
    block: usize,
    line: u32,
    columns: &'a [MarkdownAlign],
    widths: Vec<f32>,
    /// The row with the mark.
    marked: Option<usize>,
}

impl PreviewPane {
    /// Block `n` of the document, with its mark.
    pub(super) fn block(&mut self, doc: &Document, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(b) = doc.view.blocks.get(n) else {
            return div().into_any_element();
        };
        // The first part of the paragraph has drawn it.
        if goes_on(&doc.view.blocks, n) {
            return div().into_any_element();
        }
        let several = goes_on(&doc.view.blocks, n + 1);
        let p = Palette::current();
        // A table marks its row, everything else the whole block.
        let marked = self.mark.is_some_and(|m| m.block == n && m.row.is_none());
        let line = b.line;
        let content = if several {
            self.line_of_parts(doc, n, cx)
        } else {
            self.block_content(doc, n, cx)
        };
        let indent = b.indent.saturating_sub(1) as f32 * 22.;
        let lead = match (b.task, &b.marker) {
            (Some(done), _) => Some(task(done)),
            (None, Some(marker)) => Some(div().child(marker.clone())),
            _ => None,
        };
        let top = match &b.content {
            _ if n == 0 => 16.,
            ViewContent::Heading(1 | 2, _) => 18.,
            ViewContent::Heading(..) => 12.,
            _ => 4.,
        };
        div()
            .id(("preview-block", n))
            .w_full()
            .relative()
            .px(px(24.))
            .pt(px(top))
            .pb(px(4.))
            .when(marked, |d| d.bg(c(p.tree_selection_inactive)).child(bar()))
            // The parts of a line speak for themselves.
            .when(!several, |d| d.semantics(self.said_at(b, n)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.go_to_line(line, cx)))
            .child(
                div()
                    .pl(px(indent))
                    .flex()
                    .gap(px(8.))
                    .when(b.quote > 0, |d| {
                        let bar = |_| div().flex_none().w(px(3.)).bg(c(p.separator));
                        d.children((0..b.quote).map(bar)).text_color(c(p.ui_muted))
                    })
                    .when(b.indent > 0, |d| {
                        d.child(div().flex_none().min_w(px(16.)).children(lead))
                    })
                    .child(div().flex_1().min_w_0().child(content)),
            )
            .when(b.cut, |d| {
                let cut = div().text_color(c(p.ui_muted));
                d.child(cut.child(t!("preview-block-cut")))
            })
            .into_any_element()
    }

    /// What a screen reader and a test see of block `n`.
    fn said_at(&self, b: &ViewBlock, n: usize) -> Semantics {
        let first = self.mark.filter(|m| m.row.is_none()).map(|m| m.block);
        self.said(b)
            .test_id(self.id(format!("preview-block-{n}")))
            .selected(first == Some(n))
            .action(AxAction::Click)
            .effects(&[Effect::None])
    }

    /// A paragraph with pictures from its first part `n` on: its words and pictures in lines, each in the
    /// middle of its line's height (`SPEC-0394` behaviour 12).
    fn line_of_parts(&mut self, doc: &Document, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let blocks = &doc.view.blocks;
        let mut lines: Vec<Vec<AnyElement>> = vec![Vec::new()];
        let mut at = n;
        while let Some(b) = blocks.get(at) {
            let said = self.said_at(b, at);
            match &b.content {
                ViewContent::Paragraph(text) => {
                    let first = doc.links.partition_point(|l| l.block < at);
                    let rows = self.word_rows(text, &pieces(text), first, cx);
                    let mut said = Some(said);
                    for (i, row) in rows.into_iter().enumerate() {
                        if i > 0 {
                            lines.push(Vec::new());
                        }
                        let line = lines.last_mut().expect("there is a line");
                        for word in row {
                            // The whole text is said once, at its first word.
                            let word = match said.take() {
                                Some(said) => word.relative().semantics(said).into_any_element(),
                                None => word.into_any_element(),
                            };
                            line.push(word);
                        }
                    }
                }
                _ => {
                    let drawn = self.block_content(doc, at, cx);
                    let part = div().flex_none().max_w_full().pr(px(SPACE)).relative();
                    let part = part.semantics(said).child(drawn).into_any_element();
                    lines.last_mut().expect("there is a line").push(part);
                }
            }
            at += 1;
            if !goes_on(blocks, at) {
                break;
            }
        }
        let line = |parts| div().flex().flex_wrap().items_center().children(parts);
        div()
            .flex()
            .flex_col()
            .text_size(px(14.))
            .line_height(px(21.))
            .children(lines.into_iter().map(line))
            .into_any_element()
    }

    fn block_content(&mut self, doc: &Document, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        // The number of the first link of this block in the document.
        let mut link = doc.links.partition_point(|l| l.block < n);
        match &doc.view.blocks[n].content {
            ViewContent::Heading(level, text) => {
                let size = [26., 21., 18., 16., 15., 14.][usize::from(*level).clamp(1, 6) - 1];
                div()
                    .text_size(px(size))
                    .line_height(px(size * 1.35))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(*level == 1, |d| {
                        d.pb(px(6.)).border_b_1().border_color(c(p.separator))
                    })
                    .child(self.text(text, &mut link, cx))
                    .into_any_element()
            }
            ViewContent::Paragraph(text) => div()
                .text_size(px(14.))
                .line_height(px(21.))
                .child(self.text(text, &mut link, cx))
                .into_any_element(),
            ViewContent::Picture {
                path, description, ..
            } => {
                let b = &doc.view.blocks[n];
                let steps = b.indent.saturating_sub(1) as f32 * 22. + b.quote as f32 * 11.;
                let marker = if b.indent > 0 { 24. } else { 0. };
                let drawn = self.picture_block(path, description, 56. + steps + marker);
                let Some(link) = doc.links.get(link).filter(|l| l.block == n) else {
                    return drawn;
                };
                self.picture_link(n, link, drawn, cx)
            }
            ViewContent::Code { .. } => {
                let lines = doc.code.get(&n).map_or(&[][..], Vec::as_slice);
                code(n, lines.iter().map(|l| styled_line(l).into_any_element()))
            }
            ViewContent::Html(source) => {
                let lines = source.trim_end().split('\n');
                code(n, lines.map(|l| l.to_owned().into_any_element()))
            }
            ViewContent::Rule => {
                let rule = div().my(px(8.)).h(px(1.)).bg(c(p.separator));
                rule.into_any_element()
            }
            ViewContent::Table {
                columns,
                header,
                rows,
            } => {
                let mark = self.mark.filter(|m| m.block == n);
                let table = Table {
                    block: n,
                    line: doc.view.blocks[n].line,
                    columns,
                    widths: widths(header, rows),
                    marked: mark.and_then(|m| m.row),
                };
                let all = std::iter::once(header).chain(rows).enumerate();
                let drawn: Vec<AnyElement> = all
                    .map(|(r, cells)| self.table_row(&table, r, cells, &mut link, cx))
                    .collect();
                let whole = table.widths.iter().sum::<f32>() + 1.;
                div()
                    .id(("preview-table", n))
                    .overflow_x_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w(px(whole))
                            .text_size(px(14.))
                            .border_t_1()
                            .border_l_1()
                            .border_color(c(p.separator))
                            .children(drawn),
                    )
                    .into_any_element()
            }
        }
    }

    fn table_row(
        &mut self,
        table: &Table,
        r: usize,
        cells: &[ViewText],
        link: &mut usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let marked = table.marked == Some(r);
        let line = table.line + if r == 0 { 0 } else { r as u32 + 1 };
        let words: Vec<&str> = cells.iter().map(|c| c.text.as_str()).collect();
        let id = format!("preview-row-{}-{r}", table.block);
        let mut drawn = Vec::with_capacity(cells.len());
        for (i, (cell, width)) in cells.iter().zip(&table.widths).enumerate() {
            let text = self.text(cell, link, cx);
            let cell = div()
                .flex_none()
                .w(px(*width))
                .px(px(10.))
                .py(px(5.))
                .border_r_1()
                .border_color(c(p.separator))
                .flex()
                .map(|d| match table.columns.get(i) {
                    Some(MarkdownAlign::Right) => d.justify_end(),
                    Some(MarkdownAlign::Center) => d.justify_center(),
                    _ => d,
                })
                .child(div().min_w_0().child(text));
            drawn.push(cell);
        }
        div()
            .id(SharedString::from(id.clone()))
            .relative()
            .flex()
            .border_b_1()
            .border_color(c(p.separator))
            .when(r == 0, |d| d.font_weight(FontWeight::SEMIBOLD))
            .when(marked, |d| d.bg(c(p.tree_selection_inactive)))
            .semantics(
                Semantics::new(Role::Row)
                    .name(words.join(" | "))
                    .test_id(self.id(id))
                    .selected(marked)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.go_to_line(line, cx);
            }))
            .children(drawn)
            .when(marked, |d| d.child(bar()))
            .into_any_element()
    }

    /// A text with its styles; one with links word by word, so that each link is a thing of its
    /// own. `link` is the number of its first link and becomes that of the next text's.
    fn text(&mut self, text: &ViewText, link: &mut usize, cx: &mut Context<Self>) -> AnyElement {
        let pieces = pieces(text);
        let first = *link;
        *link += links_of(text).len();
        let picture = |(_, style): &_| matches!(style, ViewStyle::Picture(_));
        // Code in a line has a surface of its own.
        let code = pieces.iter().any(|(_, look)| look.code);
        if *link > first || code || text.spans.iter().any(picture) {
            return self.words(text, &pieces, first, cx);
        }
        let looks = pieces.into_iter().filter(|(_, l)| *l != Look::default());
        let looks = looks.map(|(range, l)| {
            let look = HighlightStyle {
                font_weight: l.bold.then_some(FontWeight::BOLD),
                font_style: l.italic.then_some(FontStyle::Italic),
                strikethrough: l.strike.then(|| StrikethroughStyle {
                    thickness: px(1.),
                    color: None,
                }),
                ..HighlightStyle::default()
            };
            (range, look)
        });
        gpui::StyledText::new(text.text.clone())
            .with_highlights(looks)
            .into_any_element()
    }

    /// A picture that is a link: a click or Enter follows it.
    fn picture_link(
        &self,
        block: usize,
        link: &Link,
        drawn: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let Shown::Document(doc) = &self.shown else {
            return drawn;
        };
        let n = doc.links.partition_point(|l| l.block < block);
        let (leads, _) = leads_to(&link.target);
        let focused = self.has_keys && self.stop == Stop::Link(n);
        let tip = leads.clone();
        let ring = if focused {
            c(p.focus_outline())
        } else {
            gpui::transparent_black()
        };
        let link_node = Semantics::new(Role::Link)
            .name(link.words.clone())
            .description(leads)
            .test_id(self.id(format!("preview-link-{n}")))
            .focused(focused)
            .handles_keys(&["enter", "space", "tab", "escape"])
            .action(AxAction::Click)
            .effects(&[Effect::None]);
        div()
            .flex()
            .child(
                div()
                    .id(("preview-picture-link", n))
                    .relative()
                    .border_2()
                    .border_color(ring)
                    .cursor_pointer()
                    .tooltip(move |_, cx| {
                        crate::tips::view(ferris_idea_ui::tooltip::Tip::plain(tip.clone()), cx)
                    })
                    .semantics(link_node)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.press_link(n, window, cx);
                    }))
                    .child(drawn),
            )
            .into_any_element()
    }

    fn words(
        &mut self,
        text: &ViewText,
        pieces: &[(Range<usize>, Look)],
        first: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = self.word_rows(text, pieces, first, cx).into_iter();
        div()
            .flex()
            .flex_col()
            .children(rows.map(|row| div().flex().flex_wrap().items_center().children(row)))
            .into_any_element()
    }

    /// The words of `text`, each with the space behind it, in the lines the text itself breaks.
    fn word_rows(
        &mut self,
        text: &ViewText,
        pieces: &[(Range<usize>, Look)],
        first: usize,
        cx: &mut Context<Self>,
    ) -> Vec<Vec<gpui::Div>> {
        let mut rows: Vec<Vec<gpui::Div>> = vec![Vec::new()];
        let mut word: Vec<AnyElement> = Vec::new();
        for (range, look) in pieces {
            let mut at = range.start;
            let whole = &text.text[range.clone()];
            // Code stays one surface, with the spaces in it.
            let parts: Vec<&str> = match look.code {
                true => vec![whole],
                false => whole.split_inclusive([' ', '\n']).collect(),
            };
            for part in parts {
                let shown = part.trim_end_matches([' ', '\n']);
                let ends = shown.len() < part.len() && !look.code;
                // The line under a link does not stop between its words.
                let on = ends && look.link.is_some() && at + part.len() < range.end;
                if !shown.is_empty() {
                    // A link says its name once, at its first word.
                    let says = at == range.start;
                    let shown = match on {
                        true => format!("{shown}\u{a0}"),
                        false => shown.to_owned(),
                    };
                    word.push(self.piece(&shown, *look, first, (at, says), cx));
                }
                at += part.len();
                if ends && !word.is_empty() {
                    let done = div().flex_none().max_w_full().flex();
                    let done = done.when(!on, |d| d.pr(px(SPACE)));
                    let row = rows.last_mut().expect("there is a row");
                    row.push(done.children(word.drain(..)));
                }
                if part.ends_with('\n') {
                    rows.push(Vec::new());
                }
            }
            for (r, style) in &text.spans {
                if let (ViewStyle::Picture(target), true) = (style, r.end == range.end) {
                    let why = not_loaded(left_out(target));
                    let said = div().text_color(c(Palette::current().ui_muted));
                    let row = rows.last_mut().expect("there is a row");
                    row.push(div().pr(px(SPACE)).children(word.drain(..)));
                    row.push(said.pr(px(SPACE)).child(format!("({why})")));
                }
            }
        }
        if !word.is_empty() {
            let done = div().flex_none().max_w_full().flex();
            let row = rows.last_mut().expect("there is a row");
            row.push(done.children(word));
        }
        rows
    }

    fn piece(
        &mut self,
        shown: &str,
        look: Look,
        first: usize,
        (at, says): (usize, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let piece = div()
            .min_w_0()
            .when(look.bold, |d| d.font_weight(FontWeight::BOLD))
            .when(look.italic || look.picture, |d| d.italic())
            .when(look.strike, |d| d.line_through())
            .when(look.code, |d| {
                let d = d
                    .font_family(crate::fonts::editor_family())
                    .text_size(px(13.));
                d.px(px(4.))
                    .rounded(px(3.))
                    .bg(c(p.tree_selection_inactive))
            })
            .child(shown.to_owned());
        let Shown::Document(doc) = &self.shown else {
            return piece.into_any_element();
        };
        let number = look.link.map(|l| first + l);
        let Some((n, link)) = number.and_then(|n| Some((n, doc.links.get(n)?))) else {
            return piece.into_any_element();
        };
        let (leads, refused) = leads_to(&link.target);
        let focused = self.has_keys && self.stop == Stop::Link(n);
        let tip = leads.clone();
        piece
            .id(SharedString::from(format!("preview-link-{n}-{at}")))
            .relative()
            .map(|d| match (focused, refused) {
                (true, _) => d.bg(c(p.tree_selection)).text_color(c(p.ui_text)),
                (_, true) => d.text_color(c(p.ui_muted)).line_through(),
                _ => d.text_color(c(p.link)).underline(),
            })
            .cursor_pointer()
            .tooltip(move |_, cx| {
                crate::tips::view(ferris_idea_ui::tooltip::Tip::plain(tip.clone()), cx)
            })
            .when(says, |d| {
                d.semantics(
                    Semantics::new(Role::Link)
                        .name(link.words.clone())
                        .description(leads)
                        .test_id(self.id(format!("preview-link-{n}")))
                        .focused(focused)
                        .handles_keys(&["enter", "space", "tab", "escape"])
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.press_link(n, window, cx);
            }))
            .into_any_element()
    }
}

impl PreviewPane {
    /// What a screen reader hears of a block; of a picture also why it is not drawn.
    fn said(&self, b: &ViewBlock) -> Semantics {
        let node = said(b);
        let ViewContent::Picture { path, .. } = &b.content else {
            return node;
        };
        match self.picture_missing(path) {
            Some(why) => node.description(not_loaded(why)),
            None => node,
        }
    }
}

/// The part of it that only the document says.
fn said(b: &ViewBlock) -> Semantics {
    match &b.content {
        ViewContent::Heading(level, text) => Semantics::new(Role::Heading)
            .name(text.text.clone())
            .description(t!("preview-heading-level", level = u32::from(*level))),
        ViewContent::Paragraph(text) => match b.task {
            Some(done) => {
                let word = task_word(done);
                Semantics::new(Role::ListItem).name(format!("{word}: {}", text.text))
            }
            None if b.marker.is_some() => Semantics::new(Role::ListItem).name(text.text.clone()),
            None => Semantics::new(Role::Paragraph).name(text.text.clone()),
        },
        ViewContent::Picture {
            path, description, ..
        } => Semantics::new(Role::Image).name(if description.is_empty() {
            path.clone()
        } else {
            description.clone()
        }),
        ViewContent::Code { text, .. } | ViewContent::Html(text) => {
            Semantics::new(Role::Code).name(text.clone())
        }
        ViewContent::Table { rows, .. } => {
            Semantics::new(Role::Table).name(t!("preview-table", count = rows.len()))
        }
        ViewContent::Rule => Semantics::new(Role::Splitter).name(t!("preview-rule")),
    }
}

fn task_word(done: bool) -> String {
    if done {
        t!("preview-task-done")
    } else {
        t!("preview-task-open")
    }
}

/// A task as a word, not as a box: nothing here can be ticked.
fn task(done: bool) -> gpui::Div {
    let p = Palette::current();
    div()
        .px(px(5.))
        .rounded(px(3.))
        .border_1()
        .border_color(c(p.popup_border))
        .text_size(px(11.))
        .when(!done, |d| d.text_color(c(p.ui_muted)))
        .child(task_word(done))
}

/// The lines of block `n`, which roll sideways by themselves.
fn code(n: usize, lines: impl Iterator<Item = AnyElement>) -> AnyElement {
    let p = Palette::current();
    div()
        .id(("preview-code", n))
        .overflow_x_scroll()
        .rounded(px(4.))
        .bg(gpui::rgb(p.background))
        .text_color(gpui::rgb(p.text))
        .px(px(10.))
        .py(px(8.))
        .font_family(crate::fonts::editor_family())
        .text_size(px(13.))
        .children(lines.map(|l| div().h(px(19.)).whitespace_nowrap().child(l)))
        .into_any_element()
}

fn refusal(reason: MarkdownRefusal) -> String {
    match reason {
        MarkdownRefusal::TooLong => t!("preview-refused-long"),
        MarkdownRefusal::Invisible => t!("preview-refused-invisible"),
        MarkdownRefusal::Space => t!("preview-refused-space"),
        MarkdownRefusal::Scheme => t!("preview-refused-scheme"),
        MarkdownRefusal::NoHeading => t!("preview-refused-heading"),
        MarkdownRefusal::NoFile => t!("preview-refused-file"),
        MarkdownRefusal::LeavesProject | MarkdownRefusal::NotInside => {
            t!("preview-refused-outside")
        }
        _ => t!("preview-refused-other"),
    }
}

/// Where a link leads in words, and whether it is refused.
fn leads_to(target: &MarkdownTarget) -> (String, bool) {
    match target {
        MarkdownTarget::Heading { line } => (t!("preview-link-heading", line = *line), false),
        MarkdownTarget::File { path, .. } => (path.clone(), false),
        MarkdownTarget::Outside { address, .. } => (address.clone(), false),
        MarkdownTarget::Refused { address, reason } => {
            let why = refusal(*reason);
            (format!("{address}: {why}"), true)
        }
    }
}

/// The width of each column: its longest cell, within limits.
fn widths(header: &[ViewText], rows: &[Vec<ViewText>]) -> Vec<f32> {
    let column = |i: usize| {
        let cells = std::iter::once(header).chain(rows.iter().map(Vec::as_slice));
        let widths = cells
            .filter_map(|r| r.get(i))
            .map(|cell| width_of(&cell.text));
        (widths.fold(0., f32::max) + 4.).clamp(60., 360.)
    };
    (0..header.len()).map(column).collect()
}

/// The bar at the left edge of what belongs to the caret's line.
pub(super) fn bar() -> gpui::Div {
    let p = Palette::current();
    div()
        .absolute()
        .top_0()
        .left_0()
        .h_full()
        .w(px(3.))
        .bg(c(p.accent))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Document {
        let root = std::env::temp_dir();
        Document::read(&root, "README.md", text).unwrap()
    }

    /// SPEC-0394 AK-20: the line of a table is its row, the line of dashes belongs to the header.
    #[test]
    fn a_line_marks_its_block_and_in_a_table_its_row() {
        let doc = read("# A\n\n| a |\n|---|\n| b |\n| c |\n\nEnd\n");
        let mark = |line| doc.mark(line).map(|m| (m.block, m.row));
        assert_eq!(mark(1), Some((0, None)));
        assert_eq!(mark(3), Some((1, Some(0))));
        assert_eq!(mark(4), Some((1, Some(0))));
        assert_eq!(mark(5), Some((1, Some(1))));
        assert_eq!(mark(6), Some((1, Some(2))));
        assert_eq!(mark(8), Some((2, None)));
        assert_eq!(mark(99), Some((2, None)));
        assert_eq!(read("").mark(1).map(|m| m.block), None);
    }

    /// SPEC-0394 behaviour 8: only the blocks that look different are laid out again.
    #[test]
    fn only_changed_blocks_are_replaced() {
        let old = read("one\n\ntwo\n\nthree\n");
        assert_eq!(old.changed(&read("one\n\ntwo\n\nthree\n")), (3..3, 0));
        assert_eq!(old.changed(&read("one\n\n2\n\nthree\n")), (1..2, 1));
        assert_eq!(
            old.changed(&read("one\n\ntwo\n\nnew\n\nthree\n")),
            (2..2, 1)
        );
        // Another line alone moves nothing.
        assert_eq!(old.changed(&read("\n\none\n\ntwo\n\nthree\n")), (3..3, 0));
        assert_eq!(old.changed(&read("")), (0..3, 0));
    }

    #[test]
    fn links_are_numbered_in_reading_order_and_styles_nest() {
        let doc = read("[a](#b) and\n\n| [c](x.md) | [d](https://e.example) |\n|--|--|\n");
        let words: Vec<_> = doc.links.iter().map(|l| (l.block, &*l.words)).collect();
        assert_eq!(words, [(0, "a"), (1, "c"), (1, "d")]);
        assert!(leads_to(&doc.links[0].target).1, "no such heading");
        let doc = read("**bold *both*** `x`");
        let ViewContent::Paragraph(text) = &doc.view.blocks[0].content else {
            panic!("a paragraph");
        };
        let looks: Vec<_> = pieces(text)
            .into_iter()
            .map(|(r, l)| (&text.text[r], l.bold, l.italic, l.code))
            .collect();
        assert_eq!(
            looks,
            [
                ("bold ", true, false, false),
                ("both", true, true, false),
                (" ", false, false, false),
                ("x", false, false, true),
            ]
        );
    }

    #[test]
    fn code_has_the_colours_of_its_language_line_by_line() {
        let doc = read("```rust\nfn a() {}\n// ü note\n```\n");
        let lines = &doc.code[&0];
        assert_eq!(lines.len(), 2);
        assert!(
            lines[0].spans.iter().any(|(r, _)| *r == (0..2)),
            "{lines:?}"
        );
        let note = lines[1].spans.iter().find(|(_, k)| k.contains("comment"));
        assert_eq!(note.map(|(r, _)| r.clone()), Some(0..9));
    }
}
