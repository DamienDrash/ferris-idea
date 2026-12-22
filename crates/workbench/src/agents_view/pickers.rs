//! The Mode and Model controls of an agent session (`SPEC-0363` behaviours 36–39): lists, never
//! cycling buttons; our normalised mode labels first; a mode without questions only after an
//! inline confirmation naming the folder, pressed by a pointer (`Effect::Trust`), for this session
//! only; "Model: set by <agent> ⓘ" with the explanation where the agent offers no model list;
//! the model the agent reports as actually used, in the warning style when it is not the one
//! chosen (`SPEC-0368` v2.8 behaviour 30).

use std::path::PathBuf;

use ferris_idea_core::agent_host::{AgentSnapshot, Offer};
use ferris_idea_core::ai_sessions::modes;
use gpui::{ClipboardItem, Context, Div, div, prelude::*};

use super::{AgentsEvent, AgentsView, button, button_node, masked, text_block};
use crate::palette::{Palette, Status as Tone};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// Which list is open under the options row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Picker {
    Mode,
    Model,
}

/// The settings file of an agent known by name, as the person writes it and as a path
/// (behaviour 39); `None` for agents not known by name.
pub fn agent_settings_file(agent: &str) -> Option<(&'static str, PathBuf)> {
    let a = agent.to_lowercase();
    let shown = if a.contains("codex") {
        "~/.codex/config.toml"
    } else if a.contains("claude") {
        "~/.claude/settings.json"
    } else if a.contains("gemini") {
        "~/.gemini/settings.json"
    } else {
        return None;
    };
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    Some((shown, home.join(&shown[2..])))
}

/// Why the model is drawn in the warning style, for those who do not see it (`SPEC-0368`
/// behaviour 30).
pub const MODEL_NOT_CHOSEN: &str = "The agent answers with another model than the one chosen";

fn with_warning(node: Semantics, warning: bool) -> Semantics {
    if warning {
        node.description(MODEL_NOT_CHOSEN)
    } else {
        node
    }
}

/// The text of mode `o` with "no questions" where it has none (behaviour 36).
fn mode_text(o: &Offer) -> String {
    let shown = modes::shown(o, &|t: &str| masked(t));
    if modes::without_questions(o) {
        format!("⚠ {shown} — no questions")
    } else {
        shown
    }
}

/// A row of an open list.
fn list_row(id: String, label: String, chosen: bool, effect: Effect) -> gpui::Stateful<Div> {
    let p = Palette::current();
    div()
        .id(gpui::SharedString::from(id.clone()))
        .w_full()
        .min_w_0()
        .px_2()
        .py(gpui::px(2.))
        .rounded(gpui::px(3.))
        .cursor_pointer()
        .hover(|s| s.bg(c(p.tree_hover)))
        .when(chosen, |d| d.bg(gpui::rgb(p.selection)))
        .relative()
        .semantics(
            Semantics::new(Role::MenuItem)
                .name(label.clone())
                .test_id(id)
                .selected(chosen)
                .action(AxAction::Click)
                .effects(&[effect]),
        )
        .child(label)
}

impl AgentsView {
    /// Mode, model, IDE tools, the plan problem and the model explanation of the selected agent
    /// (behaviours 36–39).
    pub(super) fn options_row(&self, s: &AgentSnapshot, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let agent = self.agent_name(s);
        let mut row = div().flex().flex_wrap().items_center().gap_2().text_xs();
        let current_mode = s
            .current_mode
            .as_ref()
            .and_then(|m| s.modes.iter().find(|o| o.id == *m));
        if !s.modes.is_empty() {
            let open = current_mode.is_some_and(modes::without_questions);
            let value = current_mode.map_or_else(
                || "—".to_owned(),
                |o| {
                    let shown = modes::shown(o, &|t: &str| masked(t));
                    if open {
                        format!("{shown} — no questions")
                    } else {
                        shown
                    }
                },
            );
            let label = if open {
                "⚠ No questions".to_owned()
            } else {
                format!("Mode: {value}")
            };
            row = row.child(
                button("agents-mode", label)
                    .when(open, |b| b.text_color(c(pal.status_text(Tone::Warning))))
                    .relative()
                    .semantics(
                        Semantics::new(Role::ComboBox)
                            .name("Mode of the agent")
                            .value(value)
                            .test_id("agents-mode")
                            .expanded(self.picker == Some(Picker::Mode))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.toggle_picker(Picker::Mode, cx)
                    })),
            );
        }
        if !s.models.is_empty() {
            let name = s.current_model.as_ref().map_or_else(
                || "—".to_owned(),
                |i| {
                    s.models
                        .iter()
                        .find(|o| o.id == *i)
                        .map_or_else(|| masked(i), |o| masked(&o.name))
                },
            );
            // What the agent reports as used wins over the offer's name (`SPEC-0368` behaviour 30).
            let (name, warning) = match &s.model_header {
                Some((header, warning)) => (masked(header), *warning),
                None => (name, false),
            };
            let label = format!("Model: {name}");
            row = row.child(
                button("agents-model", label.clone())
                    .when(warning, |b| b.text_color(c(pal.status_text(Tone::Warning))))
                    .relative()
                    .semantics(with_warning(
                        Semantics::new(Role::Button)
                            .name("Model of the agent")
                            .value(label)
                            .test_id("agents-model")
                            .expanded(self.picker == Some(Picker::Model))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                        warning,
                    ))
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.toggle_picker(Picker::Model, cx)
                    })),
            );
        }
        // No list of models: the agent sets its model itself (behaviour 39).
        let no_choice = s.models.is_empty() && s.session_ready && !s.exited;
        if no_choice {
            let (label, warning) = match &s.model_header {
                Some((header, warning)) => (format!("Model: {} ⓘ", masked(header)), *warning),
                None => (format!("Model: set by {agent} ⓘ"), false),
            };
            row = row.child(
                button("agents-model-chosen", label.clone())
                    .when(warning, |b| b.text_color(c(pal.status_text(Tone::Warning))))
                    .relative()
                    .semantics(with_warning(
                        button_node(&label, "agents-model-chosen".into(), Effect::None)
                            .expanded(self.model_help),
                        warning,
                    ))
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.model_help = !this.model_help;
                        cx.notify();
                    })),
            );
        }
        let list = match self.picker {
            Some(Picker::Mode) if !s.modes.is_empty() => Some(self.mode_list(s, &agent, cx)),
            Some(Picker::Model) if !s.models.is_empty() => Some(self.model_list(s, cx)),
            _ => None,
        };
        let tools = s.ide_tools.then(|| {
            text_block("Ferris IDEA tools: on (your agent rights)").text_color(c(pal.ui_dim))
        });
        let help = (no_choice && self.model_help).then(|| self.model_help_block(s, &agent, cx));
        let problem = self.plan_model_problem(s).map(|model| {
            let model = if model.is_empty() {
                "the model it is set to".to_owned()
            } else {
                format!("the model {model}")
            };
            let how = if s.models.is_empty() {
                "Choose a model your plan includes in the agent's own settings (see Model: set by), \
                 then start the agent again."
            } else {
                "Choose a model your plan includes under Model."
            };
            format!(
                "{agent} cannot use {model}: your plan with its provider does not include it. {how}"
            )
        });
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .text_xs()
            .child(row)
            .children(list)
            .children(tools)
            .when_some(problem, |d, p| {
                d.child(
                    text_block(p.clone())
                        .relative()
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(p)
                                .test_id("agents-model-problem"),
                        )
                        .text_color(c(pal.status_text(Tone::Warning))),
                )
            })
            .children(help)
    }

    fn toggle_picker(&mut self, which: Picker, cx: &mut Context<Self>) {
        self.picker = (self.picker != Some(which)).then_some(which);
        self.confirm_mode = None;
        cx.notify();
    }

    /// The Mode list: each mode with our label, the agent's name and one line; a mode without
    /// questions asks inside the list first (behaviours 36, 37).
    fn mode_list(&self, s: &AgentSnapshot, agent: &str, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let mut list = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .p_1()
            .border_1()
            .border_color(c(pal.separator))
            .rounded(gpui::px(4.))
            .relative()
            .semantics(
                Semantics::new(Role::ListBox)
                    .name("Modes")
                    .test_id("agents-modes"),
            );
        for (i, o) in s.modes.iter().enumerate() {
            let chosen = s.current_mode.as_deref() == Some(o.id.as_str());
            let id = o.id.clone();
            let description = masked(&o.description);
            list = list.child(
                list_row(
                    format!("agents-mode-{i}"),
                    mode_text(o),
                    chosen,
                    Effect::None,
                )
                .on_click(
                    cx.listener(move |this, _: &gpui::ClickEvent, _, cx| this.choose_mode(&id, cx)),
                ),
            );
            if !description.is_empty() {
                let first = description.lines().next().unwrap_or("").to_owned();
                list = list.child(div().px_3().text_color(c(pal.ui_muted)).child(first));
            }
        }
        if let Some(mode) = self.confirm_mode.clone() {
            let folder = self.root.display().to_string();
            let folder = std::env::var("HOME")
                .ok()
                .and_then(|h| folder.strip_prefix(&h).map(|r| format!("~{r}")))
                .unwrap_or(folder);
            let text = format!(
                "{agent} will change files and run commands in {folder} without asking you, until \
                 you switch back or this session ends."
            );
            list = list.child(
                div()
                    .mt_1()
                    .p_1()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .border_1()
                    .border_color(c(pal.status_text(Tone::Warning)))
                    .rounded(gpui::px(4.))
                    .child(
                        text_block(text.clone()).relative().semantics(
                            Semantics::new(Role::Label)
                                .name(text)
                                .test_id("agents-mode-confirm"),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                // Pointer only in every keyboard setting: no focus handle, and the
                                // UI driver and agents cannot press it (behaviour 37).
                                button("agents-mode-switch", "Switch to No questions")
                                    .relative()
                                    .semantics(button_node(
                                        "Switch to No questions — only you can switch; click",
                                        "agents-mode-switch".into(),
                                        Effect::Trust,
                                    ))
                                    .on_click(cx.listener(
                                        move |this, _: &gpui::ClickEvent, _, cx| {
                                            this.switch_mode(&mode, cx)
                                        },
                                    )),
                            )
                            .child(
                                button("agents-mode-cancel", "Cancel")
                                    .relative()
                                    .semantics(button_node(
                                        "Cancel",
                                        "agents-mode-cancel".into(),
                                        Effect::None,
                                    ))
                                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                        this.confirm_mode = None;
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
        list
    }

    /// The Model list: the agent's models, the current one marked (behaviour 38).
    fn model_list(&self, s: &AgentSnapshot, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let mut list = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .p_1()
            .border_1()
            .border_color(c(pal.separator))
            .rounded(gpui::px(4.))
            .relative()
            .semantics(
                Semantics::new(Role::ListBox)
                    .name("Models")
                    .test_id("agents-models"),
            );
        for (i, o) in s.models.iter().enumerate() {
            let chosen = s.current_model.as_deref() == Some(o.id.as_str());
            let id = o.id.clone();
            let mut label = masked(&o.name);
            let description = masked(&o.description);
            if let Some(first) = description.lines().next().filter(|l| !l.is_empty()) {
                label = format!("{label} — {first}");
            }
            list = list.child(
                list_row(format!("agents-model-{i}"), label, chosen, Effect::None).on_click(
                    cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.choose_model(&id, cx)
                    }),
                ),
            );
        }
        list
    }

    /// The explanation behind "Model: set by …" (behaviour 39).
    fn model_help_block(&self, s: &AgentSnapshot, agent: &str, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let file = agent_settings_file(&s.agent).or_else(|| agent_settings_file(agent));
        let place = file
            .as_ref()
            .map_or_else(String::new, |(shown, _)| format!(" ({shown})"));
        let mut text = format!(
            "{agent} does not offer a model choice to Ferris IDEA; it uses the model from its own \
             settings{place}. A change there applies to the next session."
        );
        if let Some(m) = s.current_model.as_deref().filter(|m| !m.is_empty()) {
            text.push_str(&format!(" It reported {} last.", masked(m)));
        }
        let mut block = div().w_full().min_w_0().flex().flex_col().gap_1().child(
            text_block(text.clone())
                .relative()
                .semantics(
                    Semantics::new(Role::Label)
                        .name(text)
                        .test_id("agents-model-help"),
                )
                .text_color(c(pal.ui_muted)),
        );
        if let Some((_, path)) = file {
            let open = path.clone();
            let copy = path.display().to_string();
            let name = agent.split_whitespace().next().unwrap_or(agent).to_owned();
            let open_label = format!("Open {name} settings");
            block = block.child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("agents-model-open-settings", open_label.clone())
                            .relative()
                            .semantics(button_node(
                                &open_label,
                                "agents-model-open-settings".into(),
                                Effect::None,
                            ))
                            .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(AgentsEvent::OpenFile(open.clone()))
                            })),
                    )
                    .child(
                        button("agents-model-copy-path", "Copy path")
                            .relative()
                            .semantics(button_node(
                                "Copy path",
                                "agents-model-copy-path".into(),
                                Effect::None,
                            ))
                            .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                            })),
                    ),
            );
        }
        block
    }

    /// A choice in the Mode list: a mode that asks switches at once; one without questions asks
    /// first (behaviour 37).
    fn choose_mode(&mut self, mode: &str, cx: &mut Context<Self>) {
        let Some(s) = self.selected_snapshot() else {
            return;
        };
        if s.modes
            .iter()
            .any(|o| o.id == mode && modes::without_questions(o))
        {
            self.confirm_mode = Some(mode.to_owned());
            cx.notify();
            return;
        }
        self.switch_mode(mode, cx);
    }

    /// Switches the selected session to `mode` (after the confirmation for one without questions).
    /// Nothing remembers it: the next session starts in the safest mode again.
    fn switch_mode(&mut self, mode: &str, cx: &mut Context<Self>) {
        let Some(s) = self.selected_snapshot() else {
            return;
        };
        if let Err(e) = self.host.set_mode(&s.id, mode) {
            self.note = Some(e);
        }
        self.picker = None;
        self.confirm_mode = None;
        cx.notify();
    }

    /// A choice in the Model list, for this session only (behaviour 38).
    fn choose_model(&mut self, model: &str, cx: &mut Context<Self>) {
        let Some(s) = self.selected_snapshot() else {
            return;
        };
        if let Err(e) = self.host.set_model(&s.id, model) {
            self.note = Some(e);
        }
        self.picker = None;
        cx.notify();
    }

    /// Whether the selected session runs in a mode without questions (the status line's warning).
    pub fn without_questions(&self, id: &str) -> bool {
        self.host.snapshot(id).is_ok_and(|s| {
            s.current_mode
                .as_ref()
                .and_then(|m| s.modes.iter().find(|o| o.id == *m))
                .is_some_and(modes::without_questions)
        })
    }
}
