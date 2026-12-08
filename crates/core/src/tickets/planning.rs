//! Planning fields of a work item and the iterations of a store (`SPEC-0352` v4 behaviours
//! 56–60): estimate, iteration, start, due, duration and urgent, written in `item.toml` with
//! format 2 only while one is set, and `iterations/<name>.toml` files with the ADR-0021 envelope.
//! The Scrum, Gantt and Eisenhower boards read them.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{check_label, take_envelope, toml_string, write_atomic};

/// The kind of an iteration file (behaviour 58).
pub const ITERATION_KIND: &str = "work-iteration";
/// The format of `item.toml` while a planning field is set (behaviour 56).
pub const PLANNING_FORMAT: i64 = 2;
/// The highest estimate (behaviour 56).
pub const ESTIMATE_MAX: u32 = 999;
/// The longest duration in days (behaviour 56).
pub const DURATION_MAX: u32 = 365;
/// The most days from an iteration's start to its end (behaviour 58).
pub const ITERATION_DAYS_MAX: i64 = 92;
/// The longest goal of an iteration (behaviour 58).
pub const GOAL_MAX: usize = 200;
/// The folder of the iterations inside a store (behaviour 58).
pub const ITERATIONS_DIR: &str = "iterations";
/// The names of the planning fields, as in events and refusals (behaviour 56).
pub const FIELDS: [&str; 7] = [
    "estimate",
    "iteration",
    "start",
    "due",
    "duration",
    "urgent",
    "rank",
];

/// A calendar date as days since 1970-01-01 (behaviour 56); written `YYYY-MM-DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(pub i64);

impl Day {
    /// The UTC day of `secs` since the Unix epoch (behaviour 60).
    pub fn of_secs(secs: u64) -> Self {
        Day((secs / 86_400) as i64)
    }

    /// Today in UTC (behaviour 60).
    pub fn today() -> Self {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Day::of_secs(secs)
    }

    /// The first second after this day.
    pub fn end_secs(self) -> u64 {
        u64::try_from((self.0 + 1) * 86_400).unwrap_or(0)
    }

    /// Reads `YYYY-MM-DD`; refuses a date the calendar does not have.
    pub fn parse(s: &str) -> Option<Self> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let num = |r: std::ops::Range<usize>| {
            let part = s.get(r)?;
            if !part.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            part.parse::<i64>().ok()
        };
        let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
        if !(1..=12).contains(&m) || d < 1 {
            return None;
        }
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let days_in = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if d > days_in[(m - 1) as usize] {
            return None;
        }
        let yy = if m <= 2 { y - 1 } else { y };
        let era = yy.div_euclid(400);
        let yoe = yy - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 };
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(Day(era * 146_097 + doe - 719_468))
    }

    /// `n` days later (earlier for a negative `n`).
    pub fn plus(self, n: i64) -> Self {
        Day(self.0 + n)
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let secs = u64::try_from(self.0.max(0) * 86_400).unwrap_or(0);
        f.write_str(&super::rfc3339(secs)[..10])
    }
}

impl Serialize for Day {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Day::parse(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("`{s}` is no date YYYY-MM-DD")))
    }
}

/// The planning fields of a work item, each optional (behaviour 56).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Planning {
    /// 1 to [`ESTIMATE_MAX`] in the workspace's unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate: Option<u32>,
    /// The name of an iteration of the store.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iteration: Option<String>,
    /// The first day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<Day>,
    /// The last day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<Day>,
    /// Calendar days, 1 to [`DURATION_MAX`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,
    /// Urgent for the Eisenhower matrix.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub urgent: bool,
    /// The hand-made order (v7 behaviour 94), see [`super::rank`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<String>,
}

impl Planning {
    /// Whether no field is set, so the item is written in format 1.
    pub fn is_empty(&self) -> bool {
        *self == Planning::default()
    }

    /// Checks the bounds; the iteration's existence is checked by the store (behaviour 56).
    pub fn check(&self) -> Result<(), String> {
        if let Some(e) = self.estimate
            && !(1..=ESTIMATE_MAX).contains(&e)
        {
            return Err(format!("`estimate` is 1 to {ESTIMATE_MAX}, not {e}"));
        }
        if let Some(d) = self.duration
            && !(1..=DURATION_MAX).contains(&d)
        {
            return Err(format!("`duration` is 1 to {DURATION_MAX} days, not {d}"));
        }
        if let Some(i) = &self.iteration {
            check_label(i).map_err(|e| format!("`iteration`: {e}"))?;
        }
        if let (Some(s), Some(d)) = (self.start, self.due)
            && d < s
        {
            return Err(format!("`due` {d} lies before `start` {s}"));
        }
        if let Some(r) = &self.rank {
            super::rank::check(r)?;
        }
        Ok(())
    }

    /// The lines of `item.toml`, in their order (behaviour 56).
    pub(super) fn toml_lines(&self, out: &mut String) {
        let mut field = |k: &str, v: String| out.push_str(&format!("{k} = {v}\n\n"));
        if let Some(e) = self.estimate {
            field("estimate", e.to_string());
        }
        if let Some(i) = &self.iteration {
            field("iteration", toml_string(i));
        }
        if let Some(s) = self.start {
            field("start", toml_string(&s.to_string()));
        }
        if let Some(d) = self.due {
            field("due", toml_string(&d.to_string()));
        }
        if let Some(d) = self.duration {
            field("duration", d.to_string());
        }
        if self.urgent {
            field("urgent", "true".into());
        }
        if let Some(r) = &self.rank {
            field("rank", toml_string(r));
        }
    }

    /// The JSON value of planning field `field`, for events and answers.
    pub fn value(&self, field: &str) -> Value {
        match field {
            "estimate" => json!(self.estimate),
            "iteration" => json!(self.iteration),
            "start" => json!(self.start.map(|d| d.to_string())),
            "due" => json!(self.due.map(|d| d.to_string())),
            "duration" => json!(self.duration),
            "urgent" => json!(self.urgent),
            "rank" => json!(self.rank),
            _ => Value::Null,
        }
    }
}

/// A change of the planning fields; `None` leaves a field alone, `Some(None)` clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanningChange {
    /// New estimate.
    pub estimate: Option<Option<u32>>,
    /// New iteration.
    pub iteration: Option<Option<String>>,
    /// New start.
    pub start: Option<Option<Day>>,
    /// New due date.
    pub due: Option<Option<Day>>,
    /// New duration.
    pub duration: Option<Option<u32>>,
    /// New urgency.
    pub urgent: Option<bool>,
    /// New rank (v7 behaviour 94).
    pub rank: Option<Option<String>>,
}

impl PlanningChange {
    /// `p` with this change.
    pub fn apply_to(&self, p: &mut Planning) {
        if let Some(v) = self.estimate {
            p.estimate = v;
        }
        if let Some(v) = &self.iteration {
            p.iteration.clone_from(v);
        }
        if let Some(v) = self.start {
            p.start = v;
        }
        if let Some(v) = self.due {
            p.due = v;
        }
        if let Some(v) = self.duration {
            p.duration = v;
        }
        if let Some(v) = self.urgent {
            p.urgent = v;
        }
        if let Some(v) = &self.rank {
            p.rank.clone_from(v);
        }
    }
}

/// An iteration (sprint) of a store (behaviour 58).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Iteration {
    /// Its name, as a label.
    pub name: String,
    /// The first day.
    pub start: Day,
    /// The last day.
    pub end: Day,
    /// One line, or empty.
    pub goal: String,
}

impl Iteration {
    /// Checks the bounds of behaviour 58.
    pub fn check(&self) -> Result<(), String> {
        check_label(&self.name).map_err(|e| format!("`name`: {e}"))?;
        if self.end < self.start {
            return Err(format!(
                "`end` {} lies before `start` {}",
                self.end, self.start
            ));
        }
        if self.end.0 - self.start.0 > ITERATION_DAYS_MAX {
            return Err(format!(
                "an iteration lasts at most {ITERATION_DAYS_MAX} days from start to end, not {}",
                self.end.0 - self.start.0
            ));
        }
        let n = self.goal.chars().count();
        if n > GOAL_MAX || self.goal.chars().any(char::is_control) {
            return Err(format!(
                "`goal` is one line of at most {GOAL_MAX} characters"
            ));
        }
        Ok(())
    }

    /// Whether `day` lies within it.
    pub fn contains(&self, day: Day) -> bool {
        self.start <= day && day <= self.end
    }

    /// The text of its file (behaviour 58).
    pub fn toml(&self) -> String {
        let mut out = format!(
            "[ferris-idea]\nkind = \"{ITERATION_KIND}\"\nformat = 1\n\n[iteration]\nname = {}\n\nstart = {}\n\nend = {}\n",
            toml_string(&self.name),
            toml_string(&self.start.to_string()),
            toml_string(&self.end.to_string()),
        );
        if !self.goal.is_empty() {
            out.push_str(&format!("\ngoal = {}\n", toml_string(&self.goal)));
        }
        out
    }

    /// Reads an iteration file.
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Raw {
            name: String,
            start: Day,
            end: Day,
            #[serde(default)]
            goal: String,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            iteration: Raw,
        }
        let mut table: toml::Table = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        take_envelope(&mut table, ITERATION_KIND, 1)?;
        let f: File = toml::Value::Table(table)
            .try_into()
            .map_err(|e: toml::de::Error| e.message().to_owned())?;
        let it = Iteration {
            name: f.iteration.name,
            start: f.iteration.start,
            end: f.iteration.end,
            goal: f.iteration.goal,
        };
        it.check()?;
        Ok(it)
    }
}

/// The file of iteration `name` in the store at `root`.
pub fn iteration_file(root: &Path, name: &str) -> PathBuf {
    root.join(ITERATIONS_DIR).join(format!("{name}.toml"))
}

/// The iterations of the store at `root` by start, then name, with the problems met.
pub fn load_iterations(root: &Path) -> (Vec<Iteration>, Vec<String>) {
    let mut out = Vec::new();
    let mut problems = Vec::new();
    let Ok(entries) = std::fs::read_dir(root.join(ITERATIONS_DIR)) else {
        return (out, problems);
    };
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "toml") {
            continue;
        }
        let file = e.file_name().to_string_lossy().into_owned();
        let read = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| Iteration::parse(&t));
        match read {
            Ok(it) if format!("{}.toml", it.name) == file => out.push(it),
            Ok(it) => problems.push(format!(
                "{ITERATIONS_DIR}/{file}: names the iteration `{}`, not its file's name; skipped",
                it.name
            )),
            Err(why) => problems.push(format!("{ITERATIONS_DIR}/{file}: {why}")),
        }
    }
    out.sort_by(|a, b| (a.start, &a.name).cmp(&(b.start, &b.name)));
    (out, problems)
}

/// Writes `it` to the store at `root`, creating or replacing its file (behaviour 58).
pub fn save_iteration(root: &Path, it: &Iteration) -> Result<(), String> {
    it.check()?;
    let file = iteration_file(root, &it.name);
    write_atomic(&file, it.toml()).map_err(|e| format!("{}: {e}", file.display()))
}
