//! An agent's message with its Markdown drawn (`SPEC-0363` v1.10 behaviour 43): headings, bold,
//! italic, inline code, lists, quotes, tables and code blocks. The text is untrusted, so it brings
//! nothing to press: no web link, no picture, and a code block without the buttons of a chat
//! answer. Only a link to a file of the project opens.

use ferris_idea_i18n::t;
use gpui::{AnyElement, Context, Div, FontStyle, FontWeight, HighlightStyle, div, prelude::*, px};

use super::{AiChatView, Counts};
use crate::ai_markdown::{self as md, Block, Run};
use crate::palette::Palette;
use crate::semantics::{Annotated, Role, Semantics};
use crate::workbench_view::c;

/// The words of `blocks`, a line each, as screen readers and tests get them.
pub(super) fn plain(blocks: &[Block]) -> String {
    let row = |cells: &Vec<Vec<Run>>| {
        let cells: Vec<String> = cells.iter().map(|c| md::plain(c)).collect();
        cells.join(" | ")
    };
    let lines: Vec<String> = blocks
        .iter()
        .map(|b| match b {
            Block::Heading(_, runs) | Block::Paragraph(runs) | Block::Quote(runs) => {
                md::plain(runs)
            }
            Block::Item(_, marker, runs) => format!("{marker} {}", md::plain(runs)),
            Block::Code(_, code) => code.clone(),
            Block::Table(header, rows) => std::iter::once(header)
                .chain(rows)
                .map(row)
                .collect::<Vec<_>>()
                .join("\n"),
            Block::Rule => "———".to_owned(),
        })
        .collect();
    lines.join("\n")
}

/// `runs` as one text that wraps by itself, however long the transcript is.
fn styled(runs: &[Run]) -> gpui::StyledText {
    let chip = c(Palette::current().tree_selection_inactive);
    let mut at = 0;
    let mut looks = Vec::new();
    for r in runs {
        let range = at..at + r.text.len();
        at = range.end;
        if r.bold || r.italic || r.code {
            let look = HighlightStyle {
                font_weight: r.bold.then_some(FontWeight::BOLD),
                font_style: r.italic.then_some(FontStyle::Italic),
                background_color: r.code.then_some(chip),
                ..HighlightStyle::default()
            };
            looks.push((range, look));
        }
    }
    gpui::StyledText::new(md::plain(runs)).with_highlights(looks)
}

impl AiChatView {
    fn agent_line(&self, runs: &[Run], counts: &mut Counts, cx: &mut Context<Self>) -> AnyElement {
        if runs.iter().any(|r| r.link.is_some()) {
            self.flow(runs, counts, cx).into_any_element()
        } else {
            styled(runs).into_any_element()
        }
    }

    /// The drawn `blocks` of an agent's message.
    pub(super) fn agent_blocks(
        &mut self,
        blocks: &[Block],
        counts: &mut Counts,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = Palette::current();
        let line = || div().w_full().min_w_0();
        let mut out = line().flex().flex_col().gap(px(4.));
        for block in blocks {
            out = out.child(match block {
                Block::Heading(level, runs) => line()
                    .mt(px(4.))
                    .text_size(px(match level {
                        1 => 17.,
                        2 => 15.5,
                        3 => 14.,
                        _ => 13.,
                    }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .relative()
                    .semantics(Semantics::new(Role::Heading).name(md::plain(runs)))
                    .child(self.agent_line(runs, counts, cx)),
                Block::Paragraph(runs) => line().child(self.agent_line(runs, counts, cx)),
                Block::Item(depth, marker, runs) => line()
                    .flex()
                    // Agent text decides the depth, not how much room is left.
                    .pl(px((*depth).min(6) as f32 * 16.))
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(18.))
                            .pr_1()
                            .text_color(c(p.ui_muted))
                            .child(marker.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.agent_line(runs, counts, cx)),
                    ),
                Block::Quote(runs) => line()
                    .pl_2()
                    .border_l_2()
                    .border_color(c(p.separator))
                    .text_color(c(p.ui_muted))
                    .child(self.agent_line(runs, counts, cx)),
                Block::Rule => line().my_1().h(px(1.)).bg(c(p.separator)),
                Block::Code(language, code) => self.agent_code(language, code),
                Block::Table(header, rows) => {
                    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
                    let columns = columns.max(header.len());
                    let mut table = line()
                        .flex()
                        .flex_col()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(c(p.separator))
                        .overflow_hidden();
                    for (i, cells) in std::iter::once(header).chain(rows).enumerate() {
                        let mut row = line().flex();
                        row = if i == 0 {
                            row.bg(c(p.island)).font_weight(FontWeight::SEMIBOLD)
                        } else {
                            row.border_t_1().border_color(c(p.separator))
                        };
                        for k in 0..columns {
                            let runs = cells.get(k).map(Vec::as_slice).unwrap_or_default();
                            row = row.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px_2()
                                    .py(px(3.))
                                    .when(k > 0, |d| d.border_l_1().border_color(c(p.separator)))
                                    .child(self.agent_line(runs, counts, cx)),
                            );
                        }
                        table = table.child(row);
                    }
                    table
                }
            });
        }
        out
    }

    /// A code block in the editors' font and colours; its lines wrap, so nothing is out of sight
    /// and nothing needs scrolling sideways.
    fn agent_code(&mut self, language: &str, code: &str) -> Div {
        let p = Palette::current();
        let colours = self.colours_of(language, code);
        div()
            .w_full()
            .min_w_0()
            .px_2()
            .py_1()
            .rounded(px(6.))
            .border_1()
            .border_color(c(p.separator))
            .bg(gpui::rgb(p.background))
            .font_family(crate::fonts::editor_family())
            .text_size(px(crate::fonts::editor_font_size()))
            .text_color(gpui::rgb(p.text))
            .relative()
            .semantics(
                Semantics::new(Role::Code)
                    .name(if language.is_empty() {
                        t!("ai-chat-code-text")
                    } else {
                        language.to_owned()
                    })
                    .value(code.to_owned())
                    .test_id("ai-agent-code"),
            )
            .children(code.split('\n').enumerate().map(|(i, line)| {
                let kinds = colours.get(i).cloned().unwrap_or_default();
                div()
                    .w_full()
                    .min_h(px(crate::fonts::editor_line_height()))
                    .child(crate::diff_view::side_text(line, &kinds, &[], 0))
            }))
    }
}
