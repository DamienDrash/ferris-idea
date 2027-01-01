//! What the Cockpit tool window shows (`SPEC-0351` v2 behaviours 21 and 22): the tiles of a
//! computed cockpit with their main value, weekly series, hint or "Not enough data", the selected
//! tile's values, definition and sources as plain text, and the choice of tiles and period.
//!
//! The tiles are computed by the MCP crate, which the workbench does not depend on: the
//! application registers the function that computes them with [`set_cockpit_source`]; checks set
//! a fake one. The view is [`crate::cockpit_view`]; the workbench part is `workbench_cockpit.rs`.

use ferris_idea_i18n::t;
use std::path::PathBuf;
use std::sync::RwLock;

use std::collections::BTreeMap;

use ferris_idea_core::cockpit_settings::{CockpitSettings, THRESHOLD_VALUES, Threshold};
use serde_json::Value;

/// The tiles in the order of SPEC-0351 behaviour 3 and v2, with their titles (the choice in
/// Customize; the MCP crate's `cockpit::TILES`).
pub const TILES: [(&str, &str); 11] = [
    ("tests", "Test health"),       // not-shown: tile_title words them
    ("build", "Build health"),      // not-shown: tile_title words them
    ("coverage", "Coverage"),       // not-shown: tile_title words them
    ("inspections", "Inspections"), // not-shown: tile_title words them
    ("dependencies", "Dependency vulnerabilities"), // not-shown: tile_title words them
    ("git", "Git"),                 // not-shown: tile_title words them
    ("delivery", "Delivery (DORA)"), // not-shown: tile_title words them
    ("flow", "Flow"),               // not-shown: tile_title words them
    ("agents", "Agents"),           // not-shown: tile_title words them
    ("databases", "Databases"),     // not-shown: tile_title words them
    ("pull_requests", "Open pull requests"), // not-shown: tile_title words them
];

/// The title of tile `id` in the window's language, `title` for one the window does not know.
pub fn tile_title(id: &str, title: &str) -> String {
    match id {
        "tests" => t!("b2-cockpit-tests"),
        "build" => t!("b2-cockpit-build"),
        "coverage" => t!("b2-cockpit-coverage"),
        "inspections" => t!("b2-cockpit-inspections"),
        "dependencies" => t!("b2-cockpit-dependencies"),
        "git" => t!("b2-cockpit-git"),
        "delivery" => t!("b2-cockpit-delivery"),
        "flow" => t!("b2-cockpit-flow"),
        "agents" => t!("b2-cockpit-agents"),
        "databases" => t!("b2-cockpit-databases"),
        "pull_requests" => t!("b2-cockpit-pulls"),
        _ => title.to_owned(),
    }
}

/// A heading of [`detail`] in the window's language.
pub fn heading_words(heading: &str) -> String {
    match heading {
        "Hints" => t!("b2-cockpit-hints"),           // not-shown: the key
        "Values" => t!("b2-cockpit-values"),         // not-shown: the key
        "Definition" => t!("b2-cockpit-definition"), // not-shown: the key
        "Sources" => t!("b2-cockpit-sources"),       // not-shown: the key
        _ => t!("b2-cockpit-not-enough"),
    }
}

/// The periods Customize offers, in days.
pub const PERIODS: [u32; 4] = [7, 14, 30, 90];

/// What the window shows while the first computation runs.
pub const COMPUTING: &str = "Computing the cockpit…"; // not-shown: b2-cockpit-computing is drawn

/// What the workbench asks the source for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CockpitRequest {
    /// The project's root.
    pub root: PathBuf,
    /// The settings folder: the grant file, `cockpit.toml` and the histories beside it.
    pub settings: PathBuf,
    /// The person pressed Refresh: connected pull requests are fetched first (behaviour 15).
    pub refresh: bool,
    /// The portfolio row of `root` as of this time is asked for instead of the cockpit
    /// (SPEC-0351 v6 behaviour 38).
    pub portfolio_as_of: Option<u64>,
}

/// Computes the cockpit as `project_cockpit` answers it, with series.
pub type CockpitSource = fn(&CockpitRequest) -> Value;

static SOURCE: RwLock<Option<CockpitSource>> = RwLock::new(None);

/// Registers the function that computes the cockpit (the application at start, checks a fake).
pub fn set_cockpit_source(source: CockpitSource) {
    if let Ok(mut s) = SOURCE.write() {
        *s = Some(source);
    }
}

/// Computes the cockpit with the registered source; without one, an answer that says so.
pub fn compute(request: &CockpitRequest) -> Value {
    match SOURCE.read().ok().and_then(|s| *s) {
        Some(source) => source(request),
        None => serde_json::json!({
            "tiles": [],
            "hints": [],
            "error": "no cockpit source is registered in this build",
        }),
    }
}

/// One weekly point of a series: the week's start and its value, `None` for a week without data.
pub type Point = (u64, Option<f64>);

/// One tile as the window shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct TileView {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// The main value as text, `None` for "Not enough data".
    pub main: Option<String>,
    /// Why there is not enough data.
    pub reason: Option<String>,
    /// The weekly points of its series, oldest first.
    pub series: Vec<Point>,
    /// The sentences of its crossed thresholds.
    pub hints: Vec<String>,
    /// The tile as the source answered it.
    pub raw: Value,
}

impl TileView {
    /// The name in the semantic tree: title, main value or "Not enough data", and the hints.
    pub fn label(&self) -> String {
        let mut s = format!(
            "{}: {}",
            tile_title(&self.id, &self.title),
            self.main
                .clone()
                .unwrap_or_else(|| t!("b2-cockpit-not-enough"))
        );
        for h in &self.hints {
            s.push_str(". ");
            s.push_str(h);
        }
        s
    }
}

fn number(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::Array(a) => Some(a.len() as f64),
        _ => None,
    }
}

fn shown(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x:.1}")
    }
}

/// Seconds as the largest whole unit: "3 d", "5 h", "12 min", "40 s".
pub fn duration(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    match s {
        s if s >= 86_400 => format!("{} d", s / 86_400),
        s if s >= 3_600 => format!("{} h", s / 3_600),
        // not-shown: unit symbols, the same in every language
        s if s >= 60 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}

/// The main value of a tile with status `ok` (behaviour 21).
pub fn main_value(id: &str, values: &Value) -> Option<String> {
    let v = |k: &str| number(values.get(k));
    Some(match id {
        "tests" => t!(
            "b2-cockpit-green",
            n = format!("{:.0}", v("green_share")? * 100.0)
        ),
        "coverage" => t!(
            "b2-cockpit-lines",
            n = format!("{:.1}", v("line_coverage_percent")?)
        ),
        "inspections" => {
            let by = values.get("by_level")?.as_object()?;
            let n: f64 = by.values().filter_map(Value::as_f64).sum();
            t!("b2-cockpit-problems", n = shown(n))
        }
        "dependencies" => t!("b2-cockpit-affected", n = shown(v("affected")?)),
        "git" => t!("b2-cockpit-commits", n = shown(v("commits_in_period")?)),
        "delivery" => t!(
            "b2-cockpit-per-week",
            n = shown(v("deployment_frequency_per_week")?)
        ),
        "flow" => t!(
            "b2-cockpit-done-wip",
            done = shown(v("throughput")?),
            wip = shown(v("wip").unwrap_or(0.0))
        ),
        "agents" => {
            // The success rate follows the sessions when it is known (SPEC-0351 v8 behaviour 46).
            let mut text = t!("b2-cockpit-sessions", n = shown(v("sessions")?));
            if let Some(rate) = v("success_rate") {
                text.push_str(", ");
                text.push_str(&t!("b2-cockpit-success", n = shown(rate)));
            }
            if let Some(n) = v("waiting_approvals").filter(|n| *n > 0.0) {
                text.push_str(", ");
                text.push_str(&t!("b2-cockpit-waiting", n = shown(n)));
            }
            text
        }
        "pull_requests" => t!("b2-cockpit-open", n = shown(v("open")?)),
        "databases" => t!(
            "b2-cockpit-statements",
            statements = shown(v("statements")?),
            slow = shown(v("slow").unwrap_or(0.0))
        ),
        _ => return None,
    })
}

/// The value of a tile's weekly points the sparkline draws (behaviour 19).
pub fn series_key(id: &str) -> Option<&'static str> {
    Some(match id {
        "tests" => "green_share",
        "flow" => "throughput",
        "agents" => "sessions",
        "delivery" => "deployments",
        "databases" => "statements",
        _ => return None,
    })
}

/// The tiles of a computed cockpit with their hints (behaviour 21).
pub fn tiles(answer: &Value) -> Vec<TileView> {
    let hints = answer
        .get("hints")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    answer
        .get("tiles")
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|t| {
            let id = t.get("id").and_then(Value::as_str).unwrap_or_default();
            let ok = t.get("status").and_then(Value::as_str) == Some("ok");
            let values = t.get("values").cloned().unwrap_or(Value::Null);
            let main = if ok { main_value(id, &values) } else { None };
            let reason = (!ok || main.is_none()).then(|| {
                t.get("reason")
                    .and_then(Value::as_str)
                    .map_or_else(|| t!("b2-cockpit-no-value"), str::to_owned)
            });
            let series = series_key(id)
                .and_then(|key| {
                    let points = t.get("series")?.as_array()?;
                    Some(
                        points
                            .iter()
                            .map(|p| {
                                let week = p.get("week_start").and_then(Value::as_u64);
                                (week.unwrap_or(0), number(p.get(key)))
                            })
                            .collect(),
                    )
                })
                .unwrap_or_default();
            TileView {
                id: id.to_owned(),
                title: t
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .to_owned(),
                main,
                reason,
                series,
                hints: hints
                    .iter()
                    .filter(|h| h.get("tile").and_then(Value::as_str) == Some(id))
                    .filter_map(|h| h.get("text").and_then(Value::as_str))
                    .map(str::to_owned)
                    .collect(),
                raw: t.clone(),
            }
        })
        .collect()
}

/// The sparkline's points scaled to `0.0..=1.0` (lowest to highest), `None` for empty weeks.
pub fn sparkline(series: &[Point]) -> Vec<Option<f32>> {
    let known: Vec<f64> = series.iter().filter_map(|p| p.1).collect();
    let (lo, hi) = known
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &x| {
            (lo.min(x), hi.max(x))
        });
    series
        .iter()
        .map(|p| {
            p.1.map(|x| {
                if hi > lo {
                    ((x - lo) / (hi - lo)) as f32
                } else {
                    0.5
                }
            })
        })
        .collect()
}

fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "none".into(),
        other => other.to_string(),
    }
}

/// The selected tile's values, definition and sources with their times as plain text lines
/// (behaviour 21): `(heading, lines)`.
pub fn detail(tile: &TileView) -> Vec<(&'static str, Vec<String>)> {
    let mut out = Vec::new();
    if let Some(why) = &tile.reason {
        // not-shown: the key, worded by heading_words
        out.push(("Not enough data", vec![crate::crate_words::said(why)]));
    }
    if !tile.hints.is_empty() {
        // not-shown: the key, worded by heading_words
        out.push(("Hints", tile.hints.clone()));
    }
    let values: Vec<String> = tile
        .raw
        .get("values")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, v)| format!("{k}: {}", plain(v)))
                .collect()
        })
        .unwrap_or_default();
    if !values.is_empty() {
        // not-shown: the key, worded by heading_words
        out.push(("Values", values));
    }
    let definition: Vec<String> = tile
        .raw
        .get("definition")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, v)| format!("{k}: {}", plain(v)))
                .collect()
        })
        .unwrap_or_default();
    if !definition.is_empty() {
        // not-shown: the key, worded by heading_words
        out.push(("Definition", definition));
    }
    let sources: Vec<String> = tile
        .raw
        .get("sources")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|s| {
                    let kind = s.get("kind").map(plain).unwrap_or_default();
                    let path = s.get("path").map(plain).unwrap_or_default();
                    match s.get("time").and_then(Value::as_u64) {
                        Some(t) => t!("b2-cockpit-source-read", kind = kind, path = path, time = t),
                        None => format!("{kind}: {path}"),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if !sources.is_empty() {
        // not-shown: the key, worded by heading_words
        out.push(("Sources", sources));
    }
    out
}

/// The bound of a threshold row in Customize (v4 behaviour 25).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Bound {
    /// No threshold.
    #[default]
    None,
    /// A hint below the number.
    Min,
    /// A hint above the number.
    Max,
}

impl Bound {
    /// The choices in their order.
    pub const ALL: [Bound; 3] = [Bound::None, Bound::Min, Bound::Max];

    /// The word on its button.
    pub fn label(self) -> &'static str {
        match self {
            Bound::None => "None", // not-shown: part of the test id; words() is drawn
            Bound::Min => "Min",   // not-shown: as above
            Bound::Max => "Max",   // not-shown: as above
        }
    }

    /// The bound in the window's language.
    pub fn words(self) -> String {
        match self {
            Bound::None => t!("b2-cockpit-none"),
            Bound::Min => t!("b2-cockpit-min"),
            Bound::Max => t!("b2-cockpit-max"),
        }
    }
}

/// A threshold row of Customize as the person edits it (v4 behaviour 25).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThresholdDraft {
    /// The bound chosen.
    pub bound: Bound,
    /// The number as typed.
    pub text: String,
    /// The person changed the row; an untouched row keeps the saved threshold (also one with
    /// both bounds, set over MCP).
    pub touched: bool,
}

/// The values whose thresholds are shares or per cent values: at most 100 (v4 behaviour 25).
const PER_CENT: [&str; 5] = [
    "tests.green_share",
    "coverage.line_coverage_percent",
    "delivery.change_failure_rate",
    "agents.budget_share",
    "agents.success_rate",
];
/// The values that are counts: whole numbers.
const COUNTS: [&str; 8] = [
    "dependencies.affected",
    "flow.wip",
    "flow.blocked",
    "agents.errors",
    "agents.waiting_approvals",
    "pull_requests.open",
    "databases.slow",
    "databases.failed",
];

/// The number of a threshold row, or why not (v4 behaviour 25).
pub fn threshold_number(name: &str, text: &str) -> Result<f64, String> {
    let t = text.trim();
    let n: f64 = t
        .parse()
        .ok()
        .filter(|n: &f64| n.is_finite())
        .ok_or_else(|| t!("b2-cockpit-not-number", name = name, text = t))?;
    if n < 0.0 {
        return Err(t!("b2-cockpit-below-zero", name = name, text = t));
    }
    if PER_CENT.contains(&name) && n > 100.0 {
        return Err(t!("b2-cockpit-above-hundred", name = name, text = t));
    }
    if COUNTS.contains(&name) && n.fract() != 0.0 {
        return Err(t!("b2-cockpit-not-whole", name = name, text = t));
    }
    Ok(n)
}

fn shown_number(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

/// The window's state.
#[derive(Debug, Default)]
pub struct CockpitModel {
    tiles: Vec<TileView>,
    selected: Option<usize>,
    computed: bool,
    error: Option<String>,
    settings: CockpitSettings,
    customizing: bool,
    drafts: BTreeMap<String, ThresholdDraft>,
    /// The last answer, for Export (v4 behaviour 27).
    answer: Value,
}

impl CockpitModel {
    /// Sets what a computation answered; keeps the selection by tile id.
    pub fn set_answer(&mut self, answer: &Value) {
        self.answer = answer.clone();
        let was = self.selected_tile().map(|t| t.id.clone());
        self.tiles = tiles(answer);
        self.error = answer
            .get("error")
            .or_else(|| answer.get("refresh_error"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        self.selected = was.and_then(|id| self.tiles.iter().position(|t| t.id == id));
        self.computed = true;
    }

    /// The cockpit as computed last as an export: values, hints, tiles without enough data and
    /// weekly series, without the sources' paths (v4 behaviour 27); `None` before a computation.
    pub fn export(&self) -> Option<ferris_idea_core::tickets::export::Export> {
        if !self.computed || self.answer.get("tiles").is_none() {
            return None;
        }
        Some(ferris_idea_core::tickets::export::Export {
            title: "Project cockpit".into(), // not-shown: the file's words, like its table headings in core
            // not-shown: the file's words, as above
            context: vec![("period".into(), format!("{} days", self.period_days()))],
            tables: ferris_idea_core::tickets::export::cockpit_tables(&self.answer),
        })
    }

    /// Whether a computation answered.
    pub fn computed(&self) -> bool {
        self.computed
    }

    /// The tiles in their order.
    pub fn tiles(&self) -> &[TileView] {
        &self.tiles
    }

    /// The error the last computation reported.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Selects the tile at `index`.
    pub fn select(&mut self, index: usize) {
        self.selected = (index < self.tiles.len()).then_some(index);
    }

    /// The selected tile's index.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// The selected tile.
    pub fn selected_tile(&self) -> Option<&TileView> {
        self.tiles.get(self.selected?)
    }

    /// The saved choice the window started from.
    pub fn settings(&self) -> &CockpitSettings {
        &self.settings
    }

    /// Sets the saved choice.
    pub fn set_settings(&mut self, settings: CockpitSettings) {
        self.settings = settings;
    }

    /// Whether Customize is open.
    pub fn customizing(&self) -> bool {
        self.customizing
    }

    /// Opens or closes Customize; opening starts the threshold rows from the saved choice.
    pub fn set_customizing(&mut self, on: bool) {
        self.customizing = on;
        if on {
            self.drafts = THRESHOLD_VALUES
                .iter()
                .map(|name| {
                    let saved = self.settings.thresholds.get(*name);
                    let draft = match saved {
                        Some(Threshold { min: Some(n), .. }) => ThresholdDraft {
                            bound: Bound::Min,
                            text: shown_number(*n),
                            touched: false,
                        },
                        Some(Threshold { max: Some(n), .. }) => ThresholdDraft {
                            bound: Bound::Max,
                            text: shown_number(*n),
                            touched: false,
                        },
                        _ => ThresholdDraft::default(),
                    };
                    ((*name).to_owned(), draft)
                })
                .collect();
        }
    }

    /// Every threshold row as Customize started it, by value name.
    pub fn drafts(&self) -> &BTreeMap<String, ThresholdDraft> {
        &self.drafts
    }

    /// The threshold rows of the chosen tiles, in the order of the values (v4 behaviour 25).
    pub fn threshold_rows(&self) -> Vec<(&str, &ThresholdDraft)> {
        let chosen = self.chosen();
        THRESHOLD_VALUES
            .iter()
            .filter(|name| {
                let tile = name.split('.').next().unwrap_or_default();
                chosen.iter().any(|t| t == tile)
            })
            .filter_map(|name| Some((*name, self.drafts.get(*name)?)))
            .collect()
    }

    /// Chooses the bound of a threshold row.
    pub fn set_threshold_bound(&mut self, name: &str, bound: Bound) {
        if let Some(d) = self.drafts.get_mut(name) {
            d.bound = bound;
            d.touched = true;
        }
    }

    /// Sets the number of a threshold row as typed.
    pub fn set_threshold_text(&mut self, name: &str, text: &str) {
        if let Some(d) = self.drafts.get_mut(name)
            && d.text != text
        {
            d.text = text.to_owned();
            d.touched = true;
        }
    }

    /// Apply Thresholds: checks every changed row and sets them together; a wrong number is
    /// named and nothing changes (v4 behaviour 25). Thresholds of tiles chosen off are kept.
    pub fn apply_thresholds(&mut self) -> Result<(), String> {
        let mut next = self.settings.thresholds.clone();
        for (name, d) in self.threshold_rows() {
            if !d.touched {
                continue;
            }
            match d.bound {
                Bound::None => {
                    next.remove(name);
                }
                Bound::Min | Bound::Max => {
                    let n = threshold_number(name, &d.text)?;
                    let t = if d.bound == Bound::Min {
                        Threshold {
                            min: Some(n),
                            max: None,
                        }
                    } else {
                        Threshold {
                            min: None,
                            max: Some(n),
                        }
                    };
                    next.insert(name.to_owned(), t);
                }
            }
        }
        self.settings.thresholds = next;
        for d in self.drafts.values_mut() {
            d.touched = false;
        }
        Ok(())
    }

    /// Moves a chosen tile one place up or down; the order is the saved choice (v4 behaviour 25).
    pub fn move_tile(&mut self, id: &str, up: bool) {
        let mut chosen = self.chosen();
        let Some(at) = chosen.iter().position(|t| t == id) else {
            return;
        };
        let to = if up {
            at.checked_sub(1)
        } else {
            (at + 1 < chosen.len()).then_some(at + 1)
        };
        if let Some(to) = to {
            chosen.swap(at, to);
            let all: Vec<String> = TILES.iter().map(|t| t.0.to_owned()).collect();
            self.settings.tiles = if chosen == all { Vec::new() } else { chosen };
        }
    }

    /// The chosen tile ids in their order; all without a choice.
    pub fn chosen(&self) -> Vec<String> {
        if self.settings.tiles.is_empty() {
            TILES.iter().map(|t| t.0.to_owned()).collect()
        } else {
            self.settings.tiles.clone()
        }
    }

    /// The period in days, the saved one or 30.
    pub fn period_days(&self) -> u32 {
        self.settings.period_days.unwrap_or(30)
    }

    /// Shows or hides a tile: hidden ones leave the order, shown ones join at its end. The last
    /// tile stays.
    pub fn toggle_tile(&mut self, id: &str) {
        let mut chosen = self.chosen();
        if let Some(at) = chosen.iter().position(|t| t == id) {
            if chosen.len() > 1 {
                chosen.remove(at);
            }
        } else if TILES.iter().any(|t| t.0 == id) {
            chosen.push(id.to_owned());
        }
        let all: Vec<String> = TILES.iter().map(|t| t.0.to_owned()).collect();
        self.settings.tiles = if chosen == all { Vec::new() } else { chosen };
    }

    /// Sets the period (30 days is the default and not written).
    pub fn set_period(&mut self, days: u32) {
        self.settings.period_days = (days != 30).then_some(days);
    }

    /// Sets or removes the project's budget (`SPEC-0351` v5 behaviour 32).
    pub fn set_budget(&mut self, budget: Option<ferris_idea_core::cockpit_settings::Budget>) {
        self.settings.budget = budget;
    }
}

/// The Budget row's amount as typed: a number; why not otherwise (v5 behaviour 32). The rest is
/// checked by [`ferris_idea_core::cockpit_settings::Budget::new`].
pub fn budget_amount(text: &str) -> Result<f64, String> {
    let t = text.trim();
    t.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| t!("b2-cockpit-budget-no-number", text = t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer() -> Value {
        json!({
            "tiles": [
                {"id": "flow", "title": "Flow", "status": "ok",
                 "values": {"throughput": 4, "wip": [{"key": "A-1"}, {"key": "A-2"}]},
                 "definition": {"throughput": "items that reached done in the period"},
                 "sources": [{"kind": "tickets", "path": ".ferris-idea/work", "time": 100}],
                 "series": [{"week_start": 1, "throughput": 1}, {"week_start": 2, "throughput": null},
                            {"week_start": 3, "throughput": 3}]},
                {"id": "build", "title": "Build health", "status": "not_enough_data",
                 "reason": "no build history", "values": {}, "definition": {}, "sources": []},
            ],
            "hints": [{"tile": "flow", "value": "wip", "text": "Flow: wip 2 is above 1"}],
        })
    }

    #[test]
    fn tiles_with_main_value_series_hint_and_lacking_data() {
        let mut m = CockpitModel::default();
        m.set_answer(&answer());
        let t = m.tiles();
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].main.as_deref(), Some("4 done, WIP 2"));
        assert_eq!(t[0].series, vec![(1, Some(1.0)), (2, None), (3, Some(3.0))]);
        assert_eq!(sparkline(&t[0].series), vec![Some(0.0), None, Some(1.0)]);
        assert_eq!(t[0].hints, ["Flow: wip 2 is above 1"]);
        assert_eq!(t[1].main, None);
        assert_eq!(t[1].reason.as_deref(), Some("no build history"));
        assert_eq!(t[1].label(), "Build health: Not enough data");
        m.select(0);
        let d = detail(m.selected_tile().unwrap());
        let heads: Vec<&str> = d.iter().map(|x| x.0).collect();
        assert_eq!(heads, ["Hints", "Values", "Definition", "Sources"]);
        assert_eq!(d[3].1, ["tickets: .ferris-idea/work (read at 100)"]);
        // The selection follows the tile id across a new answer.
        let mut again = answer();
        again["tiles"].as_array_mut().unwrap().reverse();
        m.set_answer(&again);
        assert_eq!(m.selected_tile().unwrap().id, "flow");
    }

    #[test]
    fn customize_toggles_tiles_and_sets_the_period() {
        let mut m = CockpitModel::default();
        assert_eq!(m.chosen().len(), TILES.len());
        m.toggle_tile("build");
        assert_eq!(m.chosen().len(), TILES.len() - 1);
        assert!(!m.chosen().contains(&"build".to_owned()));
        m.toggle_tile("build");
        assert_eq!(m.chosen().last().map(String::as_str), Some("build"));
        m.set_period(7);
        assert_eq!(m.settings().period_days, Some(7));
        m.set_period(30);
        assert_eq!(m.settings().period_days, None);
        assert_eq!(duration(90_000.0), "1 d");
    }

    /// SPEC-0351 v4 AK-12 (model): the order moves, rows of chosen tiles only, numbers checked,
    /// nothing set on a wrong one, untouched rows keep a threshold with both bounds.
    #[test]
    fn customize_orders_tiles_and_checks_thresholds() {
        let mut m = CockpitModel::default();
        m.set_settings(CockpitSettings {
            tiles: vec!["flow".into(), "agents".into(), "tests".into()],
            ..Default::default()
        });
        m.move_tile("agents", true);
        assert_eq!(m.chosen(), ["agents", "flow", "tests"]);
        m.move_tile("agents", true);
        m.move_tile("tests", false);
        assert_eq!(m.chosen(), ["agents", "flow", "tests"]);
        m.move_tile("flow", false);
        assert_eq!(m.chosen(), ["agents", "tests", "flow"]);

        let mut saved = m.settings().clone();
        saved.thresholds.insert(
            "flow.cycle_time_median".into(),
            Threshold {
                min: Some(60.0),
                max: Some(600.0),
            },
        );
        saved.thresholds.insert(
            "coverage.line_coverage_percent".into(),
            Threshold {
                min: Some(80.0),
                max: None,
            },
        );
        m.set_settings(saved);
        m.set_customizing(true);
        let rows: Vec<&str> = m.threshold_rows().iter().map(|r| r.0).collect();
        assert!(rows.contains(&"agents.waiting_approvals"), "{rows:?}");
        assert!(rows.contains(&"flow.wip") && rows.contains(&"tests.green_share"));
        assert!(
            !rows.contains(&"coverage.line_coverage_percent"),
            "{rows:?}"
        );

        for (name, text, why) in [
            ("flow.wip", "-1", "below 0"),
            ("flow.wip", "2.5", "no whole number"),
            ("tests.green_share", "120", "above 100"),
            ("flow.blocked", "many", "no number"),
        ] {
            m.set_customizing(true);
            m.set_threshold_bound(name, Bound::Max);
            m.set_threshold_text(name, text);
            let e = m.apply_thresholds().unwrap_err();
            assert!(e.contains(name) && e.contains(why), "{e}");
            assert!(!m.settings().thresholds.contains_key(name));
        }
        m.set_customizing(true);
        m.set_threshold_bound("flow.wip", Bound::Max);
        m.set_threshold_text("flow.wip", " 5 ");
        m.set_threshold_bound("tests.green_share", Bound::Min);
        m.set_threshold_text("tests.green_share", "0.9");
        m.apply_thresholds().unwrap();
        let th = &m.settings().thresholds;
        assert_eq!(th["flow.wip"].max, Some(5.0));
        assert_eq!(th["tests.green_share"].min, Some(0.9));
        // Untouched and hidden ones stay as saved.
        assert_eq!(th["flow.cycle_time_median"].max, Some(600.0));
        assert_eq!(th["coverage.line_coverage_percent"].min, Some(80.0));
        m.set_customizing(true);
        m.set_threshold_bound("flow.wip", Bound::None);
        m.apply_thresholds().unwrap();
        assert!(!m.settings().thresholds.contains_key("flow.wip"));
        assert_eq!(
            main_value("agents", &json!({"sessions": 2, "waiting_approvals": 1})).as_deref(),
            Some("2 sessions, 1 approvals waiting")
        );
    }

    /// SPEC-0351 v8 AK-23: the agents' success rate on the tile and its threshold row.
    #[test]
    fn agents_main_value_shows_the_success_rate() {
        assert_eq!(
            main_value("agents", &json!({"sessions": 3, "success_rate": 75.0})).as_deref(),
            Some("3 sessions, 75 % success")
        );
        assert_eq!(
            main_value(
                "agents",
                &json!({"sessions": 3, "success_rate": null, "waiting_approvals": 0})
            )
            .as_deref(),
            Some("3 sessions")
        );
        assert_eq!(
            main_value(
                "agents",
                &json!({"sessions": 3, "success_rate": 66.67, "waiting_approvals": 2})
            )
            .as_deref(),
            Some("3 sessions, 66.7 % success, 2 approvals waiting")
        );
        assert_eq!(threshold_number("agents.success_rate", "80"), Ok(80.0));
        assert!(threshold_number("agents.success_rate", "120").is_err());
    }
}
