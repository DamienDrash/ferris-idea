//! Keys of a client in the dialogs and popups of the real window (`SPEC-0319` v15 behaviours 56f
//! to 56h, UISEC-23): Enter needs the right of the button it presses. Calls come from a scripted
//! MCP client over the window's own HTTP server, as in `ui_driver_window_tests.rs`.

use std::path::Path;

use ferris_idea_workbench::WorkbenchView;
use gpui::{Context, TestAppContext};
use serde_json::json;

use crate::f083_driver_tests::act_asked;
use crate::ui_driver_window_tests::{WINDOWS, agent, call, project, window};

fn git(root: &Path, args: &[&str]) {
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

/// A project with two commits and a change that can be stashed.
fn repository(tag: &str, rights: &[&str]) -> (std::path::PathBuf, std::path::PathBuf) {
    let (root, settings) = project(tag, true, rights);
    git(&root, &["init", "-q"]);
    git(&root, &["add", "src"]);
    git(&root, &["commit", "-qm", "one"]);
    git(&root, &["add", "Cargo.toml"]);
    git(&root, &["commit", "-qm", "two"]);
    std::fs::write(
        root.join("src/main.rs"),
        "fn main() { let _changed = 1; }\n",
    )
    .unwrap();
    (root, settings)
}

type Open = fn(&mut WorkbenchView, &mut gpui::Window, &mut Context<WorkbenchView>);
type IsOpen = fn(&WorkbenchView) -> bool;

/// UISEC-23, one dialog or popup per class of effect: with `ui` and `write` alone Enter is
/// refused with the name of the missing right and changes nothing, and Escape still closes it.
#[gpui::test]
fn uisec23_enter_in_a_dialog_needs_the_right_of_its_button(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = repository("dialog-keys", &["ui", "write"]);
    let mut w = window(&root, &settings, true, cx);
    let mut client = agent(&settings);
    let bench = w.bench.clone();
    let cases: &[(&str, &str, Open, IsOpen)] = &[
        (
            "Push",
            "vcs-write",
            |b, window, cx| b.open_push(window, cx),
            |b| b.push_dialog().is_some(),
        ),
        (
            "Update Project",
            "vcs-write",
            |b, window, cx| b.open_update(window, cx),
            |b| b.update_dialog().is_some(),
        ),
        (
            "Rebase",
            "vcs-write",
            |b, window, cx| b.open_rebase("HEAD~1", window, cx),
            |b| b.rebase_dialog().is_some(),
        ),
        (
            "Stash Changes",
            "vcs-write",
            |b, window, cx| b.open_stash_dialog(window, cx),
            |b| b.stash_dialog().is_some(),
        ),
        (
            "Attach to Process",
            "debug",
            |b, window, cx| b.open_attach(window, cx),
            |b| b.attach_dialog().is_some(),
        ),
        (
            "Run",
            "run",
            |b, window, cx| b.open_run_chooser(window, cx),
            |b| b.run_chooser().is_some(),
        ),
        (
            "Join Project by Link",
            "reserved",
            |b, window, cx| b.open_join_dialog(window, cx),
            |b| b.join_model().is_some(),
        ),
    ];
    for (name, right, open, is_open) in cases {
        bench.update_in(w.cx, open);
        w.cx.run_until_parked();
        assert!(w.cx.update(|_, cx| is_open(bench.read(cx))), "{name} opens");
        // The dialogs take Enter whatever is held with it.
        let mut c = client;
        for keys in ["enter", "alt-enter", "shift-enter"] {
            let enter = json!({"action": "press", "keys": keys});
            // The user is asked for the button's right and says no.
            let (next, r, asked) = act_asked(&mut w, c, enter, "Deny");
            c = next;
            let e = r.expect_err(name);
            // ⇧Enter also has a keymap action that nobody declared: refused without a question.
            let unknown = keys == "shift-enter" && e.starts_with("undeclared");
            assert!(e.contains(right) || unknown, "{keys} in {name}: {e}");
            let person = *right == "reserved" || unknown;
            assert_eq!(asked.is_none(), person, "{keys} in {name}: {asked:?}");
            assert!(
                w.cx.update(|_, cx| is_open(bench.read(cx))),
                "{name} is still open after {keys}"
            );
        }
        let escape = json!({"action": "press", "keys": "escape"});
        let (c, r) = call(&mut w, c, "ui_act", escape);
        r.unwrap_or_else(|e| panic!("Escape in {name}: {e}"));
        w.cx.run_until_parked();
        assert!(
            !w.cx.update(|_, cx| is_open(bench.read(cx))),
            "Escape closes {name}"
        );
        client = c;
    }
    let changed = std::fs::read_to_string(root.join("src/main.rs")).unwrap();
    assert!(changed.contains("_changed"), "nothing was stashed");
}

/// UISEC-23, the other way round: with the right of the button and without `write` Enter works.
#[gpui::test]
fn uisec23_enter_in_a_dialog_takes_the_right_of_its_button(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = repository("dialog-right", &["ui", "vcs-write"]);
    let mut w = window(&root, &settings, true, cx);
    let client = agent(&settings);
    let bench = w.bench.clone();
    bench.update_in(w.cx, |b, window, cx| b.open_stash_dialog(window, cx));
    w.cx.run_until_parked();
    let enter = json!({"action": "press", "keys": "enter"});
    let (_client, r) = call(&mut w, client, "ui_act", enter);
    let r = r.unwrap();
    assert_eq!(r["effects"], json!(["vcs-write"]), "{r}");
    w.cx.run_until_parked();
    assert!(w.cx.update(|_, cx| bench.read(cx).stash_dialog().is_none()));
}

/// UISEC-23, several keys in one call: a key that opens a popup does not take the next one with
/// it; Enter is judged by the popup that is open by then.
#[gpui::test]
fn uisec23_a_later_key_is_judged_by_what_the_first_opened(cx: &mut TestAppContext) {
    let _one = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let (root, settings) = project("dialog-later", true, &["ui", "write"]);
    let mut w = window(&root, &settings, true, cx);
    let client = agent(&settings);
    let bench = w.bench.clone();
    bench.update_in(w.cx, |b, window, cx| {
        b.open_at(&root.join("src/main.rs"), None, None, window, cx)
    });
    w.cx.run_until_parked();
    let both = json!({"action": "press", "keys": "ctrl-alt-r enter"});
    let (_client, r) = call(&mut w, client, "ui_act", both);
    let e = r.expect_err("Enter in Run… needs `run`");
    assert!(e.contains("run") && e.contains("was not delivered"), "{e}");
    assert!(
        w.cx.update(|_, cx| bench.read(cx).run_chooser().is_some()),
        "the first key opened Run…, and nothing was chosen in it"
    );
}
