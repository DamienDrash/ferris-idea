//! Baselines of the Gantt schedule (`SPEC-0352` v7 behaviours 113–115): a saved copy of each
//! scheduled item's earliest start and finish in `<store>/baselines/<name>.toml`, never changed
//! once saved (D13), and the variance of today's schedule against it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::plan_boards::Schedule;
use super::planning::Day;
use super::{check_label, take_envelope, toml_string, write_atomic};

/// The kind of a baseline file (behaviour 113).
pub const BASELINE_KIND: &str = "work-baseline";
/// The folder of the baselines inside a store.
pub const BASELINES_DIR: &str = "baselines";
/// The most items of a baseline.
pub const ITEMS_MAX: usize = 5_000;
/// The largest baseline file read.
pub const BYTES_MAX: u64 = 1024 * 1024;

/// One item of a baseline: its earliest start and finish (finish exclusive, as the schedule).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The item's id.
    pub id: String,
    /// Earliest start.
    pub start: Day,
    /// Earliest finish.
    pub finish: Day,
}

/// A baseline (behaviour 113).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Baseline {
    /// Its name, with the rules of a label.
    pub name: String,
    /// The day it was saved.
    pub saved: Day,
    /// The project's finish then.
    pub finish: Option<Day>,
    /// Its items.
    pub items: Vec<Entry>,
}

/// The default name of a baseline saved on `day` (behaviour 113).
pub fn default_name(day: Day) -> String {
    format!("baseline-{day}")
}

impl Baseline {
    /// The baseline `name` of schedule `s` saved on `saved`.
    pub fn of(name: &str, saved: Day, s: &Schedule<'_>) -> Result<Self, String> {
        check_label(name).map_err(|e| format!("the baseline's name {e}"))?;
        if s.bars.len() > ITEMS_MAX {
            return Err(format!("a baseline holds at most {ITEMS_MAX} items"));
        }
        Ok(Baseline {
            name: name.to_owned(),
            saved,
            finish: s.finish,
            items: s
                .bars
                .iter()
                .map(|b| Entry {
                    id: b.ticket.item.id.clone(),
                    start: b.start,
                    finish: b.finish,
                })
                .collect(),
        })
    }

    /// The text of its file.
    pub fn toml(&self) -> String {
        let mut out = format!(
            "[ferris-idea]\nkind = \"{BASELINE_KIND}\"\nformat = 1\n\n[baseline]\nname = {}\nsaved = {}\n",
            toml_string(&self.name),
            toml_string(&self.saved.to_string()),
        );
        if let Some(f) = self.finish {
            out.push_str(&format!("finish = {}\n", toml_string(&f.to_string())));
        }
        for e in &self.items {
            out.push_str(&format!(
                "\n[[item]]\nid = {}\nstart = \"{}\"\nfinish = \"{}\"\n",
                toml_string(&e.id),
                e.start,
                e.finish
            ));
        }
        out
    }

    /// Reads a baseline file (ADR-0021 envelope, format 1).
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Head {
            name: String,
            saved: Day,
            finish: Option<Day>,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            baseline: Head,
            #[serde(default)]
            item: Vec<Entry>,
        }
        let mut table: toml::Table = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        take_envelope(&mut table, BASELINE_KIND, 1)?;
        let f: File = toml::Value::Table(table)
            .try_into()
            .map_err(|e: toml::de::Error| e.message().to_owned())?;
        check_label(&f.baseline.name).map_err(|e| format!("the baseline's name {e}"))?;
        if f.item.len() > ITEMS_MAX {
            return Err(format!("a baseline holds at most {ITEMS_MAX} items"));
        }
        Ok(Baseline {
            name: f.baseline.name,
            saved: f.baseline.saved,
            finish: f.baseline.finish,
            items: f.item,
        })
    }

    /// The entry of item `id`.
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.items.iter().find(|e| e.id == id)
    }
}

/// The file of baseline `name` in the store at `root`.
pub fn baseline_file(root: &Path, name: &str) -> PathBuf {
    root.join(BASELINES_DIR).join(format!("{name}.toml"))
}

/// Reads the baseline `name` of the store at `root`; a file over [`BYTES_MAX`] is refused.
pub fn load(root: &Path, name: &str) -> Result<Baseline, String> {
    check_label(name).map_err(|e| format!("the baseline's name {e}"))?;
    let file = baseline_file(root, name);
    let shown = format!("{BASELINES_DIR}/{name}.toml");
    let meta = std::fs::metadata(&file).map_err(|_| format!("no baseline `{name}`"))?;
    if meta.len() > BYTES_MAX {
        return Err(format!("{shown}: larger than 1 MiB; not read"));
    }
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{shown}: {e}"))?;
    let b = Baseline::parse(&text).map_err(|e| format!("{shown}: {e}"))?;
    if b.name != name {
        return Err(format!("{shown}: names the baseline `{}`", b.name));
    }
    Ok(b)
}

/// The baselines of the store at `root` by day saved, then name, with the problems met.
pub fn list(root: &Path) -> (Vec<Baseline>, Vec<String>) {
    let mut out = Vec::new();
    let mut problems = Vec::new();
    let Ok(entries) = std::fs::read_dir(root.join(BASELINES_DIR)) else {
        return (out, problems);
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(name) = name.strip_suffix(".toml") else {
            continue;
        };
        match load(root, name) {
            Ok(b) => out.push(b),
            Err(why) => problems.push(why),
        }
    }
    out.sort_by(|a, b| (a.saved, &a.name).cmp(&(b.saved, &b.name)));
    (out, problems)
}

/// Writes `b` to the store at `root`; a name already used is refused (behaviour 113).
pub fn save(root: &Path, b: &Baseline) -> Result<(), String> {
    check_label(&b.name).map_err(|e| format!("the baseline's name {e}"))?;
    let file = baseline_file(root, &b.name);
    if file.exists() {
        return Err(format!(
            "a baseline `{}` exists already; a baseline never changes, choose another name",
            b.name
        ));
    }
    write_atomic(&file, b.toml()).map_err(|e| format!("{}: {e}", file.display()))
}

/// The variance of today's schedule `s` against `b`, by item id: finish today minus finish then,
/// in days; items not in the baseline are left out (behaviour 114).
pub fn variances(b: &Baseline, s: &Schedule<'_>) -> BTreeMap<String, i64> {
    s.bars
        .iter()
        .filter_map(|bar| {
            let e = b.entry(&bar.ticket.item.id)?;
            Some((bar.ticket.item.id.clone(), bar.finish.0 - e.finish.0))
        })
        .collect()
}

/// How a variance reads (behaviour 114).
pub fn variance_text(days: Option<i64>) -> String {
    match days {
        None => "not in baseline".into(),
        Some(0) => "as in baseline".into(),
        Some(1) => "1 day later than baseline".into(),
        Some(-1) => "1 day earlier than baseline".into(),
        Some(n) if n > 0 => format!("{n} days later than baseline"),
        Some(n) => format!("{} days earlier than baseline", -n),
    }
}
