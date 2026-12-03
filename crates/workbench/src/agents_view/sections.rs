//! The parts of an agent session in the AI Chat window (`SPEC-0363` behaviour 3): the programs of
//! the Find agents dialog. The needs-you block is replaced by the request dock (`SPEC-0363`
//! behaviours 23–35). The agent list and the Add or start an agent area of v4 are replaced
//! by the session switcher and the + menu, the card's header, output, status line and task field
//! by the one conversation component of the window (`SPEC-0363` behaviours 1, 13, 22, 40).

use gpui::{Context, Div, div, prelude::*};

use super::{AgentsView, button, button_node, claude_acp_label, is_claude_acp, masked, text_block};
use crate::palette::Palette;
use crate::semantics::{Annotated, Effect};
use crate::workbench_view::c;

impl AgentsView {
    /// The ACP programs found on this computer and not configured, each with Add, for the Find
    /// agents dialog (`SPEC-0357` behaviour 3, moved by `SPEC-0363` behaviour 3).
    pub fn find_rows(&self, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let plan = crate::appearance::ide_settings(cx).ai.claude_plan_mode;
        let found: Vec<usize> = self
            .found
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.configured)
            .map(|(i, _)| i)
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .when(found.is_empty(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c(pal.ui_muted))
                        .child("No other ACP program was found on this computer."),
                )
            })
            .children(found.into_iter().map(|i| {
                let f = &self.found[i];
                let test_id = format!("ai-find-add-{}", f.id);
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(
                        text_block(format!(
                            "{} — {} {}{}",
                            f.name,
                            f.command.display(),
                            f.args.join(" "),
                            if is_claude_acp(&f.command) {
                                format!(" — {}", claude_acp_label(plan))
                            } else {
                                String::new()
                            }
                        ))
                        .flex_1(),
                    )
                    .child(
                        button(gpui::SharedString::from(test_id.clone()), "Add")
                            .relative()
                            // Configuring a program is the person's decision (behaviour 3).
                            .semantics(button_node(
                                &format!("Add {}", f.name),
                                test_id,
                                Effect::Trust,
                            ))
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.add(i, cx)
                            })),
                    )
            }))
            .when_some(self.note.clone(), |d, n| {
                d.child(text_block(masked(&n)).text_xs().text_color(c(pal.ui_muted)))
            })
    }
}
