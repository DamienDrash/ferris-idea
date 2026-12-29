//! `SPEC-0278` v12 behaviour 5 (AK-20): Rerun in the Debug window asks for the trust again. A test
//! binary of its own, because the trust that goes is the one of the whole process.

#![cfg(target_os = "macos")]

use std::time::{Duration, Instant};

use ferris_idea_core::trust;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use gpui::{TestAppContext, VisualTestContext, px, size};

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

#[track_caller]
fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(cx) {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(100));
        draw(cx);
    }
}

#[gpui::test]
fn a_rerun_is_refused_when_the_trust_has_gone(cx: &mut TestAppContext) {
    trust::enforce();
    cx.executor().allow_parking();
    let dir = std::env::temp_dir().join(format!("ferris-rerun-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/.ferris-idea")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    let file = root.join("a.txt");
    std::fs::write(&file, "one\n").unwrap();
    std::fs::write(
        root.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"quiet\"\ncommand = [\"/usr/bin/true\"]\n",
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    trust::trust_all_for_process();
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    bench.update(cx, |b, cx| b.select_run_configuration("quiet", cx));
    draw(cx);

    // While the project is trusted, Debug starts and Rerun starts again.
    bench.update_in(cx, |b, window, cx| b.menu_action("Debug", window, cx));
    draw(cx);
    let view = bench
        .read_with(cx, |b, _| b.debug_view())
        .unwrap_or_else(|| {
            let answer = bench.read_with(cx, |b, _| b.status_answer());
            panic!("no session: {answer:?}")
        });
    until(cx, "the first session ends", |cx| {
        view.read_with(cx, |v, _| !v.active())
    });
    assert!(bench.update(cx, |b, cx| b.rerun_debug(cx)));
    assert!(view.read_with(cx, |v, _| v.active()), "a second session");
    until(cx, "the second session ends", |cx| {
        view.read_with(cx, |v, _| !v.active())
    });

    trust::stop_trusting_all_for_process();
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.replace_text("typed\n", cx));
    let focus = view.read_with(cx, |v, _| v.focus());
    cx.update(|window, cx| window.focus(&focus, cx));
    draw(cx);
    // By the action, as the key and the menu do, and directly, as the button does.
    for by_action in [true, false] {
        if by_action {
            bench.update_in(cx, |b, window, cx| b.menu_action("Rerun", window, cx));
        } else {
            bench.update(cx, |b, cx| b.rerun_debug(cx));
        }
        assert!(!view.read_with(cx, |v, _| v.active()), "no session");
        draw(cx);
        let answer = bench.read_with(cx, |b, _| b.status_answer()).unwrap();
        let words = "Not started: this project is in safe mode";
        assert!(answer.text.starts_with(words), "{answer:?}");
        assert_eq!(answer.button.unwrap().action, "TrustProject");
        assert!(!cx.has_pending_prompt(), "only the button asks");
        assert!(
            editor.read_with(cx, |e, _| e.is_modified()),
            "nothing saved"
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\n");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
