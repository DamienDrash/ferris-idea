//! The Mode and Model controls of an agent session (`SPEC-0363` behaviours 36–39): lists, never
//! cycling buttons; our normalised mode labels first; a mode without questions only after an
//! inline confirmation naming the folder, pressed by a pointer (`Effect::Trust`), for this session
//! only; "Model: set by <agent> ⓘ" with the explanation where the agent offers no model list;
//! the model the agent reports as actually used, in the warning style when it is not the one
//! chosen (`SPEC-0368` v2.8 behaviour 30).

use ferris_idea_i18n::{protected, t};
use std::path::PathBuf;

use ferris_idea_core::agent_host::{AgentSnapshot, Offer};
use ferris_idea_core::ai_sessions::modes;
use gpui::{ClipboardItem, Context, Div, FocusHandle, KeyDownEvent, Window, div, prelude::*};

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

/// The keyboard's stops of the Mode or the Model control: its button, the rows of its list (or the
/// buttons of the model explanation), and the button that leaves the confirmation or the refusal
/// of a mode. Switch is none of them (`SPEC-0363` behaviour 37).
pub(super) struct PickerKeys {
    button: FocusHandle,
    rows: Vec<FocusHandle>,
    back: FocusHandle,
}

impl PickerKeys {
    pub(super) fn new(cx: &mut Context<AgentsView>) -> Self {
        Self {
            button: cx.focus_handle(),
            rows: Vec::new(),
            back: cx.focus_handle(),
        }
    }

    fn rows(&mut self, n: usize, cx: &mut Context<AgentsView>) {
        while self.rows.len() < n {
            self.rows.push(cx.focus_handle());
        }
    }
}

/// What the keys find on a control (`SPEC-0363` behaviours 36, 38, 39).
struct Rows {
    count: usize,
    /// The row in force, which gets the focus when the list opens.
    now: usize,
    open: bool,
}

/// What a mode without questions does, for its confirmation (`SPEC-0363` behaviour 37): only one
/// that runs commands unasked is said to.
fn what_is_unasked(agent: &str, o: &Offer, folder: &str) -> String {
    // not-shown: compared with core's label of the mode
    let edits_only = modes::label(o) == Some("Edits without asking");
    if edits_only {
        String::from(protected!(
            "b2-agents-asks-unasked-edits",
            agent = agent,
            folder = folder
        ))
    } else {
        String::from(protected!(
            "b2-agents-asks-unasked-all",
            agent = agent,
            folder = folder
        ))
    }
}

/// The pointer uses the Mode and Model controls without taking the keyboard focus from the composer.
fn keeps_focus(_: &gpui::MouseDownEvent, window: &mut Window, _: &mut gpui::App) {
    window.prevent_default();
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
pub const MODEL_NOT_CHOSEN: &str =
    // not-shown: the English of b2-agents-model-not-chosen, for tests
    "The agent answers with another model than the one chosen";

fn with_warning(node: Semantics, warning: bool) -> Semantics {
    if warning {
        node.description(t!("b2-agents-model-not-chosen"))
    } else {
        node
    }
}

/// The text of mode `o` with "no questions" where it has none (behaviour 36).
fn mode_text(o: &Offer) -> String {
    let shown = modes::shown(o, &|t: &str| masked(t));
    if modes::without_questions(o) {
        String::from(protected!(
            "b2-agents-asks-shown-unasked",
            shown = shown.as_str()
        ))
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

/// The name of the model in force among `models`: "Default" when the agent reports an empty id,
/// so none is chosen (`SPEC-0368` v2.13 behaviour 30).
fn model_name(models: &[Offer], current: Option<&str>) -> String {
    match current {
        None => "—".to_owned(),
        Some(id) => match models.iter().find(|o| o.id == id) {
            Some(o) => masked(&o.name),
            None if id.trim().is_empty() => t!("b2-agents-default"),
            None => masked(id),
        },
    }
}

impl AgentsView {
    /// Mode, model, IDE tools, the plan problem and the model explanation of the selected agent
    /// (behaviours 36–39).
    pub(super) fn options_row(&mut self, s: &AgentSnapshot, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        self.mode_keys.rows(s.modes.len(), cx);
        self.model_keys.rows(s.models.len().max(2), cx);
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
                        String::from(protected!(
                            "b2-agents-asks-open-unasked",
                            shown = shown.as_str()
                        ))
                    } else {
                        shown
                    }
                },
            );
            let label = if open {
                String::from(protected!("b2-agents-asks-no-questions"))
            } else {
                t!("b2-agents-mode-value", value = value.as_str())
            };
            row = row.child(
                button("agents-mode", label)
                    .when(open, |b| b.text_color(c(pal.status_text(Tone::Warning))))
                    .track_focus(&self.mode_keys.button)
                    .focus(|b| b.border_color(c(pal.ui_text)))
                    .on_mouse_down(gpui::MouseButton::Left, keeps_focus)
                    .relative()
                    .semantics(
                        Semantics::new(Role::ComboBox)
                            .name(t!("b2-agents-mode-of-agent"))
                            .value(value)
                            .test_id("agents-mode")
                            .expanded(self.picker == Some(Picker::Mode))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(|this, e: &gpui::ClickEvent, window, cx| {
                        // Keys are judged when they go down (`picker_key`).
                        if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                            this.toggle_picker(Picker::Mode, cx);
                            this.keep_picker_focus(window, cx);
                        }
                    })),
            );
        }
        if !s.models.is_empty() {
            let name = model_name(&s.models, s.current_model.as_deref());
            // What the agent reports as used wins over the offer's name (`SPEC-0368` behaviour 30).
            let (name, warning) = match &s.model_header {
                Some((header, warning)) => (masked(header), *warning),
                None => (name, false),
            };
            let label = t!("b2-agents-model-name", name = name.as_str());
            row = row.child(
                button("agents-model", label.clone())
                    .when(warning, |b| b.text_color(c(pal.status_text(Tone::Warning))))
                    .track_focus(&self.model_keys.button)
                    .focus(|b| b.border_color(c(pal.ui_text)))
                    .on_mouse_down(gpui::MouseButton::Left, keeps_focus)
                    .relative()
                    .semantics(with_warning(
                        Semantics::new(Role::Button)
                            .name(t!("b2-agents-model-of-agent"))
                            .value(label)
                            .test_id("agents-model")
                            .expanded(self.picker == Some(Picker::Model))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                        warning,
                    ))
                    .on_click(cx.listener(|this, e: &gpui::ClickEvent, window, cx| {
                        if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                            this.toggle_picker(Picker::Model, cx);
                            this.keep_picker_focus(window, cx);
                        }
                    })),
            );
        }
        // No list of models: the agent sets its model itself (behaviour 39).
        let no_choice = s.models.is_empty() && s.session_ready && !s.exited;
        if no_choice {
            let (label, warning) = match &s.model_header {
                Some((header, warning)) => (
                    t!("b2-agents-model-header", header = masked(header)),
                    *warning,
                ),
                None => (t!("b2-agents-model-set-by", agent = agent.as_str()), false),
            };
            row = row.child(
                button("agents-model-chosen", label.clone())
                    .when(warning, |b| b.text_color(c(pal.status_text(Tone::Warning))))
                    .track_focus(&self.model_keys.button)
                    .focus(|b| b.border_color(c(pal.ui_text)))
                    .on_mouse_down(gpui::MouseButton::Left, keeps_focus)
                    .relative()
                    .semantics(with_warning(
                        button_node(&label, "agents-model-chosen".into(), Effect::None)
                            .expanded(self.model_help),
                        warning,
                    ))
                    .on_click(cx.listener(|this, e: &gpui::ClickEvent, window, cx| {
                        if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                            this.model_help = !this.model_help;
                            this.keep_picker_focus(window, cx);
                            cx.notify();
                        }
                    })),
            );
        }
        let list = match self.picker {
            Some(Picker::Mode) if !s.modes.is_empty() => Some(self.mode_list(s, &agent, cx)),
            Some(Picker::Model) if !s.models.is_empty() => Some(self.model_list(s, cx)),
            _ => None,
        };
        let tools = s.ide_tools.then(|| {
            text_block(String::from(protected!("b2-agents-asks-ide-tools")))
                .text_color(c(pal.ui_dim))
        });
        let help = (no_choice && self.model_help).then(|| self.model_help_block(s, &agent, cx));
        let problem = self.plan_model_problem(s).map(|model| {
            let (agent, set) = (agent.as_str(), s.models.is_empty());
            match (model.is_empty(), set) {
                (true, true) => t!("b2-agents-plan-model-set", agent = agent),
                (false, true) => t!(
                    "b2-agents-plan-model-named-set",
                    agent = agent,
                    model = model.as_str()
                ),
                (true, false) => t!("b2-agents-plan-model-choose", agent = agent),
                (false, false) => t!(
                    "b2-agents-plan-model-named-choose",
                    agent = agent,
                    model = model.as_str()
                ),
            }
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
        let open = self.picker != Some(which);
        self.close_picker();
        self.picker = open.then_some(which);
        cx.notify();
    }

    /// Closes the open list with its confirmation or refusal.
    pub(super) fn close_picker(&mut self) {
        self.picker = None;
        self.confirm_mode = None;
        self.refused_mode = None;
    }

    /// The focus handles of the Mode and the Model control, as far as the shown session has them:
    /// the stops after the message field (`SPEC-0363` behaviour 69).
    pub fn picker_stops(&self) -> Vec<FocusHandle> {
        let Some(s) = self.selected_snapshot() else {
            return Vec::new();
        };
        [Picker::Mode, Picker::Model]
            .into_iter()
            .filter(|which| self.rows_of(*which, &s).is_some())
            .map(|which| self.keys_of(which).button.clone())
            .collect()
    }

    fn keys_of(&self, which: Picker) -> &PickerKeys {
        match which {
            Picker::Mode => &self.mode_keys,
            Picker::Model => &self.model_keys,
        }
    }

    /// The rows of control `which` of session `s`, or `None` when it has no such control. Without
    /// a list of models they are the buttons of the explanation (behaviour 39).
    fn rows_of(&self, which: Picker, s: &AgentSnapshot) -> Option<Rows> {
        let list = |offers: &[Offer], current: Option<&str>| Rows {
            count: offers.len(),
            now: offers
                .iter()
                .position(|o| Some(o.id.as_str()) == current)
                .unwrap_or(0),
            open: self.picker == Some(which),
        };
        match which {
            Picker::Mode if s.modes.is_empty() => None,
            Picker::Mode => Some(list(&s.modes, s.current_mode.as_deref())),
            Picker::Model if !s.models.is_empty() => {
                Some(list(&s.models, s.current_model.as_deref()))
            }
            Picker::Model => (s.session_ready && !s.exited).then(|| Rows {
                count: self.model_settings_file(s).map_or(0, |_| 2),
                now: 0,
                open: self.model_help,
            }),
        }
    }

    /// Gives the focus back to a control when the part of its list that had it closed.
    fn keep_picker_focus(&self, window: &mut Window, cx: &mut gpui::App) {
        let step = self.confirm_mode.is_some() || self.refused_mode.is_some();
        for which in [Picker::Mode, Picker::Model] {
            let k = self.keys_of(which);
            let open = self.picker == Some(which) || which == Picker::Model && self.model_help;
            let row = k.rows.iter().any(|h| h.is_focused(window));
            if (row && !open) || (k.back.is_focused(window) && !step) {
                window.focus(&k.button, cx);
            }
        }
    }

    /// A key on the Mode or the Model control or in its list (behaviours 36–39): Return, Space or ↓
    /// opens the list, ↑, ↓, Tab and ⇧Tab move in it, Return or Space chooses, Escape goes back one
    /// step. Whether it was taken.
    pub fn picker_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let m = &event.keystroke.modifiers;
        if m.alt || m.control || m.platform {
            return false;
        }
        let Some(s) = self.selected_snapshot() else {
            return false;
        };
        [Picker::Mode, Picker::Model]
            .into_iter()
            .any(|which| self.key_on(which, &s, event, window, cx))
    }

    fn key_on(
        &mut self,
        which: Picker,
        s: &AgentSnapshot,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let Some(Rows { count, now, open }) = self.rows_of(which, s) else {
            return false;
        };
        let keys = self.keys_of(which);
        let rows: Vec<FocusHandle> = keys.rows.iter().take(count).cloned().collect();
        let (button, back) = (keys.button.clone(), keys.back.clone());
        // The explanation of a model the agent sets itself: its button closes it again.
        let help = which == Picker::Model && s.models.is_empty();
        let key = k.key.as_str();
        let press = matches!(key, "enter" | "space");
        if button.is_focused(window) {
            match key {
                "escape" if open => self.close_list(which),
                "tab" if open && !k.modifiers.shift && !rows.is_empty() => {
                    window.focus(&rows[0], cx)
                }
                "enter" | "space" if help => {
                    if !event.is_held {
                        self.model_help = !open;
                    }
                }
                "enter" | "space" | "down" => {
                    if !event.is_held {
                        if help {
                            self.model_help = true;
                        } else if !open {
                            self.toggle_picker(which, cx);
                        }
                        if let Some(row) = rows.get(now) {
                            window.focus(row, cx);
                        }
                    }
                }
                _ => return false,
            }
            cx.notify();
            return true;
        }
        let step =
            which == Picker::Mode && (self.confirm_mode.is_some() || self.refused_mode.is_some());
        let mut stops = rows.clone();
        if step {
            stops.push(back.clone());
        }
        let Some(at) = stops
            .iter()
            .position(|h| h.is_focused(window))
            .filter(|_| open)
        else {
            return false;
        };
        match key {
            "escape" if step => {
                (self.confirm_mode, self.refused_mode) = (None, None);
                window.focus(&rows[at.min(rows.len() - 1)], cx);
            }
            "escape" => {
                self.close_list(which);
                window.focus(&button, cx);
            }
            "up" | "tab" if key == "up" || k.modifiers.shift => {
                window.focus(if at == 0 { &button } else { &stops[at - 1] }, cx)
            }
            "down" | "tab" => window.focus(stops.get(at + 1).unwrap_or(&button), cx),
            _ if press && event.is_held => {}
            _ if press && at == rows.len() => {
                (self.confirm_mode, self.refused_mode) = (None, None);
                window.focus(&rows[0], cx);
            }
            _ if press && help => self.press_help(at, s, cx),
            _ if press && which == Picker::Model => {
                self.choose_model(&s.models[at].id, cx);
                window.focus(&button, cx);
            }
            _ if press => {
                self.choose_mode(&s.modes[at].id, cx);
                let step = self.confirm_mode.is_some() || self.refused_mode.is_some();
                window.focus(if step { &back } else { &button }, cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    fn close_list(&mut self, which: Picker) {
        self.close_picker();
        if which == Picker::Model {
            self.model_help = false;
        }
    }

    /// The settings file of session `s`'s agent, when it is known by name.
    fn model_settings_file(&self, s: &AgentSnapshot) -> Option<(&'static str, PathBuf)> {
        agent_settings_file(&s.agent).or_else(|| agent_settings_file(&self.agent_name(s)))
    }

    /// The buttons of the model explanation (behaviour 39): Open settings, Copy path.
    fn press_help(&mut self, at: usize, s: &AgentSnapshot, cx: &mut Context<Self>) {
        match self.model_settings_file(s) {
            Some((_, path)) if at == 0 => cx.emit(AgentsEvent::OpenFile(path)),
            Some((_, path)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()))
            }
            None => {}
        }
    }

    /// Why session `s` cannot be switched to mode `o`, as far as it is known before asking the
    /// agent: a Claude Agent started without the edit right never edits unasked (`SPEC-0368`
    /// v2.11 behaviour 19a). The sentence says what holds in this session.
    fn mode_refusal(&self, s: &AgentSnapshot, o: &Offer) -> Option<String> {
        let asks = *self.without_edit_right.get(&s.id)?;
        modes::without_questions(o).then(|| {
            if self.agents_may().allows(ferris_idea_core::Grant::Write) {
                String::from(protected!("b2-agents-asks-right-later"))
            } else if asks {
                String::from(protected!("b2-agents-asks-right-kept"))
            } else {
                String::from(protected!("b2-agents-asks-no-right"))
            }
        })
    }

    /// The button that leaves the confirmation or the refusal, by pointer and by key.
    fn back_button(&self, label: String, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let pal = Palette::current();
        button("agents-mode-cancel", label.clone())
            .track_focus(&self.mode_keys.back)
            .focus(|b| b.border_color(c(pal.ui_text)))
            .on_mouse_down(gpui::MouseButton::Left, keeps_focus)
            .relative()
            .semantics(button_node(
                &label,
                "agents-mode-cancel".into(),
                Effect::None,
            ))
            .on_click(cx.listener(|this, e: &gpui::ClickEvent, window, cx| {
                if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                    (this.confirm_mode, this.refused_mode) = (None, None);
                    this.keep_picker_focus(window, cx);
                    cx.notify();
                }
            }))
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
                    .name(t!("b2-agents-modes"))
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
                .border_1()
                .border_color(gpui::transparent_black())
                .when_some(self.mode_keys.rows.get(i), |d, h| {
                    d.track_focus(h).focus(|r| r.border_color(c(pal.ui_text)))
                })
                .on_mouse_down(gpui::MouseButton::Left, keeps_focus)
                .on_click(cx.listener(
                    move |this, e: &gpui::ClickEvent, window, cx| {
                        if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                            this.choose_mode(&id, cx);
                            this.keep_picker_focus(window, cx);
                        }
                    },
                )),
            );
            if !description.is_empty() {
                let first = description.lines().next().unwrap_or("").to_owned();
                list = list.child(div().px_3().text_color(c(pal.ui_muted)).child(first));
            }
        }
        let boxed = || {
            div()
                .mt_1()
                .p_1()
                .flex()
                .flex_col()
                .gap_1()
                .border_1()
                .border_color(c(pal.status_text(Tone::Warning)))
                .rounded(gpui::px(4.))
        };
        if let Some(why) = self.refused_mode.clone() {
            list = list.child(
                boxed()
                    .child(
                        text_block(why.clone()).relative().semantics(
                            Semantics::new(Role::Status)
                                .name(why)
                                .test_id("agents-mode-refused"),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .child(self.back_button(t!("b2-agents-close"), cx)),
                    ),
            );
        }
        let confirm = self.confirm_mode.clone();
        if let Some((mode, o)) =
            confirm.and_then(|m| s.modes.iter().find(|o| o.id == m).map(|o| (m, o)))
        {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            // Where it works: a Claude Agent has a worktree of its own.
            let folder = crate::chrome::tilde(&s.cwd, home.as_deref());
            let text = what_is_unasked(agent, o, &folder);
            list = list.child(
                boxed()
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
                                button(
                                    "agents-mode-switch",
                                    String::from(protected!("b2-agents-asks-switch")),
                                )
                                .relative()
                                .semantics(button_node(
                                    &String::from(protected!("b2-agents-asks-switch-spoken")),
                                    "agents-mode-switch".into(),
                                    Effect::Trust,
                                ))
                                .on_click(cx.listener(
                                    move |this, _: &gpui::ClickEvent, _, cx| {
                                        this.switch_mode(&mode, cx)
                                    },
                                )),
                            )
                            .child(self.back_button(
                                String::from(protected!("b2-agents-asks-switch-cancel")),
                                cx,
                            )),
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
                    .name(t!("b2-agents-models-list"))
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
                list_row(format!("agents-model-{i}"), label, chosen, Effect::None)
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .when_some(self.model_keys.rows.get(i), |d, h| {
                        d.track_focus(h).focus(|r| r.border_color(c(pal.ui_text)))
                    })
                    .on_mouse_down(gpui::MouseButton::Left, keeps_focus)
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                        if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                            this.choose_model(&id, cx);
                            this.keep_picker_focus(window, cx);
                        }
                    })),
            );
        }
        list
    }

    /// The explanation behind "Model: set by …" (behaviour 39).
    fn model_help_block(&self, s: &AgentSnapshot, agent: &str, cx: &mut Context<Self>) -> Div {
        let pal = Palette::current();
        let file = self.model_settings_file(s);
        let mut text = match &file {
            Some((shown, _)) => t!("b2-agents-no-choice-at", agent = agent, place = *shown),
            None => t!("b2-agents-no-choice", agent = agent),
        };
        if let Some(m) = s.current_model.as_deref().filter(|m| !m.is_empty()) {
            text.push(' ');
            text.push_str(&t!("b2-agents-reported-last", model = masked(m)));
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
        if file.is_some() {
            let name = agent.split_whitespace().next().unwrap_or(agent).to_owned();
            let open_label = t!("b2-agents-open-settings", name = name.as_str());
            let press = |at: usize| {
                let s = s.clone();
                cx.listener(move |this: &mut Self, e: &gpui::ClickEvent, _, cx| {
                    if !matches!(e, gpui::ClickEvent::Keyboard(_)) {
                        this.press_help(at, &s, cx)
                    }
                })
            };
            let stop = |b: gpui::Stateful<Div>, at: usize| {
                b.when_some(self.model_keys.rows.get(at), |b, h| {
                    b.track_focus(h).focus(|b| b.border_color(c(pal.ui_text)))
                })
                .on_mouse_down(gpui::MouseButton::Left, keeps_focus)
                .on_click(press(at))
            };
            block = block.child(
                div()
                    .flex()
                    .gap_2()
                    .child(stop(
                        button("agents-model-open-settings", open_label.clone())
                            .relative()
                            .semantics(button_node(
                                &open_label,
                                "agents-model-open-settings".into(),
                                Effect::None,
                            )),
                        0,
                    ))
                    .child(stop(
                        button("agents-model-copy-path", t!("b2-agents-copy-path"))
                            .relative()
                            .semantics(button_node(
                                &t!("b2-agents-copy-path"),
                                "agents-model-copy-path".into(),
                                Effect::None,
                            )),
                        1,
                    )),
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
        (self.confirm_mode, self.refused_mode) = (None, None);
        let Some(o) = s
            .modes
            .iter()
            .find(|o| o.id == mode && modes::without_questions(o))
        else {
            self.switch_mode(mode, cx);
            return;
        };
        // Whether the switch is possible first: a question about a switch that is then refused
        // would say what does not hold.
        match self.mode_refusal(&s, o) {
            Some(why) => self.refused_mode = Some(why.to_owned()),
            None => self.confirm_mode = Some(mode.to_owned()),
        }
        cx.notify();
    }

    /// Switches the selected session to `mode` (after the confirmation for one without questions).
    /// Nothing remembers it: the next session starts in the safest mode again.
    fn switch_mode(&mut self, mode: &str, cx: &mut Context<Self>) {
        // A session chosen right after it opened may not have been looked at yet: a start mode that
        // does not ask is left first, so the later look never takes this choice back (`SPEC-0357`
        // v4 behaviour 30), and an agent that refuses the choice stays in a mode that asks.
        self.check_start_modes(cx);
        let Some(s) = self.selected_snapshot() else {
            return;
        };
        if let Err(e) = self.host.set_mode(&s.id, mode) {
            self.note = Some(e);
        }
        self.close_picker();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0368 AK-22 (v2.13): no empty name when no model is chosen.
    #[test]
    fn no_chosen_model_is_the_default() {
        let models = [Offer {
            id: "sonnet".into(),
            name: "Sonnet".into(),
            description: String::new(),
        }];
        let name = |current| model_name(&models, current);
        assert_eq!(name(Some("")), "Default");
        assert_eq!(name(Some("sonnet")), "Sonnet");
        assert_eq!(name(Some("other")), "other");
        assert_eq!(name(None), "—");
    }
}
