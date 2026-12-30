//! The stash popup (`SPEC-0106`): stash the local changes, or apply, pop or drop a stash.

use ferris_idea_i18n::{Protected, protected, t};
use ferris_idea_vcs::Stash;
use gpui::{Context, EventEmitter, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use crate::palette::Palette;
use crate::workbench_view::c;

/// What the popup asks the workbench to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StashEvent {
    /// Stash the local changes; `true` includes untracked files.
    Push(bool),
    /// Apply stash `index`; `true` drops it afterwards (pop).
    Apply(usize, bool),
    /// Delete stash `index`.
    Drop(usize),
    /// Show the changes of stash `index` (⌘D, `SPEC-0145`).
    Show(usize),
    /// Close the popup.
    Close,
}

/// The two stash commands followed by the stashes (behaviour 7).
pub struct StashView {
    stashes: Vec<Stash>,
    /// 0 and 1 are the commands, `i + 2` is stash `i`.
    selected: usize,
    focus: FocusHandle,
}

impl EventEmitter<StashEvent> for StashView {}

/// Rows before the stashes.
const COMMANDS: usize = 2;

/// The words of the commands. The popup drops a stash at a key, so its texts are protected
/// (`SPEC-0369` behaviour 33).
fn commands() -> [Protected; COMMANDS] {
    [
        protected!("git-asks-stash-changes"),
        protected!("git-asks-stash-untracked"),
    ]
}

/// The row selected when the popup opens: the newest stash, or the first command without
/// stashes (`SPEC-0106` v4 behaviour 15).
fn first_selection(stashes: usize) -> usize {
    if stashes == 0 { 0 } else { COMMANDS }
}

/// A shortcut of this dialog written for the platform: ⌘ is Ctrl and ⌥ is Alt outside macOS
/// (`SPEC-0028` v8 behaviour 13).
fn keys(text: &str) -> String {
    ferris_idea_ui::keymap::local_keys(text, cfg!(target_os = "macos"))
}

#[cfg(test)]
mod tests {
    use super::first_selection;

    // SPEC-0106 v4 AK-11: Unstash opens on the newest stash.
    #[test]
    fn unstash_opens_on_the_newest_stash() {
        assert_eq!(first_selection(0), 0);
        assert_eq!(first_selection(3), 2);
    }

    /// The message field has room for its line: at height 0 its text was cut off and a click did not
    /// reach it.
    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn the_message_field_has_room_for_its_line(cx: &mut gpui::TestAppContext) {
        let window = cx.add_window(|_, cx| super::StashDialog::new("main".into(), Vec::new(), cx));
        let dialog = window.root(cx).unwrap();
        let cx = gpui::VisualTestContext::from_window(window.into(), cx).into_mut();
        cx.simulate_resize(gpui::size(gpui::px(600.), gpui::px(400.)));
        cx.run_until_parked();
        let (_, height) = dialog.read_with(cx, |d, cx| d.field().read(cx).painted_size());
        assert!(height >= 18., "{height} px");
    }
}

impl StashView {
    /// A popup listing `stashes`, newest first.
    /// The newest stash is selected when there is one, so Enter applies it right away, as the
    /// reference selects it when Unstash opens (SPEC-0106 v4 behaviour 15; before, Enter made a new stash).
    pub fn new(stashes: Vec<Stash>, cx: &mut Context<Self>) -> Self {
        Self {
            selected: first_selection(stashes.len()),
            stashes,
            focus: cx.focus_handle(),
        }
    }

    /// Focus handle of the popup.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The rows as shown: the commands, then each stash's message.
    pub fn rows(&self) -> Vec<String> {
        commands()
            .into_iter()
            .map(String::from)
            .chain(self.stashes.iter().map(|s| s.message.clone()))
            .collect()
    }

    /// Selects row `i`.
    pub fn select(&mut self, i: usize, cx: &mut Context<Self>) {
        self.selected = i.min(COMMANDS + self.stashes.len() - 1);
        cx.notify();
    }

    /// Enter on a command stashes; on a stash it applies it, with `pop` it pops it.
    pub fn choose(&mut self, pop: bool, cx: &mut Context<Self>) {
        match self.selected.checked_sub(COMMANDS) {
            None => cx.emit(StashEvent::Push(self.selected == 1)),
            Some(i) => cx.emit(StashEvent::Apply(i, pop)),
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let n = COMMANDS + self.stashes.len();
        // The first and the last row (`SPEC-0275` v19 behaviour 47).
        if let Some(to) = crate::list_nav::edge(k, n) {
            self.selected = to;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match k.key.as_str() {
            "down" => self.selected = (self.selected + 1) % n,
            "up" => self.selected = (self.selected + n - 1) % n,
            "enter" => self.choose(k.modifiers.shift, cx),
            "d" if k.modifiers.platform || k.modifiers.control => {
                if let Some(i) = self.selected.checked_sub(COMMANDS) {
                    cx.emit(StashEvent::Show(i));
                }
            }
            "delete" | "backspace" => {
                if let Some(i) = self.selected.checked_sub(COMMANDS) {
                    cx.emit(StashEvent::Drop(i));
                }
            }
            "escape" => cx.emit(StashEvent::Close),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for StashView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let selected = self.selected;
        let row = |i: usize, text: String| {
            div()
                .id(("stash-row", i))
                .h(px(26.))
                .mx_1()
                .px_2()
                .flex()
                .items_center()
                .rounded(px(4.))
                .overflow_hidden()
                .whitespace_nowrap()
                .when(i == selected, |d| d.bg(c(p.tree_selection)))
                .when(i != selected, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                // A long message shows that it goes on.
                .child(div().flex_1().min_w_0().truncate().child(text))
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    this.selected = i;
                    this.choose(false, cx);
                }))
        };
        div()
            .id("stash-popup")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .w(crate::vcs_ops_view::fitting(460., window))
            .py_1()
            .bg(c(p.island))
            .border_1()
            .border_color(c(p.separator))
            .rounded(px(8.))
            .shadow_lg()
            .children(
                commands()
                    .into_iter()
                    .enumerate()
                    .map(|(i, t)| row(i, t.into())),
            )
            .child(
                div()
                    .px_3()
                    .pt_2()
                    .pb_1()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(crate::vcs_ops_model::keys(
                        &if self.stashes.is_empty() {
                            protected!("git-asks-stash-none")
                        } else {
                            protected!("git-asks-stash-keys")
                        },
                        cfg!(target_os = "macos"),
                    )),
            )
            .children(
                self.stashes
                    .iter()
                    .enumerate()
                    .map(|(k, s)| row(k + COMMANDS, s.message.clone())),
            )
    }
}

/// What the stash dialog asks the workbench to do (`SPEC-0106` v3 behaviour 14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StashDialogEvent {
    /// Stash the local changes with these options.
    Stash(ferris_idea_vcs::StashOptions),
    /// Close without stashing.
    Close,
}

/// Stash Changes: a message with the earlier messages on ↑/↓, "Keep index" (⌥K) and "Include
/// untracked files" (⌥U) (`SPEC-0106` v3 behaviour 14, OBS-0022 L14).
pub struct StashDialog {
    message: gpui::Entity<crate::EditorView>,
    branch: String,
    history: Vec<String>,
    /// Position in `history` while browsing it with ↑/↓.
    at: Option<usize>,
    keep_index: bool,
    include_untracked: bool,
}

impl EventEmitter<StashDialogEvent> for StashDialog {}

impl StashDialog {
    /// The dialog for the current `branch`, with earlier messages, newest first.
    pub fn new(branch: String, history: Vec<String>, cx: &mut Context<Self>) -> Self {
        Self {
            message: cx.new(crate::EditorView::field),
            branch,
            history,
            at: None,
            keep_index: false,
            include_untracked: false,
        }
    }

    /// Focus handle of the message field.
    pub fn focus(&self, cx: &gpui::App) -> FocusHandle {
        self.message.read(cx).focus()
    }

    /// The message field (edit actions of the menu bar go here, OBS-0022 L23).
    pub fn field(&self) -> gpui::Entity<crate::EditorView> {
        self.message.clone()
    }

    /// The options as chosen.
    pub fn options(&self, cx: &gpui::App) -> ferris_idea_vcs::StashOptions {
        let text = self.message.read(cx).state.buffer.text().trim().to_owned();
        ferris_idea_vcs::StashOptions {
            message: (!text.is_empty()).then_some(text),
            include_untracked: self.include_untracked,
            keep_index: self.keep_index,
        }
    }

    /// Sets the message (self-test).
    pub fn set_message(&mut self, text: &str, cx: &mut Context<Self>) {
        self.message.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// Switches "Keep index" (⌥K).
    pub fn toggle_keep_index(&mut self, cx: &mut Context<Self>) {
        self.keep_index = !self.keep_index;
        cx.notify();
    }

    /// Switches "Include untracked files" (⌥U).
    pub fn toggle_untracked(&mut self, cx: &mut Context<Self>) {
        self.include_untracked = !self.include_untracked;
        cx.notify();
    }

    /// ↑ goes to an older message, ↓ to a newer one and finally back to an empty field.
    pub fn browse_history(&mut self, older: bool, cx: &mut Context<Self>) {
        if self.history.is_empty() {
            return;
        }
        self.at = match (self.at, older) {
            (None, true) => Some(0),
            (Some(i), true) => Some((i + 1).min(self.history.len() - 1)),
            (Some(0), false) | (None, false) => None,
            (Some(i), false) => Some(i - 1),
        };
        let text = self.at.map(|i| self.history[i].clone()).unwrap_or_default();
        self.message.update(cx, |f, cx| f.set_text(&text, cx));
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let alt = k.modifiers.alt && !k.modifiers.platform && !k.modifiers.control;
        match k.key.as_str() {
            "enter" if !k.modifiers.shift => cx.emit(StashDialogEvent::Stash(self.options(cx))),
            "escape" => cx.emit(StashDialogEvent::Close),
            "up" => self.browse_history(true, cx),
            "down" => self.browse_history(false, cx),
            "k" if alt => self.toggle_keep_index(cx),
            "u" if alt => self.toggle_untracked(cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for StashDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let check = |on: bool| if on { "☑" } else { "☐" };
        div()
            .id("stash-dialog")
            .occlude()
            .capture_key_down(cx.listener(Self::on_key))
            .w(crate::vcs_ops_view::fitting(480., window))
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .bg(c(p.island))
            .border_1()
            .border_color(c(p.separator))
            .rounded(px(8.))
            .shadow_lg()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(t!("git-ops-stash-title", branch = &self.branch)),
            )
            .child(
                crate::metrics::field_frame().child(
                    div()
                        .relative()
                        .flex_1()
                        // The field needs a height of its own, or its text is cut off.
                        .h(px(18.))
                        .child(crate::field_hint::with_hint(
                            &self.message,
                            t!("git-ops-stash-message"),
                            cx,
                        )),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_4()
                    .gap_y_1()
                    .child(
                        div()
                            .id("stash-keep-index")
                            .max_w_full()
                            .child(format!(
                                "{} {}",
                                check(self.keep_index),
                                keys(&t!("git-ops-stash-index"))
                            ))
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.toggle_keep_index(cx)
                            })),
                    )
                    .child(
                        div()
                            .id("stash-untracked")
                            .max_w_full()
                            .child(format!(
                                "{} {}",
                                check(self.include_untracked),
                                keys(&t!("git-ops-stash-untracked"))
                            ))
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.toggle_untracked(cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(c(p.ui_dim))
                            .child(t!("git-ops-stash-note")),
                    )
                    .child(
                        crate::modal_layer::dialog_button(
                            "stash-cancel",
                            t!("common-cancel"),
                            false,
                        )
                        .on_click(cx.listener(
                            |_, _: &gpui::ClickEvent, _, cx| cx.emit(StashDialogEvent::Close),
                        )),
                    )
                    .child(
                        crate::modal_layer::dialog_button("stash-create", t!("dialog-stash"), true)
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                cx.emit(StashDialogEvent::Stash(this.options(cx)))
                            })),
                    ),
            )
    }
}
