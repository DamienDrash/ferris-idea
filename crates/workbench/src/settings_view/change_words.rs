//! A change of the settings in words with both values (`SPEC-0388` behaviour 18): "Font size is now
//! 14 (was 13)". The labels are those of [`crate::settings_rows`]; a test fails for a value
//! of [`IdeSettings`] without one. The words of a choice are those its row shows.

use ferris_idea_i18n::t;
use std::collections::BTreeMap;

use ferris_idea_core::{CODE_STYLE_LANGUAGES, IdeSettings, advanced_settings};
use serde_json::Value;

use crate::settings_rows;

/// The settings that stand on no row of their own.
// i18n-id: settings-named-*
const UNDRAWN: &[(&str, &str)] = &[
    ("appearance.dark_theme", "settings-named-dark-theme"),
    ("appearance.light_theme", "settings-named-light-theme"),
    ("appearance.focus_line", "settings-named-focus-line"),
    ("appearance.success_notes", "settings-named-success-notes"),
    ("appearance.ide_zoom", "settings-named-zoom"),
    ("editor.spelling_dictionary", "settings-named-dictionary"),
    ("ai.claude_plan_mode", "settings-named-plan-mode"),
    (
        "ai.claude_plan_max_sessions",
        "settings-named-plan-sessions",
    ),
    ("ai.claude_program", "settings-named-claude-program"),
];

/// What a value is called where its row does not show it as it is stored.
// i18n-id: settings-tabs-*
// i18n-protected-id: settings-approve-pointer settings-approve-space-twice settings-approve-system-check
const WORDS: &[(&str, &str, &str)] = &[
    (
        "appearance.editor_scheme",
        "",
        "settings-appearance-scheme-same-as-theme",
    ),
    ("editor.folding_arrows", "always", "settings-arrows-always"),
    ("editor.folding_arrows", "hover", "settings-arrows-hover"),
    ("editor.tabs.placement", "top", "settings-tabs-top"),
    ("editor.tabs.placement", "none", "settings-tabs-none"),
    ("editor.tabs.rows", "scroll", "settings-tabs-scroll"),
    ("editor.tabs.rows", "squeeze", "settings-tabs-squeeze"),
    ("editor.tabs.rows", "wrap", "settings-tabs-wrap"),
    ("editor.tabs.close_button", "right", "settings-tabs-right"),
    ("editor.tabs.close_button", "left", "settings-tabs-left"),
    (
        "editor.tabs.close_button",
        "none",
        "settings-tabs-close-none",
    ),
    (
        "editor.tabs.close_button_on_all",
        "true",
        "settings-tabs-every",
    ),
    (
        "editor.tabs.close_button_on_all",
        "false",
        "settings-tabs-active",
    ),
    (
        "editor.tabs.limit_rule",
        "close_unchanged",
        "settings-tabs-close-unchanged",
    ),
    (
        "editor.tabs.limit_rule",
        "close_unused",
        "settings-tabs-close-unused",
    ),
    (
        "editor.tabs.activate_on_close",
        "recent",
        "settings-tabs-recent",
    ),
    (
        "editor.tabs.activate_on_close",
        "left",
        "settings-tabs-to-left",
    ),
    (
        "editor.tabs.activate_on_close",
        "right",
        "settings-tabs-to-right",
    ),
    ("vcs.update_method", "merge", "settings-update-merge"),
    ("vcs.update_method", "rebase", "settings-update-rebase"),
    ("ai.claude_backend", "plan", "settings-part-my-claude-plan"),
    (
        "ai.claude_backend",
        "api_key",
        "settings-part-anthropic-api-key",
    ),
    ("ai.subscription", "", "settings-named-an-api"),
    ("ai.completion_api", "chat", "settings-request-chat"),
    ("ai.completion_api", "fim", "settings-request-fim"),
    (
        "ai.sessions.keyboard_approval",
        "pointer",
        "settings-approve-pointer",
    ),
    (
        "ai.sessions.keyboard_approval",
        "space_twice",
        "settings-approve-space-twice",
    ),
    (
        "ai.sessions.keyboard_approval",
        "system_check",
        "settings-approve-system-check",
    ),
];

/// The label of `key`; the keys of one language or file type name it.
fn label(key: &str) -> Option<String> {
    if let Some(language) = key.strip_prefix("code_style.indents.") {
        return Some(t!("settings-style-width", language = language));
    }
    if let Some(rest) = key.strip_prefix("editor.grammar.file_types.") {
        let (file_type, column) = rest.rsplit_once('.')?;
        let what = match column {
            "enabled" => t!("settings-part-checked"),
            "comments" => t!("settings-part-comments"),
            "documentation" => t!("settings-part-documentation"),
            "string_literals" => t!("settings-part-string-literals"),
            _ => return None,
        };
        return Some(t!("settings-named-grammar", kind = file_type, what = what));
    }
    if let Some(title) = key.strip_prefix("intentions.disabled.") {
        return Some(t!("settings-named-intention", name = title));
    }
    if key == "preview.enabled" {
        return Some(t!("settings-appearance-previews"));
    }
    if let Some(kind) = key.strip_prefix("preview.") {
        return Some(t!("preview-setting", kind = kind));
    }
    if key == "system.agents_time_cap_offered" {
        return Some(t!("settings-agents-cap-offered"));
    }
    let undrawn = || {
        let row = UNDRAWN.iter().find(|(k, _)| *k == key);
        row.map(|(_, id)| ferris_idea_i18n::message(id))
    };
    settings_rows::by_key(key)
        .map(|r| r.said_shown())
        .or_else(undrawn)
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
            t!("settings-named-indent-tabs", n = i.tab)
        } else {
            t!("settings-named-indent-spaces", n = i.indent)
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
                out.insert(format!("{key}.{v}"), t!("settings-off"));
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
        return if key == "ai.sessions.keyboard_approval" {
            ferris_idea_i18n::protected!(w).into()
        } else {
            ferris_idea_i18n::message(w)
        };
    }
    match (key, value) {
        (_, Value::Bool(true)) => t!("settings-on"),
        (_, Value::Bool(false)) => t!("settings-off"),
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
        _ if raw.is_empty() => t!("settings-named-empty"),
        _ if raw.chars().count() > 48 => {
            format!("{}…", raw.chars().take(47).collect::<String>())
        }
        _ => raw,
    }
}

/// What differs between two settings: key, value before and value now, in the order of the rows.
fn differences(before: &IdeSettings, now: &IdeSettings) -> Vec<(String, String, String)> {
    let (old, new) = (values(before), values(now));
    let keys: std::collections::BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    // Only a disabled intention has no value while it is on.
    let value = |all: &BTreeMap<String, String>, key: &String| {
        all.get(key).cloned().unwrap_or_else(|| t!("settings-on"))
    };
    let mut all: Vec<_> = keys
        .into_iter()
        .map(|k| (k.clone(), value(&old, k), value(&new, k)))
        .filter(|(_, a, b)| a != b)
        .collect();
    let at = |key: &str| {
        settings_rows::rows()
            .iter()
            .position(|r| r.keys.contains(&key))
    };
    all.sort_by_key(|(k, _, _)| at(k).unwrap_or(usize::MAX));
    all
}

/// How many settings differ.
pub(super) fn count(before: &IdeSettings, now: &IdeSettings) -> usize {
    differences(before, now).len()
}

/// The change from `before` to `now` in words; `None` when no value looks different.
pub(super) fn change(before: &IdeSettings, now: &IdeSettings) -> Option<String> {
    let all = differences(before, now);
    let (key, old, new) = all.first()?;
    let label = label(key).unwrap_or_else(|| key.clone());
    let change = t!("settings-change", label = label, new = new, old = old);
    Some(match all.len() - 1 {
        0 => change,
        n => t!("settings-change-more", change = change, n = n),
    })
}

/// Whether going from `from` to `to` changes a setting only the person may change: UI automation
/// must not switch on by Undo what it may not switch on itself.
pub(super) fn guarded(from: &IdeSettings, to: &IdeSettings) -> bool {
    differences(from, to)
        .iter()
        .any(|(key, _, _)| settings_rows::by_key(key).is_some_and(|r| r.guarded))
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
        let rows = settings_rows::rows().iter().flat_map(|r| r.keys);
        for key in rows.chain(UNDRAWN.iter().map(|(k, _)| k)) {
            assert!(all.contains_key(*key), "`{key}` is no setting");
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
