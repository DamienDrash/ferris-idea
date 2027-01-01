//! Workspace scans: no fixed sleeps in the driver (`SPEC-0319` AK-3) and no system-wide synthetic
//! input anywhere (UISEC-9).

use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if p.is_dir() {
            if !matches!(name, "target" | ".git" | "node_modules" | "fuzz") {
                rust_files(&p, out);
            }
        } else if p
            .extension()
            .is_some_and(|x| x == "rs" || x == "swift" || x == "c")
        {
            out.push(p);
        }
    }
}

/// The source of the window self-test's executor: what runs its steps, not the steps.
fn selftest_executor(root: &Path) -> String {
    let text = std::fs::read_to_string(root.join("crates/app/src/workbench.rs")).unwrap();
    let start = text
        .find("impl Render for SelfTest {")
        .expect("the self-test's executor");
    let len = text[start..].find("\n}\n").expect("its end");
    text[start..start + len].to_owned()
}

/// AK-3: the driver crate, the window's driver host and the self-test's executor wait on frames,
/// never on a timer.
#[test]
fn ak3_no_fixed_sleep_in_the_driver() {
    let root = workspace();
    let mut files = Vec::new();
    rust_files(&root.join("crates/uidriver/src"), &mut files);
    for f in [
        "crates/app/src/ui_driver.rs",
        "crates/workbench/src/semantics.rs",
    ] {
        files.push(root.join(f));
    }
    let mut sources: Vec<(String, String)> = files
        .iter()
        .map(|f| {
            let text =
                std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            (f.display().to_string(), text)
        })
        .collect();
    let executor = selftest_executor(&root);
    assert!(executor.contains("Step::WaitFor"), "the executor was found");
    sources.push(("the self-test's executor".into(), executor));
    let mut found = Vec::new();
    for (name, text) in &sources {
        for (i, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if code.contains("thread::sleep") || code.contains(".timer(") {
                found.push(format!("{name}:{}: {}", i + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "fixed sleeps or timers in the driver:\n{}",
        found.join("\n")
    );
}

/// `Step::Act` stand-ins for clicks in the window self-test at the first implementation
/// (SPEC-0319 behaviour 44): they may only become fewer. Set-up that is not a user action uses
/// `Step::Setup`, clicks use the driver.
const STEP_ACT_STAND_INS: usize = 591;

/// `hit_targets::mark` sites at the first implementation: they may only become fewer, as views
/// get their annotation (`semantics::Annotated`).
const MARK_SITES: usize = 25;

fn count_lines(files: &[PathBuf], pattern: &str, skip: &[&str]) -> (usize, Vec<String>) {
    let mut n = 0;
    let mut at = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        for (i, line) in text.lines().enumerate() {
            let t = line.trim_start();
            if t.starts_with("//") || skip.iter().any(|s| line.contains(s)) {
                continue;
            }
            let k = line.matches(pattern).count();
            if k > 0 {
                n += k;
                at.push(format!("{}:{}", f.display(), i + 1));
            }
        }
    }
    (n, at)
}

/// AK-11: the ratchet of the self-test's migration; it fails when a stand-in or a mark is added.
#[test]
fn ak11_ratchet_stand_ins_and_marks_only_fall() {
    let root = workspace();
    let mut app = Vec::new();
    rust_files(&root.join("crates/app/src"), &mut app);
    // The executor's own matches on the variant are not stand-ins.
    let (acts, _) = count_lines(&app, "Step::Act(", &["Step::Act(_)", "Step::Act(act)"]);
    assert!(
        acts <= STEP_ACT_STAND_INS,
        "{acts} `Step::Act` stand-ins, more than the {STEP_ACT_STAND_INS} recorded: click through the UI driver (Step::Click by test id) or use Step::Setup for set-up (SPEC-0319 behaviour 44)"
    );
    let mut crates = Vec::new();
    rust_files(&root.join("crates"), &mut crates);
    crates.retain(|f| !f.ends_with("hit_targets.rs") && !f.ends_with("tests/it/scans.rs"));
    let (marks, at) = count_lines(&crates, "hit_targets::mark(", &[]);
    assert!(
        marks <= MARK_SITES,
        "{marks} `hit_targets::mark` sites, more than the {MARK_SITES} recorded: annotate the element with `.semantics(…)` instead (SPEC-0319 behaviour 44):\n{}",
        at.join("\n")
    );
    // A count that fell is progress: lower the record in the same change.
    if acts < STEP_ACT_STAND_INS || marks < MARK_SITES {
        eprintln!(
            "ratchet: {acts} stand-ins (recorded {STEP_ACT_STAND_INS}), {marks} marks (recorded {MARK_SITES}): lower the records"
        );
    }
}

/// AK-2: every click of the self-test's group `mouse` names its element for the UI driver; the
/// group uses no mark's place, no coordinates and no sleep.
#[test]
fn ak2_the_mouse_group_clicks_through_the_driver() {
    let text = std::fs::read_to_string(workspace().join("crates/app/src/workbench.rs")).unwrap();
    let from = text.find("fn mouse_steps() -> Vec<Step> {").unwrap();
    let group = &text[from..from + text[from..].find("\n}\n").unwrap()];
    let driven = group.matches(" ui(\"id=").count();
    assert!(driven >= 15, "{driven} clicks through the driver");
    for other in [
        "Step::Click",
        "Step::Hover",
        " click(",
        "hit_targets::get",
        "thread::sleep",
        "position:",
        "px(",
    ] {
        assert!(!group.contains(other), "the group uses {other}");
    }
}

/// UISEC-9: nothing in the workspace posts input system-wide. `CGEventCreateCopy` in the
/// self-test's native clicks only copies an event of Ferris IDEA's own queue to set its button
/// number; the copy is posted to Ferris IDEA only (`SPEC-0319` v2 behaviour 20a).
#[test]
fn uisec9_no_system_wide_input() {
    let root = workspace();
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    rust_files(&root.join("scripts"), &mut files);
    rust_files(&root.join("tests"), &mut files);
    let banned = [
        "CGEventPost",
        "CGEventCreateMouseEvent",
        "CGEventCreateKeyboardEvent",
        "CGEventCreateScrollWheelEvent",
        "CGEventTapCreate",
        "XTestFake",
        "XSendEvent",
        "SendInput(",
        "keybd_event",
        "mouse_event(",
        "AXUIElementPostKeyboardEvent",
        // Linux: XTEST through x11rb, a synthetic event sent through the X server, the
        // compositor's virtual pointer and keyboard, the kernel's input device (SPEC-0319 v5 20c).
        "xtest_fake_input",
        "send_event(",
        "zwlr_virtual_pointer",
        "zwp_virtual_keyboard",
        "/dev/uinput",
    ];
    // As a name of its own: `on_mouse_event(` of the toolkit is not `mouse_event(`.
    let words: Vec<regex::Regex> = banned
        .iter()
        .map(|b| {
            regex::Regex::new(&format!(r"(^|[^A-Za-z0-9_]){}", regex::escape(b))).expect("pattern")
        })
        .collect();
    let me = Path::new(file!()).file_name().unwrap();
    let mut found = Vec::new();
    for f in &files {
        if f.file_name() == Some(me) {
            continue;
        }
        let text = std::fs::read_to_string(f).unwrap_or_default();
        for (i, line) in text.lines().enumerate() {
            for (b, word) in banned.iter().zip(&words) {
                if line.contains(b) && word.is_match(line) {
                    found.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
                }
            }
        }
    }
    assert!(found.is_empty(), "system-wide input:\n{}", found.join("\n"));
    // Native events go to Ferris IDEA's own application queue only (macOS), or to the window's own
    // input handler (Linux, SPEC-0319 v5 behaviour 20c).
    let native = std::fs::read_to_string(root.join("crates/app/src/native_click.rs")).unwrap();
    assert!(native.contains("app.postEvent_atStart"));
    // The toolkit's input handler is called from that file only, once, and for pointer events only.
    let hook = ".dispatch_event(";
    assert_eq!(native.matches(hook).count(), 1, "one way into the window");
    let callers: Vec<_> = files
        .iter()
        .filter(|f| f.file_name() != Some(me) && !f.ends_with("crates/app/src/native_click.rs"))
        .filter(|f| {
            std::fs::read_to_string(f)
                .unwrap_or_default()
                .contains(hook)
        })
        .map(|f| f.display().to_string())
        .collect();
    assert!(
        callers.is_empty(),
        "the toolkit's input handler outside native_click.rs: {callers:?}"
    );
    let at = native.find("fn dispatch_pointer(").expect("the way in");
    let body = &native[at..at + native[at..].find("\n}\n").expect("its end")];
    assert!(body.contains("if pointer {\n        window.dispatch_event(event, cx);"));
    let kinds: Vec<&str> = body
        .match_indices("PlatformInput::")
        .filter_map(|(at, name)| {
            body[at + name.len()..]
                .split_once('(')
                .map(|(kind, _)| kind)
        })
        .collect();
    assert_eq!(
        kinds,
        ["MouseMove", "MouseDown", "MouseUp", "MouseExited", "Scroll"],
        "pointer events only"
    );
    // The origin of a key (SPEC-0363 behaviour 30) is told by the toolkit's platform layers alone.
    let forged: Vec<_> = files
        .iter()
        .filter(|f| f.file_name() != Some(me))
        .filter(|f| {
            let text = std::fs::read_to_string(f).unwrap_or_default();
            text.contains("set_key_origin(") || text.contains("CGEventSetSource")
        })
        .map(|f| f.display().to_string())
        .collect();
    assert!(forged.is_empty(), "key origins set by us: {forged:?}");
    // A native key marked as the keyboard's would get past that origin. Only the self-test's own
    // check of the origin makes one, in debug builds, and only F19, which does nothing in Ferris IDEA.
    let named = |word: &str| -> Vec<String> {
        files
            .iter()
            .filter(|f| f.file_name() != Some(me))
            .filter(|f| {
                std::fs::read_to_string(f)
                    .unwrap_or_default()
                    .contains(word)
            })
            .map(|f| f.strip_prefix(&root).unwrap_or(f).display().to_string())
            .collect()
    };
    const KEYS: &str = "crates/app/src/origin_keys.rs";
    for word in ["CGEventSource::new", "CGEvent::set_source"] {
        assert_eq!(named(word), [KEYS], "{word}");
    }
    assert_eq!(named("press_f19("), [KEYS, "crates/app/src/workbench.rs"]);
    let main = std::fs::read_to_string(root.join("crates/app/src/main.rs")).unwrap();
    assert!(
        main.contains("#[cfg(all(target_os = \"macos\", debug_assertions))]\nmod origin_keys;\n"),
        "no released build has the mark"
    );
    let keys = std::fs::read_to_string(root.join(KEYS)).unwrap();
    assert_eq!(keys.matches("app.postEvent_atStart(").count(), 1);
    assert_eq!(keys.matches("keyEventWithType").count(), 1);
    assert!(
        keys.contains("NSString::from_str(\"\\u{f716}\")")
            && keys.contains("            false,\n            80,\n"),
        "F19 alone"
    );
    let gpui = std::fs::read_to_string(root.join("vendor/gpui-0.3/gpui/src/window.rs")).unwrap();
    // Every change in gpui's window.rs is one of these functions: the focus
    // that a drawn prompt keeps (SPEC-0281 v4 behaviour 9) and withdrawing a prompt (SPEC-0053 v11
    // behaviour 8), the zoom of a window (SPEC-0061 v20 behaviour 69, which only rescales the
    // platform's positions before gpui dispatches them) and capturing the frame (SPEC-0319 v7
    // behaviour 53), and what a screen reader is told (SPEC-0319 behaviour 45: the frame's tree for
    // the system, the element around another one, the way to the focus, what the view answers when
    // a reader asks for an action) and where an element described for the driver is (behaviour 41),
    // which dispatch no input; and, in `dispatch_event` before the function named here, the name of a
    // key pressed with AltGr (SPEC-0028 v11 behaviour 15), which rewrites a key press the platform
    // sent and makes none.
    // A new change needs its place here.
    let changed: Vec<&str> = gpui
        .match_indices("Ferris IDEA change")
        .map(|(at, _)| {
            let rest = &gpui[at..];
            let f = rest.find("fn ").expect("a function after each change");
            rest[f + 3..]
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(
        changed,
        [
            "new",
            "focus",
            "focus_ignoring_prompt",
            "blur",
            "capture_frame",
            "zoom",
            "set_zoom",
            "unzoomed_input",
            "note_place",
            "promote_external_drag_to_platform",
            "fallback_prompt",
            "withdraw_prompt",
            "a11y_subtree",
            "enclosing_element",
            "focused_path",
            "answer_from_subtree",
            "handle_a11y_action",
        ],
        "the changes in gpui's window.rs"
    );
    for name in [
        "focus_ignoring_prompt",
        "fallback_prompt",
        "withdraw_prompt",
        "set_zoom",
        "unzoomed_input",
        "capture_frame",
        "a11y_subtree",
        "enclosing_element",
        "focused_path",
        "note_place",
        "answer_from_subtree",
    ] {
        let at = gpui.find(&format!("fn {name}(")).expect("the function");
        let end = at + gpui[at..].find("\n    }\n").expect("its end");
        // `dispatch_tree` is the frame's list of elements, which two of them read.
        assert!(
            !gpui[at..end]
                .replace(".dispatch_tree.", "")
                .contains("dispatch"),
            "{name} dispatches no input"
        );
    }
}

/// `SPEC-0281` v3 behaviour 8, AK-7: every question asked in the system's alert is listed here. The
/// ones that grant a right name the test that Space gives the answer which grants nothing; a new
/// question needs its row, and one that grants a right its test.
#[test]
fn every_question_in_an_alert_is_listed_with_the_test_of_its_focused_answer() {
    // (file, questions, the tests of those that grant a right)
    const QUESTIONS: [(&str, usize, &[&str]); 9] = [
        (
            "crates/app/src/mcp_http.rs",
            1,
            &["deny_is_the_default_and_holds_the_keyboard_focus"],
        ),
        // The self-test's own copy of the trust question; its answer is only recorded.
        ("crates/app/src/workbench.rs", 1, &[]),
        (
            "crates/workbench/src/preview_pane.rs",
            1,
            &["the_question_before_a_web_address_focuses_cancel"],
        ),
        (
            "crates/workbench/src/vault_git.rs",
            1,
            &["the_vault_question_focuses_deny"],
        ),
        // Delete; Save All, Don't Save, Cancel (`native_prompt_focus.rs`).
        ("crates/workbench/src/workbench_menus.rs", 1, &[]),
        (
            "crates/workbench/src/workbench_plugins_ui.rs",
            1,
            &["the_guard_question_focuses_cancel"],
        ),
        (
            "crates/workbench/src/workbench_remote_project.rs",
            1,
            &["the_pairing_question_focuses_cancel"],
        ),
        ("crates/workbench/src/workbench_tabs.rs", 1, &[]),
        // The trust question (its buttons and their test are in `trust_model.rs`); About.
        (
            "crates/workbench/src/workbench_view.rs",
            2,
            &["the_trust_question_focuses_preview_in_safe_mode"],
        ),
    ];
    let root = workspace();
    let mut found = std::collections::BTreeMap::new();
    let mut tests = String::new();
    for dir in ["crates/app/src", "crates/workbench/src"] {
        let mut files = Vec::new();
        rust_files(&root.join(dir), &mut files);
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let asks = text
                .lines()
                .filter(|l| !l.trim_start().starts_with("//") && l.contains("window.prompt("))
                .count();
            if asks > 0 {
                let name = file.strip_prefix(&root).unwrap().display().to_string();
                found.insert(name, asks);
            }
            tests.push_str(&text);
        }
    }
    let listed: std::collections::BTreeMap<_, _> = QUESTIONS
        .iter()
        .map(|(file, asks, _)| (file.to_string(), *asks))
        .collect();
    assert_eq!(found, listed, "the questions asked in an alert");
    for test in QUESTIONS.iter().flat_map(|(_, _, tests)| *tests) {
        assert!(tests.contains(&format!("fn {test}()")), "{test} is gone");
    }
}

/// ADR-0003 criterion 4: a window beside the active one draws at the display's rate. gpui 0.3.0
/// halves it by default, so every window starts from `ferris_idea_ui::window_defaults`.
#[test]
fn every_window_starts_from_our_defaults() {
    let root = workspace();
    let mut files = Vec::new();
    for dir in ["crates/app/src", "crates/workbench/src"] {
        rust_files(&root.join(dir), &mut files);
    }
    let mut windows = 0;
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let opened = text.matches("WindowOptions {\n").count()
            - text.matches("-> WindowOptions {\n").count();
        let ours = text.matches("..ferris_idea_ui::window_defaults()").count();
        assert_eq!(opened, ours, "{}", file.display());
        windows += opened;
    }
    assert!(windows >= 9, "{windows}");
    let ui = std::fs::read_to_string(root.join("crates/ui/src/lib.rs")).unwrap();
    assert!(ui.contains("inactive_frame_interval: None,"));
    assert!(ui.contains("low_power_frame_interval: None,"));
}
