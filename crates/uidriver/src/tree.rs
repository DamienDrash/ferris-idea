//! The semantic tree of one window (`SPEC-0319` behaviours 1-7): AccessKit nodes with the bounds
//! they were painted at, plus what the driver needs for its security rules (declared effects,
//! reserved elements, secret and terminal text) — kept beside the node, never added to the schema.
//!
//! On GPUI 0.2.2 the window builds the tree itself (the **bridge producer**, ADR-0027 section 6):
//! each annotated element reports its [`Semantics`] and painted bounds to a [`TreeBuilder`] in
//! paint order, and [`TreeBuilder::finish`] derives the hierarchy from the bounds (`SPEC-0319` v2
//! behaviour 1a).

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use accesskit::{Action, Live, Node, Role, Toggled};
use serde::{Deserialize, Serialize};

use crate::text::{ShownPlace, ShownSelection, ShownText};

/// A node id, stable for the node's lifetime (behaviour 4).
pub type ElementId = u64;

/// A rectangle in window coordinates (logical pixels, origin at the top left of the content).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Rect {
    /// A rectangle.
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Whether nothing of it is there.
    pub fn is_empty(&self) -> bool {
        self.w <= 0. || self.h <= 0.
    }

    /// The part inside `clip`, if any.
    pub fn intersect(&self, clip: &Rect) -> Option<Rect> {
        let x = self.x.max(clip.x);
        let y = self.y.max(clip.y);
        let right = (self.x + self.w).min(clip.x + clip.w);
        let bottom = (self.y + self.h).min(clip.y + clip.h);
        (right > x && bottom > y).then_some(Rect::new(x, y, right - x, bottom - y))
    }

    /// Whether `other` lies inside this one (half a pixel of tolerance).
    pub fn contains_rect(&self, other: &Rect) -> bool {
        const E: f32 = 0.5;
        other.x >= self.x - E
            && other.y >= self.y - E
            && other.x + other.w <= self.x + self.w + E
            && other.y + other.h <= self.y + self.h + E
    }

    /// Whether the point lies inside.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    /// Its centre.
    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }

    /// Whether both are the same within half a pixel.
    pub fn same(&self, other: &Rect) -> bool {
        const E: f32 = 0.5;
        (self.x - other.x).abs() <= E
            && (self.y - other.y).abs() <= E
            && (self.w - other.w).abs() <= E
            && (self.h - other.h).abs() <= E
    }

    fn area(&self) -> f32 {
        self.w.max(0.) * self.h.max(0.)
    }
}

/// What an element's action does, derived from the shared action ids (behaviour 35). Each needs
/// the agent right of the same name, except `none`; `trust` is reserved for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Effect {
    /// Changes nothing outside the window (navigation, showing, selecting).
    None,
    /// Changes files of the workspace (also editing a document that can be saved).
    Write,
    /// Changes the repository or the working tree through version control.
    VcsWrite,
    /// Starts programs.
    Run,
    /// Starts debug sessions.
    Debug,
    /// Fetches, pulls or pushes Git remotes.
    Remote,
    /// Reaches SSH hosts.
    Ssh,
    /// Sends HTTP requests.
    Http,
    /// Trusts the project (reserved for the user).
    Trust,
    /// Quits while work is pending.
    Quit,
    /// Forwards ports of a remote host.
    Ports,
}

impl Effect {
    /// The name, as in the grant file.
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Write => "write",
            Self::VcsWrite => "vcs-write",
            Self::Run => "run",
            Self::Debug => "debug",
            Self::Remote => "remote",
            Self::Ssh => "ssh",
            Self::Http => "http",
            Self::Trust => "trust",
            Self::Quit => "quit",
            Self::Ports => "ports",
        }
    }

    /// The agent right the effect needs (`None` for `none`).
    pub fn right(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            other => Some(other.name()),
        }
    }

    /// What it allows, in words for refusals.
    pub fn meaning(self) -> &'static str {
        match self {
            Self::None => "nothing outside the window",
            Self::Write => "create, change, move or delete files of the workspace",
            Self::VcsWrite => "change the repository through version control",
            Self::Run => "start programs",
            Self::Debug => "start debug sessions",
            Self::Remote => "fetch, pull and push Git remotes",
            Self::Ssh => "reach SSH hosts and their files",
            Self::Http => "send HTTP requests",
            Self::Trust => {
                "decide for the person: trust the project, approve an agent's request, add an agent program"
            }
            Self::Quit => "quit Ferris IDEA while work is pending",
            Self::Ports => "forward ports of a remote project's host",
        }
    }
}

/// Why an element is reserved for the user (behaviour 35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reserved {
    /// An answer SPEC-0281 reserves: an agent's request for a right, plugin installation and its
    /// rights, "Always Allow" for plugin commands.
    Decision,
    /// The trust question and "Trust Project…".
    Trust,
    /// The Settings pages for agent rights, MCP and UI automation.
    Settings,
    /// A keychain prompt.
    Keychain,
    /// Typing into a secret field.
    Secret,
    /// Reading the system clipboard (Paste and its variants).
    Clipboard,
    /// Reaching a database through the window: connecting, opening table data, running SQL
    /// (`SPEC-0319` v10 behaviour 56b). Agents read databases only through the MCP database tools,
    /// whose permissions the person grants per connection.
    Database,
}

impl Reserved {
    /// The name in errors.
    pub fn name(self) -> &'static str {
        match self {
            Self::Decision => "decision",
            Self::Trust => "trust",
            Self::Settings => "settings",
            Self::Keychain => "keychain",
            Self::Secret => "secret",
            Self::Clipboard => "clipboard",
            Self::Database => "database",
        }
    }
}

/// What kind of text a node's value holds, for masking (behaviour 33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextClass {
    /// Ordinary text.
    #[default]
    Plain,
    /// Terminal output: only for clients with `terminal-read`, masked by the producer (SPEC-0313).
    Terminal,
    /// Terminal output that shows something SPEC-0313 masks (a token): like [`Self::Terminal`],
    /// and filled in every screenshot, also for clients with `terminal-read`.
    TerminalSecret,
    /// A document outside the workspace root: no value for external clients.
    OutsideWorkspace,
    /// The text of a file that may hold credentials, which the person released for assistive tools
    /// (`SPEC-0319` v22 behaviour 45g): the system gets it, no client of the driver does.
    AssistiveOnly,
}

/// What a key does in the dialog or popup that takes it (`SPEC-0319` v15 behaviour 56f).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyDoes {
    /// These effects, as the control it triggers declares them.
    Effects(Vec<Effect>),
    /// The control it triggers is reserved for the user.
    Reserved(Reserved),
    /// Not known before the key is pressed: no external client may press it.
    Unknown,
}

/// Where the keyboard focus of a window is when no described element is around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeysAt {
    /// Not told (a tree without a window).
    #[default]
    Unknown,
    /// In the editor of an open file.
    Editor,
    /// Somewhere else: a tool window, a dialog, nothing.
    Elsewhere,
}

/// How an element describes itself: the annotation a view gives once (behaviour 1).
#[derive(Debug, Clone, PartialEq)]
pub struct Semantics {
    /// AccessKit role.
    pub role: Role,
    /// Accessible name.
    pub name: Option<String>,
    /// Description.
    pub description: Option<String>,
    /// Value (dropped for secret nodes).
    pub value: Option<String>,
    /// Stable test id (AccessKit author id).
    pub test_id: Option<String>,
    /// Disabled.
    pub disabled: bool,
    /// Focused.
    pub focused: bool,
    /// The arrow keys stand on it while the focus itself is on the list or page around it: what a
    /// screen reader announces ([`Tree::announced`]), without a meaning for the driver's keys.
    pub announced: bool,
    /// Selected.
    pub selected: Option<bool>,
    /// Expanded.
    pub expanded: Option<bool>,
    /// Checked.
    pub checked: Option<bool>,
    /// Read-only.
    pub read_only: bool,
    /// Holds a secret.
    pub secret: bool,
    /// Busy.
    pub busy: bool,
    /// The AccessKit actions it answers.
    pub actions: Vec<Action>,
    /// The effects of its actions; `None`: undeclared.
    pub effects: Option<Vec<Effect>>,
    /// Reserved for the user.
    pub reserved: Option<Reserved>,
    /// Kind of text of its value.
    pub text_class: TextClass,
    /// Painted on top of what was painted before it (menus, dialogs, popups): never the parent of
    /// an element painted earlier.
    pub overlay: bool,
    /// A dialog that keeps the focus and the pointer while it is shown (AccessKit `modal`).
    pub modal: bool,
    /// The keys that give its action without the focus on it, in AccessKit's form (`Enter`,
    /// `Escape`, several separated by spaces).
    pub keyboard_shortcut: Option<String>,
    /// Keys its view handles itself before the keymap (`delete` on the Containers list, `cmd-n`
    /// in the Remote Host window), as the keymap writes them: pressed while it or an element in
    /// it has the focus, they take the effects declared on it and around it instead of their
    /// keymap actions' (`SPEC-0319` v7 behaviour 56).
    pub own_keys: Vec<String>,
    /// A dialog's or popup's keys with what each does; every other key may do any of it
    /// (`SPEC-0319` v15 behaviour 56f). Empty: it takes no keys of its own.
    pub takes: Vec<(String, KeyDoes)>,
    /// The effects of a drop on it, when they differ from those of its actions (a folder row
    /// whose click only selects, while a dropped file is written into the folder); `None`: its
    /// declared effects apply (`SPEC-0319` v8 behaviour 16c).
    pub drops: Option<Vec<Effect>>,
    /// Opening it — a double click — is reserved for the user, while a single click only selects
    /// it (a table row whose double click opens the table's data); `None`: a double click has its
    /// declared effects (`SPEC-0319` v10 behaviour 16d).
    pub opens: Option<Reserved>,
    /// How a screen reader speaks its text when it comes or changes, without the focus on it; set
    /// by [`Semantics::spoken`] (`SPEC-0319` v18 behaviour 45c).
    live: Option<Live>,
}

impl Semantics {
    /// An element with `role`.
    pub fn new(role: Role) -> Self {
        Self {
            role,
            name: None,
            description: None,
            value: None,
            test_id: None,
            disabled: false,
            focused: false,
            announced: false,
            selected: None,
            expanded: None,
            checked: None,
            read_only: false,
            secret: role == Role::PasswordInput,
            busy: false,
            actions: Vec::new(),
            effects: None,
            reserved: None,
            text_class: TextClass::Plain,
            overlay: matches!(
                role,
                Role::Menu | Role::Dialog | Role::AlertDialog | Role::Tooltip | Role::Window
            ),
            modal: false,
            keyboard_shortcut: None,
            own_keys: Vec::new(),
            takes: Vec::new(),
            drops: None,
            opens: None,
            live: None,
        }
    }

    /// A sentence that a screen reader speaks when it comes or changes, wherever the focus is
    /// (`SPEC-0319` v18 behaviour 45c). The sentence is the value of a label: only that is spoken on
    /// every platform (macOS speaks a value, Windows and Linux a name, which for a label is its
    /// value). The test id keeps the node the same while the sentence changes.
    pub fn spoken(test_id: impl Into<String>, sentence: impl Into<String>, live: Live) -> Self {
        let mut said = Self::new(Role::Label).test_id(test_id).value(sentence);
        said.live = Some(live);
        said
    }

    /// An element known only by its test id (a `hit_targets::mark` site, migration step 1): no
    /// role, no name, no actions, so external clients may read it but not operate it.
    pub fn marked(test_id: impl Into<String>) -> Self {
        Self::new(Role::GenericContainer).test_id(test_id)
    }

    /// Sets the accessible name.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Sets the description.
    pub fn description(mut self, d: impl Into<String>) -> Self {
        self.description = Some(d.into());
        self
    }

    /// Sets the value.
    pub fn value(mut self, v: impl Into<String>) -> Self {
        self.value = Some(v.into());
        self
    }

    /// Sets the test id.
    pub fn test_id(mut self, id: impl Into<String>) -> Self {
        self.test_id = Some(id.into());
        self
    }

    /// Enabled or disabled.
    pub fn enabled(mut self, on: bool) -> Self {
        self.disabled = !on;
        self
    }

    /// Focused.
    pub fn focused(mut self, on: bool) -> Self {
        self.focused = on;
        self
    }

    /// The arrow keys stand on it (see [`Semantics::announced`]).
    pub fn announced(mut self, on: bool) -> Self {
        self.announced = on;
        self
    }

    /// Selected.
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = Some(on);
        self
    }

    /// Expanded or collapsed.
    pub fn expanded(mut self, on: bool) -> Self {
        self.expanded = Some(on);
        self
    }

    /// Checked.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    /// Read-only.
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    /// Holds a secret: its value never leaves (behaviour 33).
    pub fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    /// Leaves out the text of a secret: only whether there is one stays.
    fn drop_secret(&mut self) {
        if self.secret
            && let Some(value) = &mut self.value
            && !value.is_empty()
        {
            *value = "*".to_owned();
        }
    }

    /// Busy.
    pub fn busy(mut self, on: bool) -> Self {
        self.busy = on;
        self
    }

    /// Answers `action`.
    pub fn action(mut self, action: Action) -> Self {
        if !self.actions.contains(&action) {
            self.actions.push(action);
        }
        self
    }

    /// Declares the effects of its actions (`&[Effect::None]` for none).
    pub fn effects(mut self, effects: &[Effect]) -> Self {
        let mut list: Vec<Effect> = effects.to_vec();
        list.sort();
        list.dedup();
        self.effects = Some(list);
        self
    }

    /// Reserved for the user.
    pub fn reserved(mut self, why: Reserved) -> Self {
        self.reserved = Some(why);
        self
    }

    /// The kind of its text.
    pub fn text_class(mut self, class: TextClass) -> Self {
        self.text_class = class;
        self
    }

    /// Drawn on top of what came before (menus, popups, dialogs).
    pub fn overlay(mut self, on: bool) -> Self {
        self.overlay = on;
        self
    }

    /// A modal dialog: it keeps the focus and the pointer while it is shown.
    pub fn modal(mut self) -> Self {
        self.modal = true;
        self
    }

    /// The keys that give its action (`Enter`, `Escape`).
    pub fn keyboard_shortcut(mut self, keys: impl Into<String>) -> Self {
        self.keyboard_shortcut = Some(keys.into());
        self
    }

    /// Keys its view handles itself before the keymap, as the keymap writes them (`delete`,
    /// `cmd-backspace`); they take its declared effects (see [`Semantics::own_keys`]).
    pub fn handles_keys(mut self, keys: &[&str]) -> Self {
        self.own_keys = keys.iter().map(|k| (*k).to_owned()).collect();
        self
    }

    /// Its dialog or popup takes `keys` and does `does` with them (`SPEC-0319` v15 behaviour
    /// 56f); of a key named twice the later word holds.
    pub fn takes(mut self, keys: &[&str], does: KeyDoes) -> Self {
        for key in keys {
            self.takes.retain(|(k, _)| k != key);
            self.takes.push(((*key).to_owned(), does.clone()));
        }
        self
    }

    /// Declares what a drop on it does, when that differs from its actions' effects (see
    /// [`Semantics::drops`]).
    pub fn drops(mut self, effects: &[Effect]) -> Self {
        let mut list: Vec<Effect> = effects.to_vec();
        list.sort();
        list.dedup();
        self.drops = Some(list);
        self
    }

    /// Opening it (a double click) is reserved for the user (see [`Semantics::opens`]).
    pub fn opens_reserved(mut self, why: Reserved) -> Self {
        self.opens = Some(why);
        self
    }
}

/// One node of a window's tree.
#[derive(Debug, Clone, PartialEq)]
pub struct UiNode {
    /// Its id.
    pub id: ElementId,
    /// The AccessKit node: role, name (label), description, value, author id, bounds, states and
    /// actions.
    pub node: Node,
    /// Its parent (`None` for top-level nodes).
    pub parent: Option<ElementId>,
    /// Its children in paint order.
    pub children: Vec<ElementId>,
    /// Bounds clipped by the scroll areas and windows around it; `None` when nothing is shown.
    pub visible_bounds: Option<Rect>,
    /// Holds a secret.
    pub secret: bool,
    /// Whether its value was empty (secret nodes say only this).
    pub empty: bool,
    /// Declared effects; `None`: undeclared.
    pub effects: Option<Vec<Effect>>,
    /// Reserved for the user.
    pub reserved: Option<Reserved>,
    /// Kind of text of its value.
    pub text_class: TextClass,
    /// Drawn on top of what came before.
    pub overlay: bool,
    /// Keys its view handles itself before the keymap (see [`Semantics::own_keys`]).
    pub own_keys: Vec<String>,
    /// What its dialog's or popup's keys do (see [`Semantics::takes`]).
    pub takes: Vec<(String, KeyDoes)>,
    /// The effects of a drop on it (see [`Semantics::drops`]).
    pub drops: Option<Vec<Effect>>,
    /// Opening it is reserved for the user (see [`Semantics::opens`]).
    pub opens: Option<Reserved>,
    /// The lines an editor shows, with its caret and selection (`SPEC-0319` v21 behaviour 45f);
    /// `None` for a secret.
    pub text: Option<Arc<ShownText>>,
    /// Position in paint order.
    pub order: usize,
}

impl UiNode {
    /// AccessKit role.
    pub fn role(&self) -> Role {
        self.node.role()
    }

    /// Accessible name.
    pub fn name(&self) -> Option<&str> {
        self.node.label()
    }

    /// Test id (AccessKit author id).
    pub fn test_id(&self) -> Option<&str> {
        self.node.author_id()
    }

    /// Value as the producer gave it (never set for secret nodes).
    pub fn raw_value(&self) -> Option<&str> {
        self.node.value()
    }

    /// Painted bounds, unclipped.
    pub fn bounds(&self) -> Rect {
        self.node
            .bounds()
            .map(|r| {
                Rect::new(
                    r.x0 as f32,
                    r.y0 as f32,
                    (r.x1 - r.x0) as f32,
                    (r.y1 - r.y0) as f32,
                )
            })
            .unwrap_or_default()
    }

    /// Whether anything of it is shown.
    pub fn visible(&self) -> bool {
        !self.node.is_hidden() && self.visible_bounds.is_some_and(|b| !b.is_empty())
    }

    /// Whether it is enabled.
    pub fn enabled(&self) -> bool {
        !self.node.is_disabled()
    }

    /// Checked state, if it has one.
    pub fn checked(&self) -> Option<bool> {
        self.node.toggled().map(|t| t == Toggled::True)
    }

    /// Selected state, if it has one.
    pub fn selected(&self) -> Option<bool> {
        self.node.is_selected()
    }

    /// Expanded state, if it has one.
    pub fn expanded(&self) -> Option<bool> {
        self.node.is_expanded()
    }

    /// How a screen reader speaks its text when it comes or changes (`polite`, `assertive`);
    /// `None` when it does not (`SPEC-0319` v18 behaviour 45c).
    pub fn live(&self) -> Option<&'static str> {
        match self.node.live()? {
            Live::Off => None,
            Live::Polite => Some("polite"),
            Live::Assertive => Some("assertive"),
        }
    }

    /// Whether it takes text.
    pub fn editable(&self) -> bool {
        is_text_input(self.role()) && !self.node.is_read_only() && self.enabled()
    }

    /// Whether it declares an action for pointers or a semantic request.
    pub fn actionable(&self) -> bool {
        self.effects.is_some()
            || [
                Action::Click,
                Action::Expand,
                Action::Collapse,
                Action::SetValue,
                Action::Increment,
                Action::Decrement,
                Action::ShowContextMenu,
            ]
            .iter()
            .any(|a| self.node.supports_action(*a))
    }

    /// The AccessKit actions it answers, by name.
    pub fn action_names(&self) -> Vec<&'static str> {
        ACTION_NAMES
            .iter()
            .filter(|(a, _)| self.node.supports_action(*a))
            .map(|(_, n)| *n)
            .collect()
    }
}

/// AccessKit actions with the names the driver uses.
pub const ACTION_NAMES: [(Action, &str); 10] = [
    (Action::Click, "click"),
    (Action::Focus, "focus"),
    (Action::Expand, "expand"),
    (Action::Collapse, "collapse"),
    (Action::SetValue, "set-value"),
    (Action::Increment, "increment"),
    (Action::Decrement, "decrement"),
    (Action::ShowContextMenu, "show-context-menu"),
    (Action::ScrollIntoView, "scroll-into-view"),
    (Action::ReplaceSelectedText, "replace-selected-text"),
];

/// Whether `role` takes text.
pub fn is_text_input(role: Role) -> bool {
    matches!(
        role,
        Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::PasswordInput
            | Role::EmailInput
            | Role::NumberInput
            | Role::UrlInput
            | Role::PhoneNumberInput
            | Role::DateInput
            | Role::DateTimeInput
            | Role::TimeInput
            | Role::Terminal
    )
}

/// The lower-case name of `role` (`button`, `treeitem`, `passwordinput`).
pub fn role_name(role: Role) -> String {
    format!("{role:?}").to_ascii_lowercase()
}

/// The role of a name as locators write it (`button`, `treeitem`, `tree-item`, `textbox`).
pub fn parse_role(name: &str) -> Option<Role> {
    let wanted: String = name
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .collect::<String>()
        .to_ascii_lowercase();
    match wanted.as_str() {
        "textbox" | "textfield" => return Some(Role::TextInput),
        "password" => return Some(Role::PasswordInput),
        "combobox" => return Some(Role::ComboBox),
        _ => {}
    }
    (0..=u8::MAX)
        .filter_map(Role::n)
        .find(|r| role_name(*r) == wanted)
}

/// The nodes of a tree in paint order; those that did not change are shared from frame to frame.
#[derive(Debug, Clone, Default, PartialEq)]
struct Nodes {
    list: Vec<Arc<UiNode>>,
    /// Where each id is in `list`.
    places: Arc<HashMap<ElementId, usize>>,
}

impl Nodes {
    fn get(&self, id: &ElementId) -> Option<&UiNode> {
        self.places.get(id).map(|at| &*self.list[*at])
    }
}

/// The tree of one window, as the last presented frame painted it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tree {
    /// Shared with the trees of the frames before it in which no node changed.
    nodes: Arc<Nodes>,
    /// The focused node: of the nodes annotated as focused the last painted (the innermost).
    focused_id: Option<ElementId>,
    /// The node a screen reader announces as the focused one.
    announced_id: Option<ElementId>,
    /// The innermost described element around the window's focus.
    around_id: Option<ElementId>,
    /// Where the focus is without one.
    keys_at: KeysAt,
    /// The frame that painted it.
    pub frame: u64,
}

impl Tree {
    /// An empty tree of `frame`.
    pub fn empty(frame: u64) -> Self {
        Self {
            frame,
            ..Self::default()
        }
    }

    /// The node `id`.
    pub fn get(&self, id: ElementId) -> Option<&UiNode> {
        self.nodes.get(&id)
    }

    /// Every node in paint order.
    pub fn iter(&self) -> impl Iterator<Item = &UiNode> {
        self.nodes.list.iter().map(|n| &**n)
    }

    /// Number of nodes.
    pub fn len(&self) -> usize {
        self.nodes.list.len()
    }

    /// Whether it has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.list.is_empty()
    }

    /// The nodes that differ from those of `before`, an earlier tree of the window; `None` when
    /// nodes came, went or moved, so that the trees have to be compared as a whole.
    pub fn changed_since(&self, before: &Tree) -> Option<Vec<&UiNode>> {
        if Arc::ptr_eq(&self.nodes, &before.nodes) {
            return Some(Vec::new());
        }
        // The same places mean the same ids in the same order; a patched tree keeps them.
        Arc::ptr_eq(&self.nodes.places, &before.nodes.places).then(|| {
            let both = self.nodes.list.iter().zip(&before.nodes.list);
            both.filter(|(now, then)| !Arc::ptr_eq(now, then))
                .map(|(now, _)| &**now)
                .collect()
        })
    }

    /// The top-level nodes in paint order.
    pub fn roots(&self) -> Vec<ElementId> {
        self.iter()
            .filter(|n| n.parent.is_none())
            .map(|n| n.id)
            .collect()
    }

    /// The focused node. AccessKit keeps the focus on the tree, not on a node, so the tree keeps
    /// it here too.
    pub fn focused(&self) -> Option<&UiNode> {
        self.focused_id.and_then(|id| self.nodes.get(&id))
    }

    /// The node a screen reader announces as focused (`SPEC-0319` behaviour 45): the innermost
    /// described element around the window's focus, or one in it that says it is focused or that
    /// the arrow keys stand on it. The driver's rules for keys go by [`Self::focused`], which only
    /// a view's own word sets.
    pub fn announced(&self) -> Option<&UiNode> {
        self.announced_id.and_then(|id| self.nodes.get(&id))
    }

    /// The innermost described element around the window's focus.
    pub fn around_focus(&self) -> Option<&UiNode> {
        self.around_id.and_then(|id| self.nodes.get(&id))
    }

    /// Where the window's focus is when nothing described is around it.
    pub fn keys_at(&self) -> KeysAt {
        self.keys_at
    }

    /// The dialog or popup around `node` that says what its keys do.
    pub fn dialog_around<'a>(&'a self, node: &'a UiNode) -> Option<&'a UiNode> {
        let mut at = Some(node);
        while let Some(n) = at {
            if !n.takes.is_empty() {
                return Some(n);
            }
            at = n.parent.and_then(|p| self.nodes.get(&p));
        }
        None
    }

    /// The element whose keys the next key press goes to (`SPEC-0319` v15 behaviour 56f): the one
    /// a view says is focused, else the described one around the window's focus. A dialog with
    /// the focus in it goes before an element outside it that says it is focused.
    pub fn key_receiver(&self) -> Option<&UiNode> {
        let (said, around) = (self.focused(), self.around_focus());
        match (said, around) {
            (Some(s), Some(a)) if s.takes.is_empty() => match self.dialog_around(a) {
                Some(d) if !self.is_ancestor_or_self(d.id, s.id) => Some(a),
                _ => Some(s),
            },
            (Some(s), _) => Some(s),
            (None, a) => a,
        }
    }

    /// The shown modal dialog that is reserved for the user, if any — the question the toolkit
    /// draws where the platform has no alert (`SPEC-0281` v4 behaviour 9): while it is shown, no
    /// external client acts in the window (behaviour 35, v6).
    pub fn reserved_modal(&self) -> Option<&UiNode> {
        self.iter()
            .filter(|n| n.reserved.is_some() && n.node.is_modal() && n.visible())
            .last()
    }

    /// Whether `id` has the focus.
    pub fn is_focused(&self, id: ElementId) -> bool {
        self.focused_id == Some(id)
    }

    /// Whether `ancestor` is `id` or one of its ancestors.
    pub fn is_ancestor_or_self(&self, ancestor: ElementId, mut id: ElementId) -> bool {
        loop {
            if id == ancestor {
                return true;
            }
            match self.nodes.get(&id).and_then(|n| n.parent) {
                Some(p) => id = p,
                None => return false,
            }
        }
    }

    /// The descendants of `id` (not itself), in paint order.
    pub fn descendants(&self, id: ElementId) -> Vec<ElementId> {
        self.iter()
            .filter(|n| n.id != id && self.is_ancestor_or_self(id, n.id))
            .map(|n| n.id)
            .collect()
    }

    /// The first visible node painted after `target` at the point that is neither an ancestor
    /// nor a part of `target` (behaviour 12, "receives the event"). An overlay that lies within
    /// the bounds of `target` is no part of it but covers it, with all that is in the overlay.
    pub fn obscuring(&self, target: ElementId, x: f32, y: f32) -> Option<&UiNode> {
        let t = self.nodes.get(&target)?;
        self.iter()
            .filter(|n| n.order > t.order)
            .filter(|n| n.visible_bounds.is_some_and(|b| b.contains(x, y)))
            .filter(|n| !self.is_ancestor_or_self(n.id, target) && !self.is_part_of(n.id, target))
            .last()
    }

    /// Whether `id` is a descendant of `target` with no overlay between them.
    fn is_part_of(&self, mut id: ElementId, target: ElementId) -> bool {
        while id != target {
            match self.nodes.get(&id) {
                Some(n) if !n.overlay => match n.parent {
                    Some(p) => id = p,
                    None => return false,
                },
                _ => return false,
            }
        }
        true
    }

    /// The topmost visible element at `x`, `y` (the one painted last), if any.
    pub fn topmost_at(&self, x: f32, y: f32) -> Option<&UiNode> {
        self.iter()
            .filter(|n| n.visible_bounds.is_some_and(|b| b.contains(x, y)))
            .max_by_key(|n| n.order)
    }

    /// Text of the node and its descendants, values of secret nodes left out.
    pub fn text_of(&self, id: ElementId, view: &View) -> String {
        let mut parts = Vec::new();
        for n in std::iter::once(id).chain(self.descendants(id)) {
            if let Some(node) = self.nodes.get(&n) {
                if let Some(name) = node.name() {
                    parts.push(name.to_owned());
                }
                if let Some(v) = view.value_of(node) {
                    parts.push(v.to_owned());
                }
            }
        }
        parts.join(" ")
    }
}

/// Who reads the tree, for masking (behaviour 33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct View {
    /// An external client (not the in-process self-test).
    pub external: bool,
    /// The client has `terminal-read`.
    pub terminal_read: bool,
}

impl View {
    /// The in-process view (the self-test).
    pub fn in_process() -> Self {
        Self {
            external: false,
            terminal_read: true,
        }
    }

    /// The value `node` shows this reader, if any.
    pub fn value_of<'a>(&self, node: &'a UiNode) -> Option<&'a str> {
        if node.secret {
            return None;
        }
        match node.text_class {
            TextClass::Terminal | TextClass::TerminalSecret if !self.terminal_read => None,
            TextClass::OutsideWorkspace if self.external => None,
            TextClass::AssistiveOnly => None,
            _ => node.raw_value(),
        }
    }
}

/// An element as queries, errors and traces show it (behaviour 23), masked for its reader.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementInfo {
    /// Node id.
    pub id: ElementId,
    /// Role name.
    pub role: String,
    /// Accessible name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Test id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_id: Option<String>,
    /// Value, masked (never for secret nodes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Secret node.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// For secret nodes: whether the value is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty: Option<bool>,
    /// States that hold (`disabled`, `focused`, `selected`, `expanded`, `collapsed`, `checked`,
    /// `unchecked`, `read-only`, `busy`, `hidden`).
    pub states: Vec<String>,
    /// Painted bounds.
    pub bounds: Rect,
    /// Visible part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_bounds: Option<Rect>,
    /// AccessKit actions by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    /// Declared effects (`None`: undeclared).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effects: Option<Vec<Effect>>,
    /// Reserved for the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reserved: Option<Reserved>,
    /// Opening it (a double click) is reserved for the user (`SPEC-0319` v10 behaviour 16d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens_reserved: Option<Reserved>,
    /// Spoken by a screen reader when it comes or changes: `polite` or `assertive`
    /// (`SPEC-0319` v18 behaviour 45c).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<String>,
    /// The caret of an editor, counted from 1 (`SPEC-0319` v21 behaviour 45f).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caret: Option<ShownPlace>,
    /// What is selected in an editor, counted from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<ShownSelection>,
}

impl ElementInfo {
    /// `node` of `tree` as `view` may see it.
    pub fn of(tree: &Tree, node: &UiNode, view: &View) -> Self {
        let mut states = Vec::new();
        let n = &node.node;
        if n.is_disabled() {
            states.push("disabled".into());
        }
        if tree.is_focused(node.id) {
            states.push("focused".into());
        }
        if n.is_selected() == Some(true) {
            states.push("selected".into());
        }
        match n.is_expanded() {
            Some(true) => states.push("expanded".into()),
            Some(false) => states.push("collapsed".into()),
            None => {}
        }
        match node.checked() {
            Some(true) => states.push("checked".into()),
            Some(false) => states.push("unchecked".into()),
            None => {}
        }
        if n.is_read_only() {
            states.push("read-only".into());
        }
        if n.is_busy() {
            states.push("busy".into());
        }
        if !node.visible() {
            states.push("hidden".into());
        }
        // Who may not read the text learns nothing of the caret in it either.
        let text = node.text.as_ref().filter(|_| view.value_of(node).is_some());
        Self {
            id: node.id,
            role: role_name(node.role()),
            name: node.name().map(str::to_owned),
            test_id: node.test_id().map(str::to_owned),
            value: view.value_of(node).map(str::to_owned),
            description: n.description().map(str::to_owned),
            secret: node.secret,
            empty: node.secret.then_some(node.empty),
            states,
            bounds: node.bounds(),
            visible_bounds: node.visible_bounds,
            actions: node.action_names().into_iter().map(str::to_owned).collect(),
            effects: node.effects.clone(),
            reserved: node.reserved,
            opens_reserved: node.opens,
            live: node.live().map(str::to_owned),
            caret: text.map(|t| t.caret.into()),
            selection: text.and_then(|t| t.selection()),
        }
    }

    /// One line of the text outline: `role "name" #id [states]`.
    pub fn outline(&self) -> String {
        let mut line = self.role.clone();
        if let Some(n) = &self.name {
            line.push_str(&format!(" {n:?}"));
        }
        if let Some(id) = &self.test_id {
            line.push_str(&format!(" #{id}"));
        }
        if let Some(v) = &self.value {
            let short: String = v.chars().take(60).collect();
            line.push_str(&format!(" value={short:?}"));
        }
        if self.secret {
            line.push_str(if self.empty == Some(true) {
                " (secret, empty)"
            } else {
                " (secret)"
            });
        }
        if !self.states.is_empty() {
            line.push_str(&format!(" [{}]", self.states.join(", ")));
        }
        if let Some(live) = &self.live {
            line.push_str(&format!(" (live, {live})"));
        }
        line
    }
}

/// What the elements of a window said of themselves, in the order they said it. Nearly all say the
/// same in the next frame; they then share what was kept, which also tells that nothing changed.
#[derive(Debug, Default)]
pub struct Said {
    kept: Vec<Rc<Semantics>>,
    next: usize,
}

impl Said {
    /// Starts a frame; forgets what the last one did not say again.
    pub fn begin(&mut self) {
        self.kept.truncate(self.next);
        self.next = 0;
    }

    /// `semantics`, or what was kept when the element said the same in the last frame. The text
    /// of a secret is not kept.
    pub fn keep(&mut self, mut semantics: Semantics) -> Rc<Semantics> {
        semantics.drop_secret();
        let at = self.next;
        self.next += 1;
        match self.kept.get_mut(at) {
            Some(kept) if **kept == semantics => {}
            Some(kept) => *kept = Rc::new(semantics),
            None => self.kept.push(Rc::new(semantics)),
        }
        self.kept[at].clone()
    }
}

/// An element as it was painted: what it says, its bounds and the visible part of them.
#[derive(Debug, Clone)]
struct Painted {
    said: Rc<Semantics>,
    bounds: Rect,
    visible: Option<Rect>,
    text: Option<Arc<ShownText>>,
}

impl Painted {
    fn same_words(&self, other: &Self) -> bool {
        (Rc::ptr_eq(&self.said, &other.said) || self.said == other.said) && self.text == other.text
    }

    /// Whether both are the same node in the same place of the tree: what the id and the parent
    /// come from is equal.
    fn same_place(&self, other: &Self) -> bool {
        let (a, b) = (&self.said, &other.said);
        self.bounds == other.bounds
            && a.test_id == b.test_id
            && a.overlay == b.overlay
            && a.live.is_some() == b.live.is_some()
            && (a.test_id.is_some() || (a.role == b.role && a.name == b.name))
    }

    /// The node `id`, without its place in the tree.
    fn node(&self, id: ElementId) -> UiNode {
        let (sem, bounds) = (&*self.said, self.bounds);
        let mut node = Node::new(sem.role);
        if let Some(n) = &sem.name {
            node.set_label(n.as_str());
        }
        if let Some(d) = &sem.description {
            node.set_description(d.as_str());
        }
        let shown = self.text.as_ref().filter(|_| !sem.secret);
        let value = shown.map(|t| t.value()).or_else(|| sem.value.clone());
        let empty = value.as_deref().is_none_or(str::is_empty);
        if !sem.secret
            && let Some(v) = value
        {
            node.set_value(v);
        }
        if let Some(t) = &sem.test_id {
            node.set_author_id(t.as_str());
        }
        node.set_bounds(accesskit::Rect {
            x0: f64::from(bounds.x),
            y0: f64::from(bounds.y),
            x1: f64::from(bounds.x + bounds.w),
            y1: f64::from(bounds.y + bounds.h),
        });
        if sem.disabled {
            node.set_disabled();
        }
        if sem.read_only {
            node.set_read_only();
        }
        if sem.busy {
            node.set_busy();
        }
        if sem.modal {
            node.set_modal();
        }
        if let Some(k) = &sem.keyboard_shortcut {
            node.set_keyboard_shortcut(k.as_str());
        }
        if let Some(s) = sem.selected {
            node.set_selected(s);
        }
        if let Some(e) = sem.expanded {
            node.set_expanded(e);
        }
        if let Some(c) = sem.checked {
            node.set_toggled(if c { Toggled::True } else { Toggled::False });
        }
        if let Some(live) = sem.live {
            node.set_live(live);
        }
        if self.visible.is_none() {
            node.set_hidden();
        }
        for a in &sem.actions {
            node.add_action(*a);
        }
        UiNode {
            id,
            node,
            parent: None,
            children: Vec::new(),
            visible_bounds: self.visible,
            secret: sem.secret,
            empty,
            effects: sem.effects.clone(),
            reserved: sem.reserved,
            text_class: sem.text_class,
            overlay: sem.overlay,
            own_keys: sem.own_keys.clone(),
            takes: sem.takes.clone(),
            drops: sem.drops.clone(),
            opens: sem.opens,
            text: shown.cloned(),
            order: 0,
        }
    }
}

/// The last finished frame of a window, from which the next tree takes what did not change.
#[derive(Debug, Default)]
pub struct LastFrame {
    painted: Vec<Painted>,
    tree: Tree,
    /// The node of the last element that said the arrow keys stand on it.
    announced: Option<ElementId>,
    /// The emptied list of the frame before, whose memory the next one takes.
    spare: Vec<Painted>,
}

/// Collects the nodes one frame paints (the bridge producer's toolkit-free part).
#[derive(Debug, Default)]
pub struct TreeBuilder {
    entries: Vec<Painted>,
    focus_in: Option<usize>,
    keys_at: KeysAt,
    /// The texts shown, by the test ids of their editors.
    texts: Vec<(String, ShownText)>,
}

impl TreeBuilder {
    /// An empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty builder for the frame after `last`.
    pub fn after(last: &mut LastFrame) -> Self {
        Self {
            entries: std::mem::take(&mut last.spare),
            ..Self::default()
        }
    }

    /// Records an element painted at `bounds` whose visible part (clipped by the scroll areas
    /// and windows around it) is `visible`.
    pub fn push(&mut self, mut semantics: Semantics, bounds: Rect, visible: Option<Rect>) {
        semantics.drop_secret();
        self.push_kept(Rc::new(semantics), bounds, visible);
    }

    /// The same for what [`Said::keep`] returned.
    pub fn push_kept(&mut self, said: Rc<Semantics>, bounds: Rect, visible: Option<Rect>) {
        self.entries.push(Painted {
            said,
            bounds,
            visible,
            text: None,
        });
    }

    /// What the editor with the test id `of` shows; it is known only when the editor is laid out,
    /// after it was recorded.
    pub fn text(&mut self, of: String, text: ShownText) {
        self.texts.push((of, text));
    }

    /// Notes that the window's focus is on the element recorded at `index` or, undescribed, in it.
    pub fn focus_in(&mut self, index: usize) {
        self.focus_in = Some(index);
    }

    /// Notes where the window's focus is when no described element is around it.
    pub fn keys_at(&mut self, at: KeysAt) {
        self.keys_at = at;
    }

    /// Number of elements recorded.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether nothing was recorded.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The tree of frame `frame`. Ids come from test ids (else role, name and the position among
    /// equal siblings), so a node keeps its id from frame to frame. A later element with the same
    /// test id as an earlier one replaces it (an element painted twice in one frame).
    pub fn finish(self, frame: u64) -> Tree {
        self.finish_after(&mut LastFrame::default(), frame)
    }

    /// The same tree as [`Self::finish`] makes, taking the nodes that did not change from `last`,
    /// and `last` becomes this frame. What was painted is compared as a whole in every frame, so
    /// the tree is always that of the frame that was painted.
    pub fn finish_after(mut self, last: &mut LastFrame, frame: u64) -> Tree {
        for (of, text) in std::mem::take(&mut self.texts) {
            let mut entries = self.entries.iter_mut();
            if let Some(of) = entries.rfind(|e| e.said.test_id.as_deref() == Some(of.as_str())) {
                of.text = Some(Arc::new(text));
            }
        }
        let mut tree = match changed(&last.painted, &self.entries, &last.tree) {
            Some(changed) if changed.is_empty() => last.tree.clone(),
            Some(changed) => {
                let mut tree = last.tree.clone();
                let nodes = Arc::make_mut(&mut tree.nodes);
                for at in changed {
                    let old = &mut nodes.list[at];
                    *old = Arc::new(UiNode {
                        parent: old.parent,
                        children: old.children.clone(),
                        order: old.order,
                        ..self.entries[at].node(old.id)
                    });
                }
                // Each element is a node of its own here, at the same place in both lists.
                let last_of = |says: fn(&Semantics) -> bool| {
                    let at = self.entries.iter().rposition(|e| says(&e.said));
                    at.map(|at| tree.nodes.list[at].id)
                };
                last.announced = last_of(|s| s.announced);
                tree.focused_id = last_of(|s| s.focused);
                tree
            }
            None => {
                let (tree, announced) = whole(&self.entries);
                last.announced = announced;
                tree
            }
        };
        tree.frame = frame;
        tree.keys_at = self.keys_at;
        // An element painted twice is one node: its place in the list says nothing then.
        tree.around_id = self.focus_in.and_then(|at| {
            if self.entries.len() == tree.len() {
                return tree.nodes.list.get(at).map(|n| n.id);
            }
            ids(&self.entries).nth(at)
        });
        // An open menu takes every key and leaves the window's focus where it was: what is read is
        // its chosen item, else the menu (`SPEC-0124` v23 behaviour 25).
        let role = |id: &ElementId| tree.nodes.get(id).map(UiNode::role);
        let menu = tree.focused_id.filter(|id| role(id) == Some(Role::Menu));
        let item = last.announced.filter(|id| role(id) == Some(Role::MenuItem));
        tree.announced_id = match tree.around_id {
            _ if menu.is_some() => item.or(menu),
            Some(a) => last
                .announced
                .or(tree.focused_id)
                .filter(|s| tree.is_ancestor_or_self(a, *s))
                .or(Some(a)),
            None => tree.focused_id,
        };
        last.spare = std::mem::replace(&mut last.painted, self.entries);
        last.spare.clear();
        last.tree = tree.clone();
        tree
    }
}

/// Which elements of `now` say something else than in `last`, whose tree is `tree`; `None` when
/// elements came, went or moved, so that the tree has to be built anew.
fn changed(last: &[Painted], now: &[Painted], tree: &Tree) -> Option<Vec<usize>> {
    if last.len() != now.len() || tree.len() != now.len() {
        return None;
    }
    let mut changed = Vec::new();
    for (at, (then, now)) in last.iter().zip(now).enumerate() {
        if then.same_words(now) && then.bounds == now.bounds {
            if then.visible != now.visible {
                changed.push(at);
            }
        } else if then.same_place(now) {
            changed.push(at);
        } else {
            return None;
        }
    }
    Some(changed)
}

/// The id of each of `painted`.
fn ids(painted: &[Painted]) -> impl Iterator<Item = ElementId> {
    use std::fmt::Write;
    let mut ordinal: HashMap<u64, usize> = HashMap::new();
    painted.iter().map(move |p| {
        let mut key = Fnv::new();
        // Writing into the hash cannot fail.
        let _ = match &p.said.test_id {
            Some(t) => write!(key, "id:{t}"),
            None => {
                let name = p.said.name.as_deref().unwrap_or("");
                let _ = write!(key, "anon:{}:{name}", role_name(p.said.role));
                let n = ordinal.entry(key.0).or_insert(0);
                *n += 1;
                write!(key, ":{n}")
            }
        };
        key.id()
    })
}

/// The tree of `painted`, and the node of the last one that said the arrow keys stand on it.
fn whole(painted: &[Painted]) -> (Tree, Option<ElementId>) {
    let mut places: HashMap<ElementId, usize> = HashMap::with_capacity(painted.len());
    let mut list: Vec<UiNode> = Vec::with_capacity(painted.len());
    let mut focus: Vec<bool> = Vec::with_capacity(painted.len());
    let mut announced = None;
    for (p, id) in painted.iter().zip(ids(painted)) {
        if p.said.announced {
            announced = Some(id);
        }
        let node = p.node(id);
        match places.get(&id) {
            Some(&at) => {
                list[at] = node;
                focus[at] = p.said.focused;
            }
            None => {
                places.insert(id, list.len());
                list.push(node);
                focus.push(p.said.focused);
            }
        }
    }
    let placed: Vec<Placed> = list
        .iter()
        .map(|n| Placed {
            bounds: n.bounds(),
            overlay: n.overlay,
            leaf: n.node.live().is_some(),
        })
        .collect();
    // Equal bounds could make two nodes each other's parent; the earlier one wins.
    for (at, parent) in parents(&placed).into_iter().enumerate() {
        list[at].order = at;
        if let Some(parent) = parent {
            list[at].parent = Some(list[parent].id);
            let id = list[at].id;
            list[parent].children.push(id);
        }
    }
    let focused_id = focus.iter().rposition(|on| *on).map(|at| list[at].id);
    let tree = Tree {
        nodes: Arc::new(Nodes {
            list: list.into_iter().map(Arc::new).collect(),
            places: Arc::new(places),
        }),
        focused_id,
        ..Tree::default()
    };
    (tree, announced)
}

/// What the hierarchy comes from.
#[derive(Debug, Clone, Copy)]
struct Placed {
    bounds: Rect,
    overlay: bool,
    /// A spoken sentence: platforms speak what is in one too, such as a button beside the words.
    leaf: bool,
}

/// Whether element `j` can be the parent of element `i`: it contains it, equal ones only when
/// painted earlier. An overlay is never the parent of an element painted before it, a spoken
/// sentence never one at all.
fn can_hold(all: &[Placed], j: usize, i: usize) -> bool {
    let (p, b) = (&all[j], &all[i].bounds);
    j != i
        && !p.leaf
        && p.bounds.contains_rect(b)
        && (!p.bounds.same(b) || j < i)
        && !(p.overlay && j > i)
}

/// The smallest of `candidates` that can be the parent of element `i`. What lies below the overlay
/// that holds `i` is not its parent, however small it is: a dialog over the editor holds its own
/// buttons (`SPEC-0388` behaviour 71).
fn smallest(
    all: &[Placed],
    candidates: impl Iterator<Item = usize> + Clone,
    i: usize,
) -> Option<usize> {
    let holding = candidates.filter(|j| can_hold(all, *j, i));
    let over = (holding.clone().filter(|j| *j < i && all[*j].overlay))
        .max()
        .unwrap_or(0);
    holding.filter(|j| *j >= over).min_by(|a, b| {
        let (x, y) = (all[*a].bounds.area(), all[*b].bounds.area());
        x.total_cmp(&y).then(b.cmp(a))
    })
}

/// The parent of each element, from the bounds. A frame has up to thousands of elements, so only
/// those of the same height in the window are compared: the window is cut into strips, and an
/// element's parent is in the strip of its upper edge.
fn parents(all: &[Placed]) -> Vec<Option<usize>> {
    const STRIPS: usize = 256;
    let top = all.iter().map(|p| p.bounds.y).fold(f32::MAX, f32::min);
    let end = all
        .iter()
        .map(|p| p.bounds.y + p.bounds.h)
        .fold(f32::MIN, f32::max);
    let height = ((end - top) / STRIPS as f32).max(1.);
    // The cast clamps to 0 below; the tolerance of `contains_rect` is half a pixel.
    let strip = |y: f32| (((y - top) / height) as usize).min(STRIPS - 1);
    let mut strips: Vec<Vec<usize>> = vec![Vec::new(); STRIPS];
    for (j, Placed { bounds: b, .. }) in all.iter().enumerate() {
        let (from, to) = (strip(b.y - 1.), strip(b.y + b.h.max(0.) + 1.));
        for s in &mut strips[from..=to] {
            s.push(j);
        }
    }
    (0..all.len())
        .map(|i| smallest(all, strips[strip(all[i].bounds.y)].iter().copied(), i))
        .collect()
}

/// FNV-1a of what is written to it: the node id of a key.
#[derive(Clone, Copy)]
pub(crate) struct Fnv(u64);

impl Fnv {
    pub(crate) fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub(crate) fn id(self) -> ElementId {
        // AccessKit reserves no ids, but 0 reads like "none" in logs.
        self.0.max(1)
    }
}

impl std::fmt::Write for Fnv {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for b in s.bytes() {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Ok(())
    }
}

impl Tree {
    /// The tree in the text outline of behaviour 24: `role "name" #id [states]`, indented by
    /// depth, limited to `max_nodes`; the second value says how many were left out.
    pub fn outline(
        &self,
        from: Option<ElementId>,
        depth: usize,
        max_nodes: usize,
        view: &View,
    ) -> (String, usize) {
        let mut out = String::new();
        let mut count = 0usize;
        let mut left = 0usize;
        let starts = match from {
            Some(id) => vec![id],
            None => self.roots(),
        };
        let mut stack: Vec<(ElementId, usize)> = starts.into_iter().rev().map(|i| (i, 0)).collect();
        while let Some((id, d)) = stack.pop() {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            if count >= max_nodes {
                left += 1;
                continue;
            }
            count += 1;
            out.push_str(&"  ".repeat(d));
            out.push_str(&ElementInfo::of(self, node, view).outline());
            out.push('\n');
            if d + 1 < depth {
                for c in node.children.iter().rev() {
                    stack.push((*c, d + 1));
                }
            } else {
                left += self.descendants(id).len();
            }
        }
        (out, left)
    }

    /// The tree as JSON: nested elements, limited by `depth` and `max_nodes`.
    pub fn to_json(
        &self,
        from: Option<ElementId>,
        depth: usize,
        max_nodes: usize,
        view: &View,
    ) -> (serde_json::Value, usize) {
        let mut budget = max_nodes;
        let mut left = 0usize;
        let starts = match from {
            Some(id) => vec![id],
            None => self.roots(),
        };
        let nodes: Vec<serde_json::Value> = starts
            .into_iter()
            .filter_map(|id| self.json_node(id, 0, depth, &mut budget, &mut left, view))
            .collect();
        (serde_json::Value::Array(nodes), left)
    }

    fn json_node(
        &self,
        id: ElementId,
        d: usize,
        depth: usize,
        budget: &mut usize,
        left: &mut usize,
        view: &View,
    ) -> Option<serde_json::Value> {
        let node = self.nodes.get(&id)?;
        if *budget == 0 {
            *left += 1 + self.descendants(id).len();
            return None;
        }
        *budget -= 1;
        let mut value = serde_json::to_value(ElementInfo::of(self, node, view)).ok()?;
        if d + 1 < depth {
            let children: Vec<serde_json::Value> = node
                .children
                .iter()
                .filter_map(|c| self.json_node(*c, d + 1, depth, budget, left, view))
                .collect();
            if !children.is_empty() {
                value["children"] = serde_json::Value::Array(children);
            }
        } else {
            *left += self.descendants(id).len();
        }
        Some(value)
    }

    /// What changed from `before` to this tree: added, removed and changed nodes with the changed
    /// properties, masked for `view` (behaviour 27).
    pub fn diff(&self, before: &Tree, view: &View) -> TreeDiff {
        let old: BTreeSet<ElementId> = before.iter().map(|n| n.id).collect();
        let new: BTreeSet<ElementId> = self.iter().map(|n| n.id).collect();
        let node = |t: &Tree, id: &ElementId| t.nodes.list[t.nodes.places[id]].clone();
        let info = |t: &Tree, id: &ElementId| ElementInfo::of(t, &node(t, id), view);
        let mut changed = Vec::new();
        for id in old.intersection(&new) {
            if Arc::ptr_eq(&node(before, id), &node(self, id))
                && before.is_focused(*id) == self.is_focused(*id)
            {
                continue;
            }
            let a = info(before, id);
            let b = info(self, id);
            if a == b {
                continue;
            }
            let mut props = Vec::new();
            if a.name != b.name {
                props.push("name");
            }
            if a.value != b.value || a.empty != b.empty {
                props.push("value");
            }
            if a.states != b.states {
                props.push("states");
            }
            if a.bounds != b.bounds || a.visible_bounds != b.visible_bounds {
                props.push("bounds");
            }
            if a.actions != b.actions || a.effects != b.effects {
                props.push("actions");
            }
            if a.live != b.live {
                props.push("live");
            }
            if a.caret != b.caret || a.selection != b.selection {
                props.push("caret");
            }
            if props.is_empty() {
                props.push("other");
            }
            changed.push(ChangedNode {
                element: b,
                properties: props.into_iter().map(str::to_owned).collect(),
            });
        }
        TreeDiff {
            added: new.difference(&old).map(|id| info(self, id)).collect(),
            removed: old.difference(&new).copied().collect(),
            changed,
        }
    }
}

/// Tree changes between two frames.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TreeDiff {
    /// New nodes.
    pub added: Vec<ElementInfo>,
    /// Ids of nodes that are gone.
    pub removed: Vec<ElementId>,
    /// Nodes whose properties changed.
    pub changed: Vec<ChangedNode>,
}

impl TreeDiff {
    /// Whether nothing changed.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

/// A node and the properties of it that changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangedNode {
    /// The node now.
    pub element: ElementInfo,
    /// `name`, `value`, `states`, `bounds`, `actions`, `live`.
    pub properties: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(x, y, w, h)
    }

    /// The strips change only how fast the parents are found.
    #[test]
    fn parents_are_those_of_comparing_every_pair() {
        let placed = |bounds, overlay, leaf| Placed {
            bounds,
            overlay,
            leaf,
        };
        let mut seed = 7u64;
        let mut next = |below: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ((seed >> 33) % below) as f32
        };
        for round in 0..20 {
            let mut all = vec![placed(Rect::new(0., 0., 1400., 900.), false, false)];
            for n in 0..400u64 {
                let (w, h) = (next(700) / 2., next(400) / 2.);
                let r = Rect::new(next(1400), next(1200) - 150.25, w, h);
                all.push(placed(r, n % 9 == 0, n % 11 == 0));
                if n % 7 == 0 {
                    all.push(placed(r, false, false));
                }
            }
            let every: Vec<Option<usize>> = (0..all.len())
                .map(|i| smallest(&all, 0..all.len(), i))
                .collect();
            assert!(every.iter().flatten().count() > 300);
            assert_eq!(parents(&all), every, "round {round}");
        }
    }

    /// SPEC-0388 behaviour 71: a dialog larger than what lies below it keeps its own buttons, with
    /// and without a group between, and what was painted below keeps its parent.
    #[test]
    fn what_lies_below_a_dialog_is_not_the_parent_of_its_buttons() {
        let mut b = TreeBuilder::new();
        for (sem, at) in [
            (
                Semantics::new(Role::Group).test_id("area"),
                r(0., 0., 1372., 900.),
            ),
            (
                Semantics::new(Role::List).test_id("empty"),
                r(300., 60., 900., 700.),
            ),
            (
                Semantics::new(Role::ListItem).test_id("hint"),
                r(310., 400., 90., 20.),
            ),
            (
                Semantics::new(Role::Dialog).test_id("dialog"),
                r(200., 50., 1010., 720.),
            ),
            (
                Semantics::new(Role::Button).test_id("close"),
                r(1150., 70., 24., 24.),
            ),
            (
                Semantics::new(Role::Group).test_id("page"),
                r(420., 100., 700., 600.),
            ),
            (
                Semantics::new(Role::Button).test_id("reset"),
                r(500., 120., 80., 24.),
            ),
        ] {
            b.push(sem, at, Some(at));
        }
        let t = b.finish(1);
        let node = |s: &str| t.iter().find(|n| n.test_id() == Some(s)).unwrap();
        for (child, parent) in [
            ("close", "dialog"),
            ("page", "dialog"),
            ("reset", "page"),
            ("dialog", "area"),
            ("empty", "area"),
            ("hint", "empty"),
        ] {
            assert_eq!(node(child).parent, Some(node(parent).id), "{child}");
        }
    }

    #[test]
    fn roles_parse_as_locators_write_them() {
        assert_eq!(parse_role("button"), Some(Role::Button));
        assert_eq!(parse_role("treeitem"), Some(Role::TreeItem));
        assert_eq!(parse_role("tree-item"), Some(Role::TreeItem));
        assert_eq!(parse_role("menuitem"), Some(Role::MenuItem));
        assert_eq!(parse_role("textbox"), Some(Role::TextInput));
        assert_eq!(parse_role("PasswordInput"), Some(Role::PasswordInput));
        assert_eq!(parse_role("nonsense"), None);
        assert_eq!(role_name(Role::MultilineTextInput), "multilinetextinput");
    }

    #[test]
    fn parents_come_from_bounds_and_overlays_cover() {
        let mut b = TreeBuilder::new();
        let window = r(0., 0., 800., 600.);
        b.push(
            Semantics::new(Role::Tree).test_id("project-tree"),
            r(0., 40., 200., 500.),
            Some(r(0., 40., 200., 500.)),
        );
        b.push(
            Semantics::new(Role::TreeItem)
                .name("main.rs")
                .test_id("tree-main.rs"),
            r(0., 60., 200., 20.),
            Some(r(0., 60., 200., 20.)),
        );
        // The same row marked twice (row id and file name): the second is the first's child.
        b.push(
            Semantics::marked("tree-row-3"),
            r(0., 60., 200., 20.),
            Some(r(0., 60., 200., 20.)),
        );
        // A menu painted later over the tree.
        b.push(
            Semantics::new(Role::Menu).test_id("context-menu"),
            r(10., 50., 300., 200.),
            Some(r(10., 50., 300., 200.)),
        );
        b.push(
            Semantics::new(Role::MenuItem)
                .name("Copy")
                .test_id("menu-Copy"),
            r(10., 60., 300., 20.),
            Some(r(10., 60., 300., 20.)),
        );
        let _ = window;
        let t = b.finish(7);
        let id = |s: &str| t.iter().find(|n| n.test_id() == Some(s)).unwrap().id;
        assert_eq!(
            t.get(id("tree-main.rs")).unwrap().parent,
            Some(id("project-tree"))
        );
        assert_eq!(
            t.get(id("tree-row-3")).unwrap().parent,
            Some(id("tree-main.rs"))
        );
        assert_eq!(
            t.get(id("menu-Copy")).unwrap().parent,
            Some(id("context-menu"))
        );
        // The menu is not the tree's parent though it was painted over it.
        assert_eq!(t.get(id("project-tree")).unwrap().parent, None);
        // At the row's centre the menu item covers the row.
        let (x, y) = t.get(id("tree-main.rs")).unwrap().bounds().centre();
        assert_eq!(
            t.obscuring(id("tree-main.rs"), x, y).map(|n| n.id),
            Some(id("menu-Copy"))
        );
        // The row's own second mark does not count as covering it.
        assert_eq!(t.obscuring(id("menu-Copy"), 150., 70.), None);
        assert_eq!(t.frame, 7);
        // A menu within the bounds of what it was opened over covers it all the same.
        let mut b = TreeBuilder::new();
        for (s, at) in [
            (
                Semantics::new(Role::List).test_id("list"),
                r(0., 0., 400., 400.),
            ),
            (
                Semantics::new(Role::ListItem).test_id("item"),
                r(0., 40., 400., 20.),
            ),
            (
                Semantics::new(Role::Menu).test_id("menu"),
                r(10., 30., 200., 100.),
            ),
            (
                Semantics::new(Role::MenuItem).test_id("copy"),
                r(10., 40., 200., 20.),
            ),
        ] {
            b.push(s, at, Some(at));
        }
        let t = b.finish(8);
        let id = |s: &str| t.iter().find(|n| n.test_id() == Some(s)).unwrap().id;
        assert_eq!(t.get(id("menu")).unwrap().parent, Some(id("list")));
        let covers = |of: &str, x: f32| t.obscuring(id(of), x, 50.).map(|n| n.id);
        // The entry is the menu's, not the smaller item's under it, and covers both with the menu.
        assert_eq!(t.get(id("copy")).unwrap().parent, Some(id("menu")));
        assert_eq!(covers("list", 50.), Some(id("copy")));
        assert_eq!(covers("item", 50.), Some(id("copy")));
        assert_eq!(covers("item", 205.), Some(id("copy")));
        assert_eq!(covers("copy", 50.), None, "nothing lies over the entry");
        assert_eq!(covers("list", 300.), None, "beside the menu");
    }

    #[test]
    fn secret_values_never_enter_the_tree() {
        let mut b = TreeBuilder::new();
        b.push(
            Semantics::new(Role::PasswordInput)
                .name("Password")
                .value("hunter2-known-secret"),
            r(0., 0., 100., 20.),
            Some(r(0., 0., 100., 20.)),
        );
        b.push(
            Semantics::new(Role::TextInput)
                .name("Token")
                .value("tok-known-secret")
                .secret(),
            r(0., 30., 100., 20.),
            Some(r(0., 30., 100., 20.)),
        );
        let t = b.finish(1);
        let all = format!("{t:?}");
        assert!(!all.contains("known-secret"), "{all}");
        let view = View::in_process();
        let (json, _) = t.to_json(None, 10, 100, &view);
        assert!(!json.to_string().contains("known-secret"));
        assert_eq!(json[0]["secret"], true);
        assert_eq!(json[0]["empty"], false);
    }

    #[test]
    fn hidden_and_clipped_nodes() {
        let mut b = TreeBuilder::new();
        b.push(Semantics::marked("gone"), r(0., 300., 10., 10.), None);
        b.push(
            Semantics::marked("cut"),
            r(0., 0., 10., 30.),
            Some(r(0., 0., 10., 16.)),
        );
        let t = b.finish(1);
        let gone = t.iter().find(|n| n.test_id() == Some("gone")).unwrap();
        assert!(!gone.visible());
        let cut = t.iter().find(|n| n.test_id() == Some("cut")).unwrap();
        assert!(cut.visible());
        assert_eq!(cut.visible_bounds, Some(r(0., 0., 10., 16.)));
    }

    #[test]
    fn ids_are_stable_across_frames() {
        let build = |frame| {
            let mut b = TreeBuilder::new();
            b.push(
                Semantics::new(Role::Button).name("Commit"),
                r(0., 0., 10., 10.),
                Some(r(0., 0., 10., 10.)),
            );
            b.push(
                Semantics::marked("x"),
                r(20., 0., 10., 10.),
                Some(r(20., 0., 10., 10.)),
            );
            b.finish(frame)
        };
        let (a, b) = (build(1), build(2));
        let ids = |t: &Tree| t.iter().map(|n| n.id).collect::<Vec<_>>();
        assert_eq!(ids(&a), ids(&b));
        assert!(b.diff(&a, &View::in_process()).is_empty());
    }

    /// What is painted in a frame of the tests below.
    type Entries = Vec<(Semantics, Rect, Option<Rect>)>;

    fn collected(entries: &Entries, said: &mut Said, focus: Option<usize>) -> TreeBuilder {
        let mut b = TreeBuilder::new();
        said.begin();
        for (semantics, bounds, visible) in entries {
            b.push_kept(said.keep(semantics.clone()), *bounds, *visible);
        }
        if let Some(at) = focus.filter(|at| *at < entries.len()) {
            b.focus_in(at);
        }
        b
    }

    /// Whatever changes from frame to frame, the tree is the one a window without a memory builds.
    #[test]
    fn a_kept_frame_gives_the_tree_of_a_new_one() {
        let mut seed = 11u64;
        let mut next = move |below: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % below
        };
        let button = |n: usize| {
            let rect = r((n % 9) as f32 * 40., (n % 23) as f32 * 20., 30., 15.);
            let said = Semantics::new(Role::Button).name(format!("Button {}", n % 40));
            let said = if n.is_multiple_of(3) {
                said
            } else {
                said.test_id(format!("b-{n}"))
            };
            (said, rect, Some(rect))
        };
        let (mut last, mut said) = (LastFrame::default(), Said::default());
        let whole = r(0., 0., 400., 500.);
        let mut all: Entries = vec![(Semantics::new(Role::Window), whole, Some(whole))];
        all.extend((0..120).map(button));
        let (mut focus, mut shared) = (None, 0);
        let mut before = Tree::default();
        let mut twice = false;
        for frame in 0..600 {
            if std::mem::take(&mut twice) {
                all.pop();
            }
            let at = next(all.len());
            match next(15) {
                0 => all[at].0.name = Some(format!("Name {frame}")),
                1 => all[at].1.x += 25.,
                2 => all[at].1.h *= 4.,
                3 => all[at].0.disabled ^= true,
                4 => all[at].0.focused ^= true,
                5 => all[at].0.announced ^= true,
                6 => drop(all.remove(at)),
                7 => all.insert(at, button(1000 + frame)),
                8 => all[at].2 = None,
                9 => all[at].0.overlay ^= true,
                10 => focus = Some(at),
                // The same test id twice: the later one replaces the earlier.
                11 => {
                    all.push(all[at].clone());
                    twice = true;
                }
                12 => all[at].0.value = Some("text".into()),
                13 => {
                    let live = &mut all[at].0.live;
                    *live = live.is_none().then_some(Live::Polite);
                }
                _ => {}
            }
            let tree = collected(&all, &mut said, focus).finish_after(&mut last, frame as u64);
            let anew = collected(&all, &mut Said::default(), focus).finish(frame as u64);
            assert_eq!(tree, anew, "frame {frame}");
            if let Some(changed) = tree.changed_since(&before) {
                shared += 1;
                for node in tree.iter() {
                    let differs = before.get(node.id) != Some(node);
                    assert!(!differs || changed.contains(&node), "{frame}: {node:?}");
                }
                assert!(changed.len() <= 1, "{frame}: {changed:?}");
            }
            before = tree;
        }
        assert!(
            shared > 100,
            "{shared} frames took nodes from the one before"
        );
    }

    /// SPEC-0319 v18 AK-30: a spoken sentence reaches the tree with its text and its urgency, stays
    /// one node while it changes, and holds nothing that would be spoken with it.
    #[test]
    fn ak30_a_spoken_sentence_is_live_in_the_tree() {
        let bar = r(0., 0., 400., 20.);
        let frame = |live, text: &str| -> Entries {
            let button = r(300., 2., 80., 16.);
            vec![
                (
                    Semantics::new(Role::Status).name("Status bar"),
                    bar,
                    Some(bar),
                ),
                (Semantics::spoken("answer", text, live), bar, Some(bar)),
                (
                    Semantics::new(Role::Button).name("Trust Project…"),
                    button,
                    Some(button),
                ),
            ]
        };
        let (mut last, mut said) = (LastFrame::default(), Said::default());
        let mut show = |live, text: &str| {
            collected(&frame(live, text), &mut said, None).finish_after(&mut last, 1)
        };
        let answer = |t: &Tree| {
            let found = t.iter().find(|n| n.test_id() == Some("answer"));
            found.unwrap().clone()
        };
        let refused = show(Live::Polite, "Not started: safe mode");
        let node = answer(&refused);
        assert_eq!(node.node.live(), Some(Live::Polite));
        // What each platform speaks: the value of a label, which has no name beside it.
        assert_eq!(node.role(), Role::Label);
        assert_eq!(node.raw_value(), Some("Not started: safe mode"));
        assert_eq!(node.name(), None);
        // The button lies in the sentence's bounds and still beside it, in the bar.
        assert!(node.children.is_empty(), "{node:?}");
        let bar = refused.get(refused.roots()[0]).unwrap();
        assert_eq!((bar.role(), bar.children.len()), (Role::Status, 2));
        assert_eq!(bar.node.live(), None);

        // Only the sentence is said again when it changes, by the same node.
        let done = show(Live::Polite, "Started");
        let changed = done.changed_since(&refused).unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(
            (changed[0].id, changed[0].raw_value()),
            (node.id, Some("Started"))
        );
        let urgent = show(Live::Assertive, "Started");
        assert_eq!(urgent.changed_since(&done).unwrap().len(), 1);

        // The driver's clients read it too.
        let view = View::in_process();
        assert_eq!(urgent.diff(&done, &view).changed[0].properties, ["live"]);
        let (json, _) = urgent.to_json(None, 10, 100, &view);
        assert_eq!(json[0]["children"][0]["live"], "assertive");
        assert_eq!(json[0]["children"][1].get("live"), None);
        let (text, _) = urgent.outline(None, 10, 100, &view);
        assert!(
            text.contains("#answer value=\"Started\" (live, assertive)"),
            "{text}"
        );
        assert_eq!(answer(&show(Live::Off, "Started")).live(), None);
    }

    #[test]
    fn a_spoken_secret_has_no_words() {
        let at = r(0., 0., 100., 20.);
        let mut b = TreeBuilder::new();
        let token = Semantics::spoken("token", "tok-known-secret", Live::Polite).secret();
        b.push(token, at, Some(at));
        let tree = b.finish(1);
        assert_eq!(tree.iter().next().unwrap().raw_value(), None);
        assert!(!format!("{tree:?}").contains("known-secret"));
    }

    #[test]
    fn a_kept_frame_holds_no_text_of_a_secret() {
        let secret = |v: &str| Semantics::new(Role::PasswordInput).test_id("pw").value(v);
        let field = r(0., 0., 100., 20.);
        let (mut last, mut said) = (LastFrame::default(), Said::default());
        for (text, empty) in [("hunter2", false), ("", true), ("hunter3", false)] {
            let entries = vec![(secret(text), field, Some(field))];
            let tree = collected(&entries, &mut said, None).finish_after(&mut last, 1);
            assert_eq!(tree.iter().next().unwrap().empty, empty);
            assert!(!format!("{said:?}{last:?}{tree:?}").contains("hunter"));
        }
    }
}
