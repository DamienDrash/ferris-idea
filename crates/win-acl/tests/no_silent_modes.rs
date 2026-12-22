//! No silent `cfg(unix)` protection (ADR-0036 decision 3.2): a function that sets the modes 0600 or
//! 0700 inside a `#[cfg(unix)]` part also says what happens elsewhere, by
//! `ferris_idea_core::private_fs`, by this crate, or by a refusal. Runs on every system.

use std::path::{Path, PathBuf};

/// Functions that never run off Unix because another one refuses first: file, function, which.
const REFUSED_BEFORE: &[(&str, &str, &str)] = &[
    (
        "crates/claude-link/src/lockfile.rs",
        "create_private_dir",
        "its caller, `LockFile::write`",
    ),
    (
        "crates/uidriver/src/trace.rs",
        "write",
        "`create_private_dir`, called for the folder of the trace",
    ),
];

/// What makes a function answer for systems without modes.
const ANSWERS: &[&str] = &["not(unix)", "cfg(windows)", "private_fs::", "win_acl::"];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs")
            && !path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with("tests.rs"))
        {
            out.push(path);
        }
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The name of the function a line declares.
fn function(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let at = if line.starts_with("fn ") {
        3
    } else {
        // `pub fn`, `pub(crate) async fn`, …; never the word in a comment.
        if line.starts_with("//") {
            return None;
        }
        let head = line.split(['(', '"', '=']).next()?;
        let vis = head.starts_with("pub") || head.starts_with("async") || head.starts_with("const");
        if !vis {
            return None;
        }
        line.find(" fn ")? + 4
    };
    line[at..].split(['(', '<']).next()
}

/// The functions of `source` that set an owner-only mode in a `#[cfg(unix)]` part and say nothing
/// about other systems: line (from 1) and name. Relies on the layout of `cargo fmt`.
fn silent(source: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = source.lines().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        // A test module ends the shipped code of a file.
        if lines[i].starts_with("#[cfg(test)]")
            && lines
                .get(i + 1)
                .is_some_and(|l| l.contains("mod ") && l.ends_with('{'))
        {
            break;
        }
        let Some(name) = function(lines[i]) else {
            i += 1;
            continue;
        };
        let end = (i..lines.len())
            .find(|&n| lines[n].trim_end() == format!("{}}}", " ".repeat(indent(lines[i]))))
            .unwrap_or(i);
        let code: Vec<&str> = lines[i..=end]
            .iter()
            .map(|l| l.split("//").next().unwrap_or_default())
            .collect();
        let from = code.iter().position(|l| l.trim() == "#[cfg(unix)]");
        if let Some(from) = from
            && code[from..]
                .iter()
                .any(|l| l.contains("0o600") || l.contains("0o700"))
            && !code.iter().any(|l| ANSWERS.iter().any(|a| l.contains(a)))
        {
            found.push((i + 1, name.to_owned()));
        }
        i = end + 1;
    }
    found
}

#[test]
fn the_scanner_finds_a_silent_mode_only() {
    let silent_one = "pub fn save(p: &Path) {\n    #[cfg(unix)]\n    o.mode(0o600);\n}\n";
    assert_eq!(silent(silent_one), vec![(1, "save".to_owned())]);
    let refused = "fn save() {\n    if cfg!(not(unix)) {\n        return;\n    }\n    #[cfg(unix)]\n    o.mode(0o600);\n}\n";
    assert!(silent(refused).is_empty());
    let unix_only = "#[cfg(unix)]\nfn save() {\n    o.mode(0o600);\n}\n";
    assert!(silent(unix_only).is_empty());
    let commented =
        "fn save() {\n    // cfg(not(unix)) is missing\n    #[cfg(unix)]\n    o.mode(0o700);\n}\n";
    assert_eq!(silent(commented).len(), 1);
    let in_tests = format!("#[cfg(test)]\nmod tests {{\n{silent_one}}}\n");
    assert!(silent(&in_tests).is_empty());
}

#[test]
fn no_shipped_function_skips_the_owner_only_mode_silently() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for krate in std::fs::read_dir(root.join("crates")).unwrap().flatten() {
        rust_files(&krate.path().join("src"), &mut files);
    }
    assert!(files.len() > 100, "only {} files found", files.len());
    let mut found = Vec::new();
    let mut excepted = 0;
    for file in &files {
        let shown = file
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        for (line, name) in silent(&std::fs::read_to_string(file).unwrap()) {
            if REFUSED_BEFORE
                .iter()
                .any(|(f, n, _)| *f == shown && *n == name)
            {
                excepted += 1;
            } else {
                found.push(format!("{shown}:{line} {name}"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "owner-only modes that are skipped off Unix without a word; use \
         `ferris_idea_core::private_fs` or refuse (ADR-0036 decision 3.2):\n{}",
        found.join("\n")
    );
    assert_eq!(
        excepted,
        REFUSED_BEFORE.len(),
        "an exception is out of date"
    );
}
