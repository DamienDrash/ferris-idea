//! The `databases` tile of the project cockpit (`SPEC-0351` v5 behaviours 33–36): the connection
//! profiles of the workspace and the statements of their query history in the period, with the
//! slow ones. No statement text leaves the history: the slowest entries carry only the
//! statement's first keyword. The tile opens no connection.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use super::{Inputs, Source, Tile, median};

/// Bounds and default of `slow_ms` (behaviour 34).
pub const SLOW_MS: (u32, u32, u32) = (1, 600_000, 1_000);
/// The most entries `slowest` names (behaviour 34).
const SLOWEST: usize = 5;

/// One history entry of the period with its connection's name.
struct Ran {
    connection: String,
    at: u64,
    ok: bool,
    ms: Option<u64>,
    keyword: String,
}

/// The statement's first keyword, upper case, at most 20 letters; "" when it starts otherwise.
fn keyword(sql: &str) -> String {
    sql.trim_start()
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .take(20)
        .collect::<String>()
        .to_ascii_uppercase()
}

/// The profiles of the workspace (name, kind) and the entries of their histories in `start..=end`.
fn read(
    i: &Inputs<'_>,
    dir: &Path,
    start: u64,
    end: u64,
) -> (Vec<(String, String)>, Vec<Ran>, Option<u64>) {
    let profiles = ferris_idea_database::load_profiles(i.root).unwrap_or_default();
    let mut ran = Vec::new();
    let mut newest = None;
    let named: Vec<(String, String)> = profiles
        .iter()
        .map(|p| {
            let kind = p
                .system
                .clone()
                .unwrap_or_else(|| p.dialect.label().to_owned());
            (p.name.clone(), kind)
        })
        .collect();
    for p in &profiles {
        let file = ferris_idea_database::history_file_in(dir, i.root, &p.id);
        let history = ferris_idea_database::QueryHistory::load(&file);
        for e in history.entries() {
            newest = newest.max(Some(e.at));
            if e.at > start && e.at <= end {
                ran.push(Ran {
                    connection: p.name.clone(),
                    at: e.at,
                    ok: e.ok,
                    ms: e.ms,
                    keyword: keyword(&e.sql),
                });
            }
        }
    }
    (named, ran, newest)
}

/// The `databases` tile (behaviour 34).
pub fn databases_tile(i: &Inputs<'_>) -> Tile {
    let mut tile = Tile::new(
        "databases",
        "Databases",
        &[
            (
                "connections",
                "connection profiles of this workspace (.ferris-idea/connections.toml)",
            ),
            ("by_kind", "the profiles per database kind"),
            ("used", "profiles with a statement in the period"),
            (
                "statements",
                "query history entries in the period; running the newest statement again keeps only its newest time, so these are entries, not executions",
            ),
            ("failed", "those entries that ended in an error"),
            (
                "slow",
                "those entries that ran at least slow_ms milliseconds",
            ),
            (
                "slow_ms",
                "the run time from which an entry counts as slow, in milliseconds",
            ),
            (
                "untimed",
                "those entries without a run time (written before the history kept one)",
            ),
            (
                "run_time_median",
                "the median run time of the timed entries, in milliseconds",
            ),
            (
                "slowest",
                "up to five entries, slowest first: connection, milliseconds, time and the statement's first keyword only; never the statement's text",
            ),
        ],
    );
    tile.sources.push(Source {
        kind: "connection profiles",
        path: i
            .root
            .join(ferris_idea_database::PROFILE_FILE)
            .display()
            .to_string(),
        time: super::mtime(&i.root.join(ferris_idea_database::PROFILE_FILE)),
    });
    let Some(dir) = i.sql_history else {
        return tile.lacking("no settings folder is known, so there is no query history");
    };
    let (profiles, mut ran, newest) = read(i, dir, i.start(), i.as_of);
    tile.sources.push(Source {
        kind: "query history",
        path: dir.join("sql-history").display().to_string(),
        time: newest,
    });
    if profiles.is_empty() {
        return tile.lacking("No database connection in this project");
    }
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for (_, kind) in &profiles {
        *by_kind.entry(kind.clone()).or_default() += 1;
    }
    let slow_ms = u64::from(i.slow_ms);
    let used = profiles
        .iter()
        .filter(|(name, _)| ran.iter().any(|r| &r.connection == name))
        .count();
    let timed: Vec<u64> = ran.iter().filter_map(|r| r.ms).collect();
    tile.values = json!({
        "connections": profiles.len(),
        "by_kind": by_kind,
        "used": used,
        "statements": ran.len(),
        "failed": ran.iter().filter(|r| !r.ok).count(),
        "slow": timed.iter().filter(|&&ms| ms >= slow_ms).count(),
        "slow_ms": slow_ms,
        "untimed": ran.len() - timed.len(),
        "run_time_median": median(timed.clone()),
    });
    if ran.is_empty() {
        return tile.lacking("No statement in the period");
    }
    ran.retain(|r| r.ms.is_some());
    ran.sort_by(|a, b| b.ms.cmp(&a.ms).then(b.at.cmp(&a.at)));
    tile.values["slowest"] = json!(
        ran.iter()
            .take(SLOWEST)
            .map(|r| json!({
                "connection": r.connection,
                "ms": r.ms,
                "at": r.at,
                "keyword": r.keyword,
            }))
            .collect::<Vec<_>>()
    );
    tile
}

/// The weekly `statements` and `slow` of the tile (behaviour 36).
pub fn weekly(i: &Inputs<'_>, weeks: &[(u64, u64)]) -> Option<Value> {
    let dir = i.sql_history?;
    let (_, ran, _) = read(i, dir, i.start(), i.as_of);
    let slow_ms = u64::from(i.slow_ms);
    Some(json!(
        weeks
            .iter()
            .map(|&(ws, we)| {
                let week: Vec<&Ran> = ran.iter().filter(|r| r.at > ws && r.at <= we).collect();
                json!({
                    "week_start": ws,
                    "statements": week.len(),
                    "slow": week.iter().filter(|r| r.ms.is_some_and(|ms| ms >= slow_ms)).count(),
                })
            })
            .collect::<Vec<_>>()
    ))
}

#[cfg(test)]
mod tests {
    use super::keyword;

    #[test]
    fn only_the_first_keyword_is_kept() {
        assert_eq!(
            keyword("  select name from users where mail = 'a@b'"),
            "SELECT"
        );
        assert_eq!(keyword("update t set x = 1"), "UPDATE");
        assert_eq!(keyword("(select 1)"), "");
        assert_eq!(keyword(&"a".repeat(50)).len(), 20);
    }
}
