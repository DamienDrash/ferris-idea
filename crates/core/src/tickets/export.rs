//! The export of the boards and the project cockpit as CSV or Markdown (`SPEC-0352` v6
//! behaviours 86–90, `SPEC-0351` v4 behaviour 27): each board as one or more tables of plain
//! text. Exports are data, not code (rule 12): a CSV field that a spreadsheet program would run as
//! a formula gets a leading apostrophe, and Markdown escapes the characters that would make a link,
//! an image, HTML or another table cell out of ticket text.

use serde_json::Value;

use super::Ticket;
use super::board::Board;
use super::cfd::Cfd;
use super::plan_boards::{Quadrant, Schedule, Scrum};
use super::planning::Day;

/// The format of an export (behaviour 87).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// RFC 4180.
    Csv,
    /// GitHub-flavoured Markdown tables.
    Markdown,
}

impl Format {
    /// Both formats.
    pub const ALL: [Format; 2] = [Format::Csv, Format::Markdown];

    /// The name over MCP: `csv` or `markdown`.
    pub fn name(self) -> &'static str {
        match self {
            Format::Csv => "csv",
            Format::Markdown => "markdown",
        }
    }

    /// The format of a name.
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == s)
    }

    /// The file extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Csv => "csv",
            Format::Markdown => "md",
        }
    }
}

/// One table of an export.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    /// Its name: the heading in Markdown, the line before it in a CSV of several tables.
    pub name: String,
    /// The column headers.
    pub headers: Vec<String>,
    /// The rows, each as long as `headers`.
    pub rows: Vec<Vec<String>>,
}

impl Table {
    fn new(name: &str, headers: &[&str]) -> Self {
        Table {
            name: name.to_owned(),
            headers: headers.iter().map(|h| (*h).to_owned()).collect(),
            rows: Vec::new(),
        }
    }
}

/// An export: a title, what it was made of, and its tables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Export {
    /// The title: "Tickets — Kanban".
    pub title: String,
    /// What it was made of, as name and value: store, filter, day.
    pub context: Vec<(String, String)>,
    /// The tables.
    pub tables: Vec<Table>,
}

impl Export {
    /// The number of rows of every table.
    pub fn rows(&self) -> usize {
        self.tables.iter().map(|t| t.rows.len()).sum()
    }

    /// The export as text in `format`.
    pub fn text(&self, format: Format) -> String {
        match format {
            Format::Csv => csv(self),
            Format::Markdown => markdown(self),
        }
    }
}

/// A CSV field (behaviours 87, 88): a field that begins with `=`, `+`, `-`, `@`, a tab or a
/// carriage return gets a leading apostrophe; a field with a comma, a quote or a line break
/// stands in quotes with quotes doubled.
pub fn csv_field(s: &str) -> String {
    let guarded = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_owned()
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

/// A Markdown table cell (behaviour 88): line breaks become spaces, and backslash, backtick,
/// `*`, `_`, `[`, `]`, `<`, `>`, `|`, `#` and `!` are escaped.
pub fn markdown_cell(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\r' => {}
            '\n' => out.push(' '),
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|' | '#' | '!' => {
                out.push('\\');
                out.push(ch);
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// The export as RFC 4180 CSV: CRLF line ends; several tables separated by an empty line and a
/// line with the table's name (behaviour 87).
pub fn csv(e: &Export) -> String {
    let mut out = String::new();
    let several = e.tables.len() > 1;
    for (i, t) in e.tables.iter().enumerate() {
        if i > 0 {
            out.push_str("\r\n");
        }
        if several {
            out.push_str(&csv_field(&t.name));
            out.push_str("\r\n");
        }
        let line = |cells: &[String]| {
            cells
                .iter()
                .map(|c| csv_field(c))
                .collect::<Vec<_>>()
                .join(",")
        };
        out.push_str(&line(&t.headers));
        out.push_str("\r\n");
        for r in &t.rows {
            out.push_str(&line(r));
            out.push_str("\r\n");
        }
    }
    out
}

/// The export as Markdown: a heading with the title, the context as a list, then a heading and a
/// table per table (behaviour 87).
pub fn markdown(e: &Export) -> String {
    let mut out = format!("# {}\n\n", markdown_cell(&e.title));
    for (k, v) in &e.context {
        out.push_str(&format!("- {}: {}\n", markdown_cell(k), markdown_cell(v)));
    }
    for t in &e.tables {
        out.push_str(&format!("\n## {}\n\n", markdown_cell(&t.name)));
        let line = |cells: &[String]| {
            let cells: Vec<String> = cells.iter().map(|c| markdown_cell(c)).collect();
            format!("| {} |\n", cells.join(" | "))
        };
        out.push_str(&line(&t.headers));
        out.push_str(&format!(
            "|{}\n",
            t.headers.iter().map(|_| " --- |").collect::<String>()
        ));
        for r in &t.rows {
            out.push_str(&line(r));
        }
        if t.rows.is_empty() {
            out.push_str("\nNo rows.\n");
        }
    }
    out
}

fn opt<T: ToString>(v: Option<T>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

/// The common columns of an item (behaviour 86).
const ITEM: [&str; 11] = [
    "key",
    "kind",
    "title",
    "state",
    "priority",
    "assignee",
    "labels",
    "estimate",
    "iteration",
    "start",
    "due",
];

fn item_cells(t: &Ticket) -> Vec<String> {
    let p = &t.item.planning;
    vec![
        t.key.clone(),
        t.item.kind.to_string(),
        t.item.title.clone(),
        t.item.state.to_string(),
        t.item.priority.to_string(),
        opt(t.item.assignee.as_ref()),
        t.item.labels.iter().cloned().collect::<Vec<_>>().join(" "),
        opt(p.estimate),
        p.iteration.clone().unwrap_or_default(),
        opt(p.start),
        opt(p.due),
    ]
}

/// The list: one row per item in the list's order.
pub fn list_tables(shown: &[&Ticket]) -> Vec<Table> {
    let mut t = Table::new("Tickets", &ITEM);
    t.rows = shown.iter().map(|x| item_cells(x)).collect();
    vec![t]
}

/// Kanban: the column and, with swimlanes, the lane before the item's columns, in the board's
/// order.
pub fn kanban_tables(b: &Board<'_>) -> Vec<Table> {
    let lanes = b.lanes.iter().any(|l| !l.is_empty());
    let mut headers = vec!["column"];
    if lanes {
        headers.push("lane");
    }
    headers.extend(ITEM);
    let mut t = Table::new("Kanban", &headers);
    for col in &b.columns {
        for card in &col.cards {
            let mut row = vec![col.state.to_string()];
            if lanes {
                row.push(b.grouping.lane_of(card));
            }
            row.extend(item_cells(card));
            t.rows.push(row);
        }
    }
    vec![t]
}

/// Roadmap: the epics with their spans and progress, then the milestones (v7 behaviour 116).
pub fn roadmap_tables(r: &super::roadmap::Roadmap<'_>) -> Vec<Table> {
    let day = |d: Option<super::planning::Day>| d.map(|d| d.to_string()).unwrap_or_default();
    let late = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
    let mut epics = Table::new(
        "Epics",
        &[
            "key", "title", "kind", "start", "finish", "children", "done", "late by",
        ],
    );
    for e in &r.epics {
        epics.rows.push(vec![
            e.key.clone(),
            e.ticket.item.title.clone(),
            e.ticket.item.kind.to_string(),
            day(e.start),
            day(e.finish),
            e.children.to_string(),
            e.done.to_string(),
            late(e.late_by),
        ]);
    }
    for t in &r.unscheduled {
        epics.rows.push(vec![
            t.key.clone(),
            t.item.title.clone(),
            t.item.kind.to_string(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ]);
    }
    let mut milestones = Table::new("Milestones", &["key", "title", "day", "late by"]);
    for m in &r.milestones {
        milestones.rows.push(vec![
            m.key.clone(),
            m.ticket.item.title.clone(),
            day(m.day),
            late(m.late_by),
        ]);
    }
    vec![epics, milestones]
}

/// Lean: the flow numbers, the value stream, the cycle times and the Kaizen board (v7
/// behaviour 116).
pub fn lean_tables(l: &super::lean::Lean<'_>) -> Vec<Table> {
    let days = |secs: Option<u64>| secs.map(|s| format!("{:.2}", s as f64 / 86_400.0));
    let num = |v: Option<f64>| v.map_or_else(String::new, |v| format!("{v:.2}"));
    let mut flow = Table::new("Flow", &["measure", "value"]);
    for (m, v) in [
        ("throughput", l.flow.throughput.to_string()),
        (
            "throughput per week",
            format!("{:.2}", l.flow.throughput_per_week),
        ),
        (
            "lead time median (days)",
            days(l.flow.lead_time_median).unwrap_or_default(),
        ),
        ("lead time p85 (days)", num(l.lead_p85)),
        ("cycle time p50 (days)", num(l.cycle_p50)),
        ("cycle time p85 (days)", num(l.cycle_p85)),
        ("work in progress", l.flow.wip.len().to_string()),
        ("blocked", l.flow.blocked.len().to_string()),
        ("flow efficiency (%)", num(l.flow.flow_efficiency)),
        ("value stream efficiency (%)", num(l.efficiency)),
        ("unverified (left out)", l.unverified.to_string()),
    ] {
        flow.rows.push(vec![m.to_owned(), v]);
    }
    let mut stream = Table::new("Value stream", &["state", "kind", "mean days"]);
    for s in &l.value_stream {
        stream.rows.push(vec![
            s.state.to_string(),
            s.kind.to_owned(),
            format!("{:.2}", s.mean_days),
        ]);
    }
    let mut cycles = Table::new("Cycle times", &["key", "finished", "days"]);
    for c in &l.cycle_times {
        cycles.rows.push(vec![
            c.key.clone(),
            c.finished.to_string(),
            format!("{:.2}", c.days),
        ]);
    }
    let mut kaizen = Table::new("Kaizen", &["column", "key", "title", "state"]);
    for (name, cards) in &l.kaizen {
        for t in cards {
            kaizen.rows.push(vec![
                (*name).to_owned(),
                t.key.clone(),
                t.item.title.clone(),
                t.item.state.to_string(),
            ]);
        }
    }
    vec![flow, stream, cycles, kaizen]
}

/// Scrumban: the backlog, then the Kanban columns of the iteration (v7 behaviour 116).
pub fn scrumban_tables(s: &super::scrumban::Scrumban<'_>) -> Vec<Table> {
    let mut backlog = Table::new("Backlog", &ITEM);
    for t in &s.backlog {
        backlog.rows.push(item_cells(t));
    }
    let mut out = if s.all { Vec::new() } else { vec![backlog] };
    let mut columns = kanban_tables(&s.board);
    if let (Some(c), Some(i)) = (columns.first_mut(), s.iteration) {
        c.name = format!("Iteration {}", i.name);
    }
    out.extend(columns);
    out
}

/// Scrum: the backlog, the iteration's items, the days and the velocity.
pub fn scrum_tables(s: &Scrum<'_>) -> Vec<Table> {
    let mut backlog = Table::new(
        "Backlog",
        &["key", "title", "priority", "estimate", "carried from"],
    );
    for r in &s.backlog {
        let t = r.ticket;
        backlog.rows.push(vec![
            t.key.clone(),
            t.item.title.clone(),
            t.item.priority.to_string(),
            opt(t.item.planning.estimate),
            r.carried_from.clone().unwrap_or_default(),
        ]);
    }
    let name = s.iteration.map_or_else(
        || "Iteration".to_owned(),
        |i| format!("Iteration {}", i.name),
    );
    let mut items = Table::new(&name, &["group", "key", "title", "state", "estimate"]);
    for g in &s.groups {
        for t in &g.tickets {
            items.rows.push(vec![
                g.name.to_owned(),
                t.key.clone(),
                t.item.title.clone(),
                t.item.state.to_string(),
                opt(t.item.planning.estimate),
            ]);
        }
    }
    let mut days = Table::new(
        "Burndown and burnup",
        &["day", "remaining", "done", "scope", "ideal"],
    );
    for d in &s.days {
        days.rows.push(vec![
            d.day.to_string(),
            d.remaining.to_string(),
            d.done.to_string(),
            d.scope.to_string(),
            format!("{:.1}", d.ideal),
        ]);
    }
    let mut velocity = Table::new("Velocity", &["iteration", "end", "done"]);
    for v in &s.velocity {
        velocity.rows.push(vec![
            v.iteration.clone(),
            v.end.to_string(),
            v.done.to_string(),
        ]);
    }
    vec![backlog, items, days, velocity]
}

/// Gantt: one row per scheduled item whose id `shown` keeps.
pub fn gantt_tables(s: &Schedule<'_>, shown: impl Fn(&Ticket) -> bool) -> Vec<Table> {
    let mut t = Table::new(
        "Gantt",
        &[
            "key",
            "title",
            "kind",
            "state",
            "start",
            "finish",
            "latest start",
            "latest finish",
            "slack",
            "critical",
            "late by",
            "after",
        ],
    );
    for b in s.bars.iter().filter(|b| shown(b.ticket)) {
        let x = b.ticket;
        t.rows.push(vec![
            x.key.clone(),
            x.item.title.clone(),
            x.item.kind.to_string(),
            x.item.state.to_string(),
            b.start.to_string(),
            b.finish.to_string(),
            b.latest_start.to_string(),
            b.latest_finish.to_string(),
            b.slack.to_string(),
            if b.critical { "yes" } else { "no" }.to_owned(),
            opt(b.late_by),
            b.depends_on
                .iter()
                .map(|&i| s.bars[i].ticket.key.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        ]);
    }
    vec![t]
}

/// The to-do list (v7 behaviour 116): done, key, title, due, assignee and the row's bar of the
/// schedule.
pub fn todo_tables(rows: &[super::todo::Row<'_>], s: &Schedule<'_>) -> Vec<Table> {
    let mut t = Table::new(
        "To do",
        &[
            "done", "key", "title", "due", "assignee", "start", "finish", "late by",
        ],
    );
    for r in rows {
        let x = r.ticket;
        let bar = s.bars.iter().find(|b| b.ticket.item.id == x.item.id);
        t.rows.push(vec![
            if r.done { "yes" } else { "no" }.to_owned(),
            x.key.clone(),
            x.item.title.clone(),
            x.item
                .planning
                .due
                .map(|d| d.to_string())
                .unwrap_or_default(),
            x.item
                .assignee
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            bar.map(|b| b.start.to_string()).unwrap_or_default(),
            bar.map(|b| b.finish.to_string()).unwrap_or_default(),
            opt(bar.and_then(|b| b.late_by)),
        ]);
    }
    vec![t]
}

/// Eisenhower: one row per card with its quadrant.
pub fn matrix_tables(m: &[(Quadrant, Vec<&Ticket>)]) -> Vec<Table> {
    let mut t = Table::new(
        "Eisenhower",
        &["quadrant", "key", "title", "priority", "due", "urgent"],
    );
    for (q, cards) in m {
        for c in cards {
            t.rows.push(vec![
                q.label().to_owned(),
                c.key.clone(),
                c.item.title.clone(),
                c.item.priority.to_string(),
                opt(c.item.planning.due),
                if c.item.planning.urgent { "yes" } else { "" }.to_owned(),
            ]);
        }
    }
    vec![t]
}

/// Flow: the day and one column per state.
pub fn flow_tables(c: &Cfd) -> Vec<Table> {
    let mut headers = vec!["day".to_owned()];
    headers.extend(c.states.iter().map(ToString::to_string));
    let mut t = Table {
        name: "Cumulative flow".into(),
        headers,
        rows: Vec::new(),
    };
    for d in &c.days {
        let mut row = vec![d.day.to_string()];
        row.extend(d.counts.iter().map(ToString::to_string));
        t.rows.push(row);
    }
    vec![t]
}

/// A value of the cockpit as text: numbers and strings as they are, lists by their length,
/// objects as `key value` pairs.
fn plain(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => format!("{} items", a.len()),
        Value::Object(o) => o
            .iter()
            .filter(|(_, x)| !x.is_object() && !x.is_array())
            .map(|(k, x)| format!("{k} {}", plain(x)))
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    }
}

/// The portfolio's tables (`SPEC-0351` v6 behaviour 41): a row per project with its values and
/// hint count, folder names only, and the empty values with their reasons.
pub fn portfolio_tables(answer: &Value) -> Vec<Table> {
    let keys: Vec<String> = answer["values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let mut headers = vec!["project".to_owned()];
    headers.extend(keys.iter().cloned());
    headers.push("hints".to_owned());
    let mut rows = Table {
        name: "Portfolio".into(),
        headers,
        rows: Vec::new(),
    };
    let mut empty = Table::new("Empty values", &["project", "value", "reason"]);
    for r in answer["rows"].as_array().into_iter().flatten() {
        let project = plain(&r["project"]);
        let mut line = vec![project.clone()];
        line.extend(keys.iter().map(|k| plain(&r["values"][k])));
        line.push(plain(&r["hints"]));
        rows.rows.push(line);
        if let Some(m) = r["missing"].as_str() {
            empty
                .rows
                .push(vec![project.clone(), String::new(), m.to_owned()]);
        }
        for (k, why) in r["reasons"].as_object().into_iter().flatten() {
            empty
                .rows
                .push(vec![project.clone(), k.clone(), plain(why)]);
        }
    }
    vec![rows, empty]
}

/// The project cockpit (`SPEC-0351` v4 behaviour 27) from its answer: values, hints, tiles without
/// enough data and the weekly series. Sources are left out: their paths name the user's folders.
pub fn cockpit_tables(answer: &Value) -> Vec<Table> {
    let tiles = answer["tiles"].as_array().cloned().unwrap_or_default();
    let mut values = Table::new("Values", &["tile", "value", "the value", "definition"]);
    let mut lacking = Table::new("Not enough data", &["tile", "reason"]);
    let mut series = Table::new("Series", &["tile", "series", "week", "value"]);
    for t in &tiles {
        let id = t["id"].as_str().unwrap_or_default();
        if t["status"].as_str() == Some("not_enough_data") {
            lacking.rows.push(vec![id.to_owned(), plain(&t["reason"])]);
        }
        let definitions = t["definition"].as_object();
        if let Some(vs) = t["values"].as_object() {
            for (k, v) in vs {
                if k.ends_with("_note") {
                    continue;
                }
                let def = definitions
                    .and_then(|d| d.get(k))
                    .map(plain)
                    .unwrap_or_default();
                values
                    .rows
                    .push(vec![id.to_owned(), k.clone(), plain(v), def]);
            }
        }
        for point in t["series"].as_array().into_iter().flatten() {
            let week = point["week_start"]
                .as_u64()
                .map(|s| Day::of_secs(s).to_string())
                .unwrap_or_default();
            for (name, v) in point.as_object().into_iter().flatten() {
                if name != "week_start" && !v.is_object() && !v.is_array() {
                    series
                        .rows
                        .push(vec![id.to_owned(), name.clone(), week.clone(), plain(v)]);
                }
            }
        }
    }
    let mut hints = Table::new(
        "Hints",
        &["tile", "value", "the value", "threshold", "sentence"],
    );
    for h in answer["hints"].as_array().into_iter().flatten() {
        hints.rows.push(vec![
            plain(&h["tile"]),
            plain(&h["value"]),
            plain(&h["actual"]),
            format!("{} {}", plain(&h["bound"]), plain(&h["threshold"])),
            plain(&h["text"]),
        ]);
    }
    let mut out = vec![values, hints, lacking];
    if !series.rows.is_empty() {
        out.push(series);
    }
    out
}
