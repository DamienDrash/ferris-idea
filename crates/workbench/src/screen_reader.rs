//! The semantic tree for screen readers (`SPEC-0319` behaviour 45, AK-13): while one is connected,
//! the tree the UI driver works on goes to the toolkit at the end of each frame, node by node, and
//! the toolkit hands it to the system. There is one description of a view and no second one for
//! screen readers: what an element says with `.semantics(…)` is what both get.
//!
//! Two things are held back. A secret field never has its content in the tree
//! ([`TreeBuilder::finish`](ferris_idea_uidriver::TreeBuilder::finish) leaves the value out). And
//! an element reserved for the user or with the effect `trust` (behaviours 35, 56e) is shown without
//! actions: every program with the
//! system's accessibility right can ask for one, and nothing tells it from a screen reader. The
//! person answers those with the mouse or the keyboard.

use std::collections::HashMap;
use std::sync::OnceLock;

use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_uidriver::{AxAction, Effect, Role, Tree};
use gpui::accesskit::{self, NodeId};
use gpui::{A11ySubtree, AccessibleAction, App, Window};

use crate::semantics;

/// What a window's screen reader got last: only what differs from it is said again.
#[derive(Default)]
pub(crate) struct Shown {
    tree: Tree,
    scale: f64,
}

/// Hands `tree` to the toolkit; called while the frame of `window` is painted.
pub(crate) fn show(tree: &Tree, last: &mut Shown, window: &mut Window) {
    let scale = f64::from(window.scale_factor());
    let focus = tree.announced().map(|n| NodeId(n.id));
    window.a11y_subtree(focus, answer, |kept| {
        let changed = match kept && last.scale == scale {
            true => tree.changed_since(&last.tree),
            false => None,
        };
        let said = |n: &UiNode| (NodeId(n.id), translated(n, scale));
        match changed {
            Some(nodes) => A11ySubtree::Changed(nodes.into_iter().map(said).collect()),
            None => A11ySubtree::Whole {
                roots: tree.roots().into_iter().map(NodeId).collect(),
                nodes: reachable(tree).into_iter().map(said).collect(),
            },
        }
    });
    *last = Shown {
        tree: tree.clone(),
        scale,
    };
}

/// The nodes under the roots of `tree`, each once.
fn reachable(tree: &Tree) -> Vec<&UiNode> {
    let mut found: Vec<&UiNode> = tree.iter().filter(|n| n.parent.is_none()).collect();
    let mut next = 0;
    while let Some(node) = found.get(next) {
        next += 1;
        found.extend(node.children.iter().filter_map(|id| tree.get(*id)));
    }
    found
}

/// The actions `node` offers a screen reader; none when it is reserved for the user.
fn actions(node: &UiNode) -> Vec<AccessibleAction> {
    if node.reserved.is_some() || decides(node) {
        return Vec::new();
    }
    [
        (AxAction::Click, AccessibleAction::Click),
        (AxAction::Focus, AccessibleAction::Focus),
    ]
    .into_iter()
    .filter(|(ours, _)| node.node.supports_action(*ours))
    .map(|(_, theirs)| theirs)
    .collect()
}

/// Whether `node` answers for the person (effect `trust`), such as an agent's Allow.
fn decides(node: &UiNode) -> bool {
    node.effects
        .as_ref()
        .is_some_and(|e| e.contains(&Effect::Trust))
}

/// `node` in the toolkit's version of AccessKit, with its bounds in device pixels.
fn translated(node: &UiNode, scale: f64) -> accesskit::Node {
    let from = &node.node;
    let role = role(node.role());
    let mut to = accesskit::Node::new(role);
    match from.label() {
        // The adapters for Windows and Linux take the name of a label from its value: words given
        // as the name alone go there as the value, once (behaviour 45d).
        Some(words) if role == accesskit::Role::Label && from.value().is_none() => {
            to.set_value(words);
        }
        Some(name) => to.set_label(name),
        None => {}
    }
    if let Some(description) = from.description() {
        to.set_description(description);
    }
    if !node.secret
        && let Some(value) = from.value()
    {
        to.set_value(value);
    }
    match node.live() {
        Some("assertive") => to.set_live(accesskit::Live::Assertive),
        Some(_) => to.set_live(accesskit::Live::Polite),
        None => {}
    }
    if let Some(id) = from.author_id() {
        to.set_author_id(id);
    }
    if let Some(keys) = from.keyboard_shortcut() {
        to.set_keyboard_shortcut(keys);
    }
    if let Some(b) = from.bounds() {
        to.set_bounds(accesskit::Rect {
            x0: b.x0 * scale,
            y0: b.y0 * scale,
            x1: b.x1 * scale,
            y1: b.y1 * scale,
        });
    }
    if from.is_disabled() {
        to.set_disabled();
    }
    if from.is_read_only() {
        to.set_read_only();
    }
    if from.is_busy() {
        to.set_busy();
    }
    if from.is_modal() {
        to.set_modal();
    }
    if from.is_hidden() {
        to.set_hidden();
    }
    if let Some(selected) = from.is_selected() {
        to.set_selected(selected);
    }
    if let Some(expanded) = from.is_expanded() {
        to.set_expanded(expanded);
    }
    if let Some(checked) = node.checked() {
        to.set_toggled(if checked {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        });
    }
    for action in actions(node) {
        to.add_action(action);
    }
    to.set_children(
        node.children
            .iter()
            .copied()
            .map(NodeId)
            .collect::<Vec<_>>(),
    );
    to
}

/// The toolkit's role of the same name: it is built with another version of AccessKit than the
/// driver. A run of text is a label there, as screen readers skip bare runs.
fn role(role: Role) -> accesskit::Role {
    static ROLES: OnceLock<HashMap<String, accesskit::Role>> = OnceLock::new();
    if role == Role::TextRun {
        return accesskit::Role::Label;
    }
    ROLES
        .get_or_init(|| {
            (0..=u8::MAX)
                .map_while(accesskit::Role::n)
                .map(|r| (format!("{r:?}"), r))
                .collect()
        })
        .get(&format!("{role:?}"))
        .copied()
        .unwrap_or(accesskit::Role::GenericContainer)
}

/// Does what a screen reader asked for: a click in the middle of what the element shows, as the
/// user would, which also gives a field the focus. Nothing happens when the element is gone,
/// disabled or reserved by now, or when something else would get the click.
fn answer(id: NodeId, action: AccessibleAction, window: &mut Window, cx: &mut App) {
    let id = id.0;
    let Some(tree) = semantics::tree(semantics::window_id(window)) else {
        return;
    };
    let Some(node) = tree.get(id) else {
        return;
    };
    if !actions(node).contains(&action) || !node.enabled() || !node.visible() {
        return;
    }
    if action == AccessibleAction::Focus && tree.is_focused(id) {
        return;
    }
    let Some((x, y)) = node.visible_bounds.map(|b| b.centre()) else {
        return;
    };
    if tree.obscuring(id, x, y).is_some()
        || tree
            .topmost_at(x, y)
            .is_some_and(|n| n.reserved.is_some() || decides(n))
    {
        return;
    }
    semantics::press_at(x, y, window, cx);
}
