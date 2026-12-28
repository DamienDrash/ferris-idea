//! The answers people read most, drawn (`SPEC-0366` v4 behaviours 22 to 25). Each view reads the
//! JSON the capability answers and says nothing the answer does not hold; an answer of another
//! shape stays JSON.

mod git_log;
mod rows;
mod test_runs;
mod usages;

use serde_json::Value;

use crate::cli_draw::{Look, line};

/// The drawn answer of capability `id` called with `args`, or `None` when it has no view.
pub(crate) fn draw(id: &str, args: &Value, answer: &Value, look: &Look) -> Option<String> {
    let mut out = String::new();
    match id {
        "code.find_usages" => usages::draw(&read(answer)?, look, &mut out),
        "git.log" => git_log::draw(&read::<Vec<_>>(answer)?, args, look, &mut out),
        "execution.parse_test_report" => {
            test_runs::report("report", &read(answer)?, None, look, &mut out)
        }
        "execution.run_configuration" => {
            test_runs::runs(&read::<Vec<_>>(&answer["runs"])?, look, &mut out)
        }
        "database.run_sql" => rows::sql(args, answer, look, &mut out)?,
        "database.read_table_data" => {
            let found = read(answer)?;
            let of = args["table"].as_str().unwrap_or_default();
            rows::result(
                "Table",
                of,
                &found,
                answer["total_rows"].as_u64(),
                look,
                &mut out,
            );
        }
        _ => return None,
    }
    Some(out)
}

fn read<T: serde::de::DeserializeOwned>(v: &Value) -> Option<T> {
    serde_json::from_value(v.clone()).ok()
}

/// One sentence of the linear mode.
fn say(out: &mut String, text: &str) {
    out.push_str(&line(text));
    out.push('\n');
}

#[cfg(test)]
mod tests {
    use ferris_idea_core::terminal_text::clean;
    use serde_json::json;

    use super::*;

    pub(crate) fn look(width: usize) -> Look {
        Look {
            width,
            color: false,
            linear: false,
        }
    }

    /// Everything foreign in the answers, turned hostile.
    fn hostile(v: &Value) -> Value {
        match v {
            Value::String(s) => json!(format!("\u{1B}]0;t\u{7}{s}\r\n\u{202E}\u{9B}2J日本")),
            Value::Array(list) => list.iter().map(hostile).collect(),
            Value::Object(map) => map
                .iter()
                .map(|(k, v)| {
                    let kept = ["id", "status", "format"].contains(&k.as_str()) || k == "parents";
                    (k.clone(), if kept { v.clone() } else { hostile(v) })
                })
                .collect::<serde_json::Map<_, _>>()
                .into(),
            other => other.clone(),
        }
    }

    /// The text without the styles a view may use, which are the terminal's own colors.
    fn without_styles(shown: &str) -> String {
        let mut parts = shown.split("\u{1B}[");
        let mut plain = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let (style, text) = part.split_once('m').expect("a style");
            assert!(
                style
                    .split(';')
                    .all(|n| ["0", "1", "4"].contains(&n) || (31..=36).any(|c| n == c.to_string())),
                "{style}"
            );
            plain.push_str(text);
        }
        plain
    }

    /// AK-19: at every width no line is too long, color only repeats what words and signs say,
    /// and hostile text commands nothing.
    #[test]
    fn views_fit_and_pass_only_clean_text() {
        for (id, answer) in answers() {
            for answer in [answer.clone(), hostile(&answer)] {
                // Messages of a database or a test are wrapped by the terminal.
                let least = if id.starts_with("database.") || id.starts_with("execution.") {
                    80
                } else {
                    40
                };
                for width in [40, 80, 120, 200].into_iter().filter(|w| *w >= least) {
                    let plain = draw(id, &json!({}), &answer, &look(width)).expect(id);
                    let color = Look {
                        color: true,
                        ..look(width)
                    };
                    let color = draw(id, &json!({}), &answer, &color).expect(id);
                    assert_eq!(without_styles(&color), plain, "{id} {width}");
                    assert_eq!(clean(&plain), plain, "{id} {width}");
                    for l in plain.lines() {
                        assert!(crate::cli_draw::width(l) <= width, "{id} {width}: {l}");
                    }
                }
                let linear = Look {
                    linear: true,
                    ..look(80)
                };
                let linear = draw(id, &json!({}), &answer, &linear).expect(id);
                assert!(
                    !linear.contains(['━', '─', '│', '●', '›', '✓', '✗', '\u{1B}']),
                    "{linear}"
                );
                assert!(!linear.contains("  "), "columns in {id}: {linear}");
                assert_eq!(clean(&linear), linear);
            }
        }
        assert_eq!(
            draw("git.log", &json!({}), &json!({"new": "shape"}), &look(80)),
            None
        );
        assert_eq!(draw("git.status", &json!({}), &json!({}), &look(80)), None);
    }

    fn answers() -> Vec<(&'static str, Value)> {
        vec![
            ("code.find_usages", usages::tests::sample()),
            ("git.log", git_log::tests::sample()),
            ("execution.parse_test_report", test_runs::tests::sample()),
            (
                "execution.run_configuration",
                json!({"runs": [test_runs::tests::run(false, Value::Null), test_runs::tests::run(true, test_runs::tests::sample())]}),
            ),
            ("database.run_sql", rows::tests::sample()),
        ]
    }
}
