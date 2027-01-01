//! The rows that lower security (`SPEC-0388` behaviours 47, 48, 51 and 52): each carries a badge
//! and the sentence of what it exposes. Switching one on, or taking an address text goes to, asks
//! under the row by a click, a key or a search hit, with the keys on Keep Off; only the person can
//! answer. Switching off and emptying an address ask nothing.

use ferris_idea_containers::devcontainer::Switches;
use ferris_idea_core::advanced_settings::{self, Value};
use ferris_idea_core::{IdeSettings, KeyboardApproval};
use ferris_idea_i18n::{Protected, protected, t};
use gpui::{AnyElement, App, Context, Window, div, prelude::*, px};

use super::ai_sessions_section::APPROVAL_ROW;
use super::rights_page::{MCP_HTTP_ROW, WINDOW_ROW};
use super::{
    AI_COMPLETION_ENDPOINT, AI_ENDPOINT, AI_KEY, AI_OPTION_ROWS, SettingsView, ai_saved, key_zones,
};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::settings_model::Page;
use crate::settings_outside::McpHttpProblem;
use crate::settings_rows::label_at;
use crate::workbench_view::c;

/// The setting with the address of problem reports.
pub(super) const REPORT_KEY: &str = "database.report_url";

/// What a question is about.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Door {
    /// An option, off until now.
    Option,
    /// This choice of "Approve with the keyboard".
    Approval(KeyboardApproval),
    /// This address, typed into the field of the row.
    Address {
        address: String,
        /// The typed API key is stored for it too.
        key: bool,
        /// The dialog closes once every field is applied.
        close: bool,
    },
}

/// The question a row of the page shown asks, and whether Turn On has the keys; Keep Off has them
/// first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Asked {
    row: usize,
    door: Door,
    turn_on: bool,
}

/// Whether option `row` of `page` is on and what it exposes, for the options that lower security.
fn option_state(
    ide: &IdeSettings,
    devc: Switches,
    page: Page,
    row: usize,
) -> Option<(bool, Protected)> {
    Some(match (page, row) {
        (Page::Ai, 0) => (ide.ai.enabled, protected!("rights-exposes-ai")),
        (Page::AgentRights, MCP_HTTP_ROW) => (ide.mcp.http, protected!("rights-exposes-mcp-http")),
        (Page::AgentRights, WINDOW_ROW) => {
            (ide.ui.driver.external, protected!("rights-exposes-window"))
        }
        (Page::VersionControl, 1) => (
            ide.vcs.allow_force_push,
            protected!("rights-exposes-force-push"),
        ),
        (Page::VersionControl, 3) => (
            ide.git.ssh.allow_classic_kex_for_azure_devops,
            protected!("rights-exposes-classic-kex"),
        ),
        (Page::VersionControl, 4) => (
            ide.ssh.allow_own_proxy_command,
            protected!("rights-exposes-proxy-command"),
        ),
        (Page::DevContainers, 0) => (devc.debugger, protected!("rights-exposes-ptrace")),
        (Page::DevContainers, 1) => (devc.sudo, protected!("rights-exposes-sudo")),
        _ => return None,
    })
}

/// Why the row is on by default although it lowers security (behaviour 52).
pub(super) fn why_on(page: Page, row: usize) -> Option<Protected> {
    match (page, row) {
        (Page::VersionControl, 1) => Some(protected!("rights-why-force-push")),
        (Page::VersionControl, 3) => Some(protected!("rights-why-classic-kex")),
        _ => None,
    }
}

/// Whether option `row` of `page` is on; `None`: the row is no option that lowers security.
pub(super) fn on(ide: &IdeSettings, devc: Switches, page: Page, row: usize) -> Option<bool> {
    option_state(ide, devc, page, row).map(|(on, _)| on)
}

/// What row `row` of `page` exposes, whether it is on or off; `None`: it does not lower security.
pub(super) fn exposes(
    ide: &IdeSettings,
    devc: Switches,
    page: Page,
    row: usize,
) -> Option<Protected> {
    option_state(ide, devc, page, row)
        .map(|(_, exposes)| exposes)
        .or_else(|| other_exposes(page, row))
}

/// What row `row` exposes when it is not an option: a choice or an address.
fn other_exposes(page: Page, row: usize) -> Option<Protected> {
    const ENDPOINT: usize = AI_OPTION_ROWS + AI_ENDPOINT;
    const COMPLETION: usize = AI_OPTION_ROWS + AI_COMPLETION_ENDPOINT;
    match (page, row) {
        (Page::Ai, APPROVAL_ROW) => Some(protected!("rights-approval-exposes")),
        (Page::Ai, ENDPOINT) => Some(protected!("rights-exposes-endpoint")),
        (Page::Ai, COMPLETION) => Some(protected!("rights-exposes-completion-endpoint")),
        _ => None,
    }
}

/// The badge after the label of a row that lowers security (behaviour 47).
pub(super) fn badge(row: usize) -> AnyElement {
    let p = Palette::current();
    let text = protected!("rights-lowers-security").to_string();
    div()
        .flex_none()
        .px_1()
        .rounded(px(4.))
        .border_1()
        .border_color(c(p.ui_muted))
        .text_size(px(12.))
        .text_color(c(p.ui_text))
        .relative()
        .semantics(
            Semantics::new(Role::Label)
                .name(text.clone())
                .test_id(format!("settings-lowers-security-{row}")),
        )
        .child(text)
        .into_any_element()
}

/// The sentence of what a row exposes, at the size of normal text; its sign stays beside it, also
/// when it wraps.
fn sentence(id: String, text: String) -> gpui::Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_none()
                .child(crate::icon_images::icon("status/warning")),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(c(Palette::current().ui_text))
                .relative()
                .semantics(Semantics::new(Role::Status).name(text.clone()).test_id(id))
                .child(text),
        )
}

impl SettingsView {
    /// What row `row` of the page shown exposes, whether it is on or off; `None`: it does not
    /// lower security.
    pub(super) fn row_exposes(&self, row: usize) -> Option<Protected> {
        if self.page == Page::Advanced {
            return (self.advanced_rows().get(row)?.key == REPORT_KEY)
                .then(|| protected!("rights-exposes-report-address"));
        }
        exposes(&self.ide, self.devc_switches, self.page, row)
    }

    /// Under a row that lowers security: its question while it asks, else what it exposes and, for
    /// one that is on by default, why (behaviours 47, 48 and 52).
    pub(super) fn exposing_lines(&self, row: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(question) = self.exposure_question(row, cx) {
            return Some(question);
        }
        let exposes = self.row_exposes(row)?.to_string();
        let why = why_on(self.page, row).map(|w| {
            let text = w.to_string();
            div()
                .relative()
                .semantics(
                    Semantics::new(Role::Status)
                        .name(text.clone())
                        .test_id(format!("settings-why-on-{row}")),
                )
                .child(text)
        });
        Some(
            div()
                .w_full()
                .pl(px(30.))
                .pr_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(sentence(format!("settings-exposes-{row}"), exposes))
                .children(why)
                .into_any_element(),
        )
    }

    /// The address typed into AI field `i` that code or questions would newly go to. Emptying it
    /// opens nothing, and nothing is ever sent to one that is refused (`SPEC-0138` v10
    /// behaviour 14e).
    fn new_ai_address(&self, i: usize, cx: &App) -> Option<String> {
        if !matches!(i, AI_ENDPOINT | AI_COMPLETION_ENDPOINT) {
            return None;
        }
        let text = self.ai_fields[i].read(cx).state.buffer.text();
        let address = text.trim();
        (!address.is_empty()
            && address != ai_saved(&self.ide.ai, i).trim()
            && ferris_idea_ai::plain_http_refusal(address).is_none())
        .then(|| address.to_owned())
    }

    /// Applies the AI fields `which`; a new address among them asks in its row first and nothing is
    /// applied yet. `close`: the dialog closes when all of them are applied.
    pub(super) fn apply_ai_or_ask(
        &mut self,
        which: &[usize],
        close: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let new = (which.iter()).find_map(|i| self.new_ai_address(*i, cx).map(|a| (*i, a)));
        let Some((i, address)) = new else {
            self.apply_ai_fields(which, None, cx);
            return false;
        };
        if self.page != Page::Ai {
            self.show(Page::Ai, cx);
        }
        let key = i == AI_ENDPOINT && which.contains(&AI_KEY) && self.ai_field_changed(AI_KEY, cx);
        self.ask_address(
            AI_OPTION_ROWS + i,
            Door::Address {
                address,
                key,
                close,
            },
            window,
            cx,
        );
        true
    }

    /// The address of problem reports typed into the field of Advanced Settings asks before it is
    /// taken; `false`: it opens nothing new.
    pub(super) fn asks_before_report_address(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let address = text.trim();
        // Without an address or with "off" nothing goes anywhere the person did not choose.
        if matches!(address, "" | "off") || address == self.ide.database.report_url.trim() {
            return false;
        }
        let door = Door::Address {
            address: address.to_owned(),
            key: false,
            close: false,
        };
        self.advanced_editing = None;
        let row = self.report_row(cx);
        self.ask_address(row, door, window, cx);
        true
    }

    /// The row of the address of problem reports, shown again when the page's own search hides it.
    pub(super) fn report_row(&mut self, cx: &mut Context<Self>) -> usize {
        let at = |v: &Self| v.advanced_rows().iter().position(|a| a.key == REPORT_KEY);
        if at(self).is_none() {
            self.advanced_query.clear();
            self.advanced_modified_only = false;
            self.advanced_search.update(cx, |f, cx| f.set_text("", cx));
        }
        at(self).unwrap_or(0)
    }

    fn ask_address(&mut self, row: usize, door: Door, window: &mut Window, cx: &mut Context<Self>) {
        self.give_page_keys(row, window, cx);
        self.exposure_asked = Some(Asked {
            row,
            door,
            turn_on: false,
        });
        self.reveal_row.set(true);
        cx.notify();
    }

    /// The person types on in a field whose address is asked about: the question is over.
    pub(super) fn field_typed(&mut self, field: &gpui::Entity<crate::EditorView>, cx: &App) {
        let Some(Asked {
            row,
            door: Door::Address { address, .. },
            ..
        }) = &self.exposure_asked
        else {
            return;
        };
        let asked = match self.page {
            Page::Ai => row
                .checked_sub(AI_OPTION_ROWS)
                .and_then(|i| self.ai_fields.get(i)),
            _ => Some(&self.advanced_field),
        };
        if asked == Some(field) && field.read(cx).state.buffer.text().trim() != address {
            self.exposure_asked = None;
        }
    }

    fn exposing(&self, row: usize) -> Option<(bool, Protected)> {
        // Without a project the switches of Dev Containers say so instead.
        if self.page == Page::DevContainers && self.root.is_none() {
            return None;
        }
        option_state(&self.ide, self.devc_switches, self.page, row)
    }

    /// The selected option is about to switch; `true`: it lowers security and its row asks first.
    pub(super) fn asks_before_exposing(&mut self) -> bool {
        let row = self.selected;
        if !self.exposing(row).is_some_and(|(on, _)| !on) {
            return false;
        }
        // Pressed again, the row keeps asking: only its answer switches.
        if self.exposure_asked.as_ref().is_none_or(|a| a.row != row) {
            self.exposure_asked = Some(Asked {
                row,
                door: Door::Option,
                turn_on: false,
            });
            self.reveal_row.set(true);
        }
        true
    }

    /// "Approve with the keyboard" asks before `k` is chosen.
    pub(super) fn ask_approval(&mut self, k: KeyboardApproval) {
        self.exposure_asked = Some(Asked {
            row: APPROVAL_ROW,
            door: Door::Approval(k),
            turn_on: false,
        });
    }

    /// The question's answers have the keys, not the row.
    pub(super) fn exposure_answers_have_keys(&self) -> bool {
        (self.exposure_asked.as_ref()).is_some_and(|a| a.row == self.selected)
    }

    fn answer_exposure(&mut self, turn_on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asked) = self.exposure_asked.take() else {
            return;
        };
        if !turn_on {
            return;
        }
        match asked.door {
            Door::Option => {}
            Door::Approval(k) => return self.approve_with(k, cx),
            Door::Address {
                address,
                key,
                close,
            } => return self.take_address(asked.row, &address, (key, close), window, cx),
        }
        // Somebody else may have switched it on meanwhile.
        if self.exposing(asked.row).is_some_and(|(on, _)| !on) {
            let before = self.ide.clone();
            self.selected = asked.row;
            self.switch_now(cx);
            // The status line repeats what is exposed; a switch that failed says why instead.
            if let Some((true, exposes)) = self.exposing(asked.row) {
                let said = protected!(
                    "rights-is-on",
                    setting = label_at(self.page, asked.row),
                    exposes = &exposes
                );
                if self.page == Page::DevContainers {
                    self.say_beside_undo(said.to_string());
                } else {
                    self.say_of_change(&before, said.to_string());
                }
            }
        }
    }

    /// The person said yes to `address` in the question of row `row`: exactly this one is taken.
    fn take_address(
        &mut self,
        row: usize,
        address: &str,
        (key, close): (bool, bool),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(said) = self.exposes_address(row, address, key) else {
            return;
        };
        if self.page == Page::Advanced {
            let before = self.ide.clone();
            let mut next = before.clone();
            let set = advanced_settings::find(REPORT_KEY)
                .map(|a| a.set(&mut next, Value::Text(address.to_owned())));
            if let Some(Err(e)) = set {
                self.tell(Err(e));
                return;
            }
            self.change_ide(|s| *s = next, cx);
            self.say_of_change(&before, said);
            return;
        }
        let i = row - AI_OPTION_ROWS;
        if self.new_ai_address(i, cx).as_deref() != Some(address) {
            return;
        }
        let which: &[usize] = if key { &[AI_ENDPOINT, AI_KEY] } else { &[i] };
        self.apply_ai_fields(which, Some(said), cx);
        // The Apply pressed was the key's: its row has the keys (`SPEC-0138` v7 behaviour 13g).
        if key {
            self.selected = AI_OPTION_ROWS + AI_KEY;
        }
        if close {
            self.apply_and_close(window, cx);
        }
    }

    /// The sentence of the question about `address`, which it names in full.
    fn exposes_address(&self, row: usize, address: &str, key: bool) -> Option<String> {
        let exposes = if key {
            protected!("rights-exposes-endpoint-key")
        } else {
            self.row_exposes(row)?
        };
        Some(
            protected!(
                "rights-exposes-at",
                exposes = &exposes,
                address = address.to_owned()
            )
            .to_string(),
        )
    }

    /// A key while the selected row asks; `false`: it is not the question's.
    pub(super) fn exposure_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.covered() || !self.exposure_answers_have_keys() {
            return false;
        }
        let Some(asked) = &mut self.exposure_asked else {
            return false;
        };
        match key {
            "left" => asked.turn_on = false,
            "right" => asked.turn_on = true,
            "enter" | "space" => {
                let turn_on = asked.turn_on;
                if turn_on && self.not_the_persons_key() {
                    return true;
                }
                self.answer_exposure(turn_on, window, cx);
            }
            "escape" => self.answer_exposure(false, window, cx),
            // The row is left: nothing was switched.
            "up" | "down" => {
                self.exposure_asked = None;
                return false;
            }
            _ => return false,
        }
        true
    }

    /// The question under row `row` while it waits for its answer.
    fn exposure_question(&self, row: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        const IDS: [&str; 3] = [
            "settings-exposes",
            "settings-exposes-keep",
            "settings-exposes-turn-on",
        ];
        let asked = self.exposure_asked.clone().filter(|a| a.row == row)?;
        let (ids, exposes, keep, turn_on) = match &asked.door {
            Door::Approval(k) => (
                [
                    "settings-ai-approval-exposes",
                    "settings-ai-approval-keep",
                    "settings-ai-approval-turn-on",
                ],
                protected!("rights-approval-exposes").to_string(),
                protected!("rights-keep-off"),
                protected!(
                    "rights-turn-on",
                    choice = &super::ai_sessions_section::approval_shown(*k)
                ),
            ),
            Door::Option => (
                IDS,
                self.exposing(row)?.1.to_string(),
                protected!("rights-keep-off"),
                protected!("rights-turn-on-now"),
            ),
            Door::Address { address, key, .. } => (
                IDS,
                self.exposes_address(row, address, *key)?,
                protected!("rights-not-this-address"),
                protected!("rights-use-this-address"),
            ),
        };
        let keys = self.exposure_answers_have_keys() && self.key_zone() == key_zones::KeyZone::Page;
        let button = |id: &'static str, label: String, turn_on: bool| {
            let on = keys && asked.turn_on == turn_on;
            let answered = asked.clone();
            let node = Semantics::new(Role::Button)
                .name(label.clone())
                .test_id(id)
                .focused(on)
                .action(AxAction::Click);
            crate::metrics::button(id, label, false)
                .flex_none()
                .relative()
                .when(on, |d| d.child(key_zones::focus_outline()))
                .semantics(if turn_on {
                    node.effects(&[Effect::Trust]).reserved(Reserved::Settings)
                } else {
                    node.effects(&[Effect::None])
                })
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    // No click of a program lowers security, as no key of one does.
                    if turn_on && crate::semantics::is_synthesized() {
                        this.tell(Ok(protected!("rights-ai-person-only").into()));
                        cx.notify();
                        return;
                    }
                    this.give_page_keys(row, window, cx);
                    // Going to its row from another one ends an open question; this one is answered.
                    this.exposure_asked = Some(answered.clone());
                    this.answer_exposure(turn_on, window, cx);
                    cx.notify();
                }))
        };
        Some(
            div()
                .relative()
                .when(keys, |d| {
                    d.child(key_zones::question_in_view(
                        self.reveal_row.clone(),
                        self.question_place.clone(),
                        self.page_scroll.clone(),
                    ))
                })
                .px_2()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(sentence(ids[0].into(), exposes))
                .children(crate::language::own_words().map(|line| line.w_full()))
                .child(button(ids[1], keep.to_string(), false))
                .child(button(ids[2], turn_on.to_string(), true))
                .into_any_element(),
        )
    }

    /// Why MCP over HTTP is switched on and does not run.
    pub(super) fn mcp_http_problem(&self, cx: &gpui::App) -> Option<String> {
        let why = cx.try_global::<McpHttpProblem>()?.0.as_ref()?;
        self.ide
            .mcp
            .http
            .then(|| t!("settings-mcp-http-failed", reason = why))
    }

    /// The line under the row of MCP over HTTP that says so.
    pub(super) fn mcp_http_problem_line(&self, cx: &gpui::App) -> Option<AnyElement> {
        let text = self.mcp_http_problem(cx)?;
        let p = Palette::current();
        Some(
            div()
                .pl(px(30.))
                .pr_2()
                .flex()
                .items_center()
                .gap_2()
                .text_color(c(p.error_text))
                .child(crate::icon_images::icon("status/error"))
                .child(
                    div()
                        .min_w_0()
                        .relative()
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(text.clone())
                                .test_id("settings-mcp-http-problem"),
                        )
                        .child(text),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: [Page; 4] = [
        Page::Ai,
        Page::AgentRights,
        Page::VersionControl,
        Page::DevContainers,
    ];

    #[test]
    fn only_force_push_and_the_classical_exchange_are_on_by_default() {
        let ide = IdeSettings::default();
        let mut on = Vec::new();
        let mut all = 0;
        for page in PAGES {
            for row in 0..40 {
                if let Some((is_on, exposes)) = option_state(&ide, Switches::default(), page, row) {
                    all += 1;
                    assert!(exposes.as_str().starts_with("Exposes: "), "{exposes}");
                    if is_on {
                        on.push((page, row));
                    }
                }
            }
        }
        assert_eq!(all, 8);
        assert_eq!(on, [(Page::VersionControl, 1), (Page::VersionControl, 3)]);
        // Both say why, and no other row does (behaviour 52).
        for page in PAGES {
            for row in 0..40 {
                assert_eq!(why_on(page, row).is_some(), on.contains(&(page, row)));
            }
        }
    }

    #[test]
    fn every_guarded_option_asks() {
        for page in PAGES {
            // A right of agents is no option: nothing is granted there.
            let options = crate::settings_rows::of(page)
                .filter(|r| r.guarded && (page, r.keys.len()) != (Page::AgentRights, 0));
            for r in options {
                let row = r.at.unwrap();
                // The registries: adding one is an act of its own.
                if (page, row) == (Page::DevContainers, 2) {
                    continue;
                }
                let option =
                    option_state(&IdeSettings::default(), Switches::default(), page, row).is_some();
                assert!(
                    option || other_exposes(page, row).is_some(),
                    "{page:?} {row}"
                );
            }
        }
    }
}
