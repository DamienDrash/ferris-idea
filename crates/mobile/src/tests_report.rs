//! The host's test report of a run, flattened for a phone (`SPEC-0326` v5 behaviour 31).

use serde_json::Value;

/// Tests a report lists at most.
pub const MAX_TESTS: usize = 2000;
/// Bytes of a failure message kept.
const MAX_MESSAGE: usize = 4 << 10;

/// The outcome of one test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TestStatus {
    /// Passed.
    Passed,
    /// An assertion failed.
    Failed,
    /// It could not run properly.
    Error,
    /// Skipped or ignored.
    Skipped,
}

/// Counts of a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct TestCounts {
    /// All tests.
    pub tests: u32,
    /// Passed.
    pub passed: u32,
    /// Failed.
    pub failed: u32,
    /// Errors.
    pub errors: u32,
    /// Skipped.
    pub skipped: u32,
}

/// One test of a report.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TestResult {
    /// The suites around it, outermost first, joined with ` › `.
    pub suite: String,
    /// Its name.
    pub name: String,
    /// Its outcome.
    pub status: TestStatus,
    /// How long it took, if the format says.
    pub duration_ms: Option<u64>,
    /// The failure or skip message (at most 4 KiB), else the details' first lines.
    pub message: Option<String>,
}

/// A test run's results.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TestReport {
    /// The counts of the whole report.
    pub counts: TestCounts,
    /// The tests in report order, at most [`MAX_TESTS`].
    pub tests: Vec<TestResult>,
    /// The list was cut.
    pub truncated: bool,
}

fn count(v: &Value) -> u32 {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(u32::MAX)
}

fn cut(text: &str) -> String {
    if text.len() <= MAX_MESSAGE {
        return text.to_owned();
    }
    let mut end = MAX_MESSAGE;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// The report the host sent (`ferris-idea-core`'s `TestReport` as JSON).
pub fn flatten(report: &Value) -> TestReport {
    let t = &report["totals"];
    let mut out = TestReport {
        counts: TestCounts {
            tests: count(&t["tests"]),
            passed: count(&t["passed"]),
            failed: count(&t["failed"]),
            errors: count(&t["errors"]),
            skipped: count(&t["skipped"]),
        },
        tests: Vec::new(),
        truncated: false,
    };
    for suite in report["suites"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        walk(suite, &mut Vec::new(), &mut out);
    }
    out
}

fn walk<'a>(suite: &'a Value, path: &mut Vec<&'a str>, out: &mut TestReport) {
    path.push(suite["name"].as_str().unwrap_or_default());
    for case in suite["tests"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        if out.tests.len() >= MAX_TESTS {
            out.truncated = true;
            break;
        }
        let status = match case["status"].as_str() {
            Some("passed") => TestStatus::Passed,
            Some("failed") => TestStatus::Failed,
            Some("skipped") => TestStatus::Skipped,
            _ => TestStatus::Error,
        };
        let message = case["message"]
            .as_str()
            .filter(|m| !m.trim().is_empty())
            .or_else(|| case["details"].as_str().filter(|d| !d.trim().is_empty()))
            .map(cut);
        out.tests.push(TestResult {
            suite: path
                .iter()
                .filter(|p| !p.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" › "),
            name: case["name"].as_str().unwrap_or_default().to_owned(),
            status,
            duration_ms: case["duration"]
                .as_f64()
                .filter(|d| d.is_finite() && *d >= 0.0)
                .map(|d| (d * 1000.0).round() as u64),
            message,
        });
    }
    for inner in suite["suites"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        walk(inner, path, out);
    }
    path.pop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn suites_are_flattened_with_their_path_and_counts() {
        let report = json!({
            "format": "junit",
            "totals": { "tests": 3, "passed": 1, "failed": 1, "errors": 0, "skipped": 1 },
            "suites": [{
                "name": "outer", "tests": [
                    { "name": "a", "status": "passed", "duration": 0.25 },
                ],
                "suites": [{ "name": "inner", "tests": [
                    { "name": "b", "status": "failed", "message": "expected 1", "details": "trace" },
                    { "name": "c", "status": "skipped", "details": "not now" },
                ], "suites": [] }],
            }],
        });
        let r = flatten(&report);
        assert_eq!(r.counts.tests, 3);
        assert_eq!(r.counts.failed, 1);
        assert_eq!(r.tests.len(), 3);
        assert_eq!(r.tests[0].duration_ms, Some(250));
        assert_eq!(r.tests[1].suite, "outer › inner");
        assert_eq!(r.tests[1].status, TestStatus::Failed);
        assert_eq!(r.tests[1].message.as_deref(), Some("expected 1"));
        assert_eq!(r.tests[2].message.as_deref(), Some("not now"));
        assert!(!r.truncated);
    }

    #[test]
    fn long_lists_and_messages_are_cut() {
        let cases: Vec<Value> = (0..MAX_TESTS + 5)
            .map(|i| json!({ "name": format!("t{i}"), "status": "failed", "message": "é".repeat(3000) }))
            .collect();
        let r = flatten(&json!({ "totals": {}, "suites": [{ "name": "", "tests": cases }] }));
        assert_eq!(r.tests.len(), MAX_TESTS);
        assert!(r.truncated);
        assert!(r.tests[0].message.as_ref().unwrap().len() <= MAX_MESSAGE + 3);
        assert_eq!(r.tests[0].suite, "");
    }
}
