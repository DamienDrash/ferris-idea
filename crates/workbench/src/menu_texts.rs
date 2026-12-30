//! The texts of the menus in the window's language (`SPEC-0369` behaviours 1 to 4). The tables of
//! `ferris_idea_ui::menus` hold the action ids and the English names agents, scripts and Search
//! Everywhere read; what a person sees comes from `menus.ftl`, by the id of the action.

use ferris_idea_i18n as i18n;
use ferris_idea_ui::tool_windows::ToolWindow;

// i18n-id: menu-*

/// `text` in lower case with `-` between its words: `Git.CompareWithBranch` →
/// `git-compare-with-branch`, `Zoom IDE` → `zoom-ide`.
fn words(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            if !out.is_empty() && !out.ends_with('-') {
                out.push('-');
            }
            continue;
        }
        let before = i.checked_sub(1).map(|b| chars[b]);
        let next_is_lower = chars.get(i + 1).is_some_and(char::is_ascii_lowercase);
        if c.is_ascii_uppercase()
            && before.is_some_and(|b| {
                b.is_ascii_alphanumeric() && (!b.is_ascii_uppercase() || next_is_lower)
            })
        {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out.trim_end_matches('-').to_owned()
}

/// The message of the entry of action `id` that is called `english` there. Two actions have
/// another name in a second place.
fn entry_id(id: &str, english: &str) -> String {
    match (id, english) {
        // not-shown: the names in the tables, compared
        ("QuickChangeScheme", "Theme…") => "menu-theme".to_owned(),
        // not-shown: the names in the tables, compared
        ("GotoAction", "Action…") => "menu-navigate-action".to_owned(),
        // Window › Layouts: the entries below a saved layout.
        (_, "Restore" | "Save Changes" | "Apply" | "Rename…" | "Delete…")
            if id.contains("Layout") =>
        {
            format!("menu-layout-{}", words(english))
        }
        _ => format!("menu-{}", words(id)),
    }
}

/// The tool window the entry only names.
fn window(id: &str, english: &str) -> Option<ToolWindow> {
    (ToolWindow::ALL.into_iter()).find(|w| w.action() == id && w.title() == english)
}

/// The name of the entry of action `id` that the tables call `english`. A tool window has the
/// name of its button and its header.
pub fn entry(id: &str, english: &str) -> String {
    match window(id, english) {
        Some(w) => crate::button_names::window_name(w),
        None => i18n::message(&entry_id(id, english)),
    }
}

/// The name of the menu or submenu the tables call `english`.
pub fn group(english: &str) -> String {
    i18n::message(&format!("menu-group-{}", words(english)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_ui::menus::{Entry, MENUS, RUN_WIDGET_MORE, SETTINGS_BUTTON_MENU};
    use ferris_idea_ui::window_layouts::{Arrangement, Layouts, MenuItem};
    use std::collections::BTreeSet;

    type Texts = BTreeSet<(String, String)>;

    /// (message id, English text) of every entry and submenu.
    fn texts(entries: &[Entry], out: &mut Texts) {
        for e in entries {
            match e {
                Entry::Action(label, id) => {
                    if window(id, label).is_none() {
                        out.insert((entry_id(id, label), (*label).to_owned()));
                    }
                }
                Entry::Sub(name, sub) => {
                    out.insert((format!("menu-group-{}", words(name)), (*name).to_owned()));
                    texts(sub, out);
                }
                Entry::Separator => {}
            }
        }
    }

    fn layout_texts(items: &[MenuItem], out: &mut Texts) {
        for i in items {
            match i {
                MenuItem::Action { label, id, .. } => {
                    out.insert((entry_id(id, label), label.clone()));
                }
                // The name is the person's own.
                MenuItem::Sub { items, .. } => layout_texts(items, out),
                MenuItem::Separator => {}
            }
        }
    }

    /// SPEC-0369 behaviours 2 and 3: every name in the tables is the English message of its id, one
    /// text per id, and no message of the menus is left over.
    #[test]
    fn every_name_in_the_tables_is_an_english_message() {
        let mut wanted = Texts::new();
        for (name, entries) in MENUS {
            texts(&[Entry::Sub(name, entries)], &mut wanted);
        }
        texts(RUN_WIDGET_MORE, &mut wanted);
        texts(SETTINGS_BUTTON_MENU, &mut wanted);
        let mut layouts = Layouts::default();
        for name in ["One", "Two"] {
            let shown = Arrangement {
                layout: ferris_idea_ui::tool_windows::Layout::default(),
                shown: Vec::new(),
                active: None,
            };
            layouts.save_new(name, shown).unwrap();
        }
        layout_texts(&layouts.menu(), &mut wanted);
        let english = i18n::Catalog::new("en");
        for (id, text) in &wanted {
            assert_eq!(&english.format(id, &[]), text, "{id}");
        }
        let ids: BTreeSet<&str> = wanted.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids.len(), wanted.len(), "two texts with one id");
        let own = [
            "undo-step",
            "redo-step",
            "about",
            "services",
            "quit",
            "exit",
        ]
        .map(|i| format!("menu-{i}"));
        for id in i18n::syntax::message_ids(i18n::SOURCE) {
            if id.starts_with("menu-") && !own.contains(&id) {
                assert!(ids.contains(id.as_str()), "{id} has no entry any more");
            }
        }
    }

    #[test]
    fn ids_come_from_the_names_of_the_actions() {
        for (action, id) in [
            ("$Undo", "undo"),
            ("Git.CompareWithBranch", "git-compare-with-branch"),
            ("ActivateTODOToolWindow", "activate-todo-tool-window"),
            ("FerrisIDEA.AiChat", "ferris-idea-ai-chat"),
            ("ExpandToLevel1", "expand-to-level1"),
            ("Extract/Introduce", "extract-introduce"),
        ] {
            assert_eq!(words(action), id);
        }
    }
}
