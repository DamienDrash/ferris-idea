//! `usage/<year>-<month>.json`, what the workspaces used (SPEC-0386 behaviours 19, 24, 25, 74): the
//! meter as it was last written, so a restart gives nobody a used-up budget again. One file per month;
//! an older one stays as the record of its month. A file that cannot be read is an error, never no use.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    budget::{Meter, Resource, Rows, Scope, Usage},
    month::Month,
    running::{read, replace},
};

/// The largest file read: some hundred thousand pairs of person and project.
const MAX_BYTES: u64 = 32 << 20;
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    month: String,
    usage: Vec<Row>,
    /// The budgets that passed 80 %, of which people were told.
    warned: Vec<Warned>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    person: String,
    project: String,
    vcpu_seconds: u64,
    mib_seconds: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Warned {
    /// `null` is the organisation's budget.
    person: Option<String>,
    memory: bool,
}

fn file_of(dir: &Path, month: Month) -> PathBuf {
    dir.join(format!("{month}.json"))
}

/// The newest month written in `dir`.
fn newest(dir: &Path) -> io::Result<Option<Month>> {
    let mut found = None;
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        let month = name.to_str().and_then(|n| n.strip_suffix(".json"));
        found = found.max(month.and_then(Month::parse));
    }
    Ok(found)
}

impl Meter {
    /// The meter as `dir` holds it: of the newest month written, which a clock set back does not
    /// change. Without a file nothing was used.
    pub fn open(dir: &Path) -> Result<Self, String> {
        let failed =
            |e: io::Error| format!("the use of the workspaces cannot be read: {}", e.kind());
        let Some(month) = newest(dir).map_err(failed)? else {
            return Ok(Self::default());
        };
        let wrong = |why: String| format!("usage/{month}.json {why}");
        let bytes = read(&file_of(dir, month), MAX_BYTES)
            .map_err(wrong)?
            .unwrap_or_default();
        // The parser's own message could repeat what the file holds; the place is enough.
        let file: File = serde_json::from_slice(&bytes).map_err(|e| {
            wrong(format!(
                "is damaged at line {}, column {}",
                e.line(),
                e.column()
            ))
        })?;
        if file.version != VERSION || file.month != month.to_string() {
            return Err(wrong("is of another version or month".into()));
        }
        let mut rows = Rows::new();
        for r in file.usage {
            let used = Usage {
                vcpu_seconds: r.vcpu_seconds,
                mib_seconds: r.mib_seconds,
            };
            if rows.insert((r.person, r.project), used).is_some() {
                return Err(wrong("names a person's project twice".into()));
            }
        }
        let warned = file.warned.into_iter().map(|w| {
            let resource = if w.memory {
                Resource::Memory
            } else {
                Resource::Vcpu
            };
            (
                w.person.map_or(Scope::Organisation, Scope::Person),
                resource,
            )
        });
        let mut meter = Self::default();
        (meter.month, meter.rows, meter.warned) = (Some(month), rows, warned.collect());
        Ok(meter)
    }

    /// Writes the current month, and first those that ended since the last time. After an error the
    /// use is not recorded, which stops every workspace (behaviour 74).
    pub fn save(&mut self, dir: &Path) -> Result<(), String> {
        while let Some((month, rows)) = self.ended.first() {
            write(dir, *month, rows, Vec::new())?;
            self.ended.remove(0);
        }
        let Some(month) = self.month else {
            return Ok(());
        };
        let warned = self.warned.iter().map(|(scope, resource)| Warned {
            person: match scope {
                Scope::Organisation => None,
                Scope::Person(p) => Some(p.clone()),
            },
            memory: *resource == Resource::Memory,
        });
        write(dir, month, &self.rows, warned.collect())
    }
}

fn write(dir: &Path, month: Month, rows: &Rows, warned: Vec<Warned>) -> Result<(), String> {
    let usage = rows.iter().map(|((person, project), u)| Row {
        person: person.clone(),
        project: project.clone(),
        vcpu_seconds: u.vcpu_seconds,
        mib_seconds: u.mib_seconds,
    });
    let file = File {
        version: VERSION,
        month: month.to_string(),
        usage: usage.collect(),
        warned,
    };
    let text = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
    replace(&file_of(dir, month), &text).map_err(|e| format!("usage/{month}.json {e}"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::{budget::BudgetEvent, budget::Sample, org::Budgets};

    /// 2026-12-23.
    const DEC: u64 = 1_798_000_000;
    const JAN: u64 = DEC + 12 * 86_400;

    fn hour(m: &mut Meter, budgets: &Budgets, at: u64) -> Vec<BudgetEvent> {
        let sample = Sample {
            person: "person:7f3a".into(),
            workspace: "shop".into(),
            vcpus: 1,
            mem_mib: 1024,
            seconds: 60,
            at,
        };
        (0..60).flat_map(|_| m.record(budgets, &sample)).collect()
    }

    /// SPEC-0386 AK-27 (a part of behaviours 19, 21, 22): a restart keeps what was used, a warning is
    /// not repeated, and neither a new start nor a clock set back gives the budget again.
    #[test]
    fn a_restart_keeps_what_was_used() {
        let dir = tempfile::tempdir().unwrap();
        let budgets = Budgets {
            vcpu_hours_per_person: Some(1),
            ..Budgets::default()
        };
        let mut m = Meter::open(dir.path()).unwrap();
        m.save(dir.path()).unwrap();
        assert_eq!(hour(&mut m, &budgets, DEC).len(), 2, "80 % and 100 %");
        m.save(dir.path()).unwrap();

        let mut again = Meter::open(dir.path()).unwrap();
        assert_eq!(again.usage("person:7f3a", "shop").vcpu_seconds, 3600);
        for at in [DEC, DEC - 40 * 86_400] {
            assert!(again.check_start(&budgets, "person:7f3a", at).is_err());
        }
        let twice = Budgets {
            vcpu_hours_per_person: Some(2),
            ..budgets
        };
        let more = hour(&mut again, &twice, DEC);
        let warned = |e: &BudgetEvent| matches!(e, BudgetEvent::Warning(..));
        assert!(!more.iter().any(warned), "told once a month: {more:?}");
        assert!(again.check_start(&budgets, "person:7f3a", JAN).is_ok());
    }

    /// Behaviour 24: the last hours of a month are in its file, also when the next one began meanwhile.
    #[test]
    fn a_month_that_ends_is_written_whole() {
        let dir = tempfile::tempdir().unwrap();
        let (budgets, mut m) = (Budgets::default(), Meter::default());
        hour(&mut m, &budgets, DEC);
        hour(&mut m, &budgets, JAN);
        m.save(dir.path()).unwrap();
        let december = fs::read_to_string(dir.path().join("2026-12.json")).unwrap();
        assert!(december.contains("3600"), "{december}");
        let now = Meter::open(dir.path()).unwrap();
        assert_eq!(now.month, Some(Month::of(JAN)));
        assert_eq!(now.usage("person:7f3a", "shop").vcpu_seconds, 3600);
    }

    /// Behaviour 74: what cannot be read or written is said, never taken for no use.
    #[test]
    fn damage_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let mut m = Meter::default();
        hour(&mut m, &Budgets::default(), DEC);
        m.save(dir.path()).unwrap();
        let file = dir.path().join("2026-12.json");
        let sound = fs::read_to_string(&file).unwrap();
        for bad in [
            sound[..sound.len() / 2].to_owned(),
            sound.replace("2026-12", "2026-11"),
            sound.replace("\"version\": 1", "\"version\": 2"),
        ] {
            fs::write(&file, bad).unwrap();
            let why = Meter::open(dir.path()).unwrap_err();
            assert!(
                why.contains("2026-12.json") && !why.contains("7f3a"),
                "{why}"
            );
        }
        fs::write(&file, sound).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(Meter::open(dir.path()).is_err(), "readable by others");
        let gone = dir.path().join("gone");
        assert!(Meter::open(&gone).is_err() && m.save(&gone).is_err());
    }
}
