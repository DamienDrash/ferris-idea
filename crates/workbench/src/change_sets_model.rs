//! What the Change Sets tool window shows and asks (`SPEC-0340` v3 behaviours 35–43): the sets of
//! the project newest first, the selected set's metadata and files with their hunks, and the tool
//! call each button makes.
//!
//! The window has no implementation of its own for applying, rejecting or undoing: every action is
//! a call of the change-set tool an agent calls (behaviour 39). The MCP crate, which the workbench
//! does not depend on, serves those calls; the application registers the function that makes them
//! with [`set_change_set_source`], checks register a fake one. The view is
//! [`crate::change_sets_view`]; the workbench part is `workbench_change_sets.rs`.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use ferris_idea_i18n::{protected, t};
use serde_json::{Value, json};

/// One call of a change-set tool for the project at `root`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeSetCall {
    /// The project's root.
    pub root: PathBuf,
    /// The tool: `change_set_status`, `change_set_diff`, `change_set_apply`, `change_set_reject`
    /// or `change_set_undo`.
    pub tool: String,
    /// Its arguments, as an agent would give them.
    pub arguments: Value,
}

/// Makes a call and returns the tool's answer, or its refusal in words.
pub type ChangeSetSource = Arc<dyn Fn(&ChangeSetCall) -> Result<Value, String> + Send + Sync>;

static SOURCE: RwLock<Option<ChangeSetSource>> = RwLock::new(None);

/// Registers the function that calls the change-set tools (the application at start, checks a
/// fake).
pub fn set_change_set_source(source: ChangeSetSource) {
    if let Ok(mut s) = SOURCE.write() {
        *s = Some(source);
    }
}

/// What a build without the change-set tools answers; the view words it.
// not-shown: said-window-no-change-sets is shown
pub(crate) const NO_SOURCE: &str = "no change-set source is registered in this build";

/// Makes `call` with the registered source; without one, says so.
pub fn call(call: &ChangeSetCall) -> Result<Value, String> {
    let source = SOURCE.read().ok().and_then(|s| s.clone());
    match source {
        Some(source) => source(call),
        None => Err(NO_SOURCE.into()),
    }
}

/// A set in the list (behaviour 35).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetRow {
    /// `cs-…`.
    pub id: String,
    /// Its name.
    pub name: String,
    /// When it was begun (ms).
    pub created: u64,
    /// Who proposed it.
    pub agent: String,
    /// The task, when given.
    pub task: Option<String>,
    /// The model, when given.
    pub model: Option<String>,
    /// Files per status: pending, applied, rejected, undone.
    pub counts: [usize; 4],
}

impl SetRow {
    /// Whether files of the set still wait for a decision.
    pub fn pending(&self) -> usize {
        self.counts[0]
    }

    /// The counts in words, e.g. "2 pending · 1 applied".
    pub fn counts_text(&self) -> String {
        counts_text(self.counts)
    }
}

/// `counts` in words, leaving out the zeros.
pub fn counts_text(counts: [usize; 4]) -> String {
    let parts: Vec<String> = ["pending", "applied", "rejected", "undone"]
        .iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0)
        .map(|(name, n)| String::from(protected!("change-sets-count", status = *name, count = n)))
        .collect();
    if parts.is_empty() {
        String::from(protected!("change-sets-no-files"))
    } else {
        parts.join(" · ")
    }
}

fn counts_of(v: &Value) -> [usize; 4] {
    let n = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
    [n("pending"), n("applied"), n("rejected"), n("undone")]
}

fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

/// The sets of a `change_set_status` answer without `id`, newest first (behaviour 35).
pub fn parse_sets(answer: &Value) -> Vec<SetRow> {
    let mut rows: Vec<SetRow> = answer["sets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            Some(SetRow {
                id: text(&s["id"])?,
                name: text(&s["name"]).unwrap_or_default(),
                created: s["created"].as_u64().unwrap_or(0),
                agent: text(&s["agent"]).unwrap_or_default(),
                task: text(&s["task"]),
                model: text(&s["model"]),
                counts: counts_of(&s["counts"]),
            })
        })
        .collect();
    rows.sort_by(|a, b| b.created.cmp(&a.created).then(b.id.cmp(&a.id)));
    rows
}

/// The set shown first: the one kept if it is still there, else the newest with pending files,
/// else the newest (behaviour 35).
pub fn selection(rows: &[SetRow], kept: Option<&str>) -> Option<String> {
    kept.and_then(|k| rows.iter().find(|r| r.id == k))
        .or_else(|| rows.iter().find(|r| r.pending() > 0))
        .or_else(|| rows.first())
        .map(|r| r.id.clone())
}

/// The cost in words (behaviour 36): tokens in and out, the amount with its currency; `None`
/// when nothing is given.
pub fn cost_text(cost: &Value) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(n) = cost["input_tokens"].as_u64() {
        parts.push(t!("change-sets-tokens-in", count = n));
    }
    if let Some(n) = cost["output_tokens"].as_u64() {
        parts.push(t!("change-sets-tokens-out", count = n));
    }
    if let Some(a) = cost["amount"].as_f64() {
        let currency = text(&cost["currency"]).unwrap_or_default();
        parts.push(format!("{a:.2} {currency}").trim_end().to_owned());
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// One hunk of a pending file (behaviour 37).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HunkView {
    /// From 1 in file order.
    pub number: usize,
    /// `added`, `modified` or `deleted`.
    pub kind: String,
    /// Old lines, 1-based and inclusive.
    pub old: (usize, usize),
    /// New lines, 1-based and inclusive.
    pub new: (usize, usize),
    /// The base's lines.
    pub old_lines: Vec<String>,
    /// The proposed lines.
    pub new_lines: Vec<String>,
    /// Rejected already.
    pub rejected: bool,
}

impl HunkView {
    /// The header, e.g. "Hunk 2 · modified · lines 3–4 → 3–5".
    pub fn header(&self) -> String {
        let range = |(a, b): (usize, usize)| {
            if b < a {
                t!("change-sets-after-line", line = b)
            } else if a == b {
                t!("change-sets-line", line = a)
            } else {
                t!("change-sets-lines", from = a, to = b)
            }
        };
        let kind = match self.kind.as_str() {
            "added" => t!("change-sets-kind-added"),
            "modified" => t!("change-sets-kind-modified"),
            "removed" | "deleted" => t!("change-sets-kind-deleted"),
            other => other.to_owned(),
        };
        t!(
            "change-sets-hunk",
            number = self.number,
            kind = kind,
            old = range(self.old),
            new = range(self.new)
        )
    }

    /// The hunk's lines as plain text, `-` for old and `+` for new ones.
    pub fn text(&self) -> String {
        self.old_lines
            .iter()
            .map(|l| format!("-{l}"))
            .chain(self.new_lines.iter().map(|l| format!("+{l}")))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A file of the selected set (behaviour 36).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileView {
    /// Workspace-relative.
    pub path: String,
    /// `pending`, `applied`, `rejected` or `undone`.
    pub status: String,
    /// The set creates it.
    pub new_file: bool,
    /// The set deletes it.
    pub delete: bool,
    /// The hunks (empty when withheld).
    pub hunks: Vec<HunkView>,
    /// Why the file would conflict, in words.
    pub warning: Option<String>,
    /// Its name commonly holds secrets (SPEC-0053 v6 behaviour 10).
    pub secret: bool,
    /// The tool withheld its text.
    pub withheld: bool,
}

impl FileView {
    /// Pending: its hunks and Accept, Reject show.
    pub fn pending(&self) -> bool {
        self.status == "pending"
    }

    /// Applied: Undo shows.
    pub fn applied(&self) -> bool {
        self.status == "applied"
    }

    /// The status line, e.g. "pending · new file".
    pub fn status_text(&self) -> String {
        let status = self.status.as_str();
        let mut s = String::from(protected!("change-sets-status", status = status));
        if self.new_file {
            s = format!("{s} · {}", String::from(protected!("change-sets-new-file")));
        }
        if self.delete {
            s = format!(
                "{s} · {}",
                String::from(protected!("change-sets-file-deleted"))
            );
        }
        s
    }
}

/// The selected set (behaviour 36).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SetDetail {
    /// `cs-…`.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Metadata lines in order: task, agent, model, cost — each only when given.
    pub meta: Vec<(&'static str, String)>,
    /// The worktree notice (behaviour 3).
    pub notice: Option<String>,
    /// Its files.
    pub files: Vec<FileView>,
}

impl SetDetail {
    /// Whether a file of the set is pending.
    pub fn any_pending(&self) -> bool {
        self.files.iter().any(FileView::pending)
    }

    /// Whether a file of the set is applied.
    pub fn any_applied(&self) -> bool {
        self.files.iter().any(FileView::applied)
    }

    /// The file at `path`.
    pub fn file(&self, path: &str) -> Option<&FileView> {
        self.files.iter().find(|f| f.path == path)
    }
}

/// The selected set from the answers of `change_set_status` and `change_set_diff` for its id;
/// `secret` tells whether a path's name commonly holds secrets.
pub fn parse_detail(status: &Value, diff: &Value, secret: impl Fn(&str) -> bool) -> SetDetail {
    // not-shown: a field of the tool's answer
    let meta = &status["meta"];
    let mut lines = Vec::new();
    // not-shown: the kind of a line; the view words it
    for (label, key) in [("Task", "task"), ("Agent", "agent"), ("Model", "model")] {
        if let Some(t) = text(&meta[key]) {
            lines.push((label, t));
        }
    }
    if let Some(c) = cost_text(&meta["cost"]) {
        // not-shown: the kind of a line; the view words it
        lines.push(("Cost", c));
    }
    // not-shown: a field of the tool's answer
    let files = status["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let path = text(&f["path"])?;
            let status = text(&f["status"]).unwrap_or_default();
            let in_diff = diff["files"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|d| d["path"] == json!(path));
            let hunks_of = in_diff.map(|d| &d["hunks"]);
            let withheld = hunks_of.is_some_and(|h| !h.is_array());
            let rejected: BTreeSet<u64> = f["rejected_hunks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .collect();
            let range = |h: &Value, a: &str, b: &str| {
                (
                    h[a].as_u64().unwrap_or(0) as usize,
                    h[b].as_u64().unwrap_or(0) as usize,
                )
            };
            let strings = |v: &Value| -> Vec<String> {
                v.as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| l.as_str().map(str::to_owned))
                    .collect()
            };
            let hunks = hunks_of
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|h| {
                    let number = h["number"].as_u64().unwrap_or(0);
                    HunkView {
                        number: number as usize,
                        kind: text(&h["kind"]).unwrap_or_default(),
                        old: range(h, "old_start", "old_end"),
                        new: range(h, "new_start", "new_end"),
                        old_lines: strings(&h["old_lines"]),
                        new_lines: strings(&h["new_lines"]),
                        rejected: rejected.contains(&number),
                    }
                })
                .collect();
            let warning = if f["matches_base"] == json!(false) {
                Some(String::from(protected!("change-sets-stale-base")))
            } else if f["matches_written"] == json!(false) {
                Some(String::from(protected!("change-sets-stale-written")))
            } else {
                None
            };
            Some(FileView {
                secret: secret(&path),
                path,
                status,
                new_file: f["new_file"] == json!(true),
                delete: f["delete"] == json!(true),
                hunks,
                warning,
                withheld,
            })
        })
        .collect();
    SetDetail {
        // not-shown: a field of the tool's answer
        id: text(&status["id"]).unwrap_or_default(),
        // not-shown: a field of the tool's answer
        name: text(&status["name"]).unwrap_or_default(),
        meta: lines,
        // not-shown: a field of the tool's answer
        notice: text(&status["notice"]),
        files,
    }
}

/// What a button of the window asks for (behaviour 38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Apply the checked hunks of every pending file.
    AcceptSet,
    /// Reject every pending file.
    RejectSet,
    /// Take back every applied file.
    UndoSet,
    /// Apply the checked hunks of one file.
    AcceptFile(String),
    /// Reject one file.
    RejectFile(String),
    /// Take back one applied file.
    UndoFile(String),
    /// Reject one hunk.
    RejectHunk(String, usize),
}

impl Action {
    /// Whether the action writes project files (`write` in the semantic tree, behaviour 41).
    pub fn writes(&self) -> bool {
        matches!(
            self,
            Action::AcceptSet | Action::UndoSet | Action::AcceptFile(_) | Action::UndoFile(_)
        )
    }
}

/// The tool and its arguments for `action` on set `detail` with the hunks `unchecked` left out
/// (behaviour 39): the same arguments an agent gives.
pub fn request(
    action: &Action,
    detail: &SetDetail,
    unchecked: &BTreeSet<(String, usize)>,
) -> (&'static str, Value) {
    let id = detail.id.as_str();
    // The checked hunks of `f`, when any is unchecked; `None` takes the whole file.
    let chosen = |f: &FileView| -> Option<Vec<usize>> {
        let all: Vec<usize> = f
            .hunks
            .iter()
            .filter(|h| !h.rejected)
            .map(|h| h.number)
            .collect();
        let checked: Vec<usize> = all
            .iter()
            .copied()
            .filter(|n| !unchecked.contains(&(f.path.clone(), *n)))
            .collect();
        (checked.len() != all.len()).then_some(checked)
    };
    let apply = |files: Vec<&FileView>| {
        let mut hunks = serde_json::Map::new();
        let mut whole = Vec::new();
        for f in files {
            match chosen(f) {
                Some(c) => {
                    hunks.insert(f.path.clone(), json!(c));
                }
                None => whole.push(f.path.clone()),
            }
        }
        let mut args = json!({"id": id, "dry_run": false});
        if !hunks.is_empty() {
            args["hunks"] = Value::Object(hunks);
        }
        if !whole.is_empty() {
            args["files"] = json!(whole);
        }
        ("change_set_apply", args)
    };
    match action {
        Action::AcceptSet => apply(detail.files.iter().filter(|f| f.pending()).collect()),
        Action::AcceptFile(p) => apply(detail.file(p).into_iter().collect()),
        Action::RejectSet => ("change_set_reject", json!({"id": id})),
        Action::RejectFile(p) => ("change_set_reject", json!({"id": id, "files": [p]})),
        Action::RejectHunk(p, n) => (
            "change_set_reject",
            json!({"id": id, "hunks": {p.as_str(): [n]}}),
        ),
        Action::UndoSet => ("change_set_undo", json!({"id": id, "dry_run": false})),
        Action::UndoFile(p) => (
            "change_set_undo",
            json!({"id": id, "files": [p], "dry_run": false}),
        ),
    }
}

/// What a successful action did, in words (behaviour 42).
pub fn outcome(action: &Action, answer: &Value) -> String {
    let count = |key: &str| answer[key].as_array().map_or(0, Vec::len);
    String::from(match action {
        Action::AcceptSet | Action::AcceptFile(_) => {
            protected!("change-sets-done-applied", count = count("applied"))
        }
        Action::UndoSet | Action::UndoFile(_) => {
            protected!("change-sets-done-undone", count = count("undone"))
        }
        Action::RejectHunk(..) => protected!("change-sets-done-hunk"),
        Action::RejectSet | Action::RejectFile(_) => {
            protected!("change-sets-done-rejected", count = count("files"))
        }
    })
}

/// The hybrid-mode switch as the Change Sets window shows it (`SPEC-0340` v8 behaviour 66).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HybridShown {
    /// No settings folder: nothing to read or write.
    NoSettings,
    /// Off.
    Off,
    /// On since `since` (seconds), turned on by `by`, with `allow_runs`.
    On {
        /// Seconds since 1970.
        since: u64,
        /// Who turned it on.
        by: String,
        /// Whether agents may still start programs.
        allow_runs: bool,
    },
    /// The switch file cannot be read: it counts as on, and this is why.
    Broken(String),
}

/// What the person changes in the switch (behaviour 66).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HybridToggle {
    /// Hybrid mode on or off.
    Switch,
    /// Allow runs on or off, the switch staying on.
    AllowRuns,
}

/// Reads the switch beside the grant file `grant`.
pub fn hybrid_shown(grant: Option<&std::path::Path>) -> HybridShown {
    let Some(grant) = grant else {
        return HybridShown::NoSettings;
    };
    match ferris_idea_core::hybrid_mode::state(grant) {
        None => HybridShown::Off,
        Some(h) if h.since == 0 => HybridShown::Broken(h.by),
        Some(h) => HybridShown::On {
            since: h.since,
            by: h.by,
            allow_runs: h.allow_runs,
        },
    }
}

/// Changes the switch beside `grant` as the person in the window, from what `shown` says, at
/// `now`; answers what the window says, or why the file could not be written.
pub fn hybrid_toggle(
    grant: &std::path::Path,
    shown: &HybridShown,
    what: HybridToggle,
    now: u64,
) -> Result<String, String> {
    use ferris_idea_core::hybrid_mode::{turn_off, turn_on};
    match (what, shown) {
        (_, HybridShown::NoSettings) => {
            Err(String::from(protected!("change-sets-hybrid-unreadable")))
        }
        (HybridToggle::Switch, HybridShown::Off) => turn_on(grant, "window", now, None)
            .map(|_| String::from(protected!("change-sets-hybrid-now-on"))),
        (HybridToggle::Switch, _) => turn_off(grant, "window", now)
            .map(|()| String::from(protected!("change-sets-hybrid-now-off"))),
        (HybridToggle::AllowRuns, HybridShown::On { allow_runs, .. }) => {
            turn_on(grant, "window", now, Some(!allow_runs)).map(|h| {
                if h.allow_runs {
                    String::from(protected!("change-sets-runs-again"))
                } else {
                    String::from(protected!("change-sets-runs-no-more"))
                }
            })
        }
        (HybridToggle::AllowRuns, _) => Err(String::from(protected!("change-sets-hybrid-now-off"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detail() -> SetDetail {
        let status = json!({
            "id": "cs-1", "name": "Tidy",
            "meta": {"task": "T-7", "agent": "bot 1.0", "model": "m",
                     "cost": {"input_tokens": 1200, "output_tokens": 300, "amount": 0.4, "currency": "USD"}},
            "notice": "main working tree",
            "files": [
                {"path": "a.py", "status": "pending", "rejected_hunks": [3], "matches_base": true},
                {"path": ".env", "status": "pending", "rejected_hunks": [], "matches_base": false},
                {"path": "b.py", "status": "applied", "rejected_hunks": [], "matches_written": false},
            ],
        });
        let hunk = |n: u64| {
            json!({"number": n, "kind": "modified", "old_start": n, "old_end": n,
            "new_start": n, "new_end": n, "old_lines": ["x"], "new_lines": ["y"]})
        };
        let diff = json!({"files": [
            {"path": "a.py", "hunks": [hunk(1), hunk(2), hunk(3)]},
            {"path": ".env", "hunks": 1},
            {"path": "b.py", "hunks": [hunk(1)]},
        ]});
        parse_detail(&status, &diff, |p| p == ".env")
    }

    // SPEC-0340 v3 AK-8: the list is newest first, the selection prefers pending sets.
    #[test]
    fn sets_newest_first_and_the_pending_one_selected() {
        let rows = parse_sets(&json!({"sets": [
            {"id": "cs-old", "name": "Old", "created": 1, "agent": "a", "counts": {"pending": 2}},
            {"id": "cs-new", "name": "New", "created": 2, "agent": "a", "counts": {"applied": 1}},
        ]}));
        assert_eq!(rows[0].id, "cs-new");
        assert_eq!(rows[0].counts_text(), "1 applied");
        assert_eq!(selection(&rows, None).as_deref(), Some("cs-old"));
        assert_eq!(selection(&rows, Some("cs-new")).as_deref(), Some("cs-new"));
        assert_eq!(selection(&rows, Some("cs-gone")).as_deref(), Some("cs-old"));
        assert_eq!(selection(&[], None), None);
    }

    // SPEC-0340 v3 AK-8: metadata, warnings, rejected and withheld hunks.
    #[test]
    fn the_detail_shows_metadata_hunks_and_warnings() {
        let d = detail();
        assert_eq!(
            d.meta,
            vec![
                ("Task", "T-7".to_owned()),
                ("Agent", "bot 1.0".to_owned()),
                ("Model", "m".to_owned()),
                (
                    "Cost",
                    "1200 tokens in · 300 tokens out · 0.40 USD".to_owned()
                ),
            ]
        );
        let a = d.file("a.py").unwrap();
        assert_eq!(a.hunks.len(), 3);
        assert!(a.hunks[2].rejected && !a.hunks[0].rejected);
        assert_eq!(a.hunks[0].header(), "Hunk 1 · modified · line 1 → line 1");
        assert_eq!(a.hunks[0].text(), "-x\n+y");
        let env = d.file(".env").unwrap();
        assert!(env.secret && env.withheld && env.warning.is_some());
        let b = d.file("b.py").unwrap();
        assert!(
            b.warning
                .as_deref()
                .unwrap()
                .contains("undoing it is refused")
        );
        assert!(d.any_pending() && d.any_applied());
    }

    // SPEC-0340 v3 AK-8: each button is the call an agent would make.
    #[test]
    fn actions_are_the_tool_calls_an_agent_makes() {
        let d = detail();
        let none = BTreeSet::new();
        assert_eq!(
            request(&Action::AcceptFile("a.py".into()), &d, &none),
            (
                "change_set_apply",
                json!({"id": "cs-1", "dry_run": false, "files": ["a.py"]})
            )
        );
        let unchecked: BTreeSet<_> = [("a.py".to_owned(), 1)].into();
        assert_eq!(
            request(&Action::AcceptFile("a.py".into()), &d, &unchecked),
            (
                "change_set_apply",
                json!({"id": "cs-1", "dry_run": false, "hunks": {"a.py": [2]}})
            )
        );
        assert_eq!(
            request(&Action::AcceptSet, &d, &unchecked),
            (
                "change_set_apply",
                json!({"id": "cs-1", "dry_run": false,
                "hunks": {"a.py": [2]}, "files": [".env"]})
            )
        );
        assert_eq!(
            request(&Action::RejectHunk("a.py".into(), 2), &d, &none),
            (
                "change_set_reject",
                json!({"id": "cs-1", "hunks": {"a.py": [2]}})
            )
        );
        assert_eq!(
            request(&Action::RejectSet, &d, &none),
            ("change_set_reject", json!({"id": "cs-1"}))
        );
        assert_eq!(
            request(&Action::UndoFile("b.py".into()), &d, &none),
            (
                "change_set_undo",
                json!({"id": "cs-1", "files": ["b.py"], "dry_run": false})
            )
        );
        assert!(Action::UndoSet.writes() && !Action::RejectSet.writes());
        assert_eq!(
            outcome(&Action::AcceptSet, &json!({"applied": ["a", "b"]})),
            "Applied 2 files"
        );
        assert_eq!(
            outcome(&Action::RejectFile("a".into()), &json!({"files": [{}]})),
            "Rejected 1 file"
        );
    }

    #[test]
    fn without_a_source_the_call_says_so() {
        // Another test of this process may have registered one; only an empty registry says so.
        if SOURCE.read().map(|s| s.is_none()).unwrap_or(false) {
            let e = call(&ChangeSetCall {
                root: PathBuf::from("/x"),
                tool: "change_set_status".into(),
                arguments: json!({}),
            })
            .unwrap_err();
            assert!(e.contains("no change-set source"));
        }
    }

    /// SPEC-0340 v8 behaviour 66: on, Allow runs, off, and a broken file that counts as on.
    #[test]
    fn the_switch_turns_on_allows_runs_and_turns_off() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-hybrid-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let grant = dir.join(ferris_idea_core::GRANT_FILE);
        assert_eq!(hybrid_shown(None), HybridShown::NoSettings);
        assert_eq!(hybrid_shown(Some(&grant)), HybridShown::Off);
        let on = |s: &HybridShown| hybrid_toggle(&grant, s, HybridToggle::Switch, 100);
        assert_eq!(on(&HybridShown::Off).unwrap(), "Hybrid mode is on");
        let shown = hybrid_shown(Some(&grant));
        assert_eq!(
            shown,
            HybridShown::On {
                since: 100,
                by: "window".into(),
                allow_runs: false
            }
        );
        assert!(hybrid_toggle(&grant, &HybridShown::Off, HybridToggle::AllowRuns, 1).is_err());
        let said = hybrid_toggle(&grant, &shown, HybridToggle::AllowRuns, 200).unwrap();
        assert_eq!(said, "Agents may start programs again");
        assert!(matches!(
            hybrid_shown(Some(&grant)),
            HybridShown::On {
                since: 100,
                allow_runs: true,
                ..
            }
        ));
        assert_eq!(
            on(&hybrid_shown(Some(&grant))).unwrap(),
            "Hybrid mode is off"
        );
        assert_eq!(hybrid_shown(Some(&grant)), HybridShown::Off);
        let (file, _) = ferris_idea_core::hybrid_mode::files(&grant);
        std::fs::write(&file, "not json").unwrap();
        let broken = hybrid_shown(Some(&grant));
        assert!(matches!(&broken, HybridShown::Broken(why) if why.contains("broken")));
        assert_eq!(on(&broken).unwrap(), "Hybrid mode is off");
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
