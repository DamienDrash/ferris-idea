//! Test reports and runs of a configuration (`SPEC-0366` v6 behaviour 24).

use ferris_idea_core::terminal_text::clean;
use ferris_idea_core::{TestCase, TestReport, TestStatus, TestSuite};
use serde::Deserialize;

use super::say;
use crate::cli_draw::{BAD, GOOD, HEAD, Look, NOTE, PLAIN, Row, fit, head, line, width, wrapped};

/// Lines of a failed test's details that are shown.
const DETAILS: usize = 20;

#[derive(Deserialize)]
pub(super) struct Run {
    name: String,
    exit_code: Option<i32>,
    timed_out: bool,
    stopped: bool,
    start_error: Option<String>,
    stdout: String,
    stderr: String,
    millis: u64,
    report: Option<TestReport>,
    report_error: Option<String>,
    success: bool,
}

/// `120 ms`, `1.4 s`.
fn took(seconds: f64) -> String {
    if seconds < 1.0 {
        format!("{:.0} ms", seconds * 1000.0)
    } else {
        format!("{seconds:.1} s")
    }
}

/// The word of an outcome, its sign and its style.
fn state(s: TestStatus) -> (&'static str, &'static str, &'static str) {
    match s {
        TestStatus::Passed => ("passed", "✓", GOOD),
        TestStatus::Failed => ("failed", "✗", BAD),
        TestStatus::Error => ("error", "✗", BAD),
        TestStatus::Skipped => ("skipped", "○", NOTE),
    }
}

fn all<'a>(suite: &'a TestSuite, out: &mut Vec<(&'a str, &'a TestCase)>) {
    out.extend(suite.tests.iter().map(|t| {
        let place = t.class.as_deref().or(suite.file.as_deref());
        (place.unwrap_or(&suite.name), t)
    }));
    suite.suites.iter().for_each(|s| all(s, out));
}

pub(super) fn report(
    name: &str,
    report: &TestReport,
    time: Option<f64>,
    look: &Look,
    out: &mut String,
) {
    let mut list = Vec::new();
    report.suites.iter().for_each(|s| all(s, &mut list));
    let bad = |t: &TestCase| matches!(t.status, TestStatus::Failed | TestStatus::Error);
    list.sort_by_key(|(_, t)| !bad(t));
    let t = report.totals;
    let mut found = Vec::new();
    for (n, s) in [
        (t.failed, TestStatus::Failed),
        (t.errors, TestStatus::Error),
        (t.skipped, TestStatus::Skipped),
        (t.passed, TestStatus::Passed),
    ] {
        if n > 0 {
            let (word, sign, style) = state(s);
            let word = if s == TestStatus::Error && n > 1 {
                "errors"
            } else {
                word
            };
            found.push((sign, format!("{n} {word}"), style));
        }
    }
    if found.is_empty() {
        found.push(("○", "no tests".into(), NOTE));
    }
    if look.linear {
        let mut words: Vec<String> = found.into_iter().map(|(_, w, _)| w).collect();
        words.extend(time.map(took));
        say(out, &format!("Tests of {name}: {}.", words.join(", ")));
    } else {
        let mut right = Row::default();
        for (n, (sign, words, style)) in found.iter().enumerate() {
            let gap = if n > 0 { "  " } else { "" };
            right = right
                .text(gap, PLAIN)
                .text(&format!("{sign} {words}"), style);
        }
        if let Some(time) = time {
            right = right.text(&format!("  {}", took(time)), PLAIN);
        }
        head("Tests", name, right, look, out);
    }
    let page = look.page();
    for (place, t) in list {
        let (word, sign, style) = state(t.status);
        let ran = t.duration.filter(|_| t.status != TestStatus::Skipped);
        let time = ran.map(took).unwrap_or_default();
        if look.linear {
            let time = if time.is_empty() {
                time
            } else {
                format!(", {time}")
            };
            say(out, &format!("{word}: {}, {place}{time}", t.name));
        } else {
            let place = fit(&line(place), page / 3);
            let room = page - 11 - 9 - width(&place) - 2;
            let right = Row::default()
                .text(&place, PLAIN)
                .text(&format!("{time:>9}"), PLAIN);
            Row::default()
                .text(&format!("{sign} {word}"), style)
                .to(11)
                .text(
                    &fit(&line(&t.name), room),
                    if bad(t) { HEAD } else { PLAIN },
                )
                .right(page, right)
                .print(look, out);
        }
        if t.status == TestStatus::Passed {
            continue;
        }
        let message = t.message.as_deref().unwrap_or_default();
        let details = t.details.as_deref().unwrap_or_default();
        // The details mostly repeat the message.
        let whole = if details.contains(message.lines().next().unwrap_or_default()) {
            details.to_owned()
        } else {
            format!("{message}\n{details}")
        };
        let whole = clean(whole.trim_matches('\n'));
        let mut lines: Vec<String> = whole.lines().take(DETAILS).map(line).collect();
        let more = whole.lines().count().saturating_sub(DETAILS);
        if more > 0 {
            lines.push(format!("{more} more lines; --json shows all"));
        }
        for l in &lines {
            if look.linear {
                say(out, l);
            } else {
                for part in wrapped(l, page - 4) {
                    say(out, format!("    {part}").trim_end());
                }
            }
        }
        if bad(t) && !look.linear {
            out.push('\n');
        }
    }
}

pub(super) fn runs(list: &[Run], look: &Look, out: &mut String) {
    for (n, r) in list.iter().enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let time = r.millis as f64 / 1000.0;
        let explained = r
            .report
            .as_ref()
            .is_some_and(|t| r.success || t.totals.failed + t.totals.errors > 0);
        if let Some(report) = &r.report {
            self::report(&r.name, report, Some(time), look, out);
        }
        if explained {
            continue;
        }
        let words = match (r.success, r.timed_out, r.stopped, r.exit_code) {
            (true, ..) => "done".to_owned(),
            (_, true, ..) => "failed: out of time".to_owned(),
            (_, _, true, _) => "stopped".to_owned(),
            (.., Some(code)) => format!("failed: exit code {code}"),
            _ => "failed".to_owned(),
        };
        if look.linear {
            say(out, &format!("Run of {}: {words}, {}.", r.name, took(time)));
        } else {
            let (sign, style) = if r.success {
                ("✓", GOOD)
            } else {
                ("✗", BAD)
            };
            let right = Row::default()
                .text(&format!("{sign} {words}"), style)
                .text(&format!("  {}", took(time)), PLAIN);
            head("Run", &r.name, right, look, out);
        }
        for text in [&r.start_error, &r.report_error].into_iter().flatten() {
            say(out, text);
        }
        for text in [&r.stdout, &r.stderr] {
            let text = clean(text);
            if !text.trim().is_empty() {
                out.push_str(text.trim_end());
                out.push('\n');
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::{Value, json};

    use crate::cli_views::draw;
    use crate::cli_views::tests::look;

    pub(crate) fn sample() -> Value {
        let case = |name: &str, status: &str, seconds: f64, message: Value, details: Value| {
            json!({"name": name, "class": "tests.test_pricing", "status": status, "duration": seconds,
                   "message": message, "details": details, "output": null})
        };
        let totals = json!({"tests": 3, "passed": 1, "failed": 1, "errors": 0, "skipped": 1});
        json!({"format": "junit", "totals": totals, "suites": [{
            "name": "pytest", "duration": 1.4, "suites": [], "output": null, "totals": totals,
            "tests": [
                case("test_empty", "passed", 0.064, Value::Null, Value::Null),
                case("test_total", "failed", 0.12, json!("142.7 instead of 128.52"), json!("line 24\nassert total(lines) == 128.52")),
                case("test_old", "skipped", 0.0, json!("not on this system"), Value::Null)]}]})
    }

    pub(crate) fn run(success: bool, report: Value) -> Value {
        json!({"name": "unit", "exit_code": if success { 0 } else { 101 }, "timed_out": false, "stopped": false,
               "start_error": null, "stdout": "building\nready\n", "stderr": "", "millis": 1400,
               "report": report, "report_error": null, "success": success,
               "stdout_truncated": false, "stderr_truncated": false})
    }

    /// AK-23: failures first with their reason, every state a word; a step without a report
    /// shows its output.
    #[test]
    fn tests_say_what_failed_and_why() {
        let shown = draw(
            "execution.parse_test_report",
            &json!({}),
            &sample(),
            &look(70),
        )
        .unwrap();
        let rule = "━".repeat(70);
        assert_eq!(
            shown,
            format!(
                "\
Tests › report                     ✗ 1 failed  ○ 1 skipped  ✓ 1 passed
{rule}
✗ failed   test_total                      tests.test_pricing   120 ms
    142.7 instead of 128.52
    line 24
    assert total(lines) == 128.52

✓ passed   test_empty                      tests.test_pricing    64 ms
○ skipped  test_old                        tests.test_pricing
    not on this system
"
            ),
            "{shown}"
        );
        let draw = |success, report| {
            let answer = json!({"dry_run": false, "runs": [run(success, report)]});
            draw(
                "execution.run_configuration",
                &json!({}),
                &answer,
                &look(80),
            )
            .unwrap()
        };
        let build = draw(false, Value::Null);
        assert!(build.contains("✗ failed: exit code 101  1.4 s"), "{build}");
        assert!(build.ends_with("\nbuilding\nready\n"), "{build}");
        let with_report = draw(false, sample());
        assert!(!with_report.contains("building"), "{with_report}");
        // The report blames no test, so the output has to say why the run failed.
        let mut good = sample();
        good["totals"]["failed"] = json!(0);
        assert!(draw(false, good).contains("building"));
        // What a dry run would do is no result.
        let plan = json!({"dry_run": true, "would_run": []});
        assert_eq!(
            crate::cli_views::draw("execution.run_configuration", &json!({}), &plan, &look(80)),
            None
        );
    }
}
