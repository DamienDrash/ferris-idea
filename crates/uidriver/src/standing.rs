//! Whose choice the next key acts on (`SPEC-0319` v24 behaviour 56i): what Return, Space and the other
//! keys of a dialog, popup, panel or field act on in one frame, which keys of the person choose, and
//! whether a client could have pressed a key there itself.

use crate::action::{Action, KeyPress, Modifier};
use crate::engine::{Keys, handles_key, key_facts, same_key};
use crate::security::{Actor, Grants, authorize};
use crate::tree::{KeysAt, Rect, Tree, UiNode, is_text_input};
use accesskit::Action as AxAction;
use std::collections::BTreeMap;

/// What the next key acts on in a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// The element that gets the key.
    on: String,
    /// Its text.
    value: String,
    /// The marked and ticked rows around it.
    rows: Vec<String>,
}

/// What a key of the person does where it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonKey {
    /// It moves the mark or the focus: from now on the person chose.
    Chooses,
    /// It edits the text of a field or an editor, or finds a row by its letters.
    Types,
    /// It acts on what is marked or typed there.
    Acts,
    /// Anything else, such as the shortcut of an action or Escape.
    Other,
}

fn says(n: &UiNode) -> String {
    let (id, name) = (n.test_id().unwrap_or_default(), n.name());
    format!("{:?}/{id}/{}", n.role(), name.unwrap_or_default())
}

/// The dialog, popup or panel around `on`, or the field or control alone; `None` when nobody says.
fn scope<'a>(tree: &'a Tree, on: &'a UiNode) -> Option<&'a UiNode> {
    if let Some(dialog) = tree.dialog_around(on) {
        return Some(dialog);
    }
    let mut panel = None;
    let mut at = on.parent.and_then(|p| tree.get(p));
    while let Some(n) = at {
        if !n.own_keys.is_empty() || n.effects.is_some() {
            panel = Some(n);
        }
        at = n.parent.and_then(|p| tree.get(p));
    }
    let alone = is_text_input(on.role()) || on.node.supports_action(AxAction::Click);
    let own = alone || !on.own_keys.is_empty() || on.effects.is_some();
    panel.or(own.then_some(on))
}

/// The rows of the completion list, which lies over the editor that keeps the focus.
fn completes(n: &UiNode) -> bool {
    n.test_id()
        .is_some_and(|id| id.starts_with("completion-row-"))
}

fn marked<'a>(tree: &'a Tree, on: &UiNode, scope: &UiNode) -> Vec<&'a UiNode> {
    let arrows = tree.announced().map(|n| n.id);
    (tree.iter())
        .filter(|n| n.id != on.id && n.id != scope.id)
        .filter(|n| n.selected() == Some(true) || n.checked() == Some(true) || arrows == Some(n.id))
        .filter(|n| tree.is_ancestor_or_self(scope.id, n.id))
        .collect()
}

/// The marked and ticked rows of every dialog, popup and panel of a frame, by the name of each.
pub type Marks = BTreeMap<String, Vec<String>>;

fn name_of(scope: &UiNode) -> String {
    (scope.test_id()).map_or_else(|| says(scope), str::to_owned)
}

/// What is marked in all the places of `tree`, also where the keys are not.
pub fn marks(tree: &Tree) -> Marks {
    let mut all = Marks::new();
    for n in tree.iter() {
        if n.selected() == Some(true) || n.checked() == Some(true) {
            let scope = scope(tree, n).filter(|s| s.id != n.id);
            if let Some(s) = scope {
                all.entry(name_of(s)).or_default().push(says(n));
            }
        }
    }
    all
}

/// The places whose marks are not in `tree` as they were in `before`.
pub fn marked_since(before: &Marks, tree: &Tree) -> Vec<String> {
    let now = marks(tree);
    let of = |all: &Marks, other: &Marks| -> Vec<String> {
        let differ = all.iter().filter(|(k, rows)| other.get(*k) != Some(rows));
        differ.map(|(k, _)| k.clone()).collect()
    };
    let mut list = of(&now, before);
    list.extend(of(before, &now));
    list.sort();
    list.dedup();
    list
}

/// The name of the dialog, popup, panel or field that gets the keys.
pub fn place_of_keys(tree: &Tree) -> Option<String> {
    let on = tree.key_receiver()?;
    scope(tree, on).map(name_of)
}

/// The name of the dialog, popup or panel on top at `x`, `y`.
pub fn place_under(tree: &Tree, x: f32, y: f32) -> Option<String> {
    (tree.iter())
        .filter(|n| n.visible_bounds.is_some_and(|b| b.contains(x, y)))
        .filter_map(|n| scope(tree, n))
        .last()
        .map(name_of)
}

/// Whether the editor of an open file takes the keys alone: no list lies over it.
fn plain_editor(tree: &Tree) -> bool {
    let on = tree.key_receiver();
    tree.keys_at() == KeysAt::Editor
        && on.is_none_or(|n| tree.dialog_around(n).is_none())
        && !tree.iter().any(completes)
}

impl Standing {
    /// What the next key acts on in `tree`; `None` when nothing described gets it.
    pub fn of(tree: &Tree) -> Option<Self> {
        let on = tree.key_receiver()?;
        let scope = scope(tree, on)?;
        let mut rows: Vec<_> = marked(tree, on, scope).into_iter().map(says).collect();
        if tree.iter().any(completes) {
            rows.push("completion".into());
        }
        Some(Self {
            on: format!("{}/{}", says(scope), says(on)),
            value: on.raw_value().unwrap_or_default().to_owned(),
            rows,
        })
    }

    /// Whether the text in the field is the same, whatever row is marked.
    pub fn same_text(&self, other: &Self) -> bool {
        self.value == other.value
    }

    /// Whether the rows around it say which one is marked.
    pub fn has_a_mark(&self) -> bool {
        !self.rows.is_empty()
    }

    /// Where that is in `tree`: the dialog or popup, or in a panel the marked row or the field.
    pub fn at(tree: &Tree) -> Option<Rect> {
        let on = tree.key_receiver()?;
        // Below a dialog or popup, so that neither the query nor the marked row is covered.
        if let Some(bounds) = tree.dialog_around(on).and_then(|d| d.visible_bounds) {
            return Some(bounds);
        }
        let scope = scope(tree, on).unwrap_or(on);
        let arrows = tree.announced().map(|n| n.id);
        let rows = marked(tree, on, scope);
        let row = (rows.iter().find(|n| arrows == Some(n.id)))
            .or_else(|| rows.iter().find(|n| n.selected() == Some(true)));
        row.and_then(|n| n.visible_bounds).or(on.visible_bounds)
    }
}

/// Whether a click at `x`, `y` may change what the next key acts on without moving the focus.
pub fn click_reaches(tree: &Tree, x: f32, y: f32) -> bool {
    let around = tree.key_receiver().and_then(|on| scope(tree, on));
    (around.and_then(|n| n.visible_bounds)).is_none_or(|b| b.contains(x, y))
}

/// Whether [`Standing`] says everything about what the next key acts on: an editor, a field or a button
/// that stands for itself. A list may mark a row that nobody described.
pub fn stands_for_itself(tree: &Tree) -> bool {
    tree.keys_at() == KeysAt::Editor
        || tree.key_receiver().is_some_and(|on| {
            let alone = is_text_input(on.role()) || on.node.supports_action(AxAction::Click);
            alone && tree.dialog_around(on).is_none()
        })
}

/// What `key` of the person does in `tree`; `types`: it writes a character; `text`: a field or an editor
/// has the focus, also one that describes nothing.
pub fn person_key(tree: Option<&Tree>, key: &KeyPress, types: bool, text: bool) -> PersonKey {
    let on = tree.and_then(Tree::key_receiver);
    let described = on.is_some_and(|n| is_text_input(n.role()));
    let text = text || described || tree.is_some_and(|t| t.keys_at() == KeysAt::Editor);
    let named = tree.zip(on).is_some_and(|(tree, on)| {
        let own = match text && types {
            // The letters a panel names are not those of a field in it.
            true => described && on.own_keys.iter().any(|k| same_key(k, key)),
            false => handles_key(tree, on, key),
        };
        let dialog = tree.dialog_around(on);
        own || dialog.is_some_and(|d| d.takes.iter().any(|(k, _)| same_key(k, key)))
    });
    let editor = tree.is_some_and(plain_editor);
    let plain = key.modifiers.iter().all(|m| *m == Modifier::Shift);
    match key.key.as_str() {
        "up" | "down" | "left" | "right" | "tab" | "home" | "end" | "pageup" | "pagedown" => {
            PersonKey::Chooses
        }
        "escape" => PersonKey::Other,
        "enter" if editor && plain => PersonKey::Types,
        "space" | "backspace" | "delete" if text && !named => PersonKey::Types,
        "enter" | "space" | "backspace" | "delete" => PersonKey::Acts,
        _ if named => PersonKey::Acts,
        _ if types => PersonKey::Types,
        _ => PersonKey::Other,
    }
}

/// Whether a client with `grants` could press `key` in `tree` itself. A question reserved for the
/// person has rules of its own, so the person's keys there are not judged by this.
pub fn could_press(tree: &Tree, key: &KeyPress, grants: &Grants, keys: &dyn Keys) -> bool {
    if tree.reserved_modal().is_some() {
        return true;
    }
    let text = key.to_text();
    let client = Actor::External {
        client: String::new(),
        session: String::new(),
    };
    key_facts(&text, keys, tree, None).is_ok_and(|facts| {
        let press = Action::Press { keys: text };
        authorize(&client, &press, None, &facts, grants).is_ok()
    })
}
