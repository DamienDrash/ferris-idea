//! The person's choice for the project cockpit (`SPEC-0351` v2 behaviours 17 and 18): which tiles
//! in which order, the period, the deployment tags, thresholds per value and the GitHub
//! repository of the pull request tile, kept per project in `cockpit.toml` beside the grant file.
//! A file of that name inside the workspace is ignored (ADR-0031). Thresholds give hints.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::lifecycle::write_atomic;
use crate::permissions::inside_workspace;

/// The file beside the grant file (behaviour 17).
pub const COCKPIT_FILE: &str = "cockpit.toml";

/// The values a threshold may be set on (behaviour 18).
pub const THRESHOLD_VALUES: [&str; 17] = [
    "tests.green_share",
    "coverage.line_coverage_percent",
    "dependencies.affected",
    "delivery.change_failure_rate",
    "flow.wip",
    "flow.blocked",
    "flow.cycle_time_median",
    "flow.throughput_per_week",
    "agents.errors",
    "agents.waiting_approvals",
    "agents.budget_share",
    "agents.success_rate",
    "pull_requests.open",
    "pull_requests.age_median",
    "databases.slow",
    "databases.failed",
    "databases.run_time_median",
];

/// The values of a portfolio row, as `tile.value` (v6 behaviour 38).
pub const PORTFOLIO_VALUES: [&str; 12] = [
    "tests.green_share",
    "coverage.line_coverage_percent",
    "dependencies.affected",
    "delivery.deployment_frequency_per_week",
    "flow.throughput",
    "flow.wip",
    "flow.blocked",
    "agents.sessions",
    "agents.budget_share",
    "databases.slow",
    "pull_requests.open",
    // Open items waiting for another project (`SPEC-0373` behaviour 17).
    "tasks.blocked_by_other_projects",
];

/// Bounds of `slow_ms` (v5 behaviour 34).
pub const SLOW_MS_RANGE: (u32, u32) = (1, 600_000);

/// A bound of one value (behaviour 18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Threshold {
    /// A hint when the value is below it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// A hint when the value is above it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// The largest budget amount (v5 behaviour 30).
pub const BUDGET_MAX: f64 = 1_000_000.0;

/// The period of a budget (v5 behaviour 30).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BudgetPeriod {
    /// Monday to Sunday, UTC.
    Week,
    /// The calendar month, UTC.
    Month,
}

impl BudgetPeriod {
    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    /// Reads `week` or `month`.
    pub fn from_name(s: &str) -> Result<Self, String> {
        match s {
            "week" => Ok(Self::Week),
            "month" => Ok(Self::Month),
            _ => Err(format!("the budget's `period` is week or month, not `{s}`")),
        }
    }

    /// The start of the period that holds `secs`, seconds since the Unix epoch, UTC.
    pub fn start(self, secs: u64) -> u64 {
        let day = crate::tickets::planning::Day::of_secs(secs);
        let first = match self {
            // 1970-01-01 was a Thursday: Monday is 3 days before it.
            Self::Week => day.plus(-(day.0 + 3).rem_euclid(7)),
            Self::Month => {
                let text = day.to_string();
                crate::tickets::planning::Day::parse(&format!("{}-01", &text[..7])).unwrap_or(day)
            }
        };
        u64::try_from(first.0 * 86_400).unwrap_or(0)
    }
}

/// A budget of one project (v5 behaviour 30): it informs and never limits an agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    /// The amount, above 0, at most [`BUDGET_MAX`], with at most 2 decimal places.
    pub amount: f64,
    /// Three capital letters (ISO 4217 form).
    pub currency: String,
    /// Week or month.
    pub period: BudgetPeriod,
}

impl Budget {
    /// A budget from its parts, checked as behaviour 30 says.
    pub fn new(amount: f64, currency: &str, period: &str) -> Result<Self, String> {
        let budget = Budget {
            amount,
            currency: currency.to_owned(),
            period: BudgetPeriod::from_name(period)?,
        };
        budget.check()?;
        Ok(budget)
    }

    /// The amount in micro-units of the currency.
    pub fn micros(&self) -> u64 {
        (self.amount * 1_000_000.0).round() as u64
    }

    /// Checks behaviour 30.
    pub fn check(&self) -> Result<(), String> {
        let a = self.amount;
        let cents = a * 100.0;
        if !a.is_finite() || a <= 0.0 || a > BUDGET_MAX || (cents - cents.round()).abs() > 1e-6 {
            return Err(format!(
                "the budget's `amount` is above 0, at most {BUDGET_MAX}, with at most 2 decimal places, not {a}"
            ));
        }
        let c = &self.currency;
        if c.len() != 3 || !c.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(format!(
                "the budget's `currency` is three capital letters such as EUR, not `{c}`"
            ));
        }
        Ok(())
    }
}

/// The GitHub repository of the pull request tile (behaviour 15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GitHub {
    /// `owner/name`.
    pub repository: String,
    /// The name of the keychain entry that holds the token; never the token.
    pub keychain_entry: String,
}

impl GitHub {
    /// Checks the forms of behaviour 15.
    pub fn check(&self) -> Result<(), String> {
        let ok = |s: &str| {
            !s.is_empty()
                && s.len() <= 100
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        match self.repository.split_once('/') {
            Some((o, n)) if ok(o) && ok(n) && !n.contains('/') => {}
            _ => {
                return Err(format!(
                    "`repository` is `owner/name`, not `{}`",
                    self.repository
                ));
            }
        }
        let n = self.keychain_entry.chars().count();
        if n == 0 || n > 200 || self.keychain_entry.chars().any(char::is_control) {
            return Err(
                "`keychain_entry` is the name of a keychain entry, 1 to 200 characters".into(),
            );
        }
        Ok(())
    }
}

/// The person's cockpit of one project (behaviour 17).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CockpitSettings {
    /// Tiles in their order; empty: all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tiles: Vec<String>,
    /// The period in days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_days: Option<u32>,
    /// The tag pattern of deployments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deploy_tags: Option<String>,
    /// Thresholds by value name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub thresholds: BTreeMap<String, Threshold>,
    /// The connected GitHub repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<GitHub>,
    /// The run time from which a statement counts as slow, in milliseconds (v5 behaviour 34).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slow_ms: Option<u32>,
    /// The project's budget (v5 behaviour 30).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<Budget>,
}

impl CockpitSettings {
    /// Checks the names and bounds of behaviour 18; tile names are checked by the caller.
    pub fn check(&self) -> Result<(), String> {
        for (name, t) in &self.thresholds {
            if !THRESHOLD_VALUES.contains(&name.as_str()) {
                return Err(format!(
                    "no threshold on `{name}`; one of {}",
                    THRESHOLD_VALUES.join(", ")
                ));
            }
            if t.min.is_none() && t.max.is_none() {
                return Err(format!(
                    "the threshold on `{name}` has neither `min` nor `max`"
                ));
            }
            if t.min.into_iter().chain(t.max).any(|v| !v.is_finite()) {
                return Err(format!("the threshold on `{name}` is no number"));
            }
        }
        if let Some(g) = &self.github {
            g.check()?;
        }
        if let Some(ms) = self.slow_ms
            && !(SLOW_MS_RANGE.0..=SLOW_MS_RANGE.1).contains(&ms)
        {
            return Err(format!(
                "slow_ms is {} to {} milliseconds, not {ms}",
                SLOW_MS_RANGE.0, SLOW_MS_RANGE.1
            ));
        }
        if let Some(b) = &self.budget {
            b.check()?;
        }
        Ok(())
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    /// The person's portfolio (v6 behaviour 37).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    portfolio: Vec<PathBuf>,
    #[serde(default)]
    workspace: Vec<Entry>,
}

/// The most projects of the portfolio (v6 behaviour 37).
pub const PORTFOLIO_MAX: usize = 50;

/// The person's portfolio in `file` (v6 behaviour 37); empty without one or with a damaged file.
pub fn load_portfolio(file: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| toml::from_str::<File>(&text).ok())
        .map(|f| f.portfolio)
        .unwrap_or_default()
}

/// The person's portfolio in `file`, failing closed: no file is an empty list, but a file that
/// cannot be read or parsed is an error (`SPEC-0373` behaviour 2).
pub fn read_portfolio(file: &Path) -> Result<Vec<PathBuf>, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    toml::from_str::<File>(&text)
        .map(|f| f.portfolio)
        .map_err(|e| format!("{}: {}", file.display(), e.message()))
}

/// Writes the portfolio `projects` to `file`, keeping every project's cockpit entry; at most
/// [`PORTFOLIO_MAX`] projects, each named once (v6 behaviour 37).
pub fn save_portfolio(file: &Path, projects: &[PathBuf]) -> Result<(), String> {
    let mut list: Vec<PathBuf> = Vec::new();
    for p in projects {
        if !list.contains(p) {
            list.push(p.clone());
        }
    }
    if list.len() > PORTFOLIO_MAX {
        return Err(format!(
            "a portfolio has at most {PORTFOLIO_MAX} projects, not {}",
            list.len()
        ));
    }
    if let Some(p) = list.iter().find(|p| !p.is_absolute()) {
        return Err(format!("{} is no absolute folder path", p.display()));
    }
    let _in_process = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let _across_processes = lock_beside(file)?;
    let mut parsed: File = match std::fs::read_to_string(file) {
        Ok(text) => toml::from_str(&text).map_err(|e| {
            format!(
                "{}: {}; nothing was changed, fix the file first",
                file.display(),
                e.message()
            )
        })?,
        Err(_) => File::default(),
    };
    parsed.portfolio = list;
    let text = toml::to_string(&parsed).map_err(|e| e.to_string())?;
    write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: PathBuf,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tiles: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    period_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deploy_tags: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    github: Option<GitHub>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    thresholds: BTreeMap<String, Threshold>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slow_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    budget: Option<Budget>,
}

impl Entry {
    fn settings(self) -> CockpitSettings {
        CockpitSettings {
            tiles: self.tiles,
            period_days: self.period_days,
            deploy_tags: self.deploy_tags,
            thresholds: self.thresholds,
            github: self.github,
            slow_ms: self.slow_ms,
            budget: self.budget,
        }
    }
}

fn canonical(root: &Path) -> PathBuf {
    std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

/// `cockpit.toml` beside `grant_file` (behaviour 17).
pub fn cockpit_file(grant_file: &Path) -> PathBuf {
    grant_file
        .parent()
        .map_or_else(|| PathBuf::from(COCKPIT_FILE), |d| d.join(COCKPIT_FILE))
}

/// The settings of `root` in `file`, with the problem met reading it; a file inside the
/// workspace is ignored (behaviour 17).
pub fn load(file: &Path, root: &Path) -> (CockpitSettings, Option<String>) {
    if inside_workspace(file, root) {
        let why = format!(
            "{} lies inside the workspace and is ignored",
            file.display()
        );
        return (CockpitSettings::default(), Some(why));
    }
    let Ok(text) = std::fs::read_to_string(file) else {
        return (CockpitSettings::default(), None);
    };
    let parsed: File = match toml::from_str(&text) {
        Ok(p) => p,
        Err(e) => {
            return (
                CockpitSettings::default(),
                Some(format!("{}: {}", file.display(), e.message())),
            );
        }
    };
    let root = canonical(root);
    let Some(e) = parsed
        .workspace
        .into_iter()
        .find(|w| canonical(&w.path) == root)
    else {
        return (CockpitSettings::default(), None);
    };
    let settings = e.settings();
    match settings.check() {
        Ok(()) => (settings, None),
        Err(why) => (
            CockpitSettings::default(),
            Some(format!("{}: {why}", file.display())),
        ),
    }
}

/// Writes `settings` of `root` to `file`, keeping other projects' entries (behaviour 17).
pub fn save(file: &Path, root: &Path, settings: &CockpitSettings) -> Result<(), String> {
    settings.check()?;
    if inside_workspace(file, root) {
        return Err(format!(
            "{} lies inside the workspace; cockpit settings are never written there",
            file.display()
        ));
    }
    // One file holds every project's entry, so a save reads, changes and writes it as one step:
    // two saves at once would share the temporary file of the write or write the file back
    // without the other's entry. The mutex orders the windows and servers of this process, the
    // file lock other processes.
    let _in_process = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let _across_processes = lock_beside(file)?;
    let mut parsed: File = match std::fs::read_to_string(file) {
        Ok(text) => toml::from_str(&text).map_err(|e| {
            format!(
                "{}: {}; nothing was changed, fix the file first",
                file.display(),
                e.message()
            )
        })?,
        Err(_) => File::default(),
    };
    let root = canonical(root);
    parsed.workspace.retain(|w| canonical(&w.path) != root);
    if *settings != CockpitSettings::default() {
        let s = settings.clone();
        parsed.workspace.push(Entry {
            path: root,
            tiles: s.tiles,
            period_days: s.period_days,
            deploy_tags: s.deploy_tags,
            github: s.github,
            thresholds: s.thresholds,
            slow_ms: s.slow_ms,
            budget: s.budget,
        });
    }
    parsed.workspace.sort_by(|a, b| a.path.cmp(&b.path));
    let text = toml::to_string(&parsed).map_err(|e| e.to_string())?;
    write_atomic(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// Saves of this process, one at a time (see [`save`]).
static SAVING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The exclusive lock of `<file>.lock` beside `file`, held until the returned file is dropped.
fn lock_beside(file: &Path) -> Result<std::fs::File, String> {
    if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(".lock");
    let path = file.with_file_name(name);
    let mut options = std::fs::OpenOptions::new();
    options.create(true).truncate(false).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    lock.lock()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(lock)
}

/// A crossed threshold (behaviour 18).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hint {
    /// The tile.
    pub tile: String,
    /// The value's name inside the tile.
    pub value: String,
    /// The value.
    pub actual: f64,
    /// `min` or `max`.
    pub bound: &'static str,
    /// The threshold.
    pub threshold: f64,
    /// The sentence shown on the tile.
    pub text: String,
}

/// The number of `v`: a number, or a list's length; `null` and others give none.
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::Array(a) => Some(a.len() as f64),
        _ => None,
    }
}

fn shown(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

/// The hints of `tiles` (each with `id`, `title` and `values`) under `thresholds`, in the order
/// of the tiles, then of the value names (behaviour 18).
pub fn hints(tiles: &[Value], thresholds: &BTreeMap<String, Threshold>) -> Vec<Hint> {
    let mut out = Vec::new();
    for tile in tiles {
        let id = tile.get("id").and_then(Value::as_str).unwrap_or_default();
        let title = tile.get("title").and_then(Value::as_str).unwrap_or(id);
        for (name, t) in thresholds {
            let Some(value) = name.strip_prefix(id).and_then(|r| r.strip_prefix('.')) else {
                continue;
            };
            let Some(actual) = tile
                .get("values")
                .and_then(|v| v.get(value))
                .and_then(number)
            else {
                continue;
            };
            let label = value.replace('_', " ");
            let mut hint = |bound: &'static str, threshold: f64, word: &str| {
                out.push(Hint {
                    tile: id.to_owned(),
                    value: value.to_owned(),
                    actual,
                    bound,
                    threshold,
                    text: format!(
                        "{title}: {label} {} is {word} {}",
                        shown(actual),
                        shown(threshold)
                    ),
                });
            };
            if let Some(min) = t.min.filter(|m| actual < *m) {
                hint("min", min, "below");
            }
            if let Some(max) = t.max.filter(|m| actual > *m) {
                hint("max", max, "above");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saves of several projects at the same time keep every project's entry: the file holds all
    /// of them, so a save that read it before another one wrote it must not drop that entry
    /// (SPEC-0351 v2 behaviour 17; the public CI lost the thresholds of one test this way).
    /// v6 behaviour 37: the portfolio is kept beside every project's entry, each folder once,
    /// at most 50.
    #[test]
    fn the_portfolio_is_kept_beside_the_projects() {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-portfolio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(COCKPIT_FILE);
        let a = dir.join("a");
        let settings = CockpitSettings {
            period_days: Some(7),
            ..CockpitSettings::default()
        };
        save(&file, &a, &settings).unwrap();
        save_portfolio(&file, &[a.clone(), dir.join("b"), a.clone()]).unwrap();
        assert_eq!(load_portfolio(&file), [a.clone(), dir.join("b")]);
        assert_eq!(load(&file, &a).0.period_days, Some(7));
        save(&file, &a, &CockpitSettings::default()).unwrap();
        assert_eq!(
            load_portfolio(&file).len(),
            2,
            "a project's save keeps the portfolio"
        );
        let many: Vec<PathBuf> = (0..51).map(|i| dir.join(i.to_string())).collect();
        assert!(
            save_portfolio(&file, &many)
                .unwrap_err()
                .contains("at most 50")
        );
        assert!(save_portfolio(&file, &[PathBuf::from("rel")]).is_err());
        assert_eq!(load_portfolio(&file).len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saves_at_the_same_time_keep_every_project() {
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-cockpit-race-{}-{}",
            std::process::id(),
            now_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings").join(COCKPIT_FILE);
        let projects: Vec<PathBuf> = (0..8).map(|n| dir.join(format!("p{n}"))).collect();
        for p in &projects {
            std::fs::create_dir_all(p).unwrap();
        }
        std::thread::scope(|s| {
            for (n, root) in projects.iter().enumerate() {
                let file = &file;
                s.spawn(move || {
                    for round in 1..=20 {
                        let settings = CockpitSettings {
                            period_days: Some(u32::try_from(n * 20 + round).unwrap()),
                            ..CockpitSettings::default()
                        };
                        save(file, root, &settings).unwrap();
                    }
                });
            }
        });
        for (n, root) in projects.iter().enumerate() {
            let (settings, problem) = load(&file, root);
            assert_eq!(problem, None);
            assert_eq!(
                settings.period_days,
                Some(u32::try_from(n * 20 + 20).unwrap()),
                "project {n}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn now_nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    }
}
