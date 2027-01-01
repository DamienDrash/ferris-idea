//! `unsafe` code stays where it was allowed (ADR-0036 D3): in this crate's Win32 module, in
//! UniFFI's generated code of `mobile` (not in its sources) and in the files of the binary crate
//! `app` listed below, which predate the decision and do not use the workspace lints, and in the files of the
//! web preview's helper listed below (ADR-0048). Every other
//! crate keeps the workspace's `forbid(unsafe_code)`. Runs on every system.

use std::path::{Path, PathBuf};

/// The files of `crates/app` with `unsafe` blocks (process start-up and macOS AppKit calls).
/// A new file here needs the Project Owner's decision, as D3 was for this crate
/// (`src/presence_macos.rs`: LocalAuthentication, decision of 2026-12-01; `src/notify_macos.rs`:
/// UserNotifications, decision of 2026-12-02).
const APP_FILES: [&str; 8] = [
    "src/app_icon.rs",
    "src/main.rs",
    "src/native_click.rs",
    "src/notify_macos.rs",
    "src/presence_macos.rs",
    "src/splash_chrome.rs",
    "src/title_bar.rs",
    "src/traffic_lights.rs",
];

/// The files with `unsafe` blocks of the web preview's helper, a program of its own that runs foreign pages in the system's
/// sandbox (decision of 2026-12-30, ADR-0048). The IDE's process does not contain this crate.
const PREVIEW_HELPER_FILES: [&str; 2] = ["src/macos.rs", "src/macos/view.rs"];

/// Crates that set their own lints instead of the workspace's (`[lints] workspace = true`).
const OWN_LINTS: [&str; 4] = ["app", "mobile", "web-preview-helper", "win-acl"];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates folder")
        .to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The text of `source` with comments, strings and character literals blanked out, so only code
/// remains. Good enough for Rust as this workspace writes it; it errs towards keeping text.
fn code_only(source: &str) -> String {
    let s: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    while i < s.len() {
        let c = s[i];
        let next = s.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < s.len() && s[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < s.len() {
                if s[i] == '/' && s.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if s[i] == '*' && s.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if s[i] == '\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
        } else if (c == 'r' || (c == 'b' && next == Some('r'))) && (i == 0 || !ident(s[i - 1])) && {
            let start = if c == 'b' { i + 2 } else { i + 1 };
            let hashes = s[start..].iter().take_while(|&&h| h == '#').count();
            s.get(start + hashes) == Some(&'"')
        } {
            let start = if c == 'b' { i + 2 } else { i + 1 };
            let hashes = s[start..].iter().take_while(|&&h| h == '#').count();
            i = start + hashes + 1;
            while i < s.len() {
                if s[i] == '"' && s[i + 1..].iter().take_while(|&&h| h == '#').count() >= hashes {
                    i += 1 + hashes;
                    break;
                }
                if s[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            out.push_str("\"\"");
        } else if c == '"' {
            i += 1;
            while i < s.len() && s[i] != '"' {
                if s[i] == '\\' {
                    i += 1;
                }
                if s.get(i) == Some(&'\n') {
                    out.push('\n');
                }
                i += 1;
            }
            i += 1;
            out.push_str("\"\"");
        } else if c == '\'' && next == Some('\\') {
            // An escaped character literal such as '\n', '\'' or '\u{1F600}'.
            i += 3;
            while i < s.len() && s[i] != '\'' {
                i += 1;
            }
            i += 1;
            out.push_str("' '");
        } else if c == '\'' && s.get(i + 2) == Some(&'\'') {
            i += 3;
            out.push_str("' '");
        } else {
            // A lifetime's quote, or code.
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Line numbers (from 1) where `unsafe` stands as a word in the code of `source`.
fn unsafe_lines(source: &str) -> Vec<usize> {
    let word = ["uns", "afe"].concat();
    code_only(source)
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            line.match_indices(word.as_str()).any(|(at, _)| {
                let before = line[..at].chars().next_back();
                let after = line[at + word.len()..].chars().next();
                let ident = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
                !ident(before) && !ident(after)
            })
        })
        .map(|(n, _)| n + 1)
        .collect()
}

#[test]
fn the_scanner_sees_code_and_skips_comments_and_strings() {
    let word = ["uns", "afe"].concat();
    let code = format!("fn f() {{ {word} {{ g() }} }}\n");
    assert_eq!(unsafe_lines(&code), vec![1]);
    let hidden = format!(
        "// {word} here\n/* {word} */ let a = \"{word} {{\";\nlet b = r#\"{word}\"#; let c = 'x';\n\
         fn g<'a>(x: &'a str) {{}} let d = b\"{word}\"; let e = '\\n';\n"
    );
    assert!(unsafe_lines(&hidden).is_empty(), "{:?}", code_only(&hidden));
    let named = format!("let {word}_change = 1; let not_{word} = 2;\n");
    assert!(unsafe_lines(&named).is_empty());
    let after_string = format!("let s = \"a\\\"b\"; {word} {{ }}\n");
    assert_eq!(unsafe_lines(&after_string), vec![1]);
}

#[test]
fn no_crate_but_win_acl_has_unsafe_code() {
    let crates = crates_dir();
    let mut found = Vec::new();
    let mut app_files = Vec::new();
    let mut helper_files = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(&crates)
        .unwrap()
        .flatten()
        .filter(|e| e.path().join("Cargo.toml").is_file())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    assert!(entries.len() > 20, "the crates folder was not found");
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "win-acl" {
            continue;
        }
        let mut files = Vec::new();
        rust_files(&entry.path(), &mut files);
        files.sort();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let lines = unsafe_lines(&text);
            if lines.is_empty() {
                continue;
            }
            let relative = file
                .strip_prefix(entry.path())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if name == "app" && APP_FILES.contains(&relative.as_str()) {
                app_files.push(relative);
                continue;
            }
            if name == "web-preview-helper" && PREVIEW_HELPER_FILES.contains(&relative.as_str()) {
                helper_files.push(relative);
                continue;
            }
            found.push(format!("crates/{name}/{relative}: lines {lines:?}"));
        }
    }
    assert!(
        found.is_empty(),
        "`unsafe` outside crates/win-acl (ADR-0036 D3):\n{}",
        found.join("\n")
    );
    // The list stays exact, so a file that drops its last block also leaves it.
    let mut expected: Vec<_> = APP_FILES.iter().map(|f| (*f).to_owned()).collect();
    expected.sort();
    app_files.sort();
    assert_eq!(app_files, expected, "update APP_FILES");
    helper_files.sort();
    assert_eq!(
        helper_files, PREVIEW_HELPER_FILES,
        "update PREVIEW_HELPER_FILES"
    );
}

#[test]
fn every_other_crate_keeps_the_workspace_lints() {
    let workspace = std::fs::read_to_string(crates_dir().join("../Cargo.toml")).unwrap();
    assert!(
        workspace.contains("[workspace.lints.rust]\nunsafe_code = \"forbid\""),
        "the workspace must forbid `unsafe` code"
    );
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(crates_dir()).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(manifest) = std::fs::read_to_string(entry.path().join("Cargo.toml")) else {
            continue;
        };
        if OWN_LINTS.contains(&name.as_str()) {
            continue;
        }
        if !manifest.contains("[lints]\nworkspace = true") {
            wrong.push(name);
        }
    }
    wrong.sort();
    assert!(
        wrong.is_empty(),
        "crates without `[lints] workspace = true`: {wrong:?}"
    );
}
