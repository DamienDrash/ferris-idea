//! The window's own actions as capabilities (`SPEC-0361` v4 behaviour 34, ROADMAP M10.2 phase
//! 3): every action of the bundled keymaps that external clients may invoke is a capability
//! `ui.action_<name>`, carried by `ui_command` with `command: invoke` and the action bound. Its
//! effects and rights come from the action's declared effects (`effects_of_action`, through the
//! allow list `invokable`), and it needs the window: headless callers see it listed apart.
//!
//! They are no rows of the snapshot: the set follows the bundled keymaps and the allow list, and
//! each one's contract is that of `ui.command_invoke` without the action argument.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use ferris_idea_core::capability::Capability;
use ferris_idea_uidriver::Effect;
use ferris_idea_uidriver::command::invokable;
use serde_json::{Value, json};

use crate::effects::Change;

/// The start of every window action's id.
pub const PREFIX: &str = "ui.action_";

/// `id` in snake case, the words of an action id split at case changes and at every character
/// that is no letter or digit: `EditorDuplicate` → `editor_duplicate`, `$SelectAll` →
/// `select_all`, `Console.Jdbc.Execute` → `console_jdbc_execute`.
pub fn snake(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            out.push('_');
            continue;
        }
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1).copied();
        let starts_word = c.is_ascii_uppercase()
            && prev.is_some_and(|p| {
                p.is_ascii_lowercase()
                    || p.is_ascii_digit()
                    || p.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase())
            });
        if starts_word {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out.split('_')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

/// What an action with `effects` changes, and the rights it needs beside `ui`.
fn row(effects: &[Effect]) -> (Vec<String>, Vec<String>) {
    let mut changes = BTreeSet::from([Change::Ide.name().to_owned()]);
    let mut rights = vec!["ui".to_owned()];
    for e in effects {
        match e {
            Effect::None => {}
            Effect::Write => {
                changes.insert(Change::Files.name().to_owned());
            }
            _ => {
                changes.insert(Change::Processes.name().to_owned());
            }
        }
        if *e != Effect::None && !rights.iter().any(|r| r == e.name()) {
            rights.push(e.name().to_owned());
        }
    }
    (changes.into_iter().collect(), rights)
}

/// Every window action as a capability, sorted by id; an action whose name another action's
/// already gave is left out (the test names any).
pub fn window_actions() -> &'static [Capability] {
    static ALL: LazyLock<Vec<Capability>> = LazyLock::new(|| {
        let carrier = crate::capabilities::registry()
            .iter()
            .find(|c| c.tool == "ui_command" && c.binds.get("command") == Some(&json!("invoke")))
            .expect("ui_command is split by its command");
        let mut input = carrier.input.clone();
        if let Some(p) = input.get_mut("properties").and_then(Value::as_object_mut) {
            p.remove("action");
        }
        let ids: BTreeSet<String> = [
            ferris_idea_ui::keymap::Keymap::bundled_default(),
            ferris_idea_ui::keymap::Keymap::bundled_macos(),
        ]
        .iter()
        .flat_map(|k| k.actions().map(|(id, _)| id.to_owned()).collect::<Vec<_>>())
        .collect();
        let mut all: BTreeMap<String, Capability> = BTreeMap::new();
        for action in ids {
            let Ok(effects) = invokable(&action) else {
                continue;
            };
            let name = snake(&action);
            if name.is_empty() {
                continue;
            }
            let (changes, rights) = row(&effects);
            let mut binds = carrier.binds.clone();
            binds.insert("action".to_owned(), Value::from(action));
            all.entry(format!("{PREFIX}{name}"))
                .or_insert_with_key(|id| Capability {
                    id: id.clone(),
                    binds,
                    input: input.clone(),
                    changes,
                    rights,
                    aliases: Vec::new(),
                    deprecated: None,
                    ..carrier.clone()
                });
        }
        all.into_values().collect()
    });
    &ALL
}

/// Whether `c` is one of the window's actions, served only while a window is (behaviour 34).
pub fn needs_window(c: &Capability) -> bool {
    c.tool == "ui_command" && c.binds.contains_key("action")
}

/// A window action as `capabilities` lists it apart: id, action, changes and rights.
pub fn listed(c: &Capability) -> Value {
    json!({
        "id": c.id,
        "action": c.binds.get("action"),
        "changes": c.changes,
        "rights": c.rights,
    })
}
