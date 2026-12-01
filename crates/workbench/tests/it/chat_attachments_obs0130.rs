//! OBS-0130 A23 (PARITY row F-082) without a screen: "+" › Files…, Symbol…, Commit… and Project
//! Structure and `@` in the chat's field (`SPEC-0313` v3 behaviour 11). Real key and mouse events
//! go to a window of the test harness; the assistant talks to a fake OpenAI-compatible endpoint on
//! 127.0.0.1 (the harness of `ai_assistant_handtests`). No real provider, no key.

#![cfg(target_os = "macos")]

use std::path::Path;
use std::time::{Duration, Instant};

use gpui::TestAppContext;
use gpui::VisualTestContext;

use super::ai_assistant_handtests::{
    Bench, Fake, Seen, busy, chat, click, draw, keys, menu, on, open_at, pause, text, type_text,
    until, window, workspace,
};

fn fine(_: &Seen) -> String {
    "Fine.".into()
}

fn git(root: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "git {args:?}");
}

fn chips(bench: &Bench, cx: &mut VisualTestContext) -> Vec<String> {
    chat(bench, cx).read_with(cx, |v, _| v.chips())
}

/// Waits until Search Everywhere's selected row names `needle`, then presses `key`.
fn choose(bench: &Bench, cx: &mut VisualTestContext, needle: &str, key: &str) {
    let popup = bench
        .read_with(cx, |b, _| b.everywhere())
        .expect("Search Everywhere is open");
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        draw(cx);
        let first = popup.read_with(cx, |v, _| {
            let r = v.results();
            r.selected
                .and_then(|i| r.rows.get(i))
                .map(|r| format!("{r:?}"))
                .unwrap_or_default()
        });
        if first.contains(needle) {
            break;
        }
        assert!(Instant::now() < end, "{needle} is the first row: {first}");
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    keys(cx, key);
}

fn footer(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench
        .read_with(cx, |b, _| b.everywhere())
        .map(|v| v.read_with(cx, |v, _| v.footer()))
        .unwrap_or_default()
}

const CALC: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\npub fn sub(a: i32, b: i32) -> i32 {\n    a - b\n}\n";

/// SPEC-0313 v3 AK-10.
#[gpui::test]
fn plus_and_at_attach_files_symbols_commits_and_the_structure(cx: &mut TestAppContext) {
    let fake = Fake::start(None, fine);
    let root = workspace(
        "attachments",
        &[
            ("src/calc.rs", CALC),
            (
                "notes.env",
                "GITHUB_TOKEN=ghp_FAKEFAKEFAKEFAKEFAKEFAKE0000\n",
            ),
            (".gitignore", "target/\n.test-settings/\n"),
            ("target/debug/out.txt", "build output\n"),
        ],
    );
    git(&root, &["init", "-q", "-b", "main"]);
    git(
        &root,
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.invalid",
            "add",
            "-A",
        ],
    );
    git(
        &root,
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "-m",
            "First version",
        ],
    );
    std::fs::write(root.join("README.md"), "# Calc\n").unwrap();
    git(
        &root,
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.invalid",
            "add",
            "-A",
        ],
    );
    git(
        &root,
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "-m",
            "Add the readme",
        ],
    );
    let (bench, cx) = window(&root, on(&fake.endpoint), cx);
    let calc = root.join("src/calc.rs");
    open_at(&bench, cx, &calc, 0, 0);
    menu(&bench, cx, "FerrisIDEA.AiChat");

    // "+" › Files…: Search Everywhere on Files, marked; ↩ attaches the file whole.
    click(cx, "ai-add");
    click(cx, "ai-add-files");
    assert!(
        footer(&bench, cx).starts_with("Attach to Chat"),
        "{}",
        footer(&bench, cx)
    );
    type_text(cx, "notes.env");
    choose(&bench, cx, "notes.env", "enter");
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_none()));
    assert_eq!(
        chips(&bench, cx),
        ["notes.env:1-1 · 1 line · 1 masked"],
        "{:?}",
        chips(&bench, cx)
    );
    assert_eq!(
        text(&bench, cx),
        CALC,
        "the editor still shows calc.rs; nothing was opened"
    );

    // Opened for itself, Search Everywhere opens files again.
    keys(cx, "cmd-shift-o");
    assert!(!footer(&bench, cx).starts_with("Attach to Chat"));
    keys(cx, "escape");

    // `@` in the field chooses a file; the `@` goes with the choice, stays after Escape.
    click(cx, "ai-question");
    type_text(cx, "Compare @");
    assert!(
        footer(&bench, cx).starts_with("Attach to Chat"),
        "{}",
        footer(&bench, cx)
    );
    type_text(cx, "README");
    choose(&bench, cx, "README.md", "enter");
    assert!(
        chips(&bench, cx)
            .iter()
            .any(|c| c.starts_with("README.md:1-1")),
        "{:?}",
        chips(&bench, cx)
    );
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, cx| v.question(cx)),
        "Compare "
    );
    click(cx, "ai-question");
    type_text(cx, "@");
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_some()));
    keys(cx, "escape");
    assert!(bench.read_with(cx, |b, _| b.everywhere().is_none()));
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, cx| v.question(cx)),
        "Compare @"
    );
    click(cx, "ai-question");
    keys(cx, "backspace");

    // Symbol…: the declaration of `sub`.
    click(cx, "ai-add");
    click(cx, "ai-add-symbol");
    type_text(cx, "sub");
    choose(&bench, cx, "sub", "enter");
    assert!(
        chips(&bench, cx)
            .iter()
            .any(|c| c.starts_with("src/calc.rs:5-7")),
        "{:?}",
        chips(&bench, cx)
    );

    // Commit…: the two commits, one click attaches one.
    click(cx, "ai-add");
    click(cx, "ai-add-commit");
    let listed = chat(&bench, cx).read_with(cx, |v, _| v.commits_shown().map(<[_]>::to_vec));
    let listed = listed.expect("the commits are listed");
    assert_eq!(
        listed.iter().map(|c| c.1.as_str()).collect::<Vec<_>>(),
        ["Add the readme", "First version"]
    );
    click(cx, "ai-add-commit-0");
    assert!(
        chips(&bench, cx)
            .iter()
            .any(|c| c.starts_with(&format!("Commit {} · Add the readme", listed[0].0))),
        "{:?}",
        chips(&bench, cx)
    );

    // Project Structure: the tree without what Git ignores.
    click(cx, "ai-add");
    click(cx, "ai-add-structure");
    assert!(
        chips(&bench, cx)
            .iter()
            .any(|c| c.starts_with("Project structure · ")),
        "{:?}",
        chips(&bench, cx)
    );
    pause(cx, 200);
    assert!(fake.chats().is_empty(), "nothing is sent before Enter");
    let state = serde_json::to_string(&ferris_idea_ai::live::Live::global().chat(&root)).unwrap();
    assert!(
        state.contains("\"source\":\"commit\"") && state.contains("\"source\":\"structure\""),
        "{state}"
    );
    assert!(
        !state.contains("FAKEFAKE") && !state.contains("a - b"),
        "no text for MCP: {state}"
    );

    // The question carries every chip, the secret masked, the ignored build output left out.
    click(cx, "ai-question");
    type_text(cx, "What changed?");
    keys(cx, "enter");
    until(cx, 20, "the answer arrives", |cx| {
        !busy(&bench, cx) && fake.chats().len() == 1
    });
    let body = fake.chats()[0].body.clone();
    assert!(
        body.contains("GITHUB_TOKEN=") && !body.contains("FAKEFAKE"),
        "{body}"
    );
    assert!(
        body.contains("pub fn sub(a: i32, b: i32)") && !body.contains("pub fn add("),
        "{body}"
    );
    assert!(
        body.contains("Add the readme") && body.contains("+# Calc"),
        "{body}"
    );
    assert!(
        body.contains("src/") && body.contains("calc.rs") && !body.contains("out.txt"),
        "{body}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
