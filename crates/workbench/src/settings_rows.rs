//! The rows of the Settings dialog as data (`SPEC-0388` behaviour 7): where a setting stands, what
//! it is called, which keys of `settings.toml` it writes and whether only the person may change
//! it. The pages draw these labels; the search, the row a search lands on, the status line and the
//! guard of UI automation read the same rows. No second list of labels exists.
//!
//! A test compares the rows with what is drawn, both ways. Scope, help, unit, badges and the
//! question before a risk join the row with the pull requests that draw them.

use std::sync::LazyLock;

use ferris_idea_core::{CODE_STYLE_LANGUAGES, advanced_settings::ADVANCED};
use ferris_idea_i18n::t;
use ferris_idea_ui::theme::ThemeId;

use crate::settings_model::{Page, text_matches};
use crate::settings_view::ai_sessions_section::{
    APPROVAL_ROW, NEEDS_ME_ROW, SILENCE_ROW, TURN_END_ROW,
};
use crate::settings_view::{
    AI_COMPLETION_ENDPOINT, AI_COMPLETION_MODEL, AI_COMPLETION_USES_ROW, AI_ENDPOINT, AI_KEY,
    AI_MODEL, AI_OPTION_ROWS, AI_SERVICE_ROW,
};

/// One setting of the dialog.
#[derive(Debug, Clone, Copy)]
pub struct SettingRow {
    /// The page it stands on.
    pub page: Page,
    /// Its place among the rows the keys go through; `None` for a control the keys do not reach
    /// yet (the section Sessions and agents, the heading over the themes).
    pub at: Option<usize>,
    /// What the page calls it.
    pub label: &'static str,
    /// The keys of `settings.toml` it writes.
    pub keys: &'static [&'static str],
    /// Other words it is found by.
    pub also: &'static [&'static str],
    /// What the status line calls it, where the label needs its page to be understood.
    pub said: &'static str,
    /// It weakens a protection or lets others in: only the person changes it, never UI automation
    /// (`SPEC-0105` v11 behaviour 17).
    pub guarded: bool,
}

const fn row(
    page: Page,
    at: usize,
    label: &'static str,
    keys: &'static [&'static str],
) -> SettingRow {
    SettingRow {
        page,
        at: Some(at),
        label,
        keys,
        also: &[],
        said: label,
        guarded: false,
    }
}

impl SettingRow {
    const fn also(mut self, also: &'static [&'static str]) -> Self {
        self.also = also;
        self
    }

    const fn said(mut self, said: &'static str) -> Self {
        self.said = said;
        self
    }

    const fn guarded(mut self) -> Self {
        self.guarded = true;
        self
    }

    /// The keys of the keyboard do not reach it yet.
    const fn apart(mut self) -> Self {
        self.at = None;
        self
    }

    /// The label in the language of the interface.
    pub fn shown(&self) -> String {
        match self.keys {
            ["appearance.theme"] => t!("settings-appearance-theme"),
            ["appearance.editor_scheme"] => t!("settings-appearance-editor-scheme"),
            ["appearance.sync_with_os"] => t!("settings-appearance-sync-with-os"),
            ["appearance.compact_mode"] => t!("settings-appearance-compact-mode"),
            ["appearance.startup_animation"] => t!("settings-appearance-startup-animation"),
            ["appearance.button_names"] => t!("settings-appearance-button-names"),
            ["appearance.language"] => t!("settings-appearance-language"),
            _ => self.label.to_owned(),
        }
    }

    /// Whether the search text finds the row by its label, in English or the language shown, or by
    /// another word for it.
    pub fn matches(&self, query: &str) -> bool {
        text_matches(self.label, query)
            || self.also.iter().any(|a| text_matches(a, query))
            || text_matches(&self.shown(), query)
    }
}

const THEMES: usize = ThemeId::ALL.len();

/// The settings in the order their pages draw them.
const ROWS: &[SettingRow] = &[
    row(Page::Appearance, 0, "Theme", &["appearance.theme"]).apart(),
    row(
        Page::Appearance,
        THEMES,
        "Editor color scheme",
        &["appearance.editor_scheme"],
    ),
    row(
        Page::Appearance,
        THEMES + 1,
        "Sync with OS",
        &["appearance.sync_with_os"],
    ),
    row(
        Page::Appearance,
        THEMES + 2,
        "Compact mode",
        &["appearance.compact_mode"],
    ),
    row(
        Page::Appearance,
        THEMES + 3,
        "Startup animation",
        &["appearance.startup_animation"],
    ),
    row(
        Page::Appearance,
        THEMES + 4,
        "Button Names",
        &["appearance.button_names"],
    ),
    row(
        Page::Appearance,
        THEMES + 5,
        "Language",
        &["appearance.language"],
    ),
    row(
        Page::SystemSettings,
        0,
        "Confirm before quitting",
        &["system.confirm_quit"],
    ),
    row(
        Page::SystemSettings,
        1,
        "Reopen the last project at start-up",
        &["system.reopen_last_project"],
    ),
    row(
        Page::SystemSettings,
        2,
        "Save files when the window loses the focus",
        &["system.save_on_frame_deactivation"],
    ),
    row(
        Page::Notifications,
        0,
        "Keep informational notes in the Notifications tool window",
        &["notifications.log_info"],
    ),
    row(
        Page::Editor,
        0,
        "Remove trailing spaces on save (not on the caret line)",
        &["editor.strip_trailing_spaces"],
    )
    .said("Remove trailing spaces on save"),
    row(
        Page::Editor,
        1,
        "Ensure every saved file ends with a line break",
        &["editor.ensure_line_break_at_end"],
    ),
    row(
        Page::Editor,
        2,
        "Semantic highlighting from the language server",
        &["editor.semantic_highlighting"],
    ),
    row(
        Page::Editor,
        3,
        "Show parameter name hints",
        &["editor.parameter_hints"],
    ),
    row(
        Page::Editor,
        4,
        "Show usages of declarations",
        &["editor.usage_counts"],
    ),
    row(
        Page::Editor,
        5,
        "Show usages above the declaration (else at the line end)",
        &["editor.usage_counts_above"],
    )
    .said("Show usages above the declaration"),
    row(
        Page::Editor,
        6,
        "Show code author",
        &["editor.code_authors"],
    ),
    // SPEC-0295 behaviour 12.
    row(
        Page::Editor,
        7,
        "Highlight usages of the symbol at the caret",
        &["editor.highlight_usages_at_caret"],
    ),
    row(
        Page::Editor,
        8,
        "Fold one-line methods when a file opens",
        &["editor.fold_one_line_methods"],
    ),
    // SPEC-0083 v4 behaviour 10.
    row(
        Page::Editor,
        9,
        "Fold the imports of Java and Kotlin files when a file opens",
        &["editor.fold_imports"],
    ),
    // SPEC-0115 v5 behaviour 13.
    row(
        Page::Editor,
        10,
        "Show configuration values in place of ${…} placeholders",
        &["editor.config_values"],
    ),
    // Drawn with its value (SPEC-0083 v8 behaviour 22).
    row(
        Page::Editor,
        11,
        "Show code folding arrows",
        &["editor.folding_arrows"],
    )
    .also(&[
        "Show code folding arrows: on hover",
        "Show code folding arrows: always",
    ]),
    row(Page::Font, 0, "Font", &["editor.font_family"]),
    row(Page::Font, 1, "Size", &["editor.font_size"]).said("Font size"),
    row(Page::Font, 2, "Line spacing", &["editor.line_spacing"]),
    row(Page::Font, 3, "Enable ligatures", &["editor.ligatures"]),
    row(
        Page::EditorTabs,
        0,
        "Tab placement",
        &["editor.tabs.placement"],
    ),
    row(
        Page::EditorTabs,
        1,
        "Tabs that do not fit",
        &["editor.tabs.rows"],
    ),
    row(
        Page::EditorTabs,
        2,
        "Pinned tabs in a separate row",
        &["editor.tabs.pinned_row"],
    ),
    row(
        Page::EditorTabs,
        3,
        "Show file icon",
        &["editor.tabs.show_icon"],
    ),
    row(
        Page::EditorTabs,
        4,
        "Show file extension",
        &["editor.tabs.show_extension"],
    ),
    row(
        Page::EditorTabs,
        5,
        "Show the folder for equal names",
        &["editor.tabs.show_folder_for_equal_names"],
    ),
    row(
        Page::EditorTabs,
        6,
        "Mark modified tabs with *",
        &["editor.tabs.mark_modified"],
    ),
    row(
        Page::EditorTabs,
        7,
        "Show the full path on hover",
        &["editor.tabs.path_tooltip"],
    ),
    row(
        Page::EditorTabs,
        8,
        "Close button position",
        &["editor.tabs.close_button"],
    ),
    row(
        Page::EditorTabs,
        9,
        "Close button on",
        &["editor.tabs.close_button_on_all"],
    ),
    row(
        Page::EditorTabs,
        10,
        "Sort tabs alphabetically",
        &["editor.tabs.sort_alphabetically"],
    ),
    row(
        Page::EditorTabs,
        11,
        "Open new tabs at the end",
        &["editor.tabs.open_at_end"],
    ),
    row(
        Page::EditorTabs,
        12,
        "Preview tab (single click in the project tree)",
        &["editor.tabs.preview_tab"],
    )
    .said("Preview tab"),
    row(Page::EditorTabs, 13, "Tab limit", &["editor.tabs.limit"]),
    row(
        Page::EditorTabs,
        14,
        "When the limit is reached",
        &["editor.tabs.limit_rule"],
    ),
    row(
        Page::EditorTabs,
        15,
        "When the active tab closes, activate",
        &["editor.tabs.activate_on_close"],
    ),
    row(
        Page::CodeStyle,
        0,
        "Hard wrap at",
        &["code_style.right_margin"],
    ),
    row(
        Page::CodeStyle,
        1,
        "Show the right margin in the editor",
        &["code_style.show_right_margin"],
    ),
    // A cell of the table.
    row(
        Page::Grammar,
        0,
        "Commit messages",
        &["editor.grammar.commit_messages"],
    )
    .apart(),
    row(
        Page::VersionControl,
        0,
        "Update method",
        &["vcs.update_method"],
    ),
    row(
        Page::VersionControl,
        1,
        "Allow force push (with lease)",
        &["vcs.allow_force_push"],
    ),
    row(
        Page::VersionControl,
        2,
        "Protected branches",
        &["vcs.protected_branches"],
    ),
    // ADR-0025.
    row(
        Page::VersionControl,
        3,
        "Allow a classical SSH key exchange for Azure DevOps",
        &["git.ssh.allowClassicKexForAzureDevOps"],
    )
    .guarded(),
    row(
        Page::VersionControl,
        4,
        "Allow a ProxyCommand from the SSH configuration",
        &["ssh.allowOwnProxyCommand"],
    )
    .guarded(),
    // SPEC-0371 v7; kept in files of their own.
    row(
        Page::DevContainers,
        0,
        "Debugger: add SYS_PTRACE for this project",
        &[],
    )
    .guarded(),
    row(
        Page::DevContainers,
        1,
        "sudo: leave out no-new-privileges for this project",
        &[],
    )
    .guarded(),
    // The first of its list.
    row(Page::DevContainers, 2, "Feature registries", &[]).guarded(),
    // The page is one field: its row has no number the keys count.
    row(Page::Terminal, 0, "Shell path", &["terminal.shell"]),
    row(Page::Ai, 0, "Use AI features", &["ai.enabled"]),
    row(Page::Ai, 7, "Connect with", &["ai.claude_backend"]).also(&[
        "Claude",
        "My Claude plan",
        "Anthropic API key",
    ]),
    row(Page::Ai, 1, "Chat uses", &["ai.subscription"]),
    row(Page::Ai, AI_OPTION_ROWS + AI_MODEL, "Model", &["ai.model"]),
    // It fills in Endpoint.
    row(Page::Ai, AI_SERVICE_ROW, "Service", &[]),
    row(
        Page::Ai,
        AI_OPTION_ROWS + AI_ENDPOINT,
        "Endpoint",
        &["ai.endpoint"],
    ),
    // Kept in the system's keychain.
    row(Page::Ai, AI_OPTION_ROWS + AI_KEY, "API key", &[]),
    row(
        Page::Ai,
        2,
        "Suggest code at the caret",
        &["ai.inline_completion"],
    )
    .also(&["Inline completion"]),
    row(Page::Ai, 8, "Request style", &["ai.completion_api"]),
    row(
        Page::Ai,
        AI_OPTION_ROWS + AI_COMPLETION_MODEL,
        "Completion model",
        &["ai.completion_model"],
    ),
    // It empties Completion endpoint.
    row(Page::Ai, AI_COMPLETION_USES_ROW, "Completion uses", &[]),
    row(
        Page::Ai,
        AI_OPTION_ROWS + AI_COMPLETION_ENDPOINT,
        "Completion endpoint",
        &["ai.completion_endpoint"],
    ),
    row(
        Page::Ai,
        NEEDS_ME_ROW,
        "Notify when a session needs me",
        &["ai.sessions.notify_needs_me"],
    ),
    row(
        Page::Ai,
        TURN_END_ROW,
        "Notify when a turn ends",
        &["ai.sessions.notify_turn_end"],
    ),
    row(
        Page::Ai,
        APPROVAL_ROW,
        "Approve with the keyboard",
        &["ai.sessions.keyboard_approval"],
    )
    .guarded(),
    row(
        Page::Ai,
        SILENCE_ROW,
        "Show No sign of life after",
        &["ai.sessions.no_sign_of_life_secs"],
    ),
    // SPEC-0221.
    row(
        Page::Ai,
        4,
        "Serve MCP to local agents over HTTP",
        &["mcp.http"],
    )
    .guarded(),
    // SPEC-0319.
    row(
        Page::Ai,
        6,
        "Allow agents and scripts to operate the window",
        &["ui.driver.external"],
    )
    .guarded(),
    row(
        Page::Ai,
        5,
        "Terminal lines to attach",
        &["ai.terminal_lines"],
    ),
];

/// Every setting: the themes, the rows, the languages of Code Style and Advanced Settings.
pub fn rows() -> &'static [SettingRow] {
    static ALL: LazyLock<Vec<SettingRow>> = LazyLock::new(|| {
        let themes = ThemeId::ALL
            .iter()
            .enumerate()
            .map(|(i, t)| row(Page::Appearance, i, t.name(), &[]));
        let languages = CODE_STYLE_LANGUAGES
            .into_iter()
            .enumerate()
            .map(|(i, l)| row(Page::CodeStyle, 2 + i, l, &[]));
        let advanced = ADVANCED
            .iter()
            .enumerate()
            .map(|(i, a)| row(Page::Advanced, i, a.label, std::slice::from_ref(&a.key)));
        themes
            .chain(ROWS.iter().copied())
            .chain(languages)
            .chain(advanced)
            .collect()
    });
    &ALL
}

/// The rows of `page`.
pub fn of(page: Page) -> impl Iterator<Item = &'static SettingRow> {
    rows().iter().filter(move |r| r.page == page)
}

/// The row that writes `key`.
pub fn by_key(key: &str) -> Option<&'static SettingRow> {
    rows().iter().find(|r| r.keys.contains(&key))
}

/// The label of the row that writes `key`; the test of the drawn labels fails for a key without
/// one.
pub fn label_of(key: &str) -> &'static str {
    by_key(key).map_or("", |r| r.label)
}

/// The label of row `at` of `page`.
pub fn label_at(page: Page, at: usize) -> &'static str {
    of(page).find(|r| r.at == Some(at)).map_or("", |r| r.label)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0388 behaviour 7: a row has one place, a key one row, and nothing is without a name.
    #[test]
    fn a_setting_has_one_row() {
        for (i, r) in rows().iter().enumerate() {
            assert!(!r.label.is_empty() && !r.said.is_empty(), "{r:?}");
            for other in &rows()[i + 1..] {
                assert!(
                    r.at.is_none() || (r.page, r.at) != (other.page, other.at),
                    "{r:?} and {other:?} on one place"
                );
                assert!(
                    !r.keys.iter().any(|k| other.keys.contains(k)),
                    "{r:?} and {other:?} write one key"
                );
            }
        }
    }

    /// What only the person may switch (`SPEC-0105` v11 behaviour 17), by name: a row that loses
    /// its guard fails here.
    #[test]
    fn the_guarded_rows_are_known() {
        let guarded: Vec<&str> = rows()
            .iter()
            .filter(|r| r.guarded)
            .map(|r| r.label)
            .collect();
        assert_eq!(
            guarded,
            [
                "Allow a classical SSH key exchange for Azure DevOps",
                "Allow a ProxyCommand from the SSH configuration",
                "Debugger: add SYS_PTRACE for this project",
                "sudo: leave out no-new-privileges for this project",
                "Feature registries",
                "Approve with the keyboard",
                "Serve MCP to local agents over HTTP",
                "Allow agents and scripts to operate the window",
            ]
        );
    }
}
