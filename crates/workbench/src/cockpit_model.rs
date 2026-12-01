//! What the Cockpit tool window shows (`SPEC-0351` v2 behaviours 21 and 22): the tiles of a
//! computed cockpit with their main value, weekly series, hint or "Not enough data", the selected
//! tile's values, definition and sources as plain text, and the choice of tiles and period.
//!
//! The tiles are computed by the MCP crate, which the workbench does not depend on: the
//! application registers the function that computes them with [`set_cockpit_source`]; checks set
//! a fake one. The view is [`crate::cockpit_view`]; the workbench part is `workbench_cockpit.rs`.

use std::path::PathBuf;
use std::sync::RwLock;

use ferris_idea_core::cockpit_settings::CockpitSettings;
use serde_json::Value;

/// The tiles in the order of SPEC-0351 behaviour 3 and v2, with their titles (the choice in
/// Customize; the MCP crate's `cockpit::TILES`).
pub const TILES: [(&str, &str); 10] = [
    ("tests", "Test health"),
    ("build", "Build health"),
    ("coverage", "Coverage"),
    ("inspections", "Inspections"),
    ("dependencies", "Dependency vulnerabilities"),
    ("git", "Git"),
    ("delivery", "Delivery (DORA)"),
    ("flow", "Flow"),
    ("agents", "Agents"),
    ("pull_requests", "Open pull requests"),
];

/// The periods Customize offers, in days.
pub const PERIODS: [u32; 4] = [7, 14, 30, 90];

/// What the window shows while the first computation runs.
pub const COMPUTING: &str = "Computing the cockpit…";

/// What the workbench asks the source for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CockpitRequest {
    /// The project's root.
    pub root: PathBuf,
    /// The settings folder: the grant file, `cockpit.toml` and the histories beside it.
    pub settings: PathBuf,
    /// The person pressed Refresh: connected pull requests are fetched first (behaviour 15).
    pub refresh: bool,
    /// Questions open in the window now; `None` when the window has no count of them.
    pub waiting_approvals: Option<usize>,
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
            self.title,
            self.main.as_deref().unwrap_or("Not enough data")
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
        s if s >= 60 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}

/// The main value of a tile with status `ok` (behaviour 21).
pub fn main_value(id: &str, values: &Value) -> Option<String> {
    let v = |k: &str| number(values.get(k));
    Some(match id {
        "tests" => format!("{:.0} % green", v("green_share")? * 100.0),
        "coverage" => format!("{:.1} % of lines", v("line_coverage_percent")?),
        "inspections" => {
            let by = values.get("by_level")?.as_object()?;
            let n: f64 = by.values().filter_map(Value::as_f64).sum();
            format!("{} problems", shown(n))
        }
        "dependencies" => format!("{} affected", shown(v("affected")?)),
        "git" => format!("{} commits", shown(v("commits_in_period")?)),
        "delivery" => format!("{} / week", shown(v("deployment_frequency_per_week")?)),
        "flow" => format!(
            "{} done, WIP {}",
            shown(v("throughput")?),
            shown(v("wip").unwrap_or(0.0))
        ),
        "agents" => format!("{} sessions", shown(v("sessions")?)),
        "pull_requests" => format!("{} open", shown(v("open")?)),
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
                    .unwrap_or("no value")
                    .to_owned()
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
        out.push(("Not enough data", vec![why.clone()]));
    }
    if !tile.hints.is_empty() {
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
                        Some(t) => format!("{kind}: {path} (read at {t})"),
                        None => format!("{kind}: {path}"),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if !sources.is_empty() {
        out.push(("Sources", sources));
    }
    out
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
}

impl CockpitModel {
    /// Sets what a computation answered; keeps the selection by tile id.
    pub fn set_answer(&mut self, answer: &Value) {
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

    /// Opens or closes Customize.
    pub fn set_customizing(&mut self, on: bool) {
        self.customizing = on;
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
        assert_eq!(m.chosen().len(), 10);
        m.toggle_tile("build");
        assert_eq!(m.chosen().len(), 9);
        assert!(!m.chosen().contains(&"build".to_owned()));
        m.toggle_tile("build");
        assert_eq!(m.chosen().last().map(String::as_str), Some("build"));
        m.set_period(7);
        assert_eq!(m.settings().period_days, Some(7));
        m.set_period(30);
        assert_eq!(m.settings().period_days, None);
        assert_eq!(duration(90_000.0), "1 d");
    }
}
