//! The result of a failed test behind the line of its declaration (`SPEC-0088` v6 behaviour 14): which tests
//! a report names, where they are declared, and what stands there until the test passes.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ferris_idea_core::{TestCase, TestReport, TestStatus, TestSuite};
use ferris_idea_i18n::t;
use ferris_idea_languages::jvm::{MarkerKind, RunMarker};
use gpui::Context;

use super::WorkbenchView;
use crate::sql_editor_model::{LineNote, NoteKind};
use crate::test_tree_model::module_file;

/// The source of the notes in the editor.
pub(crate) const SOURCE: &str = "tests";
/// Failures of one report that get a note; a run that fails as a whole needs no more.
const MOST: usize = 200;
/// Characters of a reason that are shown.
const LONGEST: usize = 120;

/// A test as its report names it, the same in every run of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum TestId {
    /// Jest and Vitest: the file as the report names it and the names below it, joined by spaces.
    Script { file: String, name: String },
    /// JUnit XML: the class with its package or module, and the test without parameters.
    Method { class: String, name: String },
}

impl TestId {
    fn of(case: &TestCase, suites: &[&TestSuite]) -> Option<Self> {
        if let Some(k) = suites.iter().rposition(|s| s.file.is_some()) {
            let mut names: Vec<&str> = suites[k + 1..].iter().map(|s| s.name.as_str()).collect();
            names.push(&case.name);
            return Some(Self::Script {
                file: suites[k].file.clone()?,
                name: names.join(" "),
            });
        }
        let name = case.name.split(['[', '(']).next().unwrap_or(&case.name);
        Some(Self::Method {
            class: case.class.clone()?,
            name: name.to_owned(),
        })
    }

    /// The file that declares it, below `root`.
    fn file(&self, root: &Path) -> Option<PathBuf> {
        match self {
            Self::Script { file, .. } => {
                let file = PathBuf::from(file);
                // Runners name the real folder, the project may be open through a link.
                let real = root.canonicalize().ok();
                let below = (real.as_deref().and_then(|r| file.strip_prefix(r).ok()))
                    .or_else(|| file.strip_prefix(root).ok())
                    .or_else(|| file.is_relative().then_some(file.as_path()))?;
                Some(root.join(below)).filter(|f| f.is_file())
            }
            Self::Method { class, .. } => {
                let parts: Vec<&str> = class.split('.').collect();
                let first = (parts.iter())
                    .position(|p| p.starts_with(char::is_uppercase))
                    .unwrap_or(parts.len());
                let mut files = Vec::new();
                if first > 0 {
                    files.push(format!("{}.py", parts[..first].join("/")));
                }
                // `shop.CartTest$Full` stands in `shop/CartTest.java`.
                if let Some(outer) = parts.get(first).and_then(|c| c.split('$').next()) {
                    let stem = [&parts[..first], &[outer]].concat().join("/");
                    files.extend(["java", "kt"].map(|end| format!("{stem}.{end}")));
                }
                files.iter().find_map(|f| module_file(root, Path::new(f)))
            }
        }
    }

    /// The line of its declaration among the ▶ markers of its file.
    fn line(&self, markers: &[RunMarker]) -> Option<usize> {
        let found = match self {
            Self::Script { name, .. } => markers
                .iter()
                .find(|m| m.kind == MarkerKind::TestMethod && m.class == *name),
            Self::Method { class, name } => {
                let own = class.rsplit(['.', '$']).next().unwrap_or("");
                // A test of a Python module is in no class.
                let own = if own.starts_with(char::is_lowercase) {
                    ""
                } else {
                    own
                };
                markers
                    .iter()
                    .find(|m| m.method.as_deref() == Some(name) && m.class == own)
            }
        };
        found.map(|m| m.line)
    }
}

/// A test whose last result is a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FailedTest {
    id: TestId,
    file: PathBuf,
    /// The first line of what the runner said.
    reason: String,
}

/// The tests that ran and those of them that failed, each once; what was skipped keeps its last result.
fn results(report: &TestReport) -> (HashSet<TestId>, Vec<(TestId, String)>) {
    fn walk<'a>(
        suites: &'a [TestSuite],
        above: &mut Vec<&'a TestSuite>,
        ran: &mut HashSet<TestId>,
        failed: &mut Vec<(TestId, String)>,
    ) {
        for s in suites {
            above.push(s);
            for case in &s.tests {
                if case.status == TestStatus::Skipped {
                    continue;
                }
                let Some(id) = TestId::of(case, above) else {
                    continue;
                };
                // One case of a test with parameters is enough.
                if case.status != TestStatus::Passed && !failed.iter().any(|(f, _)| *f == id) {
                    failed.push((id.clone(), reason(case)));
                }
                ran.insert(id);
            }
            walk(&s.suites, above, ran, failed);
            above.pop();
        }
    }
    let (mut ran, mut failed) = (HashSet::new(), Vec::new());
    walk(&report.suites, &mut Vec::new(), &mut ran, &mut failed);
    failed.truncate(MOST);
    (ran, failed)
}

/// Why it failed, in one line: Jest's expected and received value, else the first line of the message.
fn reason(case: &TestCase) -> String {
    let said = [case.message.as_deref(), case.details.as_deref()];
    let lines = || {
        said.into_iter()
            .flatten()
            .flat_map(str::lines)
            .map(|l| plain(&ferris_idea_core::build_errors::strip_ansi(l)))
            .filter(|l| !l.is_empty())
    };
    let starting = |word: &str| lines().find(|l| l.starts_with(word));
    let line = match (starting("Expected"), starting("Received")) {
        (Some(e), Some(r)) => format!("{e} · {r}"),
        _ => lines().next().unwrap_or_default(),
    };
    if line.chars().count() <= LONGEST {
        return line;
    }
    line.chars().take(LONGEST - 1).chain(['…']).collect()
}

/// `text` without signs that are not seen or change how the line around it reads.
fn plain(text: &str) -> String {
    let turns = |c: char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let shown: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !turns(*c))
        .collect();
    shown.trim().to_owned()
}

/// The notes of `failed` in a file with these ▶ markers, one for each line.
fn notes(failed: &[&FailedTest], markers: &[RunMarker]) -> Vec<LineNote> {
    let mut all: Vec<LineNote> = Vec::new();
    for f in failed {
        let Some(line) = f.id.line(markers) else {
            continue;
        };
        if all.iter().any(|n| n.line == line) {
            continue;
        }
        let text = if f.reason.is_empty() {
            t!("test-failed-here")
        } else {
            t!("test-failed-because", reason = f.reason.clone())
        };
        all.push(LineNote {
            first: line,
            last: line,
            line,
            text: format!("✖ {text}"),
            kind: NoteKind::Error,
        });
    }
    all
}

impl WorkbenchView {
    /// A run finished with `report`: the tests that failed get a note, those that passed lose theirs.
    pub(super) fn take_test_results(&mut self, report: TestReport, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let task = cx.background_executor().spawn(async move {
            let (ran, failed) = results(&report);
            let mut files = std::collections::HashMap::new();
            let failed: Vec<FailedTest> = failed
                .into_iter()
                .filter_map(|(id, reason)| {
                    // One search for each class or file: it may go through the whole project.
                    let key = match &id {
                        TestId::Script { file, .. } => file.clone(),
                        TestId::Method { class, .. } => class.clone(),
                    };
                    let file = files.entry(key).or_insert_with(|| id.file(&root));
                    file.clone().map(|file| FailedTest { id, file, reason })
                })
                .collect();
            (ran, failed)
        });
        cx.spawn(async move |this, cx| {
            let (ran, failed) = task.await;
            let _ = this.update(cx, |this, cx| {
                let mut files: HashSet<PathBuf> = failed.iter().map(|f| f.file.clone()).collect();
                this.failed_tests.retain(|f| {
                    let again = ran.contains(&f.id);
                    if again {
                        files.insert(f.file.clone());
                    }
                    !again
                });
                this.failed_tests.extend(failed);
                for file in files {
                    this.show_failed_tests(&file, cx);
                }
            });
        })
        .detach();
    }

    /// Puts the notes of `path` on the lines of the ▶ markers found last.
    pub(super) fn show_failed_tests(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(markers) = self.run_marker_info.get(path) else {
            return;
        };
        let failed: Vec<&FailedTest> =
            (self.failed_tests.iter().filter(|f| f.file == path)).collect();
        let notes = notes(&failed, markers);
        for e in self.views_of(path) {
            e.update(cx, |e, cx| e.set_line_notes(SOURCE, notes.clone(), cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::{ReportFormat, parse_report};

    fn junit(cases: &str) -> TestReport {
        let text = format!("<testsuites><testsuite name=\"s\">{cases}</testsuite></testsuites>");
        parse_report(&text, Some(ReportFormat::Junit)).unwrap()
    }

    /// SPEC-0088 AK-11 without a window: one entry for each test, skipped ones not among them.
    #[test]
    fn what_ran_and_what_failed() {
        let (ran, failed) = results(&junit(
            r#"<testcase classname="shop.CartTest" name="adds()"/>
<testcase classname="shop.CartTest" name="each(int)[1]"><failure message="one"/></testcase>
<testcase classname="shop.CartTest" name="each(int)[2]"><failure message="two"/></testcase>
<testcase classname="shop.CartTest" name="later()"><skipped/></testcase>"#,
        ));
        assert_eq!(ran.len(), 2);
        let each = TestId::Method {
            class: "shop.CartTest".into(),
            name: "each".into(),
        };
        assert_eq!(failed, [(each, "one".to_owned())]);
    }

    #[test]
    fn the_reason_is_one_plain_line() {
        let case = |message: &str, details: &str| TestCase {
            name: "t".into(),
            class: None,
            status: TestStatus::Failed,
            duration: None,
            message: Some(message.into()),
            details: Some(details.into()),
            output: None,
        };
        let jest = "Error: \u{1b}[2mexpect(\u{1b}[22mreceived).toBe(expected)";
        let more = format!("{jest}\n\nExpected: \u{1b}[32m2\u{1b}[39m\nReceived: 1\n  at x");
        assert_eq!(reason(&case(jest, &more)), "Expected: 2 · Received: 1");
        assert_eq!(
            reason(&case("\n assert 1 == 2\n + where", "")),
            "assert 1 == 2"
        );
        assert_eq!(reason(&case("a\u{202e}b\tc", "")), "ab c");
        assert_eq!(reason(&case("", "")), "");
        let long = reason(&case(&"ä".repeat(500), ""));
        assert_eq!((long.chars().count(), long.ends_with('…')), (LONGEST, true));
    }

    /// The line comes from the markers of the file: Java, pytest, Vitest.
    #[test]
    fn the_line_of_a_failed_test() {
        use ferris_idea_languages::{js_tests, jvm, test_markers};
        let java = "package shop;\nimport org.junit.jupiter.api.*;\nclass CartTest {\n  @Test void adds() {}\n  @Nested class Full {\n    @Test void adds() {}\n  }\n}\n";
        let java = jvm::run_markers(jvm::Jvm::Java, java);
        let method = |class: &str, name: &str| TestId::Method {
            class: class.into(),
            name: name.into(),
        };
        assert_eq!(method("shop.CartTest", "adds").line(&java), Some(3));
        // A nested class has no ▶, so its test has no line, and not that of its namesake.
        assert_eq!(method("shop.CartTest$Full", "adds").line(&java), None);
        assert_eq!(method("shop.CartTest", "gone").line(&java), None);
        let py =
            "def test_a():\n    pass\n\nclass TestCart:\n    def test_a(self):\n        pass\n";
        let py = test_markers::markers("test_calc.py", py);
        assert_eq!(method("tests.test_calc", "test_a").line(&py), Some(0));
        assert_eq!(
            method("tests.test_calc.TestCart", "test_a").line(&py),
            Some(4)
        );
        let js = "describe(\"sum\", () => {\n  it(\"adds\", () => {});\n});\n";
        let js = js_tests::markers("sum.test.js", js);
        let id = TestId::Script {
            file: "sum.test.js".into(),
            name: "sum adds".into(),
        };
        assert_eq!(id.line(&js), Some(1));
    }
}
