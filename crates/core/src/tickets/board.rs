//! The Kanban board over the work items (`SPEC-0352` v3 behaviours 46–53): one column per state
//! of the transition table, counts and WIP limits, swimlanes, and the person's own board
//! settings beside the grant file. The window's board and the MCP tool `ticket_board` both use
//! it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::stages::{self, Stage};
use super::{Kind, State, Ticket, beside_grant_file, canonical, inside_workspace, write_atomic};

/// The file of the person's board settings beside the grant file (behaviour 52).
pub const BOARDS_FILE: &str = "ticket-boards.toml";
/// The highest WIP limit (behaviour 50).
pub const WIP_MAX: u32 = 99;
/// The columns in their order (behaviour 47): the open states, `blocked`, then the closed ones.
pub const COLUMNS: [State; 9] = [
    State::Proposed,
    State::Ready,
    State::Assigned,
    State::InProgress,
    State::InReview,
    State::Blocked,
    State::Done,
    State::Failed,
    State::Cancelled,
];
/// The lane of cards without an assignee (behaviour 51).
pub const UNASSIGNED: &str = "Unassigned";

/// How the cards of every column are grouped (behaviour 51).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lanes {
    /// One lane.
    #[default]
    None,
    /// By assignee, "Unassigned" last.
    Assignee,
    /// By kind, in the order of behaviour 2.
    Kind,
}

impl Lanes {
    /// Every choice, in the toolbar's order.
    pub const ALL: [Lanes; 3] = [Lanes::None, Lanes::Assignee, Lanes::Kind];

    /// The name as in the settings file and the tool.
    pub fn name(self) -> &'static str {
        match self {
            Lanes::None => "none",
            Lanes::Assignee => "assignee",
            Lanes::Kind => "kind",
        }
    }

    /// The choice of a name.
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.name() == s)
    }

    /// The lane of `t`.
    pub fn lane_of(self, t: &Ticket) -> String {
        match self {
            Lanes::None => String::new(),
            Lanes::Assignee => t
                .item
                .assignee
                .as_ref()
                .map_or_else(|| UNASSIGNED.to_owned(), ToString::to_string),
            Lanes::Kind => t.item.kind.name().to_owned(),
        }
    }
}

/// The board of a workspace (behaviour 46, v4 behaviour 59).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    /// The list.
    #[default]
    List,
    /// The Kanban board.
    Board,
    /// The Scrum board (v4).
    Scrum,
    /// The Gantt board (v4).
    Gantt,
    /// The Eisenhower matrix (v4).
    Eisenhower,
    /// The cumulative flow diagram (v6 behaviour 82).
    Flow,
    /// The to-do list with Gantt bars (v7 behaviour 104).
    Todo,
    /// Kanban over an iteration with a backlog column (v7 behaviour 98).
    Scrumban,
    /// Flow, value stream, cycle times and Kaizen (v7 behaviour 101).
    Lean,
    /// Epics and milestones on a time scale (v7 behaviour 109).
    Roadmap,
}

/// The roadmap's scale (v7 behaviour 111).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoadmapScale {
    /// A column per month.
    #[default]
    Months,
    /// A column per quarter.
    Quarters,
}

impl RoadmapScale {
    /// The name as in the settings file and the tools.
    pub fn name(self) -> &'static str {
        match self {
            RoadmapScale::Months => "months",
            RoadmapScale::Quarters => "quarters",
        }
    }

    /// The choice of a name.
    pub fn from_name(s: &str) -> Option<Self> {
        [RoadmapScale::Months, RoadmapScale::Quarters]
            .into_iter()
            .find(|v| v.name() == s)
    }
}

fn is_months(s: &RoadmapScale) -> bool {
    *s == RoadmapScale::Months
}

impl View {
    /// Every choice, in the toolbar's order (v4 behaviour 59).
    pub const ALL: [View; 10] = [
        View::List,
        View::Board,
        View::Scrum,
        View::Gantt,
        View::Eisenhower,
        View::Flow,
        View::Todo,
        View::Scrumban,
        View::Lean,
        View::Roadmap,
    ];

    /// The name as in the settings file and the tools.
    pub fn name(self) -> &'static str {
        match self {
            View::List => "list",
            View::Board => "board",
            View::Scrum => "scrum",
            View::Gantt => "gantt",
            View::Eisenhower => "eisenhower",
            View::Flow => "flow",
            View::Todo => "todo",
            View::Scrumban => "scrumban",
            View::Lean => "lean",
            View::Roadmap => "roadmap",
        }
    }

    /// The name people read.
    pub fn label(self) -> &'static str {
        match self {
            View::List => "List",
            View::Board => "Kanban",
            View::Scrum => "Scrum",
            View::Gantt => "Gantt",
            View::Eisenhower => "Eisenhower",
            View::Flow => "Flow",
            View::Todo => "To do",
            View::Scrumban => "Scrumban",
            View::Lean => "Lean",
            View::Roadmap => "Roadmap",
        }
    }

    /// The choice of a name.
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.name() == s)
    }
}

/// The unit of estimates, only a label (v4 behaviour 59).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstimateUnit {
    /// Story points.
    #[default]
    Points,
    /// Hours.
    Hours,
}

impl EstimateUnit {
    /// The name as in the settings file and the tools.
    pub fn name(self) -> &'static str {
        match self {
            EstimateUnit::Points => "points",
            EstimateUnit::Hours => "hours",
        }
    }

    /// The choice of a name.
    pub fn from_name(s: &str) -> Option<Self> {
        [EstimateUnit::Points, EstimateUnit::Hours]
            .into_iter()
            .find(|u| u.name() == s)
    }
}

/// The default of `urgent_days` (v4 behaviour 59).
pub const URGENT_DAYS: u32 = 3;
/// The highest `urgent_days` (v4 behaviour 59).
pub const URGENT_DAYS_MAX: u32 = 90;

fn default_urgent_days() -> u32 {
    URGENT_DAYS
}

fn is_default_urgent_days(d: &u32) -> bool {
    *d == URGENT_DAYS
}

/// The periods of the Flow board's toolbar, in days; the first default is 30 (v6 behaviour 82).
pub const FLOW_DAYS: [u32; 3] = [14, 30, 90];
/// The default period of the Flow board.
pub const FLOW_DAYS_DEFAULT: u32 = 30;

fn default_flow_days() -> u32 {
    FLOW_DAYS_DEFAULT
}

fn is_default_flow_days(d: &u32) -> bool {
    *d == FLOW_DAYS_DEFAULT
}

fn is_points(u: &EstimateUnit) -> bool {
    *u == EstimateUnit::Points
}

/// The person's own board settings of one workspace (behaviour 52, v4 behaviour 59).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardSettings {
    /// The board.
    pub view: View,
    /// The swimlanes.
    pub lanes: Lanes,
    /// WIP limits of open states, 1 to [`WIP_MAX`].
    pub wip: BTreeMap<State, u32>,
    /// The unit of estimates.
    pub estimate_unit: EstimateUnit,
    /// Days ahead of a due date that make an item urgent, 0 to [`URGENT_DAYS_MAX`].
    pub urgent_days: u32,
    /// The Flow board's period, one of [`FLOW_DAYS`] (v6 behaviour 82).
    pub flow_days: u32,
    /// Stages over adjacent columns (v7 behaviour 91).
    pub stages: Vec<Stage>,
    /// The to-do list shows its Gantt bars (v7 behaviour 108).
    pub todo_timeline: bool,
    /// Scrumban's planning trigger, 0 (off) to [`WIP_MAX`] (v7 behaviour 100).
    pub ready_trigger: u32,
    /// The Lean board's period, one of [`super::lean::LEAN_DAYS`] (v7 behaviour 101).
    pub lean_days: u32,
    /// The roadmap's scale (v7 behaviour 111).
    pub roadmap_scale: RoadmapScale,
    /// The baseline the Gantt board compares with (v7 behaviour 114).
    pub baseline: Option<String>,
}

impl Default for BoardSettings {
    fn default() -> Self {
        BoardSettings {
            view: View::default(),
            lanes: Lanes::default(),
            wip: BTreeMap::new(),
            estimate_unit: EstimateUnit::default(),
            urgent_days: URGENT_DAYS,
            flow_days: FLOW_DAYS_DEFAULT,
            stages: Vec::new(),
            todo_timeline: true,
            ready_trigger: 0,
            lean_days: LEAN_DAYS_DEFAULT,
            roadmap_scale: RoadmapScale::Months,
            baseline: None,
        }
    }
}

impl BoardSettings {
    /// Sets `urgent_days`; refused above [`URGENT_DAYS_MAX`] (v4 behaviour 59).
    pub fn set_urgent_days(&mut self, days: u32) -> Result<(), String> {
        if days > URGENT_DAYS_MAX {
            return Err(format!(
                "`urgent_days` is 0 to {URGENT_DAYS_MAX}, not {days}"
            ));
        }
        self.urgent_days = days;
        Ok(())
    }

    /// Sets the Flow board's period; refused unless one of [`FLOW_DAYS`] (v6 behaviour 82).
    pub fn set_flow_days(&mut self, days: u32) -> Result<(), String> {
        if !FLOW_DAYS.contains(&days) {
            return Err(format!("`flow_days` is 14, 30 or 90, not {days}"));
        }
        self.flow_days = days;
        Ok(())
    }

    /// Sets the stages after [`stages::check`]; the WIP limits of their states are removed
    /// (v7 behaviours 91, 92).
    pub fn set_stages(&mut self, stages: Vec<Stage>) -> Result<(), String> {
        stages::check(&stages)?;
        for st in stages.iter().flat_map(|s| &s.states) {
            self.wip.remove(st);
        }
        self.stages = stages;
        Ok(())
    }

    /// Sets Scrumban's planning trigger; refused above [`WIP_MAX`] (v7 behaviour 100).
    pub fn set_ready_trigger(&mut self, n: u32) -> Result<(), String> {
        if n > WIP_MAX {
            return Err(format!("`ready_trigger` is 0 (off) to {WIP_MAX}, not {n}"));
        }
        self.ready_trigger = n;
        Ok(())
    }

    /// Sets the Lean board's period; refused unless one of [`super::lean::LEAN_DAYS`]
    /// (v7 behaviour 101).
    pub fn set_lean_days(&mut self, days: u32) -> Result<(), String> {
        if !super::lean::LEAN_DAYS.contains(&days) {
            return Err(format!("`lean_days` is 14, 30 or 90, not {days}"));
        }
        self.lean_days = days;
        Ok(())
    }

    /// The stage that holds `state`.
    pub fn stage_of(&self, state: State) -> Option<&Stage> {
        self.stages.iter().find(|s| s.states.contains(&state))
    }

    /// Sets the WIP limit of `state`; 0 removes it. Refused for a closed state and above
    /// [`WIP_MAX`] (behaviour 50).
    pub fn set_wip(&mut self, state: State, limit: u32) -> Result<(), String> {
        if !state.is_open() {
            return Err(format!("`{state}` is closed and has no WIP limit"));
        }
        if let Some(stage) = self.stage_of(state).filter(|_| limit > 0) {
            return Err(format!(
                "`{state}` is in the stage `{}`; set the stage's limit",
                stage.name
            ));
        }
        if limit > WIP_MAX {
            return Err(format!("a WIP limit is 1 to {WIP_MAX}, or 0 to remove it"));
        }
        if limit == 0 {
            self.wip.remove(&state);
        } else {
            self.wip.insert(state, limit);
        }
        Ok(())
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BoardsFile {
    #[serde(default)]
    workspace: Vec<BoardsEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BoardsEntry {
    path: PathBuf,
    #[serde(default)]
    view: View,
    #[serde(default)]
    swimlanes: Lanes,
    /// State name to limit.
    #[serde(default)]
    wip: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "is_points")]
    estimate_unit: EstimateUnit,
    #[serde(
        default = "default_urgent_days",
        skip_serializing_if = "is_default_urgent_days"
    )]
    urgent_days: u32,
    #[serde(
        default = "default_flow_days",
        skip_serializing_if = "is_default_flow_days"
    )]
    flow_days: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stage: Vec<Stage>,
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    todo_timeline: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    ready_trigger: u32,
    #[serde(
        default = "default_lean_days",
        skip_serializing_if = "is_default_lean_days"
    )]
    lean_days: u32,
    #[serde(default, skip_serializing_if = "is_months")]
    roadmap_scale: RoadmapScale,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    baseline: Option<String>,
}

/// The Lean board's period without a setting (v7 behaviour 101).
pub const LEAN_DAYS_DEFAULT: u32 = 30;

fn default_lean_days() -> u32 {
    LEAN_DAYS_DEFAULT
}

fn is_default_lean_days(d: &u32) -> bool {
    *d == LEAN_DAYS_DEFAULT
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn yes() -> bool {
    true
}

fn is_yes(b: &bool) -> bool {
    *b
}

/// The board settings file beside `grant_file` (behaviour 52).
pub fn boards_file(grant_file: &Path) -> PathBuf {
    beside_grant_file(grant_file, BOARDS_FILE)
}

/// The settings of `root` in `file`, with the problem met reading it; a file inside the
/// workspace is ignored (behaviour 52).
pub fn load_board_settings(file: &Path, root: &Path) -> (BoardSettings, Option<String>) {
    if inside_workspace(file, root) {
        let why = format!(
            "{} lies inside the workspace and is ignored",
            file.display()
        );
        return (BoardSettings::default(), Some(why));
    }
    let Ok(text) = std::fs::read_to_string(file) else {
        return (BoardSettings::default(), None);
    };
    let parsed: BoardsFile = match toml::from_str(&text) {
        Ok(p) => p,
        Err(e) => {
            let why = format!("{}: {}", file.display(), e.message());
            return (BoardSettings::default(), Some(why));
        }
    };
    let root = canonical(root);
    let Some(w) = parsed.workspace.iter().find(|w| canonical(&w.path) == root) else {
        return (BoardSettings::default(), None);
    };
    let mut out = BoardSettings {
        view: w.view,
        lanes: w.swimlanes,
        estimate_unit: w.estimate_unit,
        todo_timeline: w.todo_timeline,
        roadmap_scale: w.roadmap_scale,
        baseline: w.baseline.clone(),
        ..BoardSettings::default()
    };
    let mut problem = None;
    if let Err(e) = out.set_urgent_days(w.urgent_days) {
        problem = Some(format!("{}: {e}", file.display()));
    }
    if let Err(e) = out.set_flow_days(w.flow_days) {
        problem = Some(format!("{}: {e}", file.display()));
    }
    if let Err(e) = out.set_lean_days(w.lean_days) {
        problem = Some(format!("{}: {e}", file.display()));
    }
    if let Err(e) = out.set_ready_trigger(w.ready_trigger) {
        problem = Some(format!("{}: {e}", file.display()));
    }
    if let Err(e) = out.set_stages(w.stage.clone()) {
        problem = Some(format!("{}: {e}", file.display()));
    }
    for (name, &limit) in &w.wip {
        let result = State::from_name(name)
            .ok_or_else(|| format!("`{name}` is no state"))
            .and_then(|state| out.set_wip(state, limit));
        if let Err(e) = result {
            problem = Some(format!("{}: {e}", file.display()));
        }
    }
    (out, problem)
}

/// Writes `settings` of `root` to `file`, keeping other workspaces' entries (behaviour 52).
pub fn save_board_settings(
    file: &Path,
    root: &Path,
    settings: &BoardSettings,
) -> Result<(), String> {
    if inside_workspace(file, root) {
        return Err(format!(
            "{} lies inside the workspace; board settings are never written there",
            file.display()
        ));
    }
    let mut parsed: BoardsFile = match std::fs::read_to_string(file) {
        Ok(text) => toml::from_str(&text).map_err(|e| {
            format!(
                "{}: {}; nothing was changed, fix the file first",
                file.display(),
                e.message()
            )
        })?,
        Err(_) => BoardsFile::default(),
    };
    let root = canonical(root);
    parsed.workspace.retain(|w| canonical(&w.path) != root);
    parsed.workspace.push(BoardsEntry {
        path: root,
        view: settings.view,
        swimlanes: settings.lanes,
        wip: settings
            .wip
            .iter()
            .map(|(s, l)| (s.name().to_owned(), *l))
            .collect(),
        estimate_unit: settings.estimate_unit,
        urgent_days: settings.urgent_days,
        flow_days: settings.flow_days,
        stage: settings.stages.clone(),
        todo_timeline: settings.todo_timeline,
        ready_trigger: settings.ready_trigger,
        lean_days: settings.lean_days,
        roadmap_scale: settings.roadmap_scale,
        baseline: settings.baseline.clone(),
    });
    parsed.workspace.sort_by(|a, b| a.path.cmp(&b.path));
    let text = toml::to_string(&parsed).map_err(|e| e.to_string())?;
    write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// One column of the board (behaviour 47).
#[derive(Debug, Clone)]
pub struct Column<'a> {
    /// Its state; a stage's first state (v7 behaviour 92).
    pub state: State,
    /// The stage's name when the column is a stage.
    pub stage: Option<String>,
    /// Its states: one, or a stage's.
    pub states: Vec<State>,
    /// The store's items in that state, whatever the filter hides (behaviour 50).
    pub total: usize,
    /// Its WIP limit.
    pub wip: Option<u32>,
    /// The cards shown: ranked ones by rank, then the others in the list's order.
    pub cards: Vec<&'a Ticket>,
    /// Cards of a closed state hidden without Show Closed.
    pub hidden: usize,
}

impl Column<'_> {
    /// By how many items the column is above its WIP limit (behaviour 50).
    pub fn over_limit(&self) -> Option<usize> {
        let limit = self.wip? as usize;
        (self.total > limit).then(|| self.total - limit)
    }

    /// The header's count: `4` or `4 / 3` with a limit (behaviour 47).
    pub fn count(&self) -> String {
        match self.wip {
            Some(w) => format!("{} / {w}", self.total),
            None => self.total.to_string(),
        }
    }
}

/// The board (behaviours 47, 51).
#[derive(Debug, Clone)]
pub struct Board<'a> {
    /// One column per state, in the table's order.
    pub columns: Vec<Column<'a>>,
    /// The lanes that hold cards, in their order; one empty name without swimlanes.
    pub lanes: Vec<String>,
    /// How cards are grouped.
    pub grouping: Lanes,
}

/// What a card dropped on another card does (v7 behaviour 96).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardDrop {
    /// The column's state the card moves to; `None` when it stays in its column.
    pub to: Option<State>,
    /// The rank changes that put it above the card it was dropped on, as `(id, rank)`; written
    /// after the move, and only when its state changed. Empty when the two cards are in different
    /// lanes, where the drop only moves it.
    pub ranks: Vec<(String, String)>,
}

impl Board<'_> {
    /// The drop of the card `id` on the card `onto`: in its own column and lane it takes a rank
    /// above `onto`; on a card of another column it moves to that column and, in the same lane,
    /// takes a rank above `onto` there, as computed before the move (a change of state keeps the
    /// ranks, behaviour 95). `None` when either card is not shown or both are the same.
    pub fn drop_on_card(&self, id: &str, onto: &str) -> Option<CardDrop> {
        if id == onto {
            return None;
        }
        let find = |id: &str| {
            self.columns.iter().find_map(|c| {
                let t = c.cards.iter().find(|t| t.item.id == id)?;
                Some((c, *t))
            })
        };
        let (from, moved) = find(id)?;
        let (col, target) = find(onto)?;
        let lane = self.grouping.lane_of(target);
        let to = (from.state != col.state).then_some(col.state);
        if self.grouping.lane_of(moved) != lane {
            return Some(CardDrop {
                to,
                ranks: Vec::new(),
            });
        }
        let cards: Vec<&Ticket> = col
            .cards
            .iter()
            .copied()
            .filter(|c| c.item.id != id && self.grouping.lane_of(c) == lane)
            .collect();
        let at = cards.iter().position(|c| c.item.id == onto)?;
        Some(CardDrop {
            to,
            ranks: super::rank::place(&cards, moved, at),
        })
    }
}

/// The board of `all` items of the store with the `shown` ones (the list's rows, in its order,
/// after the filter and Show Closed), under `settings` (behaviours 47, 50, 51).
pub fn board<'a>(
    all: &'a [Ticket],
    shown: &[&'a Ticket],
    show_closed: bool,
    settings: &BoardSettings,
) -> Board<'a> {
    board_of(
        &all.iter().collect::<Vec<_>>(),
        shown,
        show_closed,
        settings,
    )
}

/// [`board`] whose counts and limits take `all`, a part of the store such as one iteration's
/// items (v7 behaviour 98).
pub fn board_of<'a>(
    all: &[&Ticket],
    shown: &[&'a Ticket],
    show_closed: bool,
    settings: &BoardSettings,
) -> Board<'a> {
    let columns = COLUMNS
        .iter()
        .filter_map(|&state| {
            let stage = settings.stage_of(state);
            if stage.is_some_and(|s| s.states[0] != state) {
                return None;
            }
            let states = stage.map_or_else(|| vec![state], |s| s.states.clone());
            let total = all
                .iter()
                .filter(|t| states.contains(&t.item.state))
                .count();
            let closed = !state.is_open() && !show_closed;
            let cards: Vec<&Ticket> = if closed {
                Vec::new()
            } else {
                let mut cards: Vec<&Ticket> = shown
                    .iter()
                    .copied()
                    .filter(|t| states.contains(&t.item.state))
                    .collect();
                // Ranked cards first (v7 behaviour 95); the sort is stable.
                cards.sort_by(|a, b| super::rank::order(a, b));
                cards
            };
            Some(Column {
                state,
                stage: stage.map(|s| s.name.clone()),
                total,
                wip: stage.map_or_else(|| settings.wip.get(&state).copied(), |s| s.wip),
                cards,
                hidden: if closed { total } else { 0 },
                states,
            })
        })
        .collect::<Vec<_>>();
    let grouping = settings.lanes;
    let mut lanes: Vec<String> = Vec::new();
    for t in columns.iter().flat_map(|c| c.cards.iter()) {
        let l = grouping.lane_of(t);
        if !lanes.contains(&l) {
            lanes.push(l);
        }
    }
    match grouping {
        Lanes::None => lanes = vec![String::new()],
        Lanes::Assignee => lanes.sort_by(|a, b| (a == UNASSIGNED, a).cmp(&(b == UNASSIGNED, b))),
        Lanes::Kind => lanes.sort_by_key(|l| Kind::from_name(l).map(|k| k as usize)),
    }
    Board {
        columns,
        lanes,
        grouping,
    }
}

/// Why `t` may not go to `to`, or `None` when the table and its guard allow it (behaviour 49);
/// `Some("")` for its own column.
pub fn refusal(t: &Ticket, to: State) -> Option<String> {
    let from = t.item.state;
    if from == to {
        return Some(String::new());
    }
    if !from.may_go_to(to) {
        let next: Vec<&str> = from.next().iter().map(|s| s.name()).collect();
        return Some(format!(
            "`{from}` cannot go to `{to}`; it can go to: {}",
            next.join(", ")
        ));
    }
    if to == State::Assigned && t.item.assignee.is_none() {
        return Some("`assigned` needs an assignee".into());
    }
    if to == State::Done && t.item.criteria.iter().any(|c| !c.met) {
        return Some("`done` needs every acceptance criterion met".into());
    }
    None
}
