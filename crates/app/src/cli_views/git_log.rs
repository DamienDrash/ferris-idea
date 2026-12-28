//! The Git log with its graph (`SPEC-0366` v5 behaviour 24).

use ferris_idea_core::scheduler::zone;
use ferris_idea_workbench::git_graph::{self, Edge, GraphRow};
use serde::Deserialize;
use serde_json::Value;

use super::say;
use crate::cli_draw::{Look, NOTE, PLAIN, Row, count, fit, head, line, width};

#[derive(Deserialize)]
pub(super) struct Commit {
    id: String,
    short_id: String,
    summary: String,
    author: String,
    time: i64,
    #[serde(default)]
    parents: Vec<String>,
}

/// Seconds the person's clock is ahead of UTC at `time`; none where the system has no zone file.
fn local(time: i64) -> i64 {
    static ZONE: std::sync::OnceLock<Option<zone::Zone>> = std::sync::OnceLock::new();
    let zone = ZONE.get_or_init(|| zone::parse(&std::fs::read("/etc/localtime").ok()?).ok());
    zone.as_ref().map_or(0, |z| z.offset_at(time).into())
}

pub(super) fn draw(commits: &[Commit], args: &Value, look: &Look, out: &mut String) {
    let when = |c: &Commit| {
        let t = c.time + local(c.time);
        let minutes = t.div_euclid(60).rem_euclid(24 * 60);
        let day = ferris_idea_core::context_pack::date(t);
        (day, format!("{:02}:{:02}", minutes / 60, minutes % 60))
    };
    let of = match (args["branch"].as_str(), args["all"].as_bool()) {
        (Some(b), _) => b,
        (None, Some(true)) => "all branches",
        _ => "HEAD",
    };
    if look.linear {
        say(
            out,
            &format!("Git log of {of}: {}.", count(commits.len(), "commit")),
        );
        for c in commits {
            let merge = if c.parents.len() > 1 { "merge, " } else { "" };
            let day = when(c).0;
            say(
                out,
                &format!("{}, {merge}{day}, {}: {}", c.short_id, c.author, c.summary),
            );
        }
        return;
    }
    let page = look.page();
    let found = Row::default().text(&count(commits.len(), "commit"), PLAIN);
    head("Git log", of, found, look, out);
    // A filter leaves commits out: lines between the rest would claim what is not so.
    let filtered = ["author", "since", "until", "paths", "text"]
        .iter()
        .any(|k| !args[*k].is_null());
    let rows = if filtered {
        vec![GraphRow::default(); commits.len()]
    } else {
        git_graph::layout(
            commits
                .iter()
                .map(|c| (c.id.as_str(), c.parents.iter().map(String::as_str))),
        )
    };
    let lanes = rows.iter().map(GraphRow::width).max().unwrap_or(1);
    let shown = lanes.min(page / 8);
    let wide = page >= 100;
    let longest = commits.iter().map(|c| width(&line(&c.author))).max();
    let author = longest.unwrap_or(0).min(if wide { 24 } else { 14 });
    let date = if wide { 16 } else { 10 };
    for (c, g) in commits.iter().zip(&rows) {
        if let Some(joint) = joint(&g.up, lanes) {
            lines(Row::default(), &joint, shown).print(look, out);
        }
        let mut dots = vec![(' ', PLAIN); lanes * 2];
        for e in g.up.iter().chain(&g.down).filter(|e| e.from == e.to) {
            dots[e.from * 2] = ('│', lane_style(e.color));
        }
        dots[g.lane * 2] = ('●', lane_style(g.color));
        let (day, clock) = when(c);
        let at = shown * 2 + 9;
        let room = page - at - author - date - 4;
        let date = if wide { format!("{day} {clock}") } else { day };
        lines(Row::default(), &dots, shown)
            .to(shown * 2)
            .text(&fit(&line(&c.short_id), 8), NOTE)
            .to(at)
            .text(&fit(&line(&c.summary), room), PLAIN)
            .to(at + room + 2)
            .text(&fit(&line(&c.author), author), PLAIN)
            .right(page, Row::default().text(&date, PLAIN))
            .print(look, out);
        if let Some(joint) = joint(&g.down, lanes) {
            lines(Row::default(), &joint, shown).print(look, out);
        }
    }
}

fn lane_style(color: usize) -> &'static str {
    ["36", "35", "33", "34", "32"][color % 5]
}

/// Appends the first `shown` lanes of a graph row, `…` where it goes on.
fn lines(mut row: Row, cells: &[(char, &'static str)], shown: usize) -> Row {
    let more = cells.iter().skip(shown * 2 - 1).any(|(c, _)| *c != ' ');
    for (c, style) in cells.iter().take(shown * 2 - 1) {
        row = row.text(c.encode_utf8(&mut [0; 4]), style);
    }
    if more { row.text("…", PLAIN) } else { row }
}

/// The row in which lines change lanes, or `None` when all go straight. A line that only crosses
/// keeps its `│`, so it does not look joined.
fn joint(edges: &[Edge], lanes: usize) -> Option<Vec<(char, &'static str)>> {
    const UP: u8 = 1;
    const DOWN: u8 = 2;
    const LEFT: u8 = 4;
    const RIGHT: u8 = 8;
    const UD: u8 = UP | DOWN;
    if edges.iter().all(|e| e.from == e.to) {
        return None;
    }
    let mut ways = vec![(0u8, 0); lanes];
    let mut across = vec![None; lanes * 2];
    for e in edges {
        if e.from == e.to {
            ways[e.from].0 |= UD;
            ways[e.from].1 = e.color;
            continue;
        }
        let (start, end) = if e.to > e.from {
            (RIGHT, LEFT)
        } else {
            (LEFT, RIGHT)
        };
        ways[e.from].0 |= UP | start;
        ways[e.to].0 |= DOWN | end;
        for lane in [e.from, e.to] {
            if ways[lane].0 & UD != UD {
                ways[lane].1 = e.color;
            }
        }
        for cell in &mut across[e.from.min(e.to) * 2 + 1..e.from.max(e.to) * 2] {
            *cell = Some(e.color);
        }
    }
    let cells = across.iter().enumerate().map(|(i, over)| {
        let (mut way, color) = if i % 2 == 0 { ways[i / 2] } else { (0, 0) };
        if way == 0 {
            return over.map_or((' ', PLAIN), |c| ('─', lane_style(c)));
        }
        if way != UD && over.is_some() {
            way |= LEFT | RIGHT;
        }
        let c = match (way & UD, way & LEFT != 0, way & RIGHT != 0) {
            (UD, false, false) => '│',
            (UD, false, true) => '├',
            (UD, true, false) => '┤',
            (UD, true, true) => '┼',
            (UP, true, false) => '╯',
            (UP, false, _) => '╰',
            (UP, true, true) => '┴',
            (_, true, false) => '╮',
            (_, true, true) => '┬',
            (_, false, _) => '╭',
        };
        (c, lane_style(color))
    });
    Some(cells.collect())
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::json;

    use super::*;
    use crate::cli_views::tests::look;

    fn commit(id: &str, parents: &[&str], summary: &str) -> Value {
        json!({"id": id, "short_id": id, "summary": summary, "author": "Ada", "email": "a@example.invalid",
               "time": 1_766_836_800, "parents": parents})
    }

    pub(crate) fn sample() -> Value {
        json!([
            commit("aaaaaaa", &["bbbbbbb", "ccccccc"], "Merge the discount"),
            commit("ccccccc", &["ddddddd"], "Round the discount"),
            commit("bbbbbbb", &["ddddddd"], "Rename the cart"),
            commit("ddddddd", &[], "First"),
        ])
    }

    /// AK-22: lanes part and join in rows of their own; a filtered log draws no lines.
    #[test]
    fn the_log_has_its_graph() {
        let shown = drawn(&json!({}));
        let graph: Vec<String> = shown
            .lines()
            .skip(2)
            .map(|l| l.chars().take(12).collect::<String>().trim_end().to_owned())
            .collect();
        assert_eq!(
            graph,
            [
                "●   aaaaaaa",
                "├─╮",
                "│ ● ccccccc",
                "● │ bbbbbbb",
                "├─╯",
                "●   ddddddd"
            ],
            "{shown}"
        );
        assert!(shown.starts_with("Git log › HEAD"), "{shown}");
        assert!(
            shown.contains("Merge the discount") && shown.contains("  Ada  2025-12-27"),
            "{shown}"
        );
        let some = drawn(&json!({"text": "x"}));
        assert!(!some.contains(['│', '├', '╯']), "{some}");
        // A line that crosses others is not joined to them.
        let edge = |from, to| Edge { from, to, color: 0 };
        let row = |edges: &[Edge], lanes| -> String {
            let cells = joint(edges, lanes).unwrap();
            cells
                .iter()
                .map(|(c, _)| *c)
                .collect::<String>()
                .trim_end()
                .to_owned()
        };
        assert_eq!(row(&[edge(0, 0), edge(1, 1), edge(0, 2)], 3), "├─│─╮");
        assert_eq!(row(&[edge(0, 0), edge(1, 0), edge(2, 0)], 3), "├─┴─╯");
        assert_eq!(row(&[edge(0, 0), edge(1, 1), edge(1, 0)], 2), "├─┤");
    }

    fn drawn(args: &Value) -> String {
        let mut out = String::new();
        let commits: Vec<Commit> = serde_json::from_value(sample()).unwrap();
        draw(&commits, args, &look(80), &mut out);
        out
    }
}
