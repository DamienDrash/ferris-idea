//! `SPEC-0278` v12 AK-20 and `SPEC-0063` v15 AK-16: what safe mode holds back says so before the
//! press, and the press refuses at once with "Trust Project…". A test binary of its own, because
//! safe mode is switched on for the whole process.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_ui::tooltip;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::everywhere_model::Row;
use ferris_idea_workbench::semantics::{self, Consumer};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size};

type Bench = Entity<WorkbenchView>;

const HELD: &str = "Held back: this project is in safe mode";

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// An untrusted project with a run configuration and a changed file, in a window.
fn open<'a>(tag: &str, cx: &'a mut TestAppContext) -> (PathBuf, Bench, &'a mut VisualTestContext) {
    ferris_idea_core::trust::enforce();
    cx.executor().allow_parking();
    let dir = std::env::temp_dir().join(format!("ferris-held-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/.ferris-idea")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    git(&root, &["init", "-q", "-b", "main"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(&root, &["add", "a.txt"]);
    git(&root, &["commit", "-q", "-m", "first"]);
    std::fs::write(root.join("a.txt"), "two\n").unwrap();
    std::fs::write(
        root.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"hello\"\ncommand = [\"echo\", \"parity\"]\n",
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    semantics::set_consumer(Consumer::SelfTest, true);
    let file = root.join("a.txt");
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    draw(cx);
    (dir, bench, cx)
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// Description of the control and whether it can be pressed.
fn said(cx: &mut VisualTestContext, id: &str) -> (String, bool) {
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let node = tree.iter().find(|n| n.test_id() == Some(id));
        let node = node.unwrap_or_else(|| panic!("no {id}"));
        let words = node.node.description().unwrap_or_default().to_owned();
        (words, node.enabled())
    })
}

/// Where the element is drawn, if it is there: x, y, width, height.
fn place(cx: &mut VisualTestContext, id: &str) -> Option<[f32; 4]> {
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let node = tree.iter().find(|n| n.test_id() == Some(id))?;
        let r = node.visible_bounds?;
        Some([r.x, r.y, r.w, r.h])
    })
}

fn tip(id: &str) -> String {
    tooltip::declared_text(id, &ferris_idea_workbench::keymaps::current(), true).unwrap()
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let [x, y, w, h] = place(cx, id).unwrap_or_else(|| panic!("no {id}"));
    let at = point(px(x + w / 2.), px(y + h / 2.));
    cx.simulate_click(at, Modifiers::none());
    draw(cx);
}

/// The refusal stands with the button that only asks; nothing was asked, trusted or started.
#[track_caller]
fn refused(bench: &Bench, cx: &mut VisualTestContext, words: &str) {
    draw(cx);
    let answer = bench.read_with(cx, |b, _| b.status_answer()).expect(words);
    assert!(answer.text.starts_with(words), "{answer:?}");
    assert_eq!(answer.button.unwrap().action, "TrustProject");
    assert!(!cx.has_pending_prompt(), "only the button asks");
    assert!(bench.read_with(cx, |b, _| b.safe_mode() && b.jvm_popup().is_none()));
    cx.simulate_keystrokes("cmd-alt-a");
    assert!(cx.has_pending_prompt(), "the button asks");
    cx.simulate_prompt_answer("Stay in Safe Mode");
    draw(cx);
    assert!(bench.read_with(cx, |b, _| b.status_answer().is_none()));
}

fn trust(root: &Path, bench: &Bench, cx: &mut VisualTestContext) {
    ferris_idea_core::trust::trust_for_process(root);
    bench.update(cx, |b, cx| b.refresh_trust(cx));
    draw(cx);
}

#[gpui::test]
fn run_and_debug_say_it_before_the_press(cx: &mut TestAppContext) {
    let (dir, bench, cx) = open("run", cx);
    // First with nothing to run in the open file, then with a configuration.
    for config in [None, Some("hello")] {
        if let Some(name) = config {
            bench.update(cx, |b, cx| b.select_run_configuration(name, cx));
            draw(cx);
        }
        for id in ["run-button", "debug-button"] {
            let (words, enabled) = said(cx, id);
            assert!(words.starts_with(HELD) && enabled, "{id}: {words}");
            assert!(tip(id).contains(HELD), "{id}: {}", tip(id));
            click(cx, id);
            assert!(place(cx, "held-hint").is_none(), "after the mouse");
            refused(&bench, cx, "Not started: this project is in safe mode");
        }
    }
    // By keyboard: the words stand below the button, Return refuses.
    cx.simulate_keystrokes("alt-f6 alt-f6");
    for id in ["run-button", "debug-button"] {
        let mut steps = 0;
        let on = |cx: &mut VisualTestContext| {
            let [x, y, w, h] = place(cx, id).unwrap();
            place(cx, "held-hint").is_some_and(|hint| hint[1] >= y + h && hint[0] <= x + w)
        };
        while !on(cx) {
            steps += 1;
            assert!(steps < 20, "Tab reaches {id}");
            cx.simulate_keystrokes("tab");
            draw(cx);
        }
        cx.simulate_keystrokes("enter");
        let keystroke = gpui::Keystroke::parse("enter").unwrap();
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        refused(&bench, cx, "Not started: this project is in safe mode");
    }
    trust(&dir.join("project"), &bench, cx);
    for id in ["run-button", "debug-button"] {
        assert_eq!(said(cx, id), (String::new(), true));
        assert!(!tip(id).contains(HELD));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui::test]
fn commit_and_rollback_say_it_before_the_press(cx: &mut TestAppContext) {
    let (dir, bench, cx) = open("commit", cx);
    let file = dir.join("project/a.txt");
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.replace_text("typed\n", cx));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ActivateCommitToolWindow", window, cx)
    });
    draw(cx);
    let commit = bench.read_with(cx, |b, _| b.commit_view()).unwrap();
    commit.update(cx, |c, cx| c.set_message("why", cx));
    draw(cx);
    let git_words = "Not done: this project is in safe mode";
    assert!(place(cx, "commit-held").is_some(), "said above the message");
    cx.simulate_keystrokes("cmd-enter");
    refused(&bench, cx, git_words);
    for id in [
        "commit-button",
        "commit-and-push-button",
        "commit-tool-rollback",
    ] {
        let (words, enabled) = said(cx, id);
        assert!(words.starts_with(HELD) && enabled, "{id}: {words}");
        assert!(tip(id).contains(HELD), "{id}");
        click(cx, id);
        refused(&bench, cx, git_words);
        assert!(commit.read_with(cx, |c, _| c.rollback_pending().is_none()));
    }
    // The other way to Rollback opens neither its list nor its question.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("ChangesView.Revert", window, cx)
    });
    refused(&bench, cx, git_words);
    assert_eq!(commit.read_with(cx, |c, cx| c.message(cx)), "why");
    assert!(
        editor.read_with(cx, |e, _| e.is_modified()),
        "nothing saved"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");

    // Trusted outside the window: the next press works, before the window has noticed.
    ferris_idea_core::trust::trust_for_process(&dir.join("project"));
    commit.update(cx, |c, cx| c.ask_rollback(cx));
    assert!(commit.read_with(cx, |c, _| c.rollback_pending().is_some()));
    commit.update(cx, |c, cx| c.cancel_rollback(cx));
    trust(&dir.join("project"), &bench, cx);
    assert!(place(cx, "commit-held").is_none());
    assert_eq!(said(cx, "commit-button").0, "");
    click(cx, "commit-tool-rollback");
    assert!(commit.read_with(cx, |c, _| c.rollback_pending().is_some()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Behaviour 5: the project's trust decides, not that of the folder the configuration runs in.
#[gpui::test]
fn debug_refuses_a_configuration_in_a_trusted_folder_outside_the_project(cx: &mut TestAppContext) {
    let (dir, bench, cx) = open("outside", cx);
    let outside = dir.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    ferris_idea_core::trust::trust_for_process(&outside);
    assert!(ferris_idea_core::trust::allows_project_code(&outside));
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.replace_text("typed\n", cx));
    // Through a link of the project, and named directly, which the file's check refuses as well.
    std::os::unix::fs::symlink(&outside, dir.join("project/link")).unwrap();
    for cwd in ["link", outside.to_str().unwrap()] {
        std::fs::write(
            dir.join("project/.ferris-idea/run.toml"),
            format!(
                "[[run]]\nname = \"elsewhere\"\ncommand = [\"/usr/bin/true\"]\ncwd = {cwd:?}\n"
            ),
        )
        .unwrap();
        bench.update(cx, |b, cx| b.select_run_configuration("elsewhere", cx));
        draw(cx);
        // The button, and the action of the menu and the keymap.
        click(cx, "debug-button");
        assert!(
            bench.read_with(cx, |b, _| b.debug_view().is_none()),
            "{cwd}: no session"
        );
        refused(&bench, cx, "Not started: this project is in safe mode");
        bench.update_in(cx, |b, window, cx| b.menu_action("Debug", window, cx));
        refused(&bench, cx, "Not started: this project is in safe mode");
        assert!(bench.read_with(cx, |b, _| b.debug_view().is_none()));
    }
    assert!(
        editor.read_with(cx, |e, _| e.is_modified()),
        "nothing saved"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Behaviour 7: at every width of the window the banner has two lines at most.
#[gpui::test]
fn the_banner_has_two_lines_at_most(cx: &mut TestAppContext) {
    let (dir, _bench, cx) = open("banner", cx);
    for width in [1600., 1372., 1100., 900., 760.] {
        cx.simulate_resize(size(px(width), px(760.)));
        draw(cx);
        let [_, _, wide, high] = place(cx, "safe-mode-banner").unwrap();
        assert!(high <= 54., "{width}: {high} high, {wide} wide");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-0067 v18 AK-18: Search Everywhere says beforehand that safe mode refuses an action, and it does.
#[gpui::test]
fn the_search_says_the_refusal_before_return(cx: &mut TestAppContext) {
    let (dir, bench, cx) = open("search", cx);
    bench.update(cx, |b, cx| b.select_run_configuration("hello", cx));
    let will = |cx: &mut VisualTestContext| {
        draw(cx);
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            let line = tree.iter().find(|n| n.test_id() == Some("ew-will"));
            line.and_then(|n| n.raw_value())
                .unwrap_or_default()
                .to_owned()
        })
    };
    let ask = |id: &str, cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| b.menu_action("GotoAction", window, cx));
        let popup = bench.read_with(cx, |b, _| b.everywhere()).unwrap();
        popup.update(cx, |v, cx| v.set_query(id, cx));
        for _ in 0..600 {
            draw(cx);
            // Down to the action itself, whatever else matches.
            let there = |r: &Row| matches!(r, Row::Action(a) if a.id == id);
            let (at, on) = popup.read_with(cx, |v, _| {
                (
                    v.results().rows.iter().position(there),
                    v.results().selected,
                )
            });
            if let (Some(at), Some(on)) = (at, on) {
                (on..at).for_each(|_| cx.simulate_keystrokes("down"));
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("{id} is not found");
    };
    for (id, words) in [
        ("Run", "Not started: this project is in safe mode"),
        ("Debug", "Not started: this project is in safe mode"),
        (
            "ChangesView.Revert",
            "Not done: this project is in safe mode",
        ),
    ] {
        ask(id, cx);
        assert!(
            will(cx).ends_with("will be refused: safe mode"),
            "{id}: {}",
            will(cx)
        );
        cx.simulate_keystrokes("enter");
        refused(&bench, cx, words);
    }
    ask("SaveAll", cx);
    assert_eq!(will(cx), "Return will: run “Save All”");
    cx.simulate_keystrokes("escape");
    trust(&dir.join("project"), &bench, cx);
    ask("Run", cx);
    assert!(!will(cx).contains("refused"), "{}", will(cx));
    let _ = std::fs::remove_dir_all(&dir);
}
