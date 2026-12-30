//! `SPEC-0061` v27 AK-46: at a zoom of 200 % the second line of an answer moves nothing. A program of
//! its own: the zoom is every window's.

#![cfg(target_os = "macos")]

use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile};
use ferris_idea_workbench::semantics::{self, Rect};
use ferris_idea_workbench::status_note_model::StatusAnswer;
use gpui::{TestAppContext, VisualTestContext, px};

const LONG: &str = "Nicht gestartet: „Werkstattverwaltung“ wurde nicht ausgeführt, weil die geänderte \
    Datei Einstellungen.java nicht gespeichert werden konnte";

fn node(cx: &mut VisualTestContext, id: &str) -> Option<Rect> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        Some(tree.iter().find(|n| n.test_id() == Some(id))?.bounds())
    })
}

#[gpui::test]
fn a_second_line_moves_nothing(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("ferris-answer-zoom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("project")).unwrap();
    let root = root.canonicalize().unwrap();
    let file = root.join("project/a.txt");
    std::fs::write(&file, "one\n".repeat(80)).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(root.join("settings.toml")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let at = root.join("project");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1440.), px(900.)));
    bench.update(cx, |b, cx| b.set_ide_zoom(200, cx));
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
        b.toggle_tool_window(ToolWindow::Run, window, cx);
        b.menu_action("FerrisIDEA.DismissAnswer", window, cx);
    });
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .unwrap();
    editor.update(cx, |e, cx| e.go_to(3, 0, cx));
    let frame = |cx: &mut VisualTestContext| {
        // Twice: the zoom follows the settings after a frame.
        for _ in 0..3 {
            node(cx, "answer");
        }
        let caret = editor.read_with(cx, |e, _| (e.painted_bounds(), e.scrolled_rows()));
        (bench.read_with(cx, |b, _| b.painted_frame()), caret)
    };
    let before = frame(cx);
    assert!((cx.update(|window, _| window.zoom()) - 2.0).abs() < 0.01);
    assert!(
        before.0.iter().any(|(n, _)| *n == "bottom"),
        "a panel is open"
    );
    let mut heights = Vec::new();
    for text in ["Nicht gestartet", LONG] {
        let answer = StatusAnswer::failure(text).with_button("Vertrauen…", "TrustProject");
        bench.update(cx, |b, cx| b.set_answer(answer, cx));
        assert_eq!(frame(cx), before, "{text}");
        // Spoken whole, however much of it the bar holds (SPEC-0319 AK-32).
        let spoken = cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            let live = tree.iter().filter(|n| n.node.live().is_some());
            live.map(|n| n.raw_value().unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
        });
        assert_eq!(spoken, [text]);
        let bar = before.0.iter().find(|(n, _)| *n == "status").unwrap().1;
        let sentence = node(cx, "answer").expect("the sentence");
        let button = node(cx, "answer-button").expect("the button");
        let cross = node(cx, "answer-dismiss").expect("the cross");
        for r in [sentence, button, cross] {
            assert!(r.y >= bar.y - 0.5, "{text}: {r:?} in {bar:?}");
            assert!(r.y + r.h <= bar.y + bar.h + 0.5, "{text}: {r:?} in {bar:?}");
            assert!(r.x >= 0. && r.x + r.w <= bar.x + bar.w, "{text}: {r:?}");
        }
        assert!(
            sentence.x + sentence.w <= button.x,
            "{text}: nothing covered"
        );
        assert!(button.x + button.w <= cross.x);
        heights.push(sentence.h);
    }
    assert_eq!(heights, [16., 32.], "one line and two");
    let _ = std::fs::remove_dir_all(&root);
}
