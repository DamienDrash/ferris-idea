//! SPEC-0366 v3: what `ferris-idea <domain> <verb>` prints at a terminal. The program runs in a
//! pseudo terminal of our own, so the test sees what a person's terminal is told.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ferris_idea_terminal::{Session, SpawnOptions};

/// A file name and a file that set the terminal's title, conceal text and turn it around.
const NAME: &str = "a\u{1b}]0;taken-by-name\u{7}\u{202e}b.txt";
const TEXT: &str = "one\u{1b}]0;taken-by-text\u{7} \u{9b}8mhidden\u{9b}0m\rtwo\n";

fn folder(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("ferris-idea-tty-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(NAME), "x\n").unwrap();
    std::fs::write(dir.join("plain.txt"), TEXT).unwrap();
    let config = dir.with_extension("config");
    std::fs::create_dir_all(&config).unwrap();
    (dir, config)
}

/// The title and the text of a terminal of 100 columns in which `ferris-idea <args>` ran to its end.
fn at_a_terminal(dir: &Path, config: &Path, args: &[&str]) -> (String, String) {
    at(dir, config, args, 100, "xterm-256color")
}

/// [`at_a_terminal`] with `columns` columns that calls itself `term`.
fn at(dir: &Path, config: &Path, args: &[&str], columns: u16, term: &str) -> (String, String) {
    // The session names its own TERM, so the program gets it from `env`.
    let program = env!("CARGO_BIN_EXE_ferris-idea").to_owned();
    let mut command = vec!["/usr/bin/env".into(), format!("TERM={term}"), program];
    command.extend(args.iter().map(|a| (*a).to_owned()));
    let config = config.to_str().unwrap().to_owned();
    let options = SpawnOptions {
        env: vec![("FERRIS_IDEA_CONFIG_DIR".to_owned(), config)],
        ..SpawnOptions::default()
    };
    let mut session = Session::spawn_with(&command, dir, 40, columns, &options).unwrap();
    assert!(session.wait_output_end(Duration::from_secs(60)), "{args:?}");
    session.wait_exit(Duration::from_secs(10)).unwrap();
    session.with_terminal(|t| (t.screen.title().to_owned(), t.screen.text()))
}

fn in_a_pipe(dir: &Path, config: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .args(args)
        .current_dir(dir)
        .env("FERRIS_IDEA_CONFIG_DIR", config)
        .output()
        .unwrap()
}

/// SPEC-0366 v3 AK-17: a file name, a file's text and the message of an error cannot command the
/// terminal; in a pipe and with `--json` the same answers stay as they are.
#[test]
fn foreign_text_does_not_command_the_terminal() {
    let (dir, config) = folder("foreign");
    let read = ["workspace", "read-file", "--path", "plain.txt"];
    let (title, text) = at_a_terminal(&dir, &config, &read);
    assert_eq!(title, "", "{text}");
    assert!(text.contains("one\u{fffd} hidden"), "{text}");
    assert!(text.lines().any(|l| l.trim_end() == "two"), "{text}");

    let (title, text) = at_a_terminal(&dir, &config, &["workspace", "list-files"]);
    assert_eq!(title, "", "{text}");
    assert!(text.contains("b.txt"), "{text}");
    assert!(!text.contains('\u{202e}'), "{text}");

    let missing = ["workspace", "read-file", "--path", NAME, "--start", "x"];
    let (title, text) = at_a_terminal(&dir, &config, &missing);
    assert_eq!(title, "", "{text}");
    assert!(text.contains("error["), "{text}");

    let gone = "gone\u{1b}]0;taken-by-error\u{7}";
    let read_gone = ["workspace", "read-file", "--path", gone];
    let (title, text) = at_a_terminal(&dir, &config, &read_gone);
    assert_eq!(title, "", "{text}");
    assert!(text.contains("error[not_found]"), "{text}");

    // Not at a terminal: the bytes of the answer, unchanged.
    let piped = in_a_pipe(&dir, &config, &read);
    let raw = String::from_utf8(piped.stdout).unwrap();
    assert!(raw.contains(TEXT.trim_end()), "{raw:?}");
    let json = in_a_pipe(&dir, &config, &[&read[..], &["--json"]].concat());
    let json: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert!(json.to_string().contains("taken-by-text"), "{json}");
    let refused = in_a_pipe(&dir, &config, &read_gone);
    let raw = String::from_utf8(refused.stderr).unwrap();
    assert!(raw.contains(gone), "{raw:?}");

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// The answer of `verb` stands drawn at terminals of 80 and 120 columns, with `title` first and a
/// line that begins with `line`; a dumb terminal gets sentences. A pipe, a file and `--json` get
/// the bytes they always got: those `ferris-idea call <dir> <tool> <arguments>` prints.
fn drawn_only_at_a_terminal(
    (dir, config): (&Path, &Path),
    verb: &[&str],
    (tool, arguments): (&str, &str),
    title: &str,
    line: &str,
) {
    for columns in [80, 120] {
        let (title_set, text) = at(dir, config, verb, columns, "xterm-256color");
        assert_eq!(title_set, "", "{text}");
        assert!(text.starts_with(title), "{text}");
        assert!(text.lines().any(|l| l.starts_with(line)), "{text}");
    }
    let (_, plain) = at(dir, config, verb, 80, "dumb");
    assert!(plain.starts_with(&title.replace(" ›", "")[..5]), "{plain}");
    assert!(!plain.contains(['›', '━', '─', '●', '├', '✗']), "{plain}");

    let place = dir.to_str().unwrap();
    let call = in_a_pipe(dir, config, &["call", place, tool, arguments]).stdout;
    assert!(call.len() > 50, "{call:?}");
    assert_eq!(in_a_pipe(dir, config, verb).stdout, call);
    let file = config.join("out");
    let status = Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .args([verb, &["--linear"]].concat())
        .current_dir(dir)
        .env("FERRIS_IDEA_CONFIG_DIR", config)
        .stdout(std::fs::File::create(&file).unwrap())
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(std::fs::read(&file).unwrap(), call);

    let json = [verb, &["--json"]].concat();
    let answer: serde_json::Value = serde_json::from_slice(&call).unwrap();
    let line = format!("{answer}\n");
    assert_eq!(in_a_pipe(dir, config, &json).stdout, line.as_bytes());
    // At a terminal too; it wraps the one line.
    let (_, shown) = at(dir, config, &json, 500, "xterm-256color");
    assert!(shown.starts_with(&line[..40]), "{shown}");
}

/// SPEC-0366 v4 AK-21: usages are drawn at a terminal and nowhere else.
#[test]
fn usages_are_drawn_only_at_a_terminal() {
    let (dir, config) = folder("usages");
    std::fs::write(dir.join("a.css"), ".total { color: red }\n").unwrap();
    let html = "<p class=\"total\">1</p>\n<b class=\"total\">2</b>\n";
    std::fs::write(dir.join("a.html"), html).unwrap();
    let input = r#"{"path": "a.html", "line": 0, "character": 10}"#;
    drawn_only_at_a_terminal(
        (&dir, &config),
        &["code", "find-usages", "--input", input],
        ("find_usages", input),
        "Usages › total",
        "   2  <b class=\"total\">2</b>",
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// `git` in `dir` with fixed names and times, so that ids never change.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args([
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .envs(["AUTHOR", "COMMITTER"].into_iter().flat_map(|who| {
            [
                (format!("GIT_{who}_NAME"), "Ada"),
                (format!("GIT_{who}_EMAIL"), "ada@example.invalid"),
                (format!("GIT_{who}_DATE"), "2026-12-01T12:00:00Z"),
            ]
        }))
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// SPEC-0366 v5 AK-21, AK-22: so is the Git log, with its graph; a commit message commands nothing.
#[test]
fn the_git_log_is_drawn_only_at_a_terminal() {
    let (dir, config) = folder("log");
    git(&dir, &["init", "-q"]);
    let commit = ["commit", "-q", "--allow-empty", "-m"];
    git(&dir, &[&commit[..], &["First"]].concat());
    git(&dir, &["checkout", "-q", "-b", "side"]);
    let hostile = "Side \u{1b}]0;taken\u{7}\u{9b}8m";
    git(&dir, &[&commit[..], &[hostile]].concat());
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &[&commit[..], &["Main"]].concat());
    git(&dir, &["merge", "-q", "--no-ff", "-m", "Join", "side"]);
    drawn_only_at_a_terminal(
        (&dir, &config),
        &["git", "log"],
        ("git_log", "{}"),
        "Git log › HEAD",
        "├─╮",
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// SPEC-0366 v6 AK-25: tests and database rows at a terminal, and the unchanged bytes in a pipe.
#[test]
fn tests_and_rows_are_drawn_at_a_terminal() {
    let (dir, config) = folder("rows");
    let place = dir.canonicalize().unwrap();
    std::fs::create_dir_all(dir.join(".ferris-idea")).unwrap();
    std::fs::write(dir.join("shop.sqlite"), b"").unwrap();
    let connection = format!(
        "[[connection]]\nid = \"shop\"\nname = \"shop\"\ndialect = \"sqlite\"\npath = {:?}\nai = [\"read-data\"]\n",
        place.join("shop.sqlite").display().to_string()
    );
    std::fs::write(dir.join(".ferris-idea/connections.toml"), connection).unwrap();
    let root = place.to_str().unwrap();
    assert!(
        in_a_pipe(&dir, &config, &["trust", "add", root])
            .status
            .success()
    );
    let listed = in_a_pipe(&dir, &config, &["call", root, "list_connections"]).stdout;
    let listed: serde_json::Value = serde_json::from_slice(&listed).unwrap();
    let rows = "select 7 as id, 'La' || char(27) || ']0;taken' || char(7) || 'mp' as name";
    let sql = ["database", "run-sql", "--connection", "shop", "--sql", rows];
    // Without the person's right the terminal shows the same refusal as a pipe.
    let refused = in_a_pipe(&dir, &config, &sql);
    let (_, shown) = at(&dir, &config, &sql, 500, "xterm-256color");
    assert_eq!(refused.status.code(), Some(4), "{refused:?}");
    let why = String::from_utf8(refused.stderr).unwrap();
    assert!(
        why.starts_with("error[not_granted]") && shown.starts_with(&why[..60]),
        "{shown}"
    );
    ferris_idea_core::add_connection_grant(
        &config.join("agent-permissions.toml"),
        &place,
        "shop",
        listed[0]["target"].as_str().unwrap(),
        &["read-data"],
    )
    .unwrap();

    let report = "TAP version 13\n1..2\nok 1 - adds\nnot ok 2 - rounds\n";
    let tests = ["execution", "parse-test-report", "--text", report];
    let sql_call = serde_json::json!({"connection": "shop", "sql": rows}).to_string();
    let tests_call = serde_json::json!({"text": report}).to_string();
    let both = (&*place, &*config);
    drawn_only_at_a_terminal(
        both,
        &sql,
        ("run_sql", &sql_call),
        "Query › shop",
        " 7  La\u{fffd}mp",
    );
    drawn_only_at_a_terminal(
        both,
        &tests,
        ("parse_test_report", &tests_call),
        "Tests › report",
        "✗ failed   rounds",
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}
