//! Attachments from the tool windows for the AI chat (`SPEC-0313` behaviour 3), free of the UI
//! toolkit: failed tests of a report, the problems of a file, the working tree's Git diff.

use std::path::Path;

use ferris_idea_ai::live::FailedTest;
use ferris_idea_core::{TestReport, TestStatus, TestSuite};

use crate::problems_model::Located;

/// The failed and erroneous tests of `report`, suites joined with ` › `.
pub fn failed_tests(report: &TestReport) -> Vec<FailedTest> {
    fn walk(suite: &TestSuite, prefix: &str, out: &mut Vec<FailedTest>) {
        let here = if prefix.is_empty() {
            suite.name.clone()
        } else if suite.name.is_empty() {
            prefix.to_owned()
        } else {
            format!("{prefix} › {}", suite.name)
        };
        for t in &suite.tests {
            if matches!(t.status, TestStatus::Failed | TestStatus::Error) {
                let details = [&t.details, &t.output]
                    .into_iter()
                    .flatten()
                    .map(|s| s.trim_end())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                out.push(FailedTest {
                    name: if here.is_empty() {
                        t.name.clone()
                    } else {
                        format!("{here} › {}", t.name)
                    },
                    message: t.message.clone().unwrap_or_default(),
                    details,
                });
            }
        }
        for s in &suite.suites {
            walk(s, &here, out);
        }
    }
    let mut out = Vec::new();
    for s in &report.suites {
        walk(s, "", &mut out);
    }
    out
}

/// The text of problems: `file:line:column: severity: message` per problem, 1-based, with the
/// path relative to `root`.
pub fn problems_text(problems: &[Located], root: &Path) -> String {
    problems
        .iter()
        .map(|p| {
            let path = p.path.strip_prefix(root).unwrap_or(&p.path);
            let severity = match p.severity {
                crate::diagnostics_model::Severity::Error => "error",
                crate::diagnostics_model::Severity::Warning => "warning",
                crate::diagnostics_model::Severity::Weak => "info",
            };
            format!(
                "{}:{}:{}: {severity}: {}",
                path.display(),
                p.line + 1,
                p.column + 1,
                p.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// [`git_diff`] of a project in safe mode: read without the `git` executable, which could start
/// programs the repository names (`SPEC-0278` v6 behaviour 5a).
fn read_diff(root: &Path) -> Option<(String, usize)> {
    use ferris_idea_vcs::ChangeKind;
    let repo = ferris_idea_vcs::Repo::discover(root).ok()?;
    let status = repo.status().ok()?;
    let (new, changed): (Vec<_>, Vec<_>) = status
        .iter()
        .partition(|s| s.staged.is_none() && s.unstaged == Some(ChangeKind::Added));
    let mut parts = Vec::new();
    for s in changed {
        let hunks = repo
            .diff_file(&s.path)
            .map(|d| d.hunks.join("\n"))
            .unwrap_or_default();
        // not-shown: for the model
        parts.push(format!("diff --git a/{0} b/{0}\n{hunks}", s.path));
    }
    if !new.is_empty() {
        let names: Vec<&str> = new.iter().map(|s| s.path.as_str()).collect();
        // not-shown: for the model
        parts.push(format!("Untracked files:\n{}", names.join("\n")));
    }
    Some((parts.join("\n\n"), status.len()))
}

/// The working tree's diff against `HEAD` (staged and unstaged changes of tracked files) and the
/// untracked files, with the number of files; `None` outside a repository.
pub fn git_diff(root: &Path) -> Option<(String, usize)> {
    if !ferris_idea_core::trust::allows_project_code(root) {
        return read_diff(root);
    }
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    git(&["rev-parse", "--is-inside-work-tree"])?;
    // A repository without commits has no HEAD: everything is new.
    let diff = git(&["diff", "HEAD", "--no-color", "--no-ext-diff"])
        .or_else(|| git(&["diff", "--cached", "--no-color", "--no-ext-diff"]))
        .unwrap_or_default();
    let untracked = git(&["ls-files", "--others", "--exclude-standard"]).unwrap_or_default();
    let mut files = diff
        .lines()
        .filter(|l| l.starts_with("diff --git "))
        .count();
    let mut text = diff.trim_end().to_owned();
    let new: Vec<&str> = untracked.lines().filter(|l| !l.is_empty()).collect();
    if !new.is_empty() {
        files += new.len();
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        // not-shown: for the model
        text.push_str("Untracked files:\n");
        text.push_str(&new.join("\n"));
    }
    Some((text, files))
}

/// The most lines a symbol's declaration takes (`SPEC-0313` v3 behaviour 11).
pub const DECLARATION_LINES: usize = 400;

/// The 0-based lines of the declaration that starts at `line` of `text`: up to the brace closing
/// the first one opened on or after it (braces inside string literals are not counted), or, for
/// code without braces, the lines below indented deeper; at most [`DECLARATION_LINES`].
pub fn declaration_lines(text: &str, line: usize) -> std::ops::Range<usize> {
    let lines: Vec<&str> = text.lines().collect();
    if line >= lines.len() {
        return line..line;
    }
    let cap = (line + DECLARATION_LINES).min(lines.len());
    let indent = |l: &str| l.len() - l.trim_start().len();
    // Braces: count them outside string literals, from the declaration's line on.
    let mut depth = 0i32;
    let mut opened = false;
    for (i, l) in lines.iter().enumerate().take(cap).skip(line) {
        let chars: Vec<char> = l.chars().collect();
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut k = 0;
        while k < chars.len() {
            let ch = chars[k];
            match quote {
                Some(q) => {
                    if escaped {
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == q {
                        quote = None;
                    }
                }
                None => match ch {
                    '"' | '`' => quote = Some(ch),
                    // A character literal (`'}'`, `'\\''`); a lone `'` (a Rust lifetime, an
                    // apostrophe) opens nothing.
                    '\'' if chars.get(k + 2) == Some(&'\'') => k += 2,
                    '\'' if chars.get(k + 1) == Some(&'\\') => quote = Some('\''),
                    '{' => {
                        depth += 1;
                        opened = true;
                    }
                    '}' => depth -= 1,
                    _ => {}
                },
            }
            k += 1;
        }
        if opened && depth <= 0 {
            return line..i + 1;
        }
        // A declaration that opened no brace on its first lines is indented code.
        if !opened && i > line && !l.trim().is_empty() && indent(l) <= indent(lines[line]) {
            break;
        }
    }
    if opened {
        return line..cap;
    }
    // Without braces: the lines below indented deeper, blank lines inside kept.
    let base = indent(lines[line]);
    let mut end = line + 1;
    for (i, l) in lines.iter().enumerate().take(cap).skip(line + 1) {
        if l.trim().is_empty() {
            continue;
        }
        if indent(l) <= base {
            break;
        }
        end = i + 1;
    }
    line..end
}

/// Folders never listed in the project structure outside a repository.
const NOT_LISTED: &[&str] = &[
    "target",
    "node_modules",
    "build",
    "dist",
    "out",
    "__pycache__",
];

/// The project's file names as an indented tree and their number (`SPEC-0313` v3 behaviour 11):
/// the files Git tracks or would add, outside a repository the folder's files without hidden
/// folders and build output.
pub fn structure(root: &Path) -> (String, usize) {
    // Listing the untracked files may start the repository's file system monitor, so not in safe
    // mode (`SPEC-0278` v6 behaviour 5a).
    let listed = ferris_idea_core::trust::allows_project_code(root)
        .then(|| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["ls-files", "--cached", "--others", "--exclude-standard"])
                .output()
                .ok()
        })
        .flatten()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let mut files: Vec<String> = match listed {
        Some(text) => text
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect(),
        None => {
            let mut out = Vec::new();
            let mut stack = vec![root.to_path_buf()];
            while let Some(dir) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let path = e.path();
                    if path.is_dir() {
                        if !name.starts_with('.') && !NOT_LISTED.contains(&name.as_str()) {
                            stack.push(path);
                        }
                    } else if let Ok(rel) = path.strip_prefix(root) {
                        out.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
            out
        }
    };
    files.sort();
    files.dedup();
    (tree_of(&files), files.len())
}

/// `paths` (sorted, `/`-separated) as an indented tree: a folder once with `/`, its entries two
/// spaces deeper.
pub fn tree_of(paths: &[String]) -> String {
    let mut out = String::new();
    let mut shown: Vec<&str> = Vec::new();
    for p in paths {
        let parts: Vec<&str> = p.split('/').collect();
        let common = shown.iter().zip(&parts).take_while(|(a, b)| a == b).count();
        for (depth, part) in parts.iter().enumerate().skip(common) {
            let folder = depth + 1 < parts.len();
            out.push_str(&"  ".repeat(depth));
            out.push_str(part);
            if folder {
                out.push('/');
            }
            out.push('\n');
        }
        shown = parts[..parts.len() - 1].to_vec();
    }
    out.trim_end().to_owned()
}

/// A commit for "+" › Commit…: short hash and subject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitLine {
    /// Short hash.
    pub hash: String,
    /// First line of the message.
    pub subject: String,
}

/// The commits of `git log --format=%h%x09%s` output.
pub fn commits_of(log: &str) -> Vec<CommitLine> {
    log.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(h, s)| CommitLine {
            hash: h.trim().to_owned(),
            subject: s.trim().to_owned(),
        })
        .filter(|c| !c.hash.is_empty())
        .collect()
}

/// The 20 newest commits of `HEAD`; `None` outside a repository or without a commit.
pub fn commits(root: &Path) -> Option<Vec<CommitLine>> {
    if !ferris_idea_core::trust::allows_project_code(root) {
        let log = ferris_idea_vcs::Repo::discover(root).ok()?.log(20).ok()?;
        let list: Vec<CommitLine> = log
            .into_iter()
            .map(|c| CommitLine {
                hash: c.id.chars().take(9).collect(),
                subject: c.summary,
            })
            .collect();
        return (!list.is_empty()).then_some(list);
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["log", "-20", "--no-color", "--format=%h%x09%s", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let list = commits_of(&String::from_utf8_lossy(&out.stdout));
    (!list.is_empty()).then_some(list)
}

/// `git show --stat --patch` of `hash`; `None` when Git refuses. The hash is checked to be one
/// (hex digits only), so it is never read as an option.
pub fn commit_text(root: &Path, hash: &str) -> Option<String> {
    if hash.is_empty() || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    if !ferris_idea_core::trust::allows_project_code(root) {
        // The message and the changed files; the differences need Git (`SPEC-0278` v6 behaviour 5a).
        let d = ferris_idea_vcs::Repo::discover(root)
            .and_then(|r| r.commit_details(hash))
            .ok()?;
        let files: Vec<&str> = d.changes.iter().map(|c| c.path.as_str()).collect();
        return Some(format!(
            // not-shown: for the model
            "commit {hash}\n\n{}\n\n{}",
            d.message.trim_end(),
            files.join("\n")
        ));
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "show",
            "--stat",
            "--patch",
            "--no-color",
            "--no-ext-diff",
            hash,
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0313 v3 AK-9.
    #[test]
    fn declaration_lines_end_with_the_block() {
        let rust = "fn a() {\n    let s = \"}\";\n    if x {\n        y();\n    }\n}\nfn b() {}\n";
        assert_eq!(declaration_lines(rust, 0), 0..6);
        let lifetime = "fn f(x: &'a str) {\n    g('{');\n}\nfn h() {}\n";
        assert_eq!(declaration_lines(lifetime, 0), 0..3);
        assert_eq!(declaration_lines(rust, 6), 6..7);
        let java = "class C {\n  /** doc */\n  int f(int x)\n  {\n    return '}';\n  }\n}\n";
        assert_eq!(declaration_lines(java, 2), 2..6);
        let py = "def a(x):\n    y = 1\n\n    return y\n\ndef b():\n    pass\n";
        assert_eq!(declaration_lines(py, 0), 0..4);
        assert_eq!(declaration_lines(py, 5), 5..7);
        let long = format!("fn a() {{\n{}}}\n", "    x();\n".repeat(500));
        assert_eq!(declaration_lines(&long, 0), 0..DECLARATION_LINES);
        assert_eq!(declaration_lines("x", 3), 3..3);
    }

    /// SPEC-0313 v3 AK-9.
    #[test]
    fn the_structure_is_an_indented_tree() {
        let paths: Vec<String> = ["Cargo.toml", "src/a.rs", "src/b/c.rs", "src/b/d.rs", "z.md"]
            .map(str::to_owned)
            .to_vec();
        assert_eq!(
            tree_of(&paths),
            "Cargo.toml\nsrc/\n  a.rs\n  b/\n    c.rs\n    d.rs\nz.md"
        );
        let dir = std::env::temp_dir().join(format!("ferris-structure-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in [
            "src/main.rs",
            "target/debug/x",
            ".hidden/y",
            "node_modules/m/i.js",
            "README.md",
        ] {
            let at = dir.join(f);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, "x").unwrap();
        }
        let (text, n) = structure(&dir);
        assert_eq!((text.as_str(), n), ("README.md\nsrc/\n  main.rs", 2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0313 v3 AK-9.
    #[test]
    fn commits_are_read_from_git_log() {
        assert_eq!(
            commits_of("1a2b3c4\tFix the parser\n\nbad line\n5d6e7f8\tAdd tests\n"),
            [
                CommitLine {
                    hash: "1a2b3c4".into(),
                    subject: "Fix the parser".into()
                },
                CommitLine {
                    hash: "5d6e7f8".into(),
                    subject: "Add tests".into()
                },
            ]
        );
        assert_eq!(
            commit_text(Path::new("."), "--output=x"),
            None,
            "never an option"
        );
    }
    use ferris_idea_core::{ReportFormat, parse_report};

    #[test]
    fn failed_tests_with_suites_message_and_details() {
        let report = parse_report(
            r#"<testsuites><testsuite name="calc"><testcase name="adds"/><testcase name="divides"><failure message="expected 2, got 3">at calc.rs:3</failure></testcase></testsuite></testsuites>"#,
            Some(ReportFormat::Junit),
        )
        .unwrap();
        let failed = failed_tests(&report);
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].name, "calc › divides");
        assert_eq!(failed[0].message, "expected 2, got 3");
        assert!(failed[0].details.contains("at calc.rs:3"));
    }

    #[test]
    fn problems_as_lines() {
        let p = Located {
            path: "/ws/src/a.rs".into(),
            line: 2,
            column: 4,
            offset: 0,
            severity: crate::diagnostics_model::Severity::Error,
            message: "mismatched types".into(),
            inspection: None,
        };
        assert_eq!(
            problems_text(&[p], Path::new("/ws")),
            "src/a.rs:3:5: error: mismatched types"
        );
    }

    #[test]
    fn git_diff_of_a_repository_with_a_change_and_a_new_file() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-ai-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(git_diff(&dir), None, "not a repository");
        let run = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .output()
                .unwrap()
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-qm",
            "a",
        ]);
        std::fs::write(dir.join("a.txt"), "two\n").unwrap();
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        let (text, files) = git_diff(&dir).unwrap();
        assert_eq!(files, 2);
        assert!(text.contains("-one\n+two"), "{text}");
        assert!(text.ends_with("Untracked files:\nb.txt"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
