//! Database rows as a table (`SPEC-0366` v6 behaviour 24).

use serde::Deserialize;
use serde_json::Value;

use super::{read, say};
use crate::cli_draw::{ACCENT, BAD, HEAD, Look, PLAIN, Row, count, fit, head, line, width};

/// The narrowest a table column is cut to.
const NARROW: usize = 8;

#[derive(Deserialize)]
pub(super) struct Rows {
    columns: Vec<String>,
    rows: Vec<Vec<Option<String>>>,
}

/// One result with its rows, `total` when there are more than these.
pub(super) fn result(
    what: &str,
    of: &str,
    r: &Rows,
    total: Option<u64>,
    look: &Look,
    out: &mut String,
) {
    let shown = r.rows.len();
    let found = match total {
        Some(total) if total > shown as u64 => format!("{shown} of {total} rows"),
        _ => count(shown, "row"),
    };
    if look.linear {
        say(out, &format!("{what} {of}: {found}."));
    } else {
        head(what, of, Row::default().text(&found, PLAIN), look, out);
    }
    if table(&r.columns, &r.rows, look, out) {
        out.push('\n');
        say(out, "Some values are cut; --json shows them whole.");
    }
}

pub(super) fn sql(args: &Value, answer: &Value, look: &Look, out: &mut String) -> Option<()> {
    let of = args["connection"].as_str().unwrap_or_default();
    // A script that would change something and was not run: what it needs.
    if answer["applied"] == false {
        for s in answer["statements"].as_array()? {
            let need = s["permission"].as_str().unwrap_or("not known");
            say(out, &format!("Statement {}: needs {need}", s["statement"]));
        }
        say(out, answer["note"].as_str()?);
        return Some(());
    }
    let results = answer["results"].as_array()?;
    for (n, r) in results.iter().enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let which = if results.len() > 1 {
            format!("Result {} of {}", n + 1, results.len())
        } else {
            "Query".to_owned()
        };
        if let Some(rows) = read::<Rows>(r) {
            result(&which, of, &rows, r["row_count"].as_u64(), look, out);
        } else if let Some(changed) = r["update_count"].as_u64() {
            say(
                out,
                &format!("{which}: {} changed", count(changed as usize, "row")),
            );
        } else {
            let state = r["sqlstate"].as_str().map(|s| format!(" (SQLSTATE {s})"));
            let why = format!("{}{}", r["error"].as_str()?, state.unwrap_or_default());
            Row::default()
                .text(&format!("{which}: "), PLAIN)
                .text(
                    if look.linear {
                        "error: "
                    } else {
                        "✗ error  "
                    },
                    BAD,
                )
                .text(&why, PLAIN)
                .print(look, out);
        }
        for notice in r["notices"].as_array().into_iter().flatten() {
            let text = notice
                .as_str()
                .map_or_else(|| notice.to_string(), str::to_owned);
            say(out, &format!("Notice: {text}"));
        }
    }
    match answer["not_run"].as_u64() {
        Some(n) if n > 0 => {
            say(
                out,
                &format!("{} not run after the error", count(n as usize, "statement")),
            );
        }
        _ => {}
    }
    Some(())
}

/// A value of a table: SQL `NULL` differs from the text by its brackets.
fn value(cell: Option<&Option<String>>) -> String {
    match cell {
        Some(Some(text)) => line(text),
        _ => "<null>".to_owned(),
    }
}

/// Rows under their column names. Columns that do not fit are cut, the widest first; when even
/// that is not enough, every row is a list of `name  value`. `true` when a value was cut.
fn table(names: &[String], rows: &[Vec<Option<String>>], look: &Look, out: &mut String) -> bool {
    let names: Vec<String> = names.iter().map(|n| line(n)).collect();
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| (0..names.len()).map(|i| value(r.get(i))).collect())
        .collect();
    if look.linear {
        for (n, row) in cells.iter().enumerate() {
            let pairs: Vec<String> = names
                .iter()
                .zip(row)
                .map(|(k, v)| format!("{k}: {v}"))
                .collect();
            out.push_str(&format!("Row {}. {}\n", n + 1, pairs.join("; ")));
        }
        return false;
    }
    let mut widths: Vec<usize> = (0..names.len())
        .map(|i| {
            let widest = cells.iter().map(|r| width(&r[i])).max().unwrap_or(0);
            widest.max(width(&names[i])).min(look.width)
        })
        .collect();
    let room = look.width.saturating_sub(2 * names.len().saturating_sub(1));
    let mut cut = false;
    while widths.iter().sum::<usize>() > room {
        let Some(widest) = widths.iter_mut().max().filter(|w| **w > NARROW) else {
            let label = names.iter().map(|n| width(n)).max().unwrap_or(0);
            for (n, row) in cells.iter().enumerate() {
                Row::default()
                    .text(&format!("Row {}", n + 1), HEAD)
                    .print(look, out);
                for (name, value) in names.iter().zip(row) {
                    Row::default()
                        .text("  ", PLAIN)
                        .text(name, ACCENT)
                        .to(label + 4)
                        .text(value, PLAIN)
                        .print(look, out);
                }
            }
            return false;
        };
        *widest -= 1;
        cut = true;
    }
    // Numbers stand under each other.
    let number: Vec<bool> = (0..names.len())
        .map(|i| {
            let mut given = rows.iter().filter_map(|r| r.get(i)?.as_deref()).peekable();
            given.peek().is_some() && given.all(|v| v.parse::<f64>().is_ok())
        })
        .collect();
    let print = |row: &[String], style, out: &mut String| {
        let mut shown = Row::default();
        let mut at = 0;
        for (i, text) in row.iter().enumerate() {
            let text = fit(text, widths[i]);
            let indent = if number[i] {
                widths[i] - width(&text)
            } else {
                0
            };
            shown = shown.to(at + indent).text(&text, style);
            at += widths[i] + 2;
        }
        shown.print(look, out);
    };
    print(&names, HEAD, out);
    let rule: Vec<String> = widths.iter().map(|w| "─".repeat(*w)).collect();
    print(&rule, ACCENT, out);
    for row in &cells {
        print(row, PLAIN, out);
    }
    cut
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::{Value, json};

    use crate::cli_views::draw;
    use crate::cli_views::tests::look;

    pub(crate) fn sample() -> Value {
        json!({"results": [
            {"statement": 1, "start": 0, "end": 9, "columns": ["id", "name", "price"], "row_count": 3, "truncated": true,
             "rows": [["1", "Lamp", "60.00"], ["12", null, "7.5"]]},
            {"statement": 2, "start": 10, "end": 19, "update_count": 1},
            {"statement": 3, "start": 20, "end": 29, "error": "no such table: x", "sqlstate": "42S02", "error_offset": 5}],
            "not_run": 2})
    }

    /// AK-24: rows under their names, numbers below each other, `NULL` told apart; too many
    /// columns become one list per row; what was not run is said.
    #[test]
    fn rows_are_a_table() {
        let args = json!({"connection": "shop"});
        let shown = draw("database.run_sql", &args, &sample(), &look(60)).unwrap();
        let rule = "━".repeat(60);
        assert_eq!(
            shown,
            format!(
                "\
Result 1 of 3 › shop                             2 of 3 rows
{rule}
id  name    price
──  ──────  ─────
 1  Lamp    60.00
12  <null>    7.5

Result 2 of 3: 1 row changed

Result 3 of 3: ✗ error  no such table: x (SQLSTATE 42S02)
2 statements not run after the error
"
            ),
            "{shown}"
        );
        let names: Vec<String> = (0..12).map(|n| format!("column{n}")).collect();
        let long = vec!["v".repeat(30); 12];
        let many = json!({"columns": names, "rows": [long], "total_rows": 1});
        let list = draw(
            "database.read_table_data",
            &json!({"table": "t"}),
            &many,
            &look(80),
        )
        .unwrap();
        assert!(
            list.contains(&format!("\n  column3   {}\n", "v".repeat(30))),
            "{list}"
        );
        let two = json!({"columns": ["a", "b"], "rows": [["v".repeat(90), "x"]], "total_rows": 1});
        let cut = draw(
            "database.read_table_data",
            &json!({"table": "t"}),
            &two,
            &look(80),
        )
        .unwrap();
        assert!(
            cut.contains("v…  x\n") && cut.ends_with("--json shows them whole.\n"),
            "{cut}"
        );
        let asked = json!({"applied": false, "connection": "shop", "note": "nothing was run",
                           "statements": [{"statement": 1, "permission": "modify-data", "changes": true}]});
        let asked = draw("database.run_sql", &args, &asked, &look(80)).unwrap();
        assert_eq!(asked, "Statement 1: needs modify-data\nnothing was run\n");
    }
}
