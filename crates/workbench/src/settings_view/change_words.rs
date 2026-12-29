//! A change of the settings in words with both values (`SPEC-0388` behaviour 18): "Font size is now
//! 14 (was 13)". Every value of [`IdeSettings`] has a label here; a test fails for a new one
//! without. The words of a choice are those its row shows.

use std::collections::BTreeMap;

use ferris_idea_core::{CODE_STYLE_LANGUAGES, IdeSettings, advanced_settings};
use serde_json::Value;

/// The label of every setting by its key in `settings.toml`, in the order they are named.
const LABELS: &[(&str, &str)] = &[
    ("appearance.theme", "Theme"),
    ("appearance.dark_theme", "Theme while the system is dark"),
    ("appearance.light_theme", "Theme while the system is light"),
    ("appearance.sync_with_os", "Sync with OS"),
    ("appearance.editor_scheme", "Editor color scheme"),
    ("appearance.compact_mode", "Compact mode"),
    ("appearance.startup_animation", "Startup animation"),
    ("appearance.button_names", "Button Names"),
    ("appearance.language", "Language"),
    ("appearance.focus_line", "Focused area in the status bar"),
    (
        "appearance.success_notes",
        "Success messages in the status bar",
    ),
    ("appearance.ide_zoom", "Interface zoom"),
    ("system.confirm_quit", "Confirm before quitting"),
    (
        "system.reopen_last_project",
        "Reopen the last project at start-up",
    ),
    (
        "system.save_on_frame_deactivation",
        "Save files when the window loses the focus",
    ),
    (
        "notifications.log_info",
        "Keep informational notes in the Notifications tool window",
    ),
    ("editor.font_family", "Font"),
    ("editor.font_size", "Font size"),
    ("editor.line_spacing", "Line spacing"),
    ("editor.ligatures", "Enable ligatures"),
    (
        "editor.strip_trailing_spaces",
        "Remove trailing spaces on save",
    ),
    (
        "editor.ensure_line_break_at_end",
        "Ensure every saved file ends with a line break",
    ),
    (
        "editor.semantic_highlighting",
        "Semantic highlighting from the language server",
    ),
    ("editor.parameter_hints", "Show parameter name hints"),
    ("editor.usage_counts", "Show usages of declarations"),
    (
        "editor.usage_counts_above",
        "Show usages above the declaration",
    ),
    ("editor.code_authors", "Show code author"),
    (
        "editor.highlight_usages_at_caret",
        "Highlight usages of the symbol at the caret",
    ),
    (
        "editor.fold_one_line_methods",
        "Fold one-line methods when a file opens",
    ),
    (
        "editor.fold_imports",
        "Fold the imports of Java and Kotlin files when a file opens",
    ),
    (
        "editor.config_values",
        "Show configuration values in place of ${…} placeholders",
    ),
    ("editor.folding_arrows", "Show code folding arrows"),
    ("editor.spelling_dictionary", "Spelling dictionary"),
    ("editor.tabs.placement", "Tab placement"),
    ("editor.tabs.rows", "Tabs that do not fit"),
    ("editor.tabs.pinned_row", "Pinned tabs in a separate row"),
    ("editor.tabs.show_icon", "Show file icon"),
    ("editor.tabs.show_extension", "Show file extension"),
    (
        "editor.tabs.show_folder_for_equal_names",
        "Show the folder for equal names",
    ),
    ("editor.tabs.mark_modified", "Mark modified tabs with *"),
    ("editor.tabs.path_tooltip", "Show the full path on hover"),
    ("editor.tabs.close_button", "Close button position"),
    ("editor.tabs.close_button_on_all", "Close button on"),
    (
        "editor.tabs.sort_alphabetically",
        "Sort tabs alphabetically",
    ),
    ("editor.tabs.open_at_end", "Open new tabs at the end"),
    ("editor.tabs.preview_tab", "Preview tab"),
    ("editor.tabs.limit", "Tab limit"),
    ("editor.tabs.limit_rule", "When the limit is reached"),
    (
        "editor.tabs.activate_on_close",
        "When the active tab closes, activate",
    ),
    ("editor.grammar.commit_messages", "Commit messages"),
    ("code_style.right_margin", "Hard wrap at"),
    (
        "code_style.show_right_margin",
        "Show the right margin in the editor",
    ),
    ("vcs.update_method", "Update method"),
    ("vcs.allow_force_push", "Allow force push (with lease)"),
    ("vcs.protected_branches", "Protected branches"),
    (
        "git.ssh.allowClassicKexForAzureDevOps",
        "Allow a classical SSH key exchange for Azure DevOps",
    ),
    (
        "ssh.allowOwnProxyCommand",
        "Allow a ProxyCommand from the SSH configuration",
    ),
    ("terminal.shell", "Shell path"),
    ("ai.enabled", "Use AI features"),
    ("ai.subscription", "Chat uses"),
    ("ai.claude_backend", "Connect with"),
    ("ai.model", "Model"),
    ("ai.endpoint", "Endpoint"),
    ("ai.inline_completion", "Suggest code at the caret"),
    ("ai.completion_api", "Request style"),
    ("ai.completion_model", "Completion model"),
    ("ai.completion_endpoint", "Completion endpoint"),
    ("ai.claude_plan_mode", "On the plan, Claude Code runs"),
    (
        "ai.claude_plan_max_sessions",
        "Claude sessions at once on the plan",
    ),
    ("ai.claude_program", "Claude Code program"),
    ("ai.terminal_lines", "Terminal lines to attach"),
    (
        "ai.sessions.notify_needs_me",
        "Notify when a session needs me",
    ),
    ("ai.sessions.notify_turn_end", "Notify when a turn ends"),
    ("ai.sessions.keyboard_approval", "Approve with the keyboard"),
    (
        "ai.sessions.no_sign_of_life_secs",
        "Show No sign of life after",
    ),
    ("mcp.http", "Serve MCP to local agents over HTTP"),
    (
        "ui.driver.external",
        "Allow agents and scripts to operate the window",
    ),
    (
        "project_view.compact_middle_packages",
        "Compact middle packages in the project tree",
    ),
    ("ai.attachment_chars", "Largest chat attachment"),
    (
        "database.report_url",
        "Address for database problem reports",
    ),
];

/// What a value is called where its row does not show it as it is stored.
const WORDS: &[(&str, &str, &str)] = &[
    ("appearance.editor_scheme", "", "Same as theme"),
    ("editor.folding_arrows", "always", "always"),
    ("editor.folding_arrows", "hover", "on hover"),
    ("editor.tabs.placement", "top", "Top"),
    ("editor.tabs.placement", "none", "None"),
    ("editor.tabs.rows", "scroll", "One row, scrolling"),
    ("editor.tabs.rows", "squeeze", "One row, squeezed"),
    ("editor.tabs.rows", "wrap", "Multiple rows"),
    ("editor.tabs.close_button", "right", "Right"),
    ("editor.tabs.close_button", "left", "Left"),
    ("editor.tabs.close_button", "none", "None"),
    ("editor.tabs.close_button_on_all", "true", "Every tab"),
    (
        "editor.tabs.close_button_on_all",
        "false",
        "Active and hovered tab",
    ),
    (
        "editor.tabs.limit_rule",
        "close_unchanged",
        "Close unchanged",
    ),
    (
        "editor.tabs.limit_rule",
        "close_unused",
        "Close unused (saved first)",
    ),
    (
        "editor.tabs.activate_on_close",
        "recent",
        "Most recently opened",
    ),
    (
        "editor.tabs.activate_on_close",
        "left",
        "The tab on the left",
    ),
    (
        "editor.tabs.activate_on_close",
        "right",
        "The tab on the right",
    ),
    ("vcs.update_method", "merge", "Merge"),
    ("vcs.update_method", "rebase", "Rebase"),
    ("ai.claude_backend", "plan", "My Claude plan"),
    ("ai.claude_backend", "api_key", "Anthropic API key"),
    ("ai.subscription", "", "an API"),
    ("ai.completion_api", "chat", "Chat"),
    ("ai.completion_api", "fim", "Fill in the middle"),
    ("ai.sessions.keyboard_approval", "pointer", "Pointer only"),
    (
        "ai.sessions.keyboard_approval",
        "space_twice",
        "Space twice",
    ),
    (
        "ai.sessions.keyboard_approval",
        "system_check",
        "System check",
    ),
];

/// The settings that weaken a protection or let others in: only the person changes them, also by
/// Undo, Reset Page or Revert (`super::options::user_only`).
const GUARDED: [&str; 5] = [
    "git.ssh.allowClassicKexForAzureDevOps",
    "ssh.allowOwnProxyCommand",
    "mcp.http",
    "ui.driver.external",
    "ai.sessions.keyboard_approval",
];

/// The label of `key`; the keys of one language or file type name it.
fn label(key: &str) -> Option<String> {
    if let Some(language) = key.strip_prefix("code_style.indents.") {
        return Some(format!("Indentation of {language}"));
    }
    if let Some(rest) = key.strip_prefix("editor.grammar.file_types.") {
        let (file_type, column) = rest.rsplit_once('.')?;
        let what = match column {
            "enabled" => "Checked",
            "comments" => "Comments",
            "documentation" => "Documentation",
            "string_literals" => "String literals",
            _ => return None,
        };
        return Some(format!("Grammar of {file_type}, {what}"));
    }
    if let Some(title) = key.strip_prefix("intentions.disabled.") {
        return Some(format!("Intention “{title}”"));
    }
    LABELS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, l)| (*l).to_owned())
}

/// Every value of `ide` by its key, in words. A value that stands for the default (0, no entry) is
/// the value in effect.
fn values(ide: &IdeSettings) -> BTreeMap<String, String> {
    let mut s = ide.clone();
    s.ai.claude_backend = Some(s.ai.claude_backend());
    s.ai.claude_plan_max_sessions = s.ai.claude_plan_max_sessions();
    s.ai.terminal_lines = ferris_idea_ai::context::terminal_lines(s.ai.terminal_lines);
    s.ai.attachment_chars = advanced_settings::attachment_chars(s.ai.attachment_chars);
    let theme = ferris_idea_ui::theme::ThemeId::from_saved(s.appearance.theme.as_deref());
    s.appearance.theme = Some(theme.name().to_owned());
    for language in CODE_STYLE_LANGUAGES {
        let style = s.code_style.indent_for(language);
        s.code_style.indents.insert(language.to_owned(), style);
    }
    for file_type in ferris_idea_languages::grazie::grammar_file_types() {
        let scope = s.editor.grammar.scope(file_type);
        s.editor
            .grammar
            .file_types
            .insert(file_type.to_owned(), scope);
    }
    let indents = std::mem::take(&mut s.code_style.indents);
    let mut out = BTreeMap::new();
    flatten("", &serde_json::to_value(&s).unwrap_or_default(), &mut out);
    // An answer on record, no setting of its own.
    out.remove("ai.claude_plan_confirmed");
    out.entry("terminal.shell".into())
        .or_insert_with(|| "$SHELL".into());
    for (language, i) in indents {
        let words = if i.use_tabs {
            format!("tabs, {} wide", i.tab)
        } else {
            format!("{} spaces", i.indent)
        };
        out.insert(format!("code_style.indents.{language}"), words);
    }
    out
}

fn flatten(key: &str, value: &Value, out: &mut BTreeMap<String, String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let key = if key.is_empty() {
                    k.clone()
                } else {
                    format!("{key}.{k}")
                };
                flatten(&key, v, out);
            }
        }
        Value::Array(all) => {
            for v in all.iter().filter_map(Value::as_str) {
                out.insert(format!("{key}.{v}"), "off".into());
            }
        }
        v => _ = out.insert(key.to_owned(), words(key, v)),
    }
}

/// A value as its row shows it; a long text is cut.
fn words(key: &str, value: &Value) -> String {
    let raw = match value {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    if let Some((_, _, w)) = WORDS.iter().find(|(k, r, _)| *k == key && *r == raw) {
        return (*w).to_owned();
    }
    match (key, value) {
        (_, Value::Bool(on)) => if *on { "on" } else { "off" }.into(),
        ("appearance.ide_zoom", _) => format!("{raw} %"),
        ("ai.sessions.no_sign_of_life_secs", _) => format!("{raw} s"),
        // An f32 as f64 has digits nobody typed.
        (_, Value::Number(n)) if n.is_f64() => {
            let n = (n.as_f64().unwrap_or_default() * 100.).round() / 100.;
            n.to_string()
        }
        ("appearance.language", _) => crate::language::shown(&raw),
        ("ai.subscription", _) => ferris_idea_ai::subscription::Cli::from_id(&raw)
            .map_or(raw, |cli| cli.name().to_owned()),
        ("editor.spelling_dictionary", _) => {
            use ferris_idea_languages::dictionaries as d;
            let names: Vec<&str> = d::chosen_codes(&raw)
                .into_iter()
                .map(|c| d::entry(c).map_or(c, |e| e.name))
                .collect();
            names.join(", ")
        }
        _ if raw.is_empty() => "empty".into(),
        _ if raw.chars().count() > 48 => {
            format!("{}…", raw.chars().take(47).collect::<String>())
        }
        _ => raw,
    }
}

/// What differs between two settings: key, value before and value now, in the order of the labels.
fn differences(before: &IdeSettings, now: &IdeSettings) -> Vec<(String, String, String)> {
    let (old, new) = (values(before), values(now));
    let keys: std::collections::BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    // Only a disabled intention has no value while it is on.
    let value = |all: &BTreeMap<String, String>, key: &String| {
        all.get(key).cloned().unwrap_or_else(|| "on".into())
    };
    let mut all: Vec<_> = keys
        .into_iter()
        .map(|k| (k.clone(), value(&old, k), value(&new, k)))
        .filter(|(_, a, b)| a != b)
        .collect();
    let at = |key: &str| LABELS.iter().position(|(k, _)| *k == key);
    all.sort_by_key(|(k, _, _)| at(k).unwrap_or(usize::MAX));
    all
}

/// How many settings differ.
pub(super) fn count(before: &IdeSettings, now: &IdeSettings) -> usize {
    differences(before, now).len()
}

/// "1 setting", "3 settings".
pub(super) fn settings_words(n: usize) -> String {
    format!("{n} setting{}", if n == 1 { "" } else { "s" })
}

/// "its default", "their defaults".
pub(super) fn defaults_words(n: usize) -> &'static str {
    if n == 1 {
        "its default"
    } else {
        "their defaults"
    }
}

/// The change from `before` to `now` in words; `None` when no value looks different.
pub(super) fn change(before: &IdeSettings, now: &IdeSettings) -> Option<String> {
    let all = differences(before, now);
    let (key, old, new) = all.first()?;
    let label = label(key).unwrap_or_else(|| key.clone());
    let more = match all.len() - 1 {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    Some(format!("{label} is now {new} (was {old}){more}"))
}

/// Whether going from `from` to `to` changes a setting only the person may change: UI automation
/// must not switch on by Undo what it may not switch on itself.
pub(super) fn guarded(from: &IdeSettings, to: &IdeSettings) -> bool {
    differences(from, to)
        .iter()
        .any(|(key, _, _)| GUARDED.contains(&key.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0388 behaviour 18: a new setting cannot ship without its words, and no label is left
    /// over from a setting that is gone.
    #[test]
    fn every_setting_has_a_label() {
        let mut s = IdeSettings::default();
        s.intentions.set_enabled("Add braces", false);
        let all = values(&s);
        for key in all.keys() {
            assert!(label(key).is_some(), "`{key}` has no label");
        }
        for (key, _) in LABELS {
            assert!(all.contains_key(*key), "`{key}` is no setting");
        }
        for key in GUARDED {
            assert!(all.contains_key(key), "`{key}` is no setting");
        }
    }

    /// The rows of Editor Tabs and this list call a setting and its values the same.
    #[test]
    fn tabs_are_called_as_their_rows() {
        use crate::settings_model::{change_tab_setting, tab_setting_rows};
        let rows = tab_setting_rows(&Default::default()).len();
        for row in 0..rows {
            let before = IdeSettings::default();
            let mut now = before.clone();
            for _ in 0..2 {
                change_tab_setting(&mut now.editor.tabs, row, 1);
                let (drawn, value) = tab_setting_rows(&now.editor.tabs)[row].clone();
                let value = match value.as_str() {
                    "☑" => "on".to_owned(),
                    "☐" => "off".to_owned(),
                    v => v.to_owned(),
                };
                // Two steps bring a switch back.
                let Some(said) = change(&before, &now) else {
                    continue;
                };
                let drawn = drawn.split(" (").next().unwrap_or_default();
                assert!(
                    said.starts_with(&format!("{drawn} is now {value} (was ")),
                    "{said} / {drawn}: {value}"
                );
            }
        }
    }

    #[test]
    fn a_change_names_both_values() {
        let before = IdeSettings::default();
        let said = |f: fn(&mut IdeSettings)| {
            let mut now = before.clone();
            f(&mut now);
            (change(&before, &now), guarded(&before, &now))
        };
        let size = before.editor.font_size;
        assert_eq!(
            said(|s| s.editor.font_size += 1.),
            (
                Some(format!("Font size is now {} (was {size})", size + 1.)),
                false
            )
        );
        assert_eq!(
            said(|s| s.editor.line_spacing = 1.7).0.as_deref(),
            Some("Line spacing is now 1.7 (was 1.2)")
        );
        assert_eq!(
            said(|s| _ = s.intentions.set_enabled("Add braces", false))
                .0
                .as_deref(),
            Some("Intention “Add braces” is now off (was on)")
        );
        assert_eq!(
            said(|s| s.terminal.shell = Some("/bin/zsh".into()))
                .0
                .as_deref(),
            Some("Shell path is now /bin/zsh (was $SHELL)")
        );
        // Several at once: the first by name, the others as a number.
        assert_eq!(
            said(|s| {
                s.ai.subscription = "codex".into();
                s.ai.model = "m".into();
            })
            .0
            .map(|t| t.ends_with("(was an API) and 1 more")),
            Some(true)
        );
        // What only the person may change is known in both directions.
        assert!(said(|s| s.mcp.http = !s.mcp.http).1);
        assert!(said(|s| s.ssh.allow_own_proxy_command = true).1);
        assert!(!said(|s| s.vcs.update_method = ferris_idea_core::UpdateMethod::Rebase).1);
        assert_eq!(said(|_| {}).0, None);
    }
}
