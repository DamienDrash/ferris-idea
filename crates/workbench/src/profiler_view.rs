//! The Profiler tool window (`SPEC-0120`): the last profile as call tree, hot spots and flame
//! graph; Enter opens the source of the selected function. Memory profiles (`SPEC-0250`) read in
//! bytes; the process list attaches to a running program (`SPEC-0251`). Frames outside the
//! project are dimmed and "Only project code" filters them (`SPEC-0120` v5 behaviours 11, 12); a
//! click on a line's cost in the editor selects its function here (v5 behaviour 10). Java
//! profiles also read in total time and add a timeline and an event list (v6 behaviours 13–15);
//! the timeline zooms and draws the CPU load above the threads (v7 behaviour 14).

use ferris_idea_i18n::t;
use std::collections::HashSet;
use std::path::PathBuf;

use ferris_idea_profiler::{
    HotSpot, Kind, ProcessInfo, Profile, ProfileEvent, ProfileNode, ProfileRun, SLICES, TimeWindow,
    Timeline, Unit, ViewSettings, hot_spots,
};
use gpui::{
    Context, EventEmitter, FocusHandle, KeyDownEvent, Window, div, prelude::*, px, relative, rgb,
    rgba,
};

use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// What the window asks the workbench to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfilerEvent {
    /// Hide the window.
    Hide,
    /// Profile the selected run configuration again, for CPU or memory.
    Again(Kind),
    /// Attach to this process for CPU or a memory snapshot (`SPEC-0251`).
    Attach(u32, Kind),
    /// Close the process list.
    ClosePicker,
    /// Open this source file (as reported) at this 1-based line.
    Open(String, u32),
    /// The profile shown changed: another run, a failed one, or none after Close; the editors'
    /// costs follow (`SPEC-0120` v5 behaviour 10).
    Changed,
}

/// The views of a profile; Timeline and Events for Java profiles only (`SPEC-0120` v6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfilerTab {
    /// Callers above callees, expandable.
    CallTree,
    /// Functions by self cost.
    HotSpots,
    /// Width is cost, depth is the call stack.
    FlameGraph,
    /// One lane per thread over the recording (v6 behaviour 14).
    Timeline,
    /// The recording's events (v6 behaviour 15).
    Events,
    /// Every event type of the recording by category (v8 behaviour 18).
    Types,
}

impl ProfilerTab {
    const ALL: [ProfilerTab; 6] = [
        Self::CallTree,
        Self::HotSpots,
        Self::FlameGraph,
        Self::Timeline,
        Self::Events,
        Self::Types,
    ];

    /// The tab in the window's language.
    fn words(self) -> String {
        match self {
            Self::CallTree => t!("profiler-tab-call-tree"),
            Self::HotSpots => t!("profiler-tab-hot-spots"),
            Self::FlameGraph => t!("profiler-tab-flame"),
            Self::Timeline => t!("profiler-tab-timeline"),
            Self::Events => t!("profiler-tab-events"),
            Self::Types => t!("profiler-tab-types"),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::CallTree => "Call Tree",     // not-shown: element id
            Self::HotSpots => "Hot Spots",     // not-shown: element id
            Self::FlameGraph => "Flame Graph", // not-shown: element id
            Self::Timeline => "Timeline",      // not-shown: element id
            Self::Events => "Events",          // not-shown: element id
            Self::Types => "Event Types",      // not-shown: element id
        }
    }
}

/// One visible call tree row: path of child indices from a root.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TreeRow {
    path: Vec<usize>,
    depth: usize,
    has_children: bool,
}

/// Deepest flame graph level drawn; deeper frames are left out.
const FLAME_DEPTH: usize = 32;

/// The window.
pub struct ProfilerView {
    title: String,
    state: Result<Option<ProfileRun>, String>,
    busy: bool,
    tab: ProfilerTab,
    expanded: HashSet<Vec<usize>>,
    rows: Vec<TreeRow>,
    spots: Vec<HotSpot>,
    selected: usize,
    /// Path of the flame graph frame clicked last.
    flame_selected: Option<Vec<usize>>,
    /// The process list while picking a process to attach to (`SPEC-0251`).
    picker: Option<Picker>,
    /// The workspace, where "Only project code" is kept (`SPEC-0120` v5 behaviour 12).
    root: Option<PathBuf>,
    /// "Only project code" is on.
    only_project: bool,
    /// The profile folded to the project's frames while "Only project code" is on.
    folded: Option<Profile>,
    /// "Total time" instead of "CPU time" (`SPEC-0120` v6 behaviour 13).
    total_time: bool,
    /// "Allocations" instead of either (`SPEC-0120` v9 behaviour 13).
    allocations: bool,
    /// The zoomed part of the Timeline; `None` is the whole recording (v7 behaviour 14).
    window: Option<TimeWindow>,
    /// The event type the Events view lists; `None` lists the events of v6 behaviour 15.
    event_type: Option<String>,
    focus: FocusHandle,
}

/// Processes to attach to, a typed filter and the selected row.
#[derive(Debug, Clone, Default)]
struct Picker {
    processes: Vec<ProcessInfo>,
    filter: String,
    selected: usize,
    note: Option<String>,
}

impl Picker {
    fn shown(&self) -> Vec<&ProcessInfo> {
        let f = self.filter.to_lowercase();
        self.processes
            .iter()
            .filter(|p| {
                f.is_empty()
                    || p.command.to_lowercase().contains(&f)
                    || p.pid.to_string().starts_with(&f)
            })
            .collect()
    }
}

/// One process row: `pid  command`, marked when it cannot be attached to.
fn process_text(p: &ProcessInfo) -> String {
    let mut text = format!("{:>6}  {}", p.pid, p.command);
    if p.refused.is_some() {
        text.push_str("  — refused");
    }
    text
}

impl EventEmitter<ProfilerEvent> for ProfilerView {}

fn node_at<'a>(roots: &'a [ProfileNode], path: &[usize]) -> Option<&'a ProfileNode> {
    let (first, rest) = path.split_first()?;
    let mut node = roots.get(*first)?;
    for i in rest {
        node = node.children.get(*i)?;
    }
    Some(node)
}

/// Cost as time (a sample is one millisecond) or as a size.
fn time_label(unit: Unit, cost: f64) -> String {
    let ms = match unit {
        Unit::Samples => cost,
        Unit::Seconds => cost * 1000.0,
        Unit::Bytes => return ferris_idea_profiler::size_label(cost),
    };
    if ms >= 1000.0 {
        format!("{:.2} s", ms / 1000.0)
    } else {
        t!("profiler-ms", ms = format!("{ms:.0}"))
    }
}

/// A hot spot's own time: for samples its share of the run's wall time, since engines sample at
/// different rates (D37: JFR's 134 samples over 7.7 s read as "95 ms" for 71 %).
pub(crate) fn spot_time(unit: Unit, cost: f64, total: f64, millis: u64) -> String {
    match unit {
        Unit::Samples if total > 0.0 && millis > 0 => {
            time_label(Unit::Samples, cost / total * millis as f64)
        }
        _ => time_label(unit, cost),
    }
}

pub(crate) fn percent(cost: f64, total: f64) -> String {
    if total <= 0.0 {
        return "0.0 %".into();
    }
    format!("{:.1} %", cost / total * 100.0)
}

fn location_label(location: &Option<(String, u32)>) -> String {
    location
        .as_ref()
        .map(|(f, l)| {
            let base = f.rsplit(['/', '\\']).next().unwrap_or(f);
            format!("  {base}:{l}")
        })
        .unwrap_or_default()
}

/// Whether `n` is a frame outside the project, set apart in every view (`SPEC-0120` v5
/// behaviour 11); threads are no frames.
fn outside(n: &ProfileNode) -> bool {
    !n.in_project && !n.is_thread()
}

/// Milliseconds as `640 ms` or `1.23 s`.
fn ms_label(ms: f64) -> String {
    time_label(Unit::Samples, ms)
}

/// A Timeline lane as text and accessible name: name, life, share of the CPU samples, time
/// waited (`SPEC-0120` v6 behaviour 14).
fn lane_text(t: &Timeline, l: &ferris_idea_profiler::Lane) -> String {
    t!(
        "profiler-lane",
        thread = l.thread.to_string(),
        from = ms_label(l.start_ms).to_string(),
        to = ms_label(l.end_ms).to_string(),
        cpu = percent(t.sample_share(l), 1.0).to_string(),
        waited = ms_label(l.waited_ms).to_string()
    )
}

/// An event row: time from the recording's start, duration, kind, thread, detail and frame
/// (`SPEC-0120` v6 behaviour 15).
fn event_text(e: &ProfileEvent) -> String {
    let mut text = format!(
        "+{}  {}  {}  {}",
        ms_label(e.start_ms),
        if e.duration_ms > 0.0 {
            ms_label(e.duration_ms)
        } else {
            "–".into()
        },
        if e.kind == ferris_idea_profiler::EventKind::Other {
            e.name.as_str()
        } else {
            e.kind.label()
        },
        e.thread.as_deref().unwrap_or("–"),
    );
    if !e.detail.is_empty() {
        text.push_str("  ");
        text.push_str(&e.detail);
    }
    if let Some(f) = e.frame() {
        text.push_str(&format!("  {}{}", f.name, location_label(&f.location)));
    }
    text
}

impl ProfilerView {
    /// An empty window.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            title: String::new(),
            state: Ok(None),
            busy: false,
            tab: ProfilerTab::CallTree,
            expanded: HashSet::new(),
            rows: Vec::new(),
            spots: Vec::new(),
            selected: 0,
            flame_selected: None,
            picker: None,
            root: None,
            only_project: false,
            folded: None,
            total_time: false,
            allocations: false,
            window: None,
            event_type: None,
            focus: cx.focus_handle(),
        }
    }

    /// The workspace: "Only project code" is read from its `.ferris-idea/profiles/view.json`
    /// (`SPEC-0120` v5 behaviour 12).
    pub fn set_project(&mut self, root: PathBuf) {
        let kept = ViewSettings::load(&root.join(ferris_idea_profiler::PROFILES_DIR));
        self.only_project = kept.only_project_code;
        self.total_time = kept.total_time;
        self.allocations = kept.allocations;
        self.root = Some(root);
    }

    /// Whether "Total time" is chosen (`SPEC-0120` v6 behaviour 13); it applies to profiles that
    /// have it.
    pub fn total_time(&self) -> bool {
        self.total_time
    }

    /// Whether "Allocations" is chosen (v9 behaviour 13); it applies to profiles that have them.
    pub fn allocations(&self) -> bool {
        self.allocations
    }

    /// Whether the profile shown has allocations from its recording.
    pub fn has_allocations(&self) -> bool {
        self.run()
            .is_some_and(|r| r.profile.allocations().is_some())
    }

    /// Chooses CPU time, total time or allocations and keeps the choice for the project.
    fn set_time(&mut self, total: bool, allocations: bool, cx: &mut Context<Self>) {
        self.allocations = allocations;
        self.total_time = total && !allocations;
        self.save_settings();
        let tab = self.tab;
        self.reshape();
        self.tab = tab;
        self.rebuild();
        cx.emit(ProfilerEvent::Changed);
        cx.notify();
    }

    /// `T`: CPU time, total time, allocations (where recorded), CPU time again.
    fn next_time(&mut self, cx: &mut Context<Self>) {
        let allocs = self.allocations && self.has_allocations();
        match (self.total_time, allocs) {
            (_, true) => self.set_time(false, false, cx),
            (true, false) if self.has_allocations() => self.set_time(false, true, cx),
            (true, false) => self.set_time(false, false, cx),
            (false, false) => self.set_time(true, false, cx),
        }
    }

    /// Whether the profile shown has total time, so the choice is offered.
    pub fn has_total_time(&self) -> bool {
        self.run().is_some_and(|r| r.profile.total_time.is_some())
    }

    /// The timeline and events of the profile shown, if it has them.
    pub fn timeline(&self) -> Option<&Timeline> {
        self.run()?.profile.timeline.as_ref()
    }

    /// The events the Events view lists: those of one type after Enter in Event Types, else the
    /// events of v6 behaviour 15 (v8 behaviour 18).
    fn shown_events(&self) -> Vec<&ProfileEvent> {
        let Some(t) = self.timeline() else {
            return Vec::new();
        };
        match &self.event_type {
            Some(name) => t.events_of(name),
            None => t.events.iter().collect(),
        }
    }

    /// The properties pane of the selected event: its type, properties and stack (v8 behaviour
    /// 18); `None` outside the Events view.
    pub fn properties_text(&self) -> Option<Vec<String>> {
        if self.tab != ProfilerTab::Events {
            return None;
        }
        let e = *self.shown_events().get(self.selected)?;
        let mut out = vec![t!("profiler-event-type", name = &e.name)];
        out.extend(e.properties.iter().map(|(k, v)| format!("{k} = {v}")));
        if !e.frames.is_empty() {
            out.push(t!("profiler-stack"));
            out.extend(
                e.frames
                    .iter()
                    .map(|f| format!("  {}{}", f.name, location_label(&f.location))),
            );
        }
        Some(out)
    }

    /// The part of the recording the Timeline shows (v7 behaviour 14).
    pub fn time_window(&self) -> Option<TimeWindow> {
        let t = self.timeline()?;
        Some(self.window.unwrap_or(TimeWindow::whole(t.span_ms)))
    }

    /// The CPU row of the Timeline: the shown part, the zoom and the highest loads in it.
    pub fn cpu_text(&self) -> Option<String> {
        let (t, w) = (self.timeline()?, self.time_window()?);
        let zoom = w.zoom(t.span_ms);
        let mut text = format!("CPU  {}–{}", ms_label(w.from_ms), ms_label(w.to_ms));
        if zoom > 1.01 {
            text.push_str(&format!(" ×{zoom:.0}"));
        }
        let peak = t.cpu_curve(w, SLICES).into_iter().flatten().fold(
            None,
            |m: Option<(f64, f64)>, (j, a)| {
                Some(m.map_or((j, a), |(mj, ma)| (mj.max(j), ma.max(a))))
            },
        );
        match peak {
            Some((jvm, all)) => text.push_str(&format!(
                "  {}",
                t!(
                    "profiler-peak",
                    jvm = percent(jvm, 1.0),
                    machine = percent(all, 1.0)
                )
            )),
            None => text.push_str(&format!("  {}", t!("profiler-no-cpu"))),
        }
        Some(text)
    }

    /// Zooms (`factor` 2 in, 0.5 out), moves (`pan` shares of the width) or resets the Timeline.
    fn move_window(&mut self, factor: f64, pan: f64) {
        let Some((span, w)) = self.timeline().map(|t| t.span_ms).zip(self.time_window()) else {
            return;
        };
        let w = w.zoomed(factor, span).panned(pan, span);
        self.window = (w != TimeWindow::whole(span)).then_some(w);
    }

    /// The views the profile shown has: Timeline and Events only with a timeline.
    pub fn tabs(&self) -> Vec<ProfilerTab> {
        let n = if self.timeline().is_some() { 6 } else { 3 };
        ProfilerTab::ALL[..n].to_vec()
    }

    /// Switches between CPU and total time (`T`, the header's choice) and keeps the choice for the
    /// project (`SPEC-0120` v6 behaviour 13).
    pub fn toggle_total_time(&mut self, cx: &mut Context<Self>) {
        self.set_time(!self.total_time, false, cx);
    }

    fn save_settings(&self) {
        if let Some(root) = &self.root {
            let dir = root.join(ferris_idea_profiler::PROFILES_DIR);
            let _ = ViewSettings {
                only_project_code: self.only_project,
                total_time: self.total_time,
                allocations: self.allocations,
            }
            .save(&dir);
        }
    }

    /// The profile the tree views read: total time when chosen and recorded.
    fn timed(&self) -> Option<&Profile> {
        let p = &self.run()?.profile;
        match p.allocations() {
            Some(a) if self.allocations => Some(a),
            _ => Some(p.of_time(self.total_time)),
        }
    }

    /// Whether "Only project code" is on.
    pub fn only_project(&self) -> bool {
        self.only_project
    }

    /// Switches "Only project code" (`P`, the header's check box) and keeps the choice for the
    /// project.
    pub fn toggle_only_project(&mut self, cx: &mut Context<Self>) {
        self.only_project = !self.only_project;
        self.save_settings();
        self.reshape();
        cx.notify();
    }

    /// The tree the views show: the profile, folded while "Only project code" is on.
    fn tree(&self) -> Option<&Profile> {
        let timed = self.timed()?;
        Some(match &self.folded {
            Some(f) if self.only_project => f,
            _ => timed,
        })
    }

    /// Hot spots, the folded tree and the opened path after the profile or the filter changed.
    fn reshape(&mut self) {
        self.window = None;
        self.event_type = None;
        self.expanded.clear();
        self.selected = 0;
        self.flame_selected = None;
        let (folded, spots) = match self.timed() {
            Some(profile) => {
                let spots: Vec<HotSpot> = hot_spots(profile)
                    .into_iter()
                    .filter(|h| !self.only_project || h.in_project)
                    .collect();
                (self.only_project.then(|| profile.project_only()), spots)
            }
            None => (None, Vec::new()),
        };
        if !self.tabs().contains(&self.tab) {
            self.tab = ProfilerTab::CallTree;
        }
        self.folded = folded;
        self.spots = spots;
        let mut expanded = HashSet::new();
        if let Some(p) = self.tree() {
            for (i, root) in p.roots.iter().enumerate() {
                let mut path = vec![i];
                let mut node = root;
                while let Some(first) = node.children.first() {
                    if first.total < node.total * 0.5 {
                        break;
                    }
                    expanded.insert(path.clone());
                    path.push(0);
                    node = first;
                }
                // Other roots (threads) stay closed when the first one carries the run.
                if root.total >= p.total * 0.5 {
                    break;
                }
            }
        }
        self.expanded = expanded;
        self.rebuild();
    }

    /// Closes the profile shown: the window is empty and the editors lose its costs
    /// (`SPEC-0120` v5 behaviour 10).
    pub fn close_profile(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.run().is_none() && self.state.is_ok() {
            return;
        }
        self.state = Ok(None);
        self.reshape();
        cx.emit(ProfilerEvent::Changed);
        cx.notify();
    }

    /// Shows the Call Tree with the costliest call of `function` in the `file` (as reported)
    /// selected and its callers opened: what a click on a line's cost in the editor shows
    /// (`SPEC-0120` v5 behaviour 10). Returns whether it was found.
    pub fn reveal(&mut self, file: &str, function: &str, cx: &mut Context<Self>) -> bool {
        self.picker = None;
        let Some(p) = self.tree() else {
            return false;
        };
        fn find(
            n: &ProfileNode,
            path: &mut Vec<usize>,
            file: &str,
            function: &str,
            best: &mut Option<(f64, Vec<usize>)>,
        ) {
            let here = n.name == function && n.location.as_ref().is_some_and(|(f, _)| f == file);
            if here && best.as_ref().is_none_or(|(t, _)| n.total > *t) {
                *best = Some((n.total, path.clone()));
            }
            for (i, c) in n.children.iter().enumerate() {
                path.push(i);
                find(c, path, file, function, best);
                path.pop();
            }
        }
        let mut best = None;
        for (i, r) in p.roots.iter().enumerate() {
            find(r, &mut vec![i], file, function, &mut best);
        }
        let Some((_, path)) = best else {
            return false;
        };
        self.tab = ProfilerTab::CallTree;
        for end in 1..path.len() {
            self.expanded.insert(path[..end].to_vec());
        }
        self.rebuild();
        if let Some(i) = self.rows.iter().position(|r| r.path == path) {
            self.selected = i;
        }
        cx.notify();
        true
    }

    /// For each row of the tab shown (the flame graph's frames as [`Self::texts`] lists them),
    /// whether it is a frame outside the project, drawn dimmed (`SPEC-0120` v5 behaviour 11).
    pub fn outside_rows(&self) -> Vec<bool> {
        let Some(p) = self.tree() else {
            return Vec::new();
        };
        match self.tab {
            ProfilerTab::CallTree => self
                .rows
                .iter()
                .filter_map(|r| node_at(&p.roots, &r.path).map(outside))
                .collect(),
            ProfilerTab::HotSpots => self.spots.iter().map(|h| !h.in_project).collect(),
            ProfilerTab::FlameGraph => {
                let mut out = Vec::new();
                fn walk(n: &ProfileNode, depth: usize, total: f64, out: &mut Vec<bool>) {
                    if depth >= FLAME_DEPTH || n.total < total * 0.005 {
                        return;
                    }
                    out.push(outside(n));
                    for c in &n.children {
                        walk(c, depth + 1, total, out);
                    }
                }
                for r in &p.roots {
                    walk(r, 0, p.total, &mut out);
                }
                out
            }
            ProfilerTab::Timeline => self
                .timeline()
                .map(|t| vec![false; t.lanes.len()])
                .unwrap_or_default(),
            ProfilerTab::Events => self
                .shown_events()
                .iter()
                .map(|e| !e.in_project())
                .collect(),
            ProfilerTab::Types => vec![false; self.row_count()],
        }
    }

    /// Rows of the tab shown that ↑↓ move through.
    fn row_count(&self) -> usize {
        match self.tab {
            ProfilerTab::CallTree => self.rows.len(),
            ProfilerTab::HotSpots => self.spots.len(),
            ProfilerTab::FlameGraph => 0,
            ProfilerTab::Timeline => self.timeline().map_or(0, |t| t.lanes.len()),
            ProfilerTab::Events => self.shown_events().len(),
            ProfilerTab::Types => self.timeline().map_or(0, |t| t.types.len()),
        }
    }

    /// Shows the Call Tree with the root of `thread` selected and opened (Enter in the Timeline,
    /// `SPEC-0120` v6 behaviour 14).
    fn reveal_thread(&mut self, thread: &str) {
        let name = t!("profiler-thread", name = thread.to_string());
        let Some(i) = self
            .tree()
            .and_then(|p| p.roots.iter().position(|r| r.name == name))
        else {
            return;
        };
        self.tab = ProfilerTab::CallTree;
        // The other threads close, so the chosen one stands near the top of the list rather than
        // below the opened tree of another thread, out of sight (window check, OBS-0113 addendum).
        self.expanded.retain(|p| p.first() == Some(&i));
        self.expanded.insert(vec![i]);
        self.rebuild();
        if let Some(row) = self.rows.iter().position(|r| r.path == [i]) {
            self.selected = row;
        }
    }

    /// Shows the user's processes to pick one to attach to (`SPEC-0251` behaviour 6).
    pub fn show_processes(&mut self, processes: Vec<ProcessInfo>, cx: &mut Context<Self>) {
        self.picker = Some(Picker {
            processes,
            ..Picker::default()
        });
        cx.notify();
    }

    /// Whether the process list is shown.
    pub fn picking(&self) -> bool {
        self.picker.is_some()
    }

    /// The process rows as text after the filter (for tests).
    pub fn process_texts(&self) -> Vec<String> {
        self.picker
            .as_ref()
            .map(|p| p.shown().into_iter().map(process_text).collect())
            .unwrap_or_default()
    }

    /// Why the selected process cannot be attached to, after Enter on it.
    pub fn picker_note(&self) -> Option<&str> {
        self.picker.as_ref().and_then(|p| p.note.as_deref())
    }

    /// Types `text` into the process filter (for tests too).
    pub fn type_filter(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.picker {
            p.filter.push_str(text);
            p.selected = 0;
            p.note = None;
            cx.notify();
        }
    }

    /// The kind of the profile shown (CPU when none).
    pub fn shown_kind(&self) -> Kind {
        self.run().map(|r| r.kind).unwrap_or_default()
    }

    fn press_picker(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(picker) = &mut self.picker else {
            return false;
        };
        let n = picker.shown().len();
        match key {
            "down" if n > 0 => picker.selected = (picker.selected + 1).min(n - 1),
            "up" => picker.selected = picker.selected.saturating_sub(1),
            "backspace" => {
                picker.filter.pop();
                picker.selected = 0;
            }
            "enter" | "alt-enter" => {
                let Some(p) = picker.shown().get(picker.selected).map(|p| (*p).clone()) else {
                    return true;
                };
                if let Some(why) = p.refused {
                    picker.note = Some(why);
                } else {
                    let kind = if key == "alt-enter" {
                        Kind::Memory
                    } else {
                        Kind::Cpu
                    };
                    self.picker = None;
                    cx.emit(ProfilerEvent::Attach(p.pid, kind));
                }
            }
            "escape" => {
                self.picker = None;
                cx.emit(ProfilerEvent::ClosePicker);
            }
            k if k.chars().count() == 1 => {
                picker.filter.push_str(k);
                picker.selected = 0;
                picker.note = None;
            }
            "space" => picker.filter.push(' '),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Shows that `title` is being profiled.
    pub fn show_busy(&mut self, title: String, cx: &mut Context<Self>) {
        self.title = title;
        self.busy = true;
        cx.notify();
    }

    /// Shows a finished run (or why it failed). The most expensive path is opened down to the
    /// first function that spends most of its time itself.
    pub fn show_run(
        &mut self,
        title: String,
        run: Result<ProfileRun, String>,
        cx: &mut Context<Self>,
    ) {
        self.title = title;
        self.busy = false;
        self.state = run.map(Some);
        self.reshape();
        cx.emit(ProfilerEvent::Changed);
        cx.notify();
    }

    fn run(&self) -> Option<&ProfileRun> {
        self.state.as_ref().ok().and_then(Option::as_ref)
    }

    fn rebuild(&mut self) {
        let mut rows = Vec::new();
        fn walk(
            node: &ProfileNode,
            path: &mut Vec<usize>,
            expanded: &HashSet<Vec<usize>>,
            rows: &mut Vec<TreeRow>,
        ) {
            rows.push(TreeRow {
                path: path.clone(),
                depth: path.len() - 1,
                has_children: !node.children.is_empty(),
            });
            if expanded.contains(path) {
                for (i, c) in node.children.iter().enumerate() {
                    path.push(i);
                    walk(c, path, expanded, rows);
                    path.pop();
                }
            }
        }
        if let Some(p) = self.tree() {
            for (i, r) in p.roots.iter().enumerate() {
                walk(r, &mut vec![i], &self.expanded, &mut rows);
            }
        }
        self.rows = rows;
        let n = self.row_count();
        self.selected = self.selected.min(n.saturating_sub(1));
    }

    /// Focus handle.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The tab shown.
    pub fn tab(&self) -> ProfilerTab {
        self.tab
    }

    /// Whether a run is going on.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// The run shown, if any.
    pub fn shown_run(&self) -> Option<&ProfileRun> {
        self.run()
    }

    /// The headline: what was profiled, how long, how much was measured, or why it failed.
    pub fn summary(&self) -> String {
        if self.busy {
            return t!("profiler-busy", name = self.title.to_string());
        }
        match &self.state {
            Err(e) => format!("{}: {e}", self.title),
            Ok(None) => t!("profiler-none"),
            Ok(Some(run)) => {
                let p = &run.profile;
                let measured = match p.unit {
                    Unit::Samples => t!("profiler-samples", count = format!("{:.0}", p.total)),
                    Unit::Seconds => t!(
                        "profiler-measured",
                        amount = time_label(p.unit, p.total).to_string()
                    ),
                    Unit::Bytes => t!(
                        "profiler-held",
                        amount = time_label(p.unit, p.total).to_string()
                    ),
                };
                let end = end_label(run.timed_out, run.exit_code, run.exit_unknown);
                let time = if self.allocations && p.allocations().is_some() {
                    format!(" {}", t!("profiler-of-allocations"))
                } else if self.total_time && p.total_time.is_some() {
                    format!(" {}", t!("profiler-of-total-time"))
                } else {
                    String::new()
                };
                let dropped = match p.timeline.as_ref().map(|t| t.dropped) {
                    Some(n) if n > 0 => format!(" {}", t!("profiler-dropped", n = n)),
                    _ => String::new(),
                };
                format!(
                    "{} · {} · {} · {measured}{end}{time}{dropped}",
                    self.title,
                    p.engine,
                    t!("profiler-ms", ms = run.millis.to_string())
                )
            }
        }
    }

    /// The profile's remarks in one line (e.g. that `leaks` does not report the exit code, the
    /// peak footprint), shown under the headline (SPEC-0250 behaviour 3; missing in hand test 180).
    pub fn notes_line(&self) -> Option<String> {
        if self.busy {
            return None;
        }
        let run = self.state.as_ref().ok()?.as_ref()?;
        notes_label(&run.profile.notes)
    }

    /// The rows of the tab shown as text (for tests); the flame graph lists its frames by level.
    pub fn texts(&self) -> Vec<String> {
        let (Some(run), Some(p)) = (self.run(), self.tree()) else {
            return Vec::new();
        };
        match self.tab {
            ProfilerTab::CallTree => self
                .rows
                .iter()
                .filter_map(|r| {
                    let n = node_at(&p.roots, &r.path)?;
                    let mark = match (r.has_children, self.expanded.contains(&r.path)) {
                        (false, _) => " ",
                        (true, true) => "▾",
                        (true, false) => "▸",
                    };
                    Some(format!(
                        "{}{mark} {}  {}  {}{}",
                        "  ".repeat(r.depth),
                        n.name,
                        percent(n.total, p.total),
                        t!("profiler-self", time = percent(n.self_cost, p.total)),
                        location_label(&n.location)
                    ))
                })
                .collect(),
            ProfilerTab::HotSpots => self
                .spots
                .iter()
                .map(|h| {
                    format!(
                        "{}  {} ({})  {}{}",
                        h.name,
                        t!("profiler-self", time = percent(h.self_cost, p.total)),
                        spot_time(p.unit, h.self_cost, p.total, run.millis),
                        t!("profiler-total", time = percent(h.total, p.total)),
                        location_label(&h.location)
                    )
                })
                .collect(),
            ProfilerTab::FlameGraph => {
                let mut out = Vec::new();
                fn walk(n: &ProfileNode, depth: usize, total: f64, out: &mut Vec<String>) {
                    if depth >= FLAME_DEPTH || n.total < total * 0.005 {
                        return;
                    }
                    out.push(format!("{depth} {} {}", n.name, percent(n.total, total)));
                    for c in &n.children {
                        walk(c, depth + 1, total, out);
                    }
                }
                for r in &p.roots {
                    walk(r, 0, p.total, &mut out);
                }
                out
            }
            ProfilerTab::Timeline => self
                .timeline()
                .map(|t| t.lanes.iter().map(|l| lane_text(t, l)).collect())
                .unwrap_or_default(),
            ProfilerTab::Events => self.shown_events().into_iter().map(event_text).collect(),
            ProfilerTab::Types => self
                .timeline()
                .map(|t| {
                    t.types
                        .iter()
                        .map(|ty| {
                            format!("{}  ›  {}  {}", ty.category.join(" › "), ty.label, ty.count)
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Index of the selected row.
    pub fn selected(&self) -> usize {
        self.selected
    }

    fn selected_location(&self) -> Option<(String, u32)> {
        let p = self.tree()?;
        match self.tab {
            ProfilerTab::CallTree => node_at(&p.roots, &self.rows.get(self.selected)?.path)?
                .location
                .clone(),
            ProfilerTab::HotSpots => self.spots.get(self.selected)?.location.clone(),
            ProfilerTab::FlameGraph => node_at(&p.roots, self.flame_selected.as_ref()?)?
                .location
                .clone(),
            ProfilerTab::Timeline | ProfilerTab::Types => None,
            ProfilerTab::Events => self
                .shown_events()
                .get(self.selected)?
                .frame()?
                .location
                .clone(),
        }
    }

    /// Handles one key as the window does (for tests too): Tab next view, ↑↓ select, → open a
    /// node, ← close it or go to its caller, Enter source, F5 profile again, Escape hide.
    pub fn press(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if self.picker.is_some() {
            return self.press_picker(key, cx);
        }
        let n = self.row_count();
        let tabs = self.tabs();
        match key {
            "tab" => {
                let at = tabs.iter().position(|t| *t == self.tab).unwrap_or(0);
                self.tab = tabs[(at + 1) % tabs.len()];
                self.selected = 0;
                self.rebuild();
            }
            "1" => self.set_tab(ProfilerTab::CallTree),
            "2" => self.set_tab(ProfilerTab::HotSpots),
            "3" => self.set_tab(ProfilerTab::FlameGraph),
            "4" | "5" | "6" if tabs.len() < 5 => return true,
            "4" => self.set_tab(ProfilerTab::Timeline),
            "5" => {
                self.event_type = None;
                self.set_tab(ProfilerTab::Events);
            }
            "6" => self.set_tab(ProfilerTab::Types),
            // Enter on an event type lists its events with their properties (v8 behaviour 18).
            "enter" if self.tab == ProfilerTab::Types => {
                let name = self
                    .timeline()
                    .and_then(|t| t.types.get(self.selected))
                    .map(|t| t.name.clone());
                if name.is_some() {
                    self.event_type = name;
                    self.set_tab(ProfilerTab::Events);
                }
            }
            "t" if self.has_total_time() => self.next_time(cx),
            // Zoom and move the Timeline (v7 behaviour 14).
            "=" | "+" if self.tab == ProfilerTab::Timeline => self.move_window(2.0, 0.0),
            "-" if self.tab == ProfilerTab::Timeline => self.move_window(0.5, 0.0),
            "left" if self.tab == ProfilerTab::Timeline => self.move_window(1.0, -0.25),
            "right" if self.tab == ProfilerTab::Timeline => self.move_window(1.0, 0.25),
            "0" if self.tab == ProfilerTab::Timeline => self.window = None,
            "enter" if self.tab == ProfilerTab::Timeline => {
                let lane = self
                    .timeline()
                    .and_then(|t| t.lanes.get(self.selected))
                    .map(|l| l.thread.clone());
                if let Some(thread) = lane {
                    self.reveal_thread(&thread);
                }
            }
            "down" if n > 0 => self.selected = (self.selected + 1).min(n - 1),
            "up" => self.selected = self.selected.saturating_sub(1),
            "right" if self.tab == ProfilerTab::CallTree => {
                if let Some(r) = self.rows.get(self.selected).filter(|r| r.has_children) {
                    if !self.expanded.insert(r.path.clone()) && self.selected + 1 < n {
                        self.selected += 1;
                    }
                    self.rebuild();
                }
            }
            "left" if self.tab == ProfilerTab::CallTree => {
                if let Some(r) = self.rows.get(self.selected).cloned() {
                    if !self.expanded.remove(&r.path) && r.path.len() > 1 {
                        let parent = &r.path[..r.path.len() - 1];
                        if let Some(i) = self.rows.iter().position(|x| x.path == parent) {
                            self.selected = i;
                        }
                    }
                    self.rebuild();
                }
            }
            "enter" => match self.selected_location() {
                Some((file, line)) => cx.emit(ProfilerEvent::Open(file, line)),
                None => return true,
            },
            "f5" => cx.emit(ProfilerEvent::Again(self.shown_kind())),
            "escape" => cx.emit(ProfilerEvent::Hide),
            // "Only project code" and Close (SPEC-0120 v5 behaviours 10 and 12).
            "p" => self.toggle_only_project(cx),
            "backspace" | "delete" => self.close_profile(cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Shows `tab`.
    pub fn set_tab(&mut self, tab: ProfilerTab) {
        self.tab = tab;
        self.selected = 0;
        self.rebuild();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let m = &event.keystroke.modifiers;
        if self.picker.is_some() && m.alt && event.keystroke.key == "enter" {
            self.press("alt-enter", cx);
            cx.stop_propagation();
            return;
        }
        // The first and the last row of the process list or of the open tab (`SPEC-0275` v19
        // behaviour 47).
        let rows = match &self.picker {
            Some(p) => p.shown().len(),
            None => self.row_count(),
        };
        if let Some(to) = crate::list_nav::edge(&event.keystroke, rows) {
            match self.picker.as_mut() {
                Some(p) => p.selected = to,
                None => self.selected = to,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if m.platform || m.control || m.alt {
            return;
        }
        // In the process list, typed characters (shifted ones too) filter it; the text arrives
        // through the platform's text input, not as the key behind it (`SPEC-0004` v8
        // behaviour 17b).
        if self.picker.is_some()
            && crate::committed_text::leave_to_text_input(
                event.keystroke.key_char.as_deref(),
                false,
            )
        {
            return;
        }
        if m.shift {
            return;
        }
        let key = event.keystroke.key.clone();
        if self.press(&key, cx) {
            cx.stop_propagation();
        }
    }

    /// Takes text the platform's text input committed: in the process list it extends the
    /// filter, character by character (`SPEC-0004` v8 behaviour 17b).
    pub fn take_committed(&mut self, committed: &str, cx: &mut Context<Self>) {
        if self.picker.is_none() {
            return;
        }
        for ch in committed.chars() {
            self.press_picker(&ch.to_string(), cx);
        }
    }

    /// The typed filter of the process list, if it is open.
    pub fn picker_filter(&self) -> Option<&str> {
        self.picker.as_ref().map(|p| p.filter.as_str())
    }

    fn flame(
        &self,
        node: &ProfileNode,
        path: Vec<usize>,
        share: f32,
        total: f64,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        let depth = path.len() - 1;
        let on = self.flame_selected.as_ref() == Some(&path);
        // Warm colours from the console palette, by name, so a function keeps its colour.
        let hash = node
            .name
            .bytes()
            .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
        let tone = [3usize, 1, 11, 9][(hash % 4) as usize];
        // Frames outside the project paler, their names in the secondary text colour
        // (SPEC-0120 v5 behaviour 11).
        let away = outside(node);
        let alpha = match (on, away) {
            (true, _) => 0xee,
            (false, false) => 0x66,
            (false, true) => 0x2a,
        };
        let fill = rgba((p.console_ansi[tone] << 8) | alpha);
        let label = format!("{}  {}", node.name, percent(node.total, total));
        let id = path.iter().fold(depth as u64, |h, i| {
            h.wrapping_mul(131).wrapping_add(*i as u64 + 1)
        });
        let click_path = path.clone();
        let mut children = div().flex().flex_row().w_full();
        if depth + 1 < FLAME_DEPTH {
            for (i, ch) in node.children.iter().enumerate() {
                if ch.total < total * 0.005 || node.total <= 0.0 {
                    continue;
                }
                let mut child_path = path.clone();
                child_path.push(i);
                let s = (ch.total / node.total) as f32;
                children = children.child(self.flame(ch, child_path, s, total, cx));
            }
        }
        div()
            .id(("flame", id))
            .w(relative(share))
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(("flame-frame", id))
                    .h(px(18.))
                    .mr(px(1.))
                    .mb(px(1.))
                    .px_1()
                    .rounded(px(2.))
                    .bg(fill)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(c(if away { p.ui_muted } else { p.ui_text }))
                    .child(label)
                    .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                        this.flame_selected = Some(click_path.clone());
                        if ev.click_count() > 1 {
                            this.press("enter", cx);
                        }
                        cx.notify();
                    })),
            )
            .child(children)
    }
}

impl ProfilerView {
    /// The Timeline: a GC lane, then one lane per thread with its life, running slices and waits
    /// (`SPEC-0120` v6 behaviour 14).
    fn timeline_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let Some(t) = self.timeline() else {
            return div().into_any_element();
        };
        let w = self.window.unwrap_or(TimeWindow::whole(t.span_ms));
        let width = (w.to_ms - w.from_ms).max(1.0);
        // Left edge and width of `start..start + duration` in the window, clipped to it.
        let seg = |start: f64, duration: f64| {
            let (a, b) = (start.max(w.from_ms), (start + duration).min(w.to_ms));
            (b >= a && start <= w.to_ms)
                .then(|| (((a - w.from_ms) / width) as f32, ((b - a) / width) as f32))
        };
        let run_tone = p.console_ansi[2];
        let wait_tone = p.console_ansi[3];
        let gc_tone = p.console_ansi[1];
        let bar = |id: (&'static str, usize)| {
            div()
                .id(id)
                .flex_1()
                .min_w_0()
                .h(px(14.))
                .relative()
                .overflow_hidden()
        };
        let mark = |left: f32, width: f32, fill: u32| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(left))
                .w(relative(width.max(0.002)))
                .bg(rgba(fill))
        };
        let gcs: Vec<_> = t
            .events
            .iter()
            .filter(|e| e.kind == ferris_idea_profiler::EventKind::Gc)
            .filter_map(|e| seg(e.start_ms, e.duration_ms))
            .map(|(left, w)| mark(left, w, (gc_tone << 8) | 0xcc))
            .collect();
        // The CPU curve: the machine's load pale behind the JVM's.
        let column = 1.0 / SLICES as f32;
        let cpu_bars = t
            .cpu_curve(w, SLICES)
            .into_iter()
            .enumerate()
            .flat_map(|(k, v)| {
                v.into_iter().flat_map(move |(jvm, all)| {
                    [(all, 0x40), (jvm, 0xcc)].map(|(share, alpha)| {
                        div()
                            .absolute()
                            .bottom_0()
                            .left(relative(k as f32 * column))
                            .w(relative(column))
                            .h(relative(share as f32))
                            .bg(rgba((run_tone << 8) | alpha))
                    })
                })
            });
        let cpu_text = self.cpu_text().unwrap_or_default();
        let gc_count = gcs.len();
        let mut list = div()
            .id("profiler-timeline")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_1()
            .child(
                div()
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .text_sm()
                    .text_color(c(p.ui_muted))
                    .id("profiler-cpu-row")
                    .semantics(Semantics::new(Role::Label).name(cpu_text.clone()))
                    .child(
                        div()
                            .w(px(460.))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(cpu_text),
                    )
                    .child(bar(("profiler-cpu-lane", 0)).h(px(26.)).children(cpu_bars)),
            )
            .child(
                div()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .text_sm()
                    .text_color(c(p.ui_muted))
                    .child(
                        div()
                            .w(px(460.))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(t!(
                                "profiler-gc-pauses",
                                n = gc_count,
                                span = ms_label(t.span_ms)
                            )),
                    )
                    .child(bar(("profiler-gc-lane", 0)).children(gcs)),
            );
        for (i, lane) in t.lanes.iter().enumerate() {
            let on = i == self.selected;
            let counts = lane.counts(t.span_ms, (w.from_ms, w.to_ms), SLICES);
            let most = counts.iter().copied().max().unwrap_or(0).max(1);
            let slice = 1.0 / SLICES as f32;
            let running = counts
                .into_iter()
                .enumerate()
                .filter(|(_, n)| *n > 0)
                .map(|(k, n)| {
                    let alpha = 0x40 + (0xbf * n / most).min(0xbf);
                    mark(k as f32 * slice, slice, (run_tone << 8) | alpha)
                });
            let waits = t
                .events
                .iter()
                .filter(|e| e.kind.waits() && e.thread.as_deref() == Some(lane.thread.as_str()))
                .filter_map(|e| seg(e.start_ms, e.duration_ms))
                .map(|(left, w)| mark(left, w, (wait_tone << 8) | 0x99));
            let life = seg(lane.start_ms, lane.end_ms - lane.start_ms).map(|(left, w)| {
                div()
                    .absolute()
                    .top(px(6.))
                    .h(px(2.))
                    .left(relative(left))
                    .w(relative(w))
                    .bg(c(p.ui_dim))
            });
            let text = lane_text(t, lane);
            list = list.child(
                div()
                    .id(("profiler-lane", i))
                    .relative()
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(text.clone())
                            .selected(on)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .rounded(px(4.))
                    .font_family(crate::fonts::editor_family())
                    .text_sm()
                    .when(on, |d| d.bg(c(p.tree_selection)))
                    .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .child(
                        div()
                            .w(px(460.))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(text),
                    )
                    .child(
                        bar(("profiler-lane-bar", i))
                            .children(life)
                            .children(running)
                            .children(waits),
                    )
                    .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                        this.selected = i;
                        if ev.click_count() > 1 {
                            this.press("enter", cx);
                        }
                        cx.notify();
                    })),
            );
        }
        list.into_any_element()
    }

    fn picker_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let Some(picker) = &self.picker else {
            return div().into_any_element();
        };
        let selected = picker.selected;
        let head = match (&picker.note, picker.filter.is_empty()) {
            (Some(note), _) => note.clone(),
            (None, true) => t!("profiler-attach-head"),
            (None, false) => t!("profiler-filter", filter = picker.filter.to_string()),
        };
        let bad = picker.note.is_some();
        div()
            .id("profiler-picker")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_1()
            .child(
                div()
                    .px_2()
                    .py_1()
                    .when(bad, |d| d.text_color(rgb(p.console_ansi_text[1])))
                    .when(!bad, |d| d.text_color(c(p.ui_muted)))
                    .child(head),
            )
            .children(picker.shown().into_iter().enumerate().map(|(i, proc_)| {
                let on = i == selected;
                let refused = proc_.refused.is_some();
                div()
                    .id(("profiler-process", i))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .px_2()
                    .rounded(px(4.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .font_family(crate::fonts::editor_family())
                    .text_sm()
                    .when(refused, |d| d.text_color(c(p.ui_dim)))
                    .when(on, |d| d.bg(c(p.tree_selection)))
                    .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .child(process_text(proc_))
                    .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                        if let Some(picker) = &mut this.picker {
                            picker.selected = i;
                        }
                        if ev.click_count() > 1 {
                            this.press("enter", cx);
                        }
                        cx.notify();
                    }))
            }))
            .into_any_element()
    }
}

crate::committed_text::committed_text_input!(ProfilerView, take_committed);

impl Render for ProfilerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let focused = self.focus.is_focused(window);
        let selected = self.selected;
        let texts = self.texts();
        let outside_rows = self.outside_rows();
        let only_project = self.only_project;
        let has_profile = self.run().is_some();
        let tabs = self.tabs();
        let has_total = self.has_total_time();
        let total_time = self.total_time;
        let allocations = self.allocations && self.has_allocations();
        let choices: Vec<(String, bool, bool, &'static str)> = [
            (t!("profiler-cpu-time"), false, false, "profiler-cpu-time"),
            (
                t!("profiler-total-time"),
                true,
                false,
                "profiler-total-time",
            ),
        ]
        .into_iter()
        .chain(self.has_allocations().then_some((
            t!("profiler-allocations"),
            false,
            true,
            "profiler-allocations",
        )))
        .collect();
        let tab = self.tab;
        let failed = self.state.is_err();
        let memory = self.shown_kind() == Kind::Memory;
        let help = match tab {
            _ if self.picker.is_some() => {
                t!("profiler-help-picker")
            }
            ProfilerTab::HotSpots if memory => {
                t!("profiler-help-hot-memory")
            }
            ProfilerTab::FlameGraph if memory => {
                t!("profiler-help-flame-memory")
            }
            ProfilerTab::CallTree => {
                t!("profiler-help-tree")
            }
            ProfilerTab::HotSpots => {
                t!("profiler-help-hot")
            }
            ProfilerTab::FlameGraph => {
                t!("profiler-help-flame")
            }
            ProfilerTab::Timeline => {
                t!("profiler-help-timeline")
            }
            ProfilerTab::Types => {
                t!("profiler-help-types")
            }
            ProfilerTab::Events => {
                t!("profiler-help-events")
            }
        };
        let body = match (tab, self.run()) {
            _ if self.picker.is_some() => self.picker_body(cx),
            (ProfilerTab::Timeline, Some(_)) => self.timeline_body(cx),
            (ProfilerTab::FlameGraph, Some(run)) => {
                let tree = self.tree().unwrap_or(&run.profile);
                let total = tree.total;
                let roots: Vec<_> = tree
                    .roots
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| total > 0.0 && r.total >= total * 0.005)
                    .map(|(i, r)| self.flame(r, vec![i], (r.total / total) as f32, total, cx))
                    .collect();
                div()
                    .id("profiler-flame")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .child(div().flex().flex_row().w_full().children(roots))
                    .into_any_element()
            }
            _ => div()
                .id("profiler-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px_1()
                .when(texts.is_empty(), |d| {
                    d.child(
                        div()
                            .px_2()
                            .py_2()
                            .text_color(if failed {
                                rgb(p.console_ansi_text[1]).into()
                            } else {
                                c(p.ui_muted)
                            })
                            .child(self.summary()),
                    )
                })
                .children(texts.into_iter().enumerate().map(|(i, text)| {
                    let on = i == selected;
                    let away = outside_rows.get(i).copied().unwrap_or(false);
                    div()
                        .id(("profiler-row", i))
                        .relative()
                        .semantics(
                            Semantics::new(Role::ListItem)
                                .name(text.clone())
                                .selected(on)
                                .action(AxAction::Click)
                                .effects(&[Effect::None]),
                        )
                        .when(away, |d| d.text_color(c(p.ui_muted)))
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .px_2()
                        .rounded(px(4.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .font_family(crate::fonts::editor_family())
                        .text_sm()
                        .when(on, |d| d.bg(c(p.tree_selection)))
                        .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                        .child(text)
                        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                            this.selected = i;
                            if ev.click_count() > 1 {
                                this.press("enter", cx);
                            }
                            cx.notify();
                        }))
                }))
                .into_any_element(),
        };
        // The selected event's properties and stack below the Events list (v8 behaviour 18).
        let body = match self.properties_text() {
            Some(lines) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(body)
                .child(
                    div()
                        .id("profiler-properties")
                        .semantics(Semantics::new(Role::Group).name(t!("profiler-properties")))
                        .flex_none()
                        .max_h(px(160.))
                        .overflow_y_scroll()
                        .border_t_1()
                        .border_color(c(p.ui_dim))
                        .px_3()
                        .py_1()
                        .font_family(crate::fonts::editor_family())
                        .text_sm()
                        .children(
                            lines
                                .into_iter()
                                .map(|l| div().whitespace_nowrap().child(l)),
                        ),
                )
                .into_any_element(),
            None => body,
        };
        div()
            .id("profiler-panel")
            // Keys of the window for the UI driver (SPEC-0319 v7 behaviour 56): F5 profiles again.
            .semantics(
                Semantics::new(Role::List)
                    .name(t!("profiler-title"))
                    .test_id("profiler-panel")
                    .focused(focused && self.picker.is_none())
                    .effects(&[Effect::Run])
                    .handles_keys(&[
                        "enter",
                        "escape",
                        "tab",
                        "up",
                        "down",
                        "left",
                        "right",
                        "home",
                        "end",
                        "backspace",
                        "delete",
                        "f5",
                        "1",
                        "2",
                        "3",
                        "4",
                        "5",
                        "6",
                        "0",
                        "=",
                        "-",
                        "p",
                        "t",
                    ]),
            )
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            // Typed text from the text input (`SPEC-0004` v8 behaviour 17b).
            .relative()
            .child(crate::committed_text::input_area(&self.focus, cx.entity()))
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    // The shared tool window header (SPEC-0061 v6 behaviour 33).
                    .map(crate::metrics::panel_header)
                    .child(crate::metrics::panel_title(t!("profiler-title")))
                    .children(tabs.into_iter().map(|t| {
                        let on = t == tab;
                        div()
                            .id(t.label())
                            .relative()
                            .semantics(
                                Semantics::new(Role::Tab)
                                    .name(t.words())
                                    .selected(on)
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                            .px_2()
                            .py(px(2.))
                            .rounded(px(4.))
                            .when(on, |d| {
                                d.bg(c(p.tab_selected))
                                    .border_1()
                                    .border_color(c(p.tab_selected_border))
                            })
                            .when(!on, |d| {
                                d.text_color(c(p.ui_muted)).hover(|s| s.bg(c(p.tab_hover)))
                            })
                            .child(t.words())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_tab(t);
                                cx.notify();
                            }))
                    }))
                    .when(has_total, |d| {
                        d.children(choices.into_iter().map(|(label, total, allocs, test_id)| {
                            let on = allocs == allocations && (allocs || total == total_time);
                            div()
                                .id(test_id)
                                .relative()
                                .semantics(
                                    Semantics::new(Role::RadioButton)
                                        .name(label.clone())
                                        .selected(on)
                                        .test_id(test_id)
                                        .action(AxAction::Click)
                                        .effects(&[Effect::None]),
                                )
                                .px_2()
                                .py(px(2.))
                                .rounded(px(4.))
                                .when(on, |d| d.bg(c(p.tab_selected)))
                                .when(!on, |d| {
                                    d.text_color(c(p.ui_muted)).hover(|s| s.bg(c(p.tab_hover)))
                                })
                                .child(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !on {
                                        this.set_time(total, allocs, cx);
                                    }
                                }))
                        }))
                    })
                    .child(
                        div()
                            .id("profiler-only-project")
                            .relative()
                            .semantics(
                                Semantics::new(Role::CheckBox)
                                    .name(t!("profiler-only-project"))
                                    .checked(only_project)
                                    .test_id("profiler-only-project"),
                            )
                            .px_2()
                            .py(px(2.))
                            .rounded(px(4.))
                            .text_color(c(p.ui_muted))
                            .hover(|s| s.bg(c(p.tab_hover)))
                            .child(if only_project {
                                format!("☑ {}", t!("profiler-only-project"))
                            } else {
                                format!("☐ {}", t!("profiler-only-project"))
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_only_project(cx))),
                    )
                    .when(has_profile, |d| {
                        d.child(
                            div()
                                .id("profiler-close")
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Button)
                                        .name(t!("profiler-close-profile"))
                                        .test_id("profiler-close"),
                                )
                                .px_2()
                                .py(px(2.))
                                .rounded(px(4.))
                                .text_color(c(p.ui_muted))
                                .hover(|s| s.bg(c(p.tab_hover)))
                                .child(t!("common-close"))
                                .on_click(cx.listener(|this, _, _, cx| this.close_profile(cx))),
                        )
                    })
                    .child(div().text_xs().text_color(c(p.ui_dim)).child(keys(&help))),
            )
            .child(
                div()
                    .h(px(22.))
                    .flex_none()
                    .px_3()
                    .flex()
                    .items_center()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(self.summary()),
            )
            .when_some(self.notes_line(), |d, notes| {
                d.child(
                    div()
                        .id("profiler-notes")
                        .h(px(20.))
                        .flex_none()
                        .px_3()
                        .flex()
                        .items_center()
                        .text_xs()
                        .text_color(c(p.ui_dim))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(notes),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(c(p.separator))
                    .child(body),
            )
    }
}

/// How the program ended, after the headline: nothing for exit code 0, the code otherwise, or
/// "exit code unknown" when the engine cannot know it (`leaks`, an attached process).
fn end_label(timed_out: bool, exit_code: Option<i32>, exit_unknown: bool) -> String {
    match (timed_out, exit_code) {
        (true, _) => format!(" {}", t!("profiler-end-limit")),
        (false, _) if exit_unknown => format!(" {}", t!("profiler-end-unknown")),
        (false, Some(0)) => String::new(),
        (false, Some(code)) => format!(" {}", t!("profiler-end-code", code = code.to_string())),
        (false, None) => format!(" {}", t!("profiler-end-signal")),
    }
}

/// The remarks of a profile joined for the line under the headline; `None` without any.
fn notes_label(notes: &[String]) -> Option<String> {
    let notes: Vec<&str> = notes
        .iter()
        .map(|n| n.trim())
        .filter(|n| !n.is_empty())
        .collect();
    (!notes.is_empty()).then(|| notes.join(" · "))
}

/// A shortcut of this dialog written for the platform: ⌘ is Ctrl and ⌥ is Alt outside macOS
/// (`SPEC-0028` v8 behaviour 13).
fn keys(text: &str) -> String {
    ferris_idea_ui::keymap::local_keys(text, cfg!(target_os = "macos"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Hand test 180: the leaks remark and the unknown exit code are shown.
    #[test]
    fn the_end_and_the_remarks_are_shown() {
        assert_eq!(end_label(false, Some(0), false), "");
        assert_eq!(end_label(false, Some(3), false), " · exit code 3");
        assert_eq!(end_label(false, None, true), " · exit code unknown");
        assert_eq!(end_label(true, None, true), " · ended at the time limit");
        assert_eq!(notes_label(&[]), None);
        assert_eq!(
            notes_label(&[
                "leaks does not report the program's exit code".into(),
                " ".into(),
                "peak physical footprint 16.1M".into(),
            ])
            .as_deref(),
            Some("leaks does not report the program's exit code · peak physical footprint 16.1M")
        );
    }

    #[test]
    fn labels_read_as_time_and_share() {
        assert_eq!(time_label(Unit::Samples, 640.0), "640 ms");
        // D37: 95 of 134 samples over 7701 ms are 70.9 % of the run, about 5.46 s.
        assert_eq!(spot_time(Unit::Samples, 95.0, 134.0, 7701), "5.46 s");
        assert_eq!(spot_time(Unit::Samples, 5.0, 0.0, 7701), "5 ms");
        assert_eq!(spot_time(Unit::Seconds, 1.5, 3.0, 9000), "1.50 s");
        assert_eq!(time_label(Unit::Seconds, 1.234), "1.23 s");
        assert_eq!(percent(25.0, 200.0), "12.5 %");
        assert_eq!(percent(1.0, 0.0), "0.0 %");
        assert_eq!(
            location_label(&Some(("/a/b/app.py".into(), 4))),
            "  app.py:4"
        );
        assert_eq!(location_label(&None), "");
        assert_eq!(time_label(Unit::Bytes, 3.0 * 1024.0 * 1024.0), "3.0 MB");
    }

    #[test]
    fn processes_filter_and_mark_refusals() {
        let picker = Picker {
            processes: vec![
                ProcessInfo {
                    pid: 42,
                    command: "./busy 7".into(),
                    refused: None,
                },
                ProcessInfo {
                    pid: 7,
                    command: "/Applications/IntelliJ IDEA.app/Contents/MacOS/idea".into(),
                    refused: Some("reference".into()),
                },
            ],
            filter: "BUSY".into(),
            ..Picker::default()
        };
        let shown = picker.shown();
        assert_eq!(shown.len(), 1);
        assert_eq!(process_text(shown[0]), "    42  ./busy 7");
        assert!(process_text(&picker.processes[1]).ends_with("— refused"));
    }

    /// A JFR profile of a project method called through a JDK frame, stored in a workspace with
    /// that method's file (`SPEC-0120` v5 behaviours 10–12).
    #[cfg(target_os = "macos")]
    fn project_run(root: &std::path::Path) -> ProfileRun {
        std::fs::create_dir_all(root.join("src/demo")).unwrap();
        std::fs::write(root.join("src/demo/Busy.java"), "class Busy {}\n").unwrap();
        let sample = |frames: &str| {
            format!(
                "jdk.ExecutionSample {{\n  sampledThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n{frames}  ]\n}}\n\n"
            )
        };
        let through = "    demo.Busy.inner(long) line: 6\n    java.util.ArrayList.forEach(Consumer) line: 1596\n    demo.Busy.main(String[]) line: 11\n";
        let jdk = "    java.util.Objects.equals(Object, Object) line: 64\n    demo.Busy.main(String[]) line: 12\n";
        let text = format!("{}{}{}", sample(through), sample(through), sample(jdk));
        let mut run = ProfileRun {
            plan: ferris_idea_profiler::ProfilePlan {
                engine: ferris_idea_profiler::Engine::Jfr,
                command: vec![],
                env: Default::default(),
            },
            exit_code: Some(0),
            timed_out: false,
            millis: 300,
            output: String::new(),
            profile: ferris_idea_profiler::parse_jfr(&text),
            kind: Kind::Cpu,
            exit_unknown: false,
            attached: None,
            sources: Default::default(),
            marked: false,
        };
        ferris_idea_profiler::prepare(&mut run, root);
        run
    }

    // gpui's test support is a dev-dependency on macOS only (Cargo.toml), like the other
    // window tests of this crate.
    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn project_frames_dimmed_filtered_revealed_and_closed(cx: &mut gpui::TestAppContext) {
        let root = std::env::temp_dir().join(format!("ferris-idea-pv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let run = project_run(&root);
        let view = cx.new(ProfilerView::new);
        let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = events.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, e: &ProfilerEvent, _| {
                seen.borrow_mut().push(e.clone())
            })
            .detach()
        });
        view.update(cx, |v, cx| {
            v.set_project(root.clone());
            v.show_run("busy".into(), Ok(run), cx);
        });
        cx.run_until_parked();
        assert_eq!(events.borrow().as_slice(), [ProfilerEvent::Changed]);
        view.update(cx, |v, cx| {
            // Hot Spots: the JDK's method dimmed.
            v.press("2", cx);
            let rows: Vec<(String, bool)> = v
                .texts()
                .into_iter()
                .zip(v.outside_rows())
                .map(|(t, o)| (t.split("  ").next().unwrap().to_owned(), o))
                .collect();
            assert_eq!(
                rows,
                vec![
                    ("Busy.inner".into(), false),
                    ("Objects.equals".into(), true)
                ]
            );
            // The call tree: the thread is no frame; forEach is dimmed.
            v.press("1", cx);
            let texts = v.texts();
            let outside = v.outside_rows();
            assert!(texts[0].contains("Thread main") && !outside[0], "{texts:?}");
            let each = texts
                .iter()
                .position(|t| t.contains("ArrayList.forEach"))
                .unwrap();
            assert!(outside[each], "{texts:?}");
            // P: only project functions, kept for the project; the call tree folded.
            v.press("p", cx);
            assert!(v.only_project());
            v.press("2", cx);
            assert_eq!(v.texts().len(), 1);
            assert!(v.texts()[0].starts_with("Busy.inner"));
            v.press("1", cx);
            let folded = v.texts();
            assert!(
                !folded
                    .iter()
                    .any(|t| t.contains("forEach") || t.contains("Objects")),
                "{folded:?}"
            );
            assert!(
                folded.iter().any(|t| t.contains("Busy.inner")),
                "{folded:?}"
            );
            // The flame graph draws the folded tree too.
            v.press("3", cx);
            assert!(!v.texts().iter().any(|t| t.contains("forEach")));
            assert!(v.outside_rows().iter().all(|o| !o));
        });
        let kept = ferris_idea_profiler::ViewSettings::load(
            &root.join(ferris_idea_profiler::PROFILES_DIR),
        );
        assert!(kept.only_project_code);
        let again = cx.new(ProfilerView::new);
        again.update(cx, |v, _| v.set_project(root.clone()));
        assert!(again.read_with(cx, |v, _| v.only_project()));
        view.update(cx, |v, cx| {
            v.press("p", cx);
            // A click on a line's cost: the costliest call of the line's function, selected.
            v.press("2", cx);
            assert!(v.reveal("demo/Busy.java", "Busy.inner", cx));
            assert_eq!(v.tab(), ProfilerTab::CallTree);
            let row = v.texts()[v.selected()].clone();
            assert!(
                row.contains("Busy.inner") && row.contains("Busy.java:6"),
                "{row}"
            );
            assert!(!v.reveal("demo/Busy.java", "Busy.nothing", cx));
            // Close: nothing shown, the editors are told.
            v.press("backspace", cx);
            assert!(v.shown_run().is_none());
            assert!(v.texts().is_empty());
        });
        cx.run_until_parked();
        assert_eq!(events.borrow().len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A JFR profile with a worker that sleeps and a main thread that joins it (`SPEC-0120` v6).
    #[cfg(target_os = "macos")]
    fn timed_run(root: &std::path::Path) -> ProfileRun {
        std::fs::create_dir_all(root.join("src/demo")).unwrap();
        std::fs::write(root.join("src/demo/Busy.java"), "class Busy {}\n").unwrap();
        let text = "jdk.ThreadStart {\n  startTime = 10:00:00.000\n  thread = \"main\" (javaThreadId = 1)\n}\n\n\
jdk.ExecutionSample {\n  startTime = 10:00:00.050\n  sampledThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n    demo.Busy.inner(long) line: 6\n    demo.Busy.main(String[]) line: 15\n  ]\n}\n\n\
jdk.ThreadSleep {\n  startTime = 10:00:00.100\n  duration = 600 ms\n  eventThread = \"worker\" (javaThreadId = 17)\n  stackTrace = [\n    java.lang.Thread.sleep(long)\n    demo.Busy.nap() line: 10\n  ]\n}\n\n\
jdk.GarbageCollection {\n  startTime = 10:00:00.200\n  duration = 4 ms\n  name = \"G1New\"\n  cause = \"G1 Evacuation Pause\"\n}\n\n\
jdk.JavaMonitorWait {\n  startTime = 10:00:00.300\n  duration = 0,6 s\n  monitorClass = java.lang.Thread (classLoader = bootstrap)\n  eventThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n    java.lang.Object.wait(long)\n    java.lang.Thread.join() line: 1381\n  ]\n}\n\n\
jdk.ExecutionSample {\n  startTime = 10:00:00.900\n  sampledThread = \"worker\" (javaThreadId = 17)\n  stackTrace = [\n    demo.Busy.inner(long) line: 6\n    demo.Busy.nap() line: 11\n  ]\n}\n\n\
jdk.ThreadEnd {\n  startTime = 10:00:01.000\n  thread = \"main\" (javaThreadId = 1)\n}\n\n\
jdk.JVMInformation {\n  startTime = 10:00:00.010\n  jvmName = \"OpenJDK 64-Bit Server VM\"\n  javaArguments = \"demo.Busy --password secret\"\n}\n";
        let mut run = ProfileRun {
            plan: ferris_idea_profiler::ProfilePlan {
                engine: ferris_idea_profiler::Engine::Jfr,
                command: vec![],
                env: Default::default(),
            },
            exit_code: Some(0),
            timed_out: false,
            millis: 1000,
            output: String::new(),
            profile: ferris_idea_profiler::parse_jfr(text),
            kind: Kind::Cpu,
            exit_unknown: false,
            attached: None,
            sources: Default::default(),
            marked: false,
        };
        ferris_idea_profiler::prepare(&mut run, root);
        run
    }

    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn total_time_timeline_and_events(cx: &mut gpui::TestAppContext) {
        let root = std::env::temp_dir().join(format!("ferris-idea-pv-t-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let view = cx.new(ProfilerView::new);
        let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = events.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, e: &ProfilerEvent, _| {
                seen.borrow_mut().push(e.clone())
            })
            .detach()
        });
        view.update(cx, |v, cx| {
            v.set_project(root.clone());
            v.show_run("waits".into(), Ok(timed_run(&root)), cx);
            assert_eq!(v.tabs(), ProfilerTab::ALL.to_vec());
            assert!(v.has_total_time() && !v.total_time());
            // CPU time: only the samples, no waiting method.
            v.press("2", cx);
            assert!(!v.texts().iter().any(|t| t.contains("Object.wait")));
            // T: total time; the waits lead Hot Spots, the summary says so.
            v.press("t", cx);
            assert!(v.total_time());
            assert_eq!(v.tab(), ProfilerTab::HotSpots);
            let hot = v.texts();
            assert!(hot[0].starts_with("Busy.inner") && hot[0].contains("800 ms"), "{hot:?}");
            for waiting in ["Thread.sleep", "Object.wait"] {
                assert!(
                    hot.iter().any(|t| t.starts_with(waiting) && t.contains("(600 ms)")),
                    "{hot:?}"
                );
            }
            assert!(v.summary().ends_with("· total time"), "{}", v.summary());
            // 4: the Timeline with both threads by start; Enter shows the thread's calls.
            v.press("4", cx);
            let lanes = v.texts();
            assert_eq!(lanes.len(), 2, "{lanes:?}");
            assert!(lanes[0].starts_with("main  0 ms–1.00 s  CPU 50.0 %  waited 600 ms"), "{lanes:?}");
            assert!(lanes[1].starts_with("worker  0 ms–1.00 s"), "{lanes:?}");
            // v7: = zooms around the middle, → moves, 0 shows the whole recording again.
            assert_eq!(v.cpu_text().unwrap(), "CPU  0 ms–1.00 s  no CPU load recorded");
            v.press("=", cx);
            assert_eq!(v.cpu_text().unwrap(), "CPU  250 ms–750 ms ×2  no CPU load recorded");
            v.press("right", cx);
            v.press("right", cx);
            v.press("right", cx);
            assert_eq!(v.time_window().unwrap().to_ms, 1000.0, "never past the end");
            v.press("-", cx);
            v.press("=", cx);
            v.press("0", cx);
            assert_eq!(v.time_window(), Some(TimeWindow::whole(1000.0)));
            v.press("down", cx);
            v.press("enter", cx);
            assert_eq!(v.tab(), ProfilerTab::CallTree);
            let row = v.texts()[v.selected()].clone();
            assert!(row.contains("Thread worker"), "{row}");
            // The other thread is closed, so the chosen one is the second row, in sight.
            assert_eq!(v.selected(), 1, "{:?}", v.texts());
            // 5: Events by start; the GC has no project frame and is dimmed; Enter opens the frame.
            v.press("5", cx);
            let rows = v.texts();
            assert_eq!(rows.len(), 5, "{rows:?}");
            assert_eq!(rows[0], "+0 ms  –  Thread start  main");
            assert_eq!(rows[1], "+100 ms  600 ms  Sleep  worker  Busy.nap  Busy.java:10");
            assert_eq!(rows[2], "+200 ms  4 ms  GC  –  G1New · G1 Evacuation Pause");
            assert_eq!(
                rows[3],
                "+300 ms  600 ms  Monitor wait  main  java.lang.Thread  Thread.join  Thread.java:1381"
            );
            assert_eq!(rows[4], "+1.00 s  –  Thread end  main");
            assert_eq!(v.outside_rows(), vec![true, false, true, true, true]);
            // v8: 6 lists every type; Enter lists its events, the properties below, secrets hidden.
            v.press("6", cx);
            let types = v.texts();
            assert!(types.contains(&"Other  ›  jdk.JVMInformation  1".to_owned()), "{types:?}");
            let at = types.iter().position(|t| t.contains("jdk.JVMInformation")).unwrap();
            v.selected = at;
            v.press("enter", cx);
            assert_eq!(v.tab(), ProfilerTab::Events);
            assert_eq!(v.texts(), vec!["+10 ms  –  jdk.JVMInformation  –"]);
            let props = v.properties_text().unwrap();
            assert!(props.contains(&"javaArguments = (hidden)".to_owned()), "{props:?}");
            assert!(props.contains(&"jvmName = \"OpenJDK 64-Bit Server VM\"".to_owned()), "{props:?}");
            // 5 lists the events of behaviour 15 again.
            v.press("5", cx);
            assert_eq!(v.texts().len(), 5);
            v.press("down", cx);
            v.press("enter", cx);
        });
        cx.run_until_parked();
        assert_eq!(
            events.borrow().last(),
            Some(&ProfilerEvent::Open("demo/Busy.java".into(), 10))
        );
        // The choice is kept per project; T goes back to CPU time.
        let kept = ferris_idea_profiler::ViewSettings::load(
            &root.join(ferris_idea_profiler::PROFILES_DIR),
        );
        assert!(kept.total_time);
        view.update(cx, |v, cx| {
            v.press("t", cx);
            assert!(!v.total_time());
            // v9: allocations of the same recording are the third time choice.
            let mut run = timed_run(&root);
            let text = "jdk.ThreadStart {\n  startTime = 10:00:00.000\n  thread = \"main\" (javaThreadId = 1)\n}\n\n\
jdk.ObjectAllocationSample {\n  startTime = 10:00:00.100\n  objectClass = int[] (classLoader = bootstrap)\n  weight = 2,0 MB\n  eventThread = \"main\" (javaThreadId = 1)\n  stackTrace = [\n    demo.Busy.fill() line: 18\n  ]\n}\n";
            run.profile.timeline.as_mut().unwrap().allocations =
                ferris_idea_profiler::parse_jfr(text).timeline.unwrap().allocations;
            v.show_run("allocs".into(), Ok(run), cx);
            assert!(v.has_allocations());
            v.press("t", cx);
            v.press("t", cx);
            assert!(v.allocations() && !v.total_time());
            assert!(v.summary().ends_with("· allocations"), "{}", v.summary());
            v.press("2", cx);
            assert!(v.texts()[0].contains("Busy.fill"), "{:?}", v.texts());
            v.press("t", cx);
            assert!(!v.allocations() && !v.total_time());
            v.press("1", cx);
            // A profile without timeline: three views, no time choice, 4 does nothing.
            let mut plain = timed_run(&root);
            plain.profile.total_time = None;
            plain.profile.timeline = None;
            v.show_run("plain".into(), Ok(plain), cx);
            assert_eq!(v.tabs().len(), 3);
            assert!(!v.has_total_time());
            v.press("4", cx);
            assert_eq!(v.tab(), ProfilerTab::CallTree);
            assert!(!v.summary().contains("total time"));
        });
        let _ = std::fs::remove_dir_all(&root);
    }
}
