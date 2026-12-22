//! SPEC-0366: every capability as `ferris-idea <domain> <verb>`, generated from the registry, with
//! the rights and safe mode of `ferris-idea call`, `--json` and stable exit statuses; and the SDK
//! `ferris-idea-sdk` calling the same capabilities over `ferris-idea mcp`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-verbs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/a.txt"), "alpha\n").unwrap();
    std::fs::write(dir.join(".env"), "TOKEN=not-a-real-one\n").unwrap();
    dir
}

/// Runs `ferris-idea` with a settings folder of its own, so the user's rights and trust never count.
fn ferris_idea(config: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .args(args)
        .env("FERRIS_IDEA_CONFIG_DIR", config)
        .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The registry as `ferris-idea capabilities --json` prints it: (domain, verb) per current
/// capability (a deprecated one is never listed as a verb, SPEC-0361 v3 behaviour 27).
fn verbs(config: &Path) -> Vec<(String, String)> {
    let out = ferris_idea(config, &["capabilities", "--json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let listed: Value = serde_json::from_slice(&out.stdout).unwrap();
    listed["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c.get("deprecated").is_none())
        .map(|c| {
            let (d, v) = c["id"].as_str().unwrap().split_once('.').unwrap();
            (d.to_owned(), v.replace('_', "-"))
        })
        .collect()
}

/// The help of every domain lists exactly its verbs; `ui --help` keeps the window's usage.
#[test]
fn every_domain_lists_its_verbs() {
    let dir = folder("help");
    let config = dir.with_extension("config");
    let all = verbs(&config);
    let mut domains: Vec<&str> = all.iter().map(|(d, _)| d.as_str()).collect();
    domains.dedup();
    assert_eq!(domains.len(), 10, "{domains:?}");
    for domain in domains {
        let out = ferris_idea(&config, &[domain, "--help"]);
        let help = stdout(&out);
        assert!(out.status.success(), "{domain}: {}", stderr(&out));
        assert!(help.starts_with("usage: "), "{domain}: {help}");
        let mine: Vec<&str> = all
            .iter()
            .filter(|(d, _)| d == domain)
            .map(|(_, v)| v.as_str())
            .collect();
        assert!(
            help.contains(&format!("Verbs of {domain} ({}):", mine.len())),
            "{help}"
        );
        for v in mine {
            assert!(
                help.contains(&format!("\n  {v} ")) || help.contains(&format!("\n  {v}\n")),
                "{domain} lacks {v}"
            );
        }
        // Without a verb: the same list on standard error, status 2.
        if domain != "ui" {
            let bare = ferris_idea(&config, &[domain]);
            assert_eq!(bare.status.code(), Some(2));
            assert!(stderr(&bare).contains(&format!("Verbs of {domain}")));
        }
    }
    let ui = stdout(&ferris_idea(&config, &["ui", "--help"]));
    assert!(ui.contains("ferris-idea ui [folder"), "{ui}");
    assert!(ui.contains("Verbs of ui"), "{ui}");
    let verb = stdout(&ferris_idea(&config, &["workspace", "read-file", "--help"]));
    assert!(
        verb.starts_with("usage: ferris-idea workspace read-file --path <text>"),
        "{verb}"
    );
    assert!(verb.contains("Capability workspace.read_file "), "{verb}");
    assert!(verb.contains("Exit status: 0 done"), "{verb}");
    let top = stdout(&ferris_idea(&config, &["--help"]));
    assert!(top.contains("ferris-idea <domain> <verb>"), "{top}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// A verb answers as `ferris-idea call` answers; `--json` prints one line; the `ui` domain is
/// reached beside the window command.
#[test]
fn a_verb_calls_its_capability_like_call() {
    let dir = folder("ok");
    let config = dir.with_extension("config");
    let d = dir.to_str().unwrap();
    let verb = ferris_idea(
        &config,
        &[
            "workspace",
            "read-file",
            "--path",
            "src/a.txt",
            "--project",
            d,
            "--json",
        ],
    );
    assert!(verb.status.success(), "{}", stderr(&verb));
    assert_eq!(stdout(&verb).lines().count(), 1, "{}", stdout(&verb));
    let call = ferris_idea(
        &config,
        &["call", d, "read_file", r#"{"path": "src/a.txt"}"#],
    );
    assert!(call.status.success(), "{}", stderr(&call));
    let (verb, call): (Value, Value) = (
        serde_json::from_slice(&verb.stdout).unwrap(),
        serde_json::from_slice(&call.stdout).unwrap(),
    );
    assert_eq!(verb, call);
    assert!(verb.to_string().contains("alpha"), "{verb}");
    // The current folder is the project when none is named.
    let here = Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .args(["workspace", "read-file", "--path", "src/a.txt"])
        .current_dir(&dir)
        .env("FERRIS_IDEA_CONFIG_DIR", &config)
        .output()
        .unwrap();
    assert!(here.status.success(), "{}", stderr(&here));
    assert!(stdout(&here).contains("alpha"));
    // The domain `ui`: the registry's own capability.
    let ui = ferris_idea(
        &config,
        &[
            "ui",
            "capabilities",
            "--id",
            "workspace.read_file",
            "--project",
            d,
            "--json",
        ],
    );
    assert!(ui.status.success(), "{}", stderr(&ui));
    let ui: Value = serde_json::from_slice(&ui.stdout).unwrap();
    assert_eq!(ui["id"], "workspace.read_file");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// SPEC-0361 v3 AK-15, AK-16: a split value's verb calls its tool with the argument bound, as
/// `ferris-idea call` with the tool and the argument does; giving the argument again is refused;
/// the coarse verb still answers, with the note, and is not listed.
#[test]
fn a_split_verb_binds_its_operation() {
    let dir = folder("split");
    let config = dir.with_extension("config");
    let d = dir.to_str().unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "src/a.txt"]);
    git(&["commit", "-q", "-m", "one"]);
    // SPEC-0278 v6: running Git waits for the project's trust, on the command line too.
    let untrusted = ferris_idea(&config, &["git", "stash-list", "--project", d, "--json"]);
    assert_eq!(untrusted.status.code(), Some(8), "{}", stderr(&untrusted));
    assert!(
        stderr(&untrusted).contains("safe_mode"),
        "{}",
        stderr(&untrusted)
    );
    let trusted = ferris_idea(&config, &["trust", "add", d]);
    assert!(trusted.status.success(), "{}", stderr(&trusted));
    let verb = ferris_idea(&config, &["git", "stash-list", "--project", d, "--json"]);
    assert!(verb.status.success(), "{}", stderr(&verb));
    let call = ferris_idea(&config, &["call", d, "git_stash", r#"{"action": "list"}"#]);
    assert!(call.status.success(), "{}", stderr(&call));
    let (verb, call): (Value, Value) = (
        serde_json::from_slice(&verb.stdout).unwrap(),
        serde_json::from_slice(&call.stdout).unwrap(),
    );
    assert_eq!(verb, call);
    let by_id = ferris_idea(&config, &["call", d, "git.stash_list", "{}"]);
    assert!(by_id.status.success(), "{}", stderr(&by_id));
    let again = ferris_idea(
        &config,
        &[
            "git",
            "stash-list",
            "--input",
            r#"{"action": "drop"}"#,
            "--project",
            d,
        ],
    );
    assert!(!again.status.success());
    assert!(stderr(&again).contains("`action`"), "{}", stderr(&again));
    let coarse = ferris_idea(&config, &["git", "stash", "--project", d, "--json"]);
    assert!(coarse.status.success(), "{}", stderr(&coarse));
    assert!(
        stderr(&coarse).contains("note: `git.stash` is split"),
        "{}",
        stderr(&coarse)
    );
    let help = stdout(&ferris_idea(&config, &["git", "--help"]));
    assert!(help.contains("\n  stash-push "), "{help}");
    assert!(!help.contains("\n  stash "), "{help}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// The exit status is the stable code's (`ferris_idea_sdk::ErrorCode::exit_status`); with
/// `--json` the error is one JSON line on standard error.
#[test]
fn errors_end_with_the_status_of_their_code() {
    let dir = folder("errors");
    let config = dir.with_extension("config");
    let d = dir.to_str().unwrap();
    let failed = |args: &[&str], code: &str, status: i32| {
        let mut all = args.to_vec();
        all.extend(["--project", d, "--json"]);
        let out = ferris_idea(&config, &all);
        assert_eq!(
            out.status.code(),
            Some(status),
            "{args:?}: {}",
            stderr(&out)
        );
        assert!(stdout(&out).is_empty(), "{args:?}: {}", stdout(&out));
        let line: Value = serde_json::from_str(stderr(&out).trim()).unwrap();
        assert_eq!(line["error"]["code"], code, "{args:?}: {line}");
        assert_eq!(line["error"]["exit"], json!(status));
        line
    };
    failed(
        &["workspace", "read-file", "--path", "no/such.txt"],
        "not_found",
        3,
    );
    failed(&["workspace", "read-file", "--path", ".env"], "withheld", 6);
    failed(&["workspace", "no-such-verb"], "unknown_tool", 2);
    failed(
        &["workspace", "read-file", "--path", "a", "--nope", "1"],
        "unknown_argument",
        2,
    );
    failed(&["workspace", "read-file"], "invalid_argument", 2);
    // Running needs the user's `run` right, as with `call` (SPEC-0053).
    let run = [
        "execution",
        "run-command",
        "--command",
        "echo",
        "--command",
        "hi",
        "--no-dry-run",
    ];
    failed(&run, "not_granted", 4);
    let call = ferris_idea(
        &config,
        &[
            "call",
            d,
            "run_command",
            r#"{"command": ["echo", "hi"], "dry_run": false}"#,
        ],
    );
    assert_eq!(call.status.code(), Some(1));
    assert!(stderr(&call).contains("not granted"), "{}", stderr(&call));
    // With the right, an untrusted project still runs nothing (SPEC-0278 behaviour 11).
    let real = dir.canonicalize().unwrap();
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("agent-permissions.toml"),
        format!(
            "[[workspace]]\npath = {:?}\nallow = [\"run\"]\n",
            real.display().to_string()
        ),
    )
    .unwrap();
    failed(&run, "safe_mode", 8);
    // A folder that is no project.
    let none = ferris_idea(
        &config,
        &[
            "workspace",
            "read-file",
            "--path",
            "a",
            "--project",
            "/no/such/folder",
        ],
    );
    assert_eq!(none.status.code(), Some(2), "{}", stderr(&none));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// The SDK starts `ferris-idea mcp` and calls capabilities by id, with stable codes.
#[test]
fn the_sdk_calls_capabilities_over_stdio() {
    use ferris_idea_sdk::{Client, Error, ErrorCode};
    let dir = folder("sdk");
    let config = dir.with_extension("config");
    // A settings folder of its own, so the user's rights and trust never count.
    let mut program = Command::new(env!("CARGO_BIN_EXE_ferris-idea"));
    program
        .env("FERRIS_IDEA_CONFIG_DIR", &config)
        .env_remove("FERRIS_IDEA_TRUST_PROJECTS");
    let ide = Client::connect_command(program, &dir).unwrap();
    let text = ide
        .call("workspace.read_file", json!({"path": "src/a.txt"}))
        .unwrap();
    assert!(text.to_string().contains("alpha"), "{text}");
    match ide.call("workspace.read_file", json!({"path": "no/such.txt"})) {
        Err(Error::Call { code, .. }) => assert_eq!(code, ErrorCode::NotFound),
        other => panic!("{other:?}"),
    }
    match ide.call("workspace.no_such", json!({})) {
        Err(e) => assert_eq!(e.code(), Some(&ErrorCode::UnknownTool)),
        other => panic!("{other:?}"),
    }
    let all = ide.capabilities().unwrap();
    assert!(all.len() > 300, "{}", all.len());
    assert!(all.iter().any(|c| c.id == "workspace.read_file"));
    let one = ide.capability("workspace.read_file").unwrap();
    assert_eq!(one.tool, "read_file");
    assert!(one.input.is_some());
    assert!(ide.close().unwrap().success());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// SPEC-0366 v2 AK-13: the typed verbs of the SDK against the built program.
#[test]
fn the_sdk_runs_typed_verbs() {
    use ferris_idea_sdk::Client;
    use ferris_idea_sdk::verbs::{ListFiles, ReadFile, WorkspaceInfo};
    let dir = folder("sdk-verbs");
    std::fs::write(dir.join("src/data.json"), "{\"a\": 1}\n").unwrap();
    let config = dir.with_extension("config");
    let mut program = Command::new(env!("CARGO_BIN_EXE_ferris-idea"));
    program
        .env("FERRIS_IDEA_CONFIG_DIR", &config)
        .env_remove("FERRIS_IDEA_TRUST_PROJECTS");
    let ide = Client::connect_command(program, &dir).unwrap();
    // A JSON file is its text, not parsed.
    assert_eq!(
        ide.run(&ReadFile::new("src/data.json")).unwrap(),
        "{\"a\": 1}"
    );
    let page = ide
        .run(&ListFiles {
            limit: Some(1),
            ..ListFiles::default()
        })
        .unwrap();
    assert_eq!(page.paths.len(), 1);
    assert_eq!(page.next_offset, Some(1));
    assert!(page.total.is_some_and(|t| t >= 2), "{page:?}");
    let info = ide.run(&WorkspaceInfo {}).unwrap();
    assert_eq!(Some(info.files), page.total);
    assert!(ide.close().unwrap().success());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// SPEC-0221 v7 AK-21: against the built program the SDK speaks `2026-07-28`; a call longer
/// than two seconds comes back as a task and answers its output; a cancelled one stops its
/// program through the task.
#[cfg(unix)]
#[test]
fn the_sdk_speaks_2026_07_28_and_waits_through_a_task() {
    use ferris_idea_sdk::{Client, ErrorCode};
    let dir = folder("sdk-task");
    let config = dir.with_extension("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("agent-permissions.toml"),
        format!(
            "[[workspace]]\npath = {:?}\nallow = [\"run\"]\n",
            dir.canonicalize().unwrap().display().to_string()
        ),
    )
    .unwrap();
    let mut program = Command::new(env!("CARGO_BIN_EXE_ferris-idea"));
    program
        .env("FERRIS_IDEA_CONFIG_DIR", &config)
        .env("FERRIS_IDEA_TRUST_PROJECTS", "all");
    let ide = Client::connect_command(program, &dir).unwrap();
    assert_eq!(ide.protocol_version(), "2026-07-28");
    let run = |script: &str| json!({"command": ["sh", "-c", script], "dry_run": false});
    let out = ide
        .call("run_command", run("sleep 3; echo sdk-late"))
        .unwrap();
    assert!(out.to_string().contains("sdk-late"), "{out}");
    let call = ide
        .start(
            "run_command",
            run("echo up > started.txt; sleep 6; echo late > marker.txt"),
        )
        .unwrap();
    for _ in 0..600 {
        if dir.join("started.txt").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        dir.join("started.txt").exists(),
        "the program never started"
    );
    // Past the two seconds after which the call is a task.
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(
        call.cancel().unwrap_err().code(),
        Some(&ErrorCode::Cancelled)
    );
    std::thread::sleep(std::time::Duration::from_secs(6));
    assert!(
        !dir.join("marker.txt").exists(),
        "the cancelled program ran to its end"
    );
    assert!(ide.close().unwrap().success());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}

/// SPEC-0366 v2 AK-14: `completions` prints a script per shell that names the domains, verbs and
/// options and that the shell reads without a syntax error; another shell exits with 2.
#[test]
fn completions_are_generated_for_bash_zsh_and_fish() {
    let dir = folder("completions");
    let config = dir.with_extension("config");
    for shell in ["bash", "zsh", "fish"] {
        let out = ferris_idea(&config, &["completions", shell]);
        assert!(out.status.success(), "{shell}: {}", stderr(&out));
        let script = stdout(&out);
        for word in [
            "workspace",
            "git",
            "read-file",
            "--start-line",
            "--project",
            "completions",
        ] {
            assert!(script.contains(word), "{shell}: {word}");
        }
        // The shell itself checks the syntax where it is installed.
        let file = dir.join(format!("completion.{shell}"));
        std::fs::write(&file, &script).unwrap();
        if let Ok(checked) = Command::new(shell).arg("-n").arg(&file).output() {
            assert!(checked.status.success(), "{shell}: {}", stderr(&checked));
        }
    }
    for wrong in [&["completions", "powershell"][..], &["completions"][..]] {
        let out = ferris_idea(&config, wrong);
        assert_eq!(out.status.code(), Some(2), "{wrong:?}");
        assert!(stderr(&out).contains("bash|zsh|fish"), "{}", stderr(&out));
        assert!(out.stdout.is_empty());
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&config);
}
