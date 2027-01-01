//! `SPEC-0078` v2 behaviour 3: the popup of a finding stays inside the window, also when its word
//! stands at the right and lower edge, at 100 % and at 150 % zoom. A program of its own: the zoom is every
//! window's.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile};
use gpui::{TestAppContext, VisualTestContext, px};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn the_popup_of_a_finding_stays_inside_the_window(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("ferris-finding-popup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("project")).unwrap();
    let root = root.canonicalize().unwrap();
    // A finding `rows` lines down and `columns` characters to the right.
    let write = |name: String, rows: usize, columns: usize| {
        let source = format!(
            "class A {{\n    void f() {{\n{}{}int unused = 1;\n    }}\n}}\n",
            "\n".repeat(rows),
            " ".repeat(columns)
        );
        let file = root.join("project").join(name);
        std::fs::write(&file, &source).unwrap();
        (file, source.find("unused").unwrap())
    };
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(root.join("settings.toml")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let project = root.join("project");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&project, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    for (number, (width, height, zoom)) in [
        (1100., 760., 100),
        (1100., 760., 150),
        (1440., 900., 100),
        (1440., 900., 150),
    ]
    .into_iter()
    .enumerate()
    {
        let case = format!("{width}x{height} at {zoom} %");
        cx.simulate_resize(gpui::size(px(width), px(height)));
        bench.update(cx, |b, cx| b.set_ide_zoom(zoom, cx));
        let open = |file: &std::path::Path, cx: &mut VisualTestContext| {
            bench.update_in(cx, |b, window, cx| {
                b.open(file, window, cx);
                b.focus_editor(window, cx);
            });
            // Twice and more: the zoom follows the settings after a frame.
            for _ in 0..3 {
                draw(cx);
            }
            bench
                .read_with(cx, |b, _| b.active_editor_entity())
                .expect("the editor")
        };
        // Where the editor draws its first characters, to put the word at the window's edges.
        let (probe, _) = write(format!("Probe{number}.java"), 0, 20);
        let editor = open(&probe, cx);
        let point = |offset: usize, cx: &mut VisualTestContext| {
            editor
                .read_with(cx, |e, _| e.point_below(offset))
                .expect("drawn")
        };
        let first = point(0, cx);
        let next = point("class A {\n".len(), cx);
        let one = point(1, cx);
        let viewport = cx.update(|window, _| window.viewport_size());
        let line = next.y - first.y;
        let column = one.x - first.x;
        let rows = ((viewport.height - px(55.) - first.y) / line) as usize - 2;
        let columns = ((viewport.width - px(150.) - first.x) / column) as usize - 4;

        let (file, at) = write(format!("Edge{number}.java"), rows, columns);
        let editor = open(&file, cx);
        editor.update(cx, |e, cx| e.select_range(at..at, cx));
        let started = std::time::Instant::now();
        let popup = loop {
            draw(cx);
            bench.update_in(cx, |b, window, cx| {
                b.menu_action("ShowErrorDescription", window, cx);
            });
            draw(cx);
            if let Some(popup) = cx.debug_bounds("doc-popup") {
                break popup;
            }
            assert!(started.elapsed().as_secs() < 30, "{case}: no popup");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let shown = cx.update(|window, _| window.zoom());
        assert!((shown - zoom as f32 / 100.).abs() < 0.01, "{case}: {shown}");
        let word = editor
            .read_with(cx, |e, _| e.point_below(at))
            .expect("the word is drawn");
        assert!(
            word.x < viewport.width
                && word.x + popup.size.width > viewport.width
                && word.y < viewport.height
                && word.y + popup.size.height > viewport.height,
            "{case}: the word at {word:?} does not test the edges of {viewport:?}"
        );
        assert!(
            popup.left() >= px(0.)
                && popup.right() <= viewport.width
                && popup.top() >= px(0.)
                && popup.bottom() <= viewport.height,
            "{case}: {popup:?} in {viewport:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}
