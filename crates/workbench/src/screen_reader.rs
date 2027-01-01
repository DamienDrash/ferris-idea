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

use ferris_idea_uidriver::text::{RUN_CHARS, run_id, word_starts};
use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_uidriver::{AxAction, Effect, Role, ShownLine, ShownText, Tree};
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
    let before = &last.tree;
    window.a11y_subtree(focus, answer, |kept| {
        let changed = match kept && last.scale == scale {
            true => tree.changed_since(before),
            false => None,
        };
        // Lines that came or went are nodes that came or went.
        let changed = changed.filter(|nodes| nodes.iter().all(|n| same_lines(n, before.get(n.id))));
        let said = |n: &UiNode| (NodeId(n.id), translated(n, scale));
        match changed {
            Some(nodes) => A11ySubtree::Changed(
                nodes
                    .into_iter()
                    .flat_map(|n| {
                        let then = before.get(n.id).and_then(|n| n.text.as_deref());
                        lines(n, then, scale).chain([said(n)])
                    })
                    .collect(),
            ),
            None => A11ySubtree::Whole {
                roots: tree.roots().into_iter().map(NodeId).collect(),
                nodes: reachable(tree)
                    .into_iter()
                    .flat_map(|n| lines(n, None, scale).chain([said(n)]))
                    .collect(),
            },
        }
    });
    *last = Shown {
        tree: tree.clone(),
        scale,
    };
}

/// Whether the lines of the editor `now` are those of `then`, in as many nodes.
fn same_lines(now: &UiNode, then: Option<&UiNode>) -> bool {
    match (now.text.as_deref(), then.and_then(|n| n.text.as_deref())) {
        (None, None) => true,
        (Some(now), Some(then)) => now.same_runs(then),
        _ => false,
    }
}

/// The nodes of the lines of the editor `node` (behaviour 45f), but for those that say what they
/// said in `then`: a run of text each, from which the system answers what is on which line and
/// where a character stands.
fn lines(
    node: &UiNode,
    then: Option<&ShownText>,
    scale: f64,
) -> impl Iterator<Item = (NodeId, accesskit::Node)> {
    let shown = node.text.as_deref().map_or(&[][..], |text| &text.lines);
    let of = node.id;
    let changed = shown
        .iter()
        .enumerate()
        .filter(move |(at, line)| then.is_none_or(|then| then.lines.get(*at) != Some(*line)));
    changed.flat_map(move |(_, line)| {
        (0..line.runs()).map(move |run| {
            (
                NodeId(run_id(of, line.number, run)),
                run_of(of, line, run, scale),
            )
        })
    })
}

/// Run `run` of `line` in the editor `of`.
fn run_of(of: u64, line: &ShownLine, run: usize, scale: f64) -> accesskit::Node {
    let id = |run| NodeId(run_id(of, line.number, run));
    let last = run + 1 == line.runs();
    let edges = &line.edges[(run * RUN_CHARS).min(line.edges.len())..];
    let edges = &edges[..edges.len().min(RUN_CHARS + 1)];
    let mut words: String = line
        .text
        .chars()
        .skip(run * RUN_CHARS)
        .take(RUN_CHARS)
        .collect();
    let starts = word_starts(&words);
    let start = edges.first().copied().unwrap_or_default();
    let mut lengths: Vec<u8> = words.chars().map(|c| c.len_utf8() as u8).collect();
    let mut places: Vec<f32> = edges
        .iter()
        .take(lengths.len())
        .map(|x| x - start)
        .collect();
    let mut widths: Vec<f32> = edges.windows(2).map(|x| (x[1] - x[0]).max(0.)).collect();
    let end = edges.last().copied().unwrap_or(start);
    if last && line.breaks {
        words.push('\n');
        lengths.push(1);
        places.push(end - start);
        widths.push(0.);
    }
    let scaled =
        |all: Vec<f32>| -> Vec<f32> { all.into_iter().map(|x| x * scale as f32).collect() };
    let mut to = accesskit::Node::new(accesskit::Role::TextRun);
    to.set_value(words);
    to.set_text_direction(accesskit::TextDirection::LeftToRight);
    to.set_character_lengths(lengths);
    to.set_character_positions(scaled(places));
    to.set_character_widths(scaled(widths));
    to.set_word_starts(starts);
    to.set_bounds(accesskit::Rect {
        x0: f64::from(line.at.0 + start) * scale,
        y0: f64::from(line.at.1) * scale,
        x1: f64::from(line.at.0 + end) * scale,
        y1: f64::from(line.at.1 + line.height) * scale,
    });
    if run > 0 {
        to.set_previous_on_line(id(run - 1));
    }
    if !last {
        to.set_next_on_line(id(run + 1));
    }
    to
}

/// The caret and the selection of the editor `of`; none while the caret is not in view, as only
/// what is in view can be named. An end of the selection out of view is at the nearest line.
fn selection(of: u64, text: &ShownText) -> Option<accesskit::TextSelection> {
    let at = |place| {
        let (line, run, character_index) = text.index(place)?;
        Some(accesskit::TextPosition {
            node: NodeId(run_id(of, text.lines[line].number, run)),
            character_index,
        })
    };
    text.caret_shown().then_some(())?;
    Some(accesskit::TextSelection {
        anchor: at(text.anchor)?,
        focus: at(text.caret)?,
    })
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
    let text = node.text.as_deref();
    if let Some(selection) = text.and_then(|text| selection(node.id, text)) {
        to.set_text_selection(selection);
    }
    let lines = text.map_or(&[][..], |text| &text.lines);
    let runs = lines
        .iter()
        .flat_map(|line| (0..line.runs()).map(|run| run_id(node.id, line.number, run)));
    let children = runs.chain(node.children.iter().copied()).map(NodeId);
    to.set_children(children.collect::<Vec<_>>());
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
    // A press would move the caret of an editor: it gets the focus alone.
    if action == AccessibleAction::Focus
        && let Some(focus) = node
            .test_id()
            .and_then(|id| semantics::editor_focus(semantics::window_id(window), id))
    {
        window.focus(&focus, cx);
        return;
    }
    semantics::press_at(x, y, window, cx);
}
