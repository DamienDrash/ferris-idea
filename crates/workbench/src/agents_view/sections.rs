//! The parts of an agent session in the AI Chat window (`SPEC-0363` behaviour 3): the programs of
//! the Find agents dialog. The needs-you block is replaced by the request dock (`SPEC-0363`
//! behaviours 23–35). The agent list and the Add or start an agent area of v4 are replaced
//! by the session switcher and the + menu, the card's header, output, status line and task field
//! by the one conversation component of the window (`SPEC-0363` behaviours 1, 13, 22, 40).

use ferris_idea_i18n::{protected, t};
use gpui::{App, Div, Stateful, div, prelude::*};

use super::{AgentsView, button, button_node, claude_acp_label, is_claude_acp, masked, text_block};
use crate::palette::Palette;
use crate::semantics::{Annotated, Effect};
use crate::workbench_view::c;

impl AgentsView {
    /// Add of each program found and not configured: its place in the list, id and button.
    pub(crate) fn find_adds(&self) -> Vec<(usize, String, Stateful<Div>)> {
        let new = self.found.iter().enumerate().filter(|(_, f)| !f.configured);
        new.map(|(i, f)| {
            let id = format!("ai-find-add-{}", f.id);
            let name = protected!("b2-agents-add-spoken", name = f.name.as_str()).to_string();
            let add = button(
                gpui::SharedString::from(id.clone()),
                protected!("b2-agents-add").to_string(),
            )
            .relative()
            // Configuring a program is the person's decision (behaviour 3).
            .semantics(button_node(&name, id.clone(), Effect::Trust));
            (i, id, add)
        })
        .collect()
    }

    /// The ACP programs found on this computer and not configured, each with Add, for the Find
    /// agents dialog (`SPEC-0357` behaviour 3, moved by `SPEC-0363` behaviour 3).
    /// `adds` are the buttons of [`Self::find_adds`], which the window makes pressable.
    pub(crate) fn find_rows(&self, adds: Vec<(usize, Stateful<Div>)>, cx: &App) -> Div {
        let pal = Palette::current();
        let plan = crate::appearance::ide_settings(cx).ai.claude_plan_mode;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .when(adds.is_empty(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(c(pal.ui_muted))
                        .child(t!("b2-agents-no-acp")),
                )
            })
            .children(adds.into_iter().map(|(i, add)| {
                let f = &self.found[i];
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
                    .child(add)
            }))
            .when_some(self.note.clone(), |d, n| {
                d.child(text_block(masked(&n)).text_xs().text_color(c(pal.ui_muted)))
            })
    }
}
