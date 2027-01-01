//! `SPEC-0369` behaviour 14: in a small window at 150 % zoom, translated text stays readable:
//! Search Everywhere and the run configurations are no wider than the window, the tips of a
//! narrow empty editor break instead of being cut on both sides, a button of a choice keeps its
//! whole word and the explanations of System Settings are not squeezed to a column of syllables. A program of its own: the zoom and the language are every
//! window's.

#![cfg(target_os = "macos")]

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{
    CurrentIdeSettings, IdeSettingsFile, ide_settings, set_ide_settings,
};
use gpui::{TestAppContext, VisualTestContext, px};

fn draw(cx: &mut VisualTestContext) {
    // Twice and more: the zoom follows the settings after a frame.
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

#[gpui::test]
fn translated_text_stays_inside_a_small_window(cx: &mut TestAppContext) {
    ferris_idea_workbench::language::apply_at_start(&ferris_idea_core::IdeSettings::default());
    let root = std::env::temp_dir().join(format!("ferris-narrow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("project")).unwrap();
    let root = root.canonicalize().unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(root.join("settings.toml")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let project = root.join("project");
    // A repository with one commit, for the Git log.
    for args in [
        &["init", "-q"][..],
        &["commit", "-q", "--allow-empty", "-m", "Start"],
    ] {
        let done = std::process::Command::new("git")
            .current_dir(&project)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Ada")
            .env("GIT_AUTHOR_EMAIL", "ada@example.com")
            .env("GIT_COMMITTER_NAME", "Ada")
            .env("GIT_COMMITTER_EMAIL", "ada@example.com")
            .args(args)
            .status()
            .unwrap();
        assert!(done.success(), "git {args:?}");
    }
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&project, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    cx.update(|_, cx| {
        let mut settings = ide_settings(cx);
        settings.appearance.language = "bg".into();
        set_ide_settings(settings, cx).unwrap();
    });
    bench.update(cx, |b, cx| b.set_ide_zoom(150, cx));
    let act = |id: &str, cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
        draw(cx);
    };

    // A part of the focus line is whole or not there: in view it ends inside the line.
    let line = cx.debug_bounds("focus-line").expect("drawn");
    let area = cx.debug_bounds("focus-area").expect("drawn");
    assert!(
        area.right() <= line.right() || area.top() >= line.bottom(),
        "{area:?} cut by {line:?}"
    );

    act("SearchEverywhere", cx);
    let viewport = cx.update(|window, _| window.viewport_size());
    let popup = cx.debug_bounds("search-everywhere-popup").expect("drawn");
    assert!(
        popup.left() >= px(0.) && popup.right() <= viewport.width,
        "{popup:?} in {viewport:?}"
    );
    cx.simulate_keystrokes("escape");

    // Tool windows on both sides leave a narrow editor.
    act("ActivateStructureToolWindow", cx);
    act("ActivateDatabaseToolWindow", cx);
    let editor = cx.debug_bounds("empty-editor").expect("no file is open");
    for name in ["empty-editor-hints", "empty-editor-drop"] {
        let text = cx.debug_bounds(name).expect(name);
        assert!(
            text.left() >= editor.left() && text.right() <= editor.right(),
            "{name}: {text:?} in {editor:?}"
        );
    }
    bench.update_in(cx, |b, window, cx| {
        b.open_run_config_editor(None, window, cx)
    });
    draw(cx);
    let dialog = cx.debug_bounds("run-config-dialog").expect("open");
    assert!(
        dialog.left() >= px(0.) && dialog.right() <= viewport.width,
        "{dialog:?} in {viewport:?}"
    );
    cx.simulate_keystrokes("escape");
    draw(cx);

    use ferris_idea_workbench::settings_model::Page;
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::SystemSettings, window, cx)
    });
    draw(cx);
    for name in ["settings-system-hint-0", "settings-system-hint-1"] {
        let hint = cx.debug_bounds(name).expect(name);
        assert!(hint.size.width >= px(200.), "{name}: {hint:?}");
    }

    let open = |page: Page, cx: &mut VisualTestContext| {
        bench.update_in(cx, |b, window, cx| b.open_settings(page, window, cx));
        draw(cx);
    };
    let of = |name: String, cx: &mut VisualTestContext| {
        cx.debug_bounds(Box::leak(name.into_boxed_str()))
    };

    // The value of the setting that lowers security stays beside its badge, not under it.
    open(Page::Advanced, cx);
    let badge = cx.debug_bounds("settings-lowers-badge").expect("drawn");
    let value = cx.debug_bounds("settings-lowers-value").expect("drawn");
    assert!(!badge.intersects(&value), "{badge:?} over {value:?}");

    // A row grows with a label of two lines.
    open(Page::Editor, cx);
    for i in 0..12 {
        let row = of(format!("settings-editor-{i}-row"), cx).expect("drawn");
        let text = of(format!("settings-editor-{i}-text"), cx).expect("drawn");
        assert!(
            text.top() >= row.top() && text.bottom() <= row.bottom(),
            "row {i}: {text:?} in {row:?}"
        );
    }

    // The state of a dictionary takes one line, however long its words.
    open(Page::NaturalLanguages, cx);
    let heights: Vec<_> = (0..)
        .map_while(|i| of(format!("settings-dict-state-{i}"), cx))
        .map(|b| b.size.height)
        .collect();
    assert!(
        heights.len() > 1 && heights.iter().all(|h| *h == heights[0]),
        "{heights:?}"
    );

    // A button of a choice keeps its whole word: as wide as in a wide window.
    open(Page::Ai, cx);
    let narrow = cx
        .debug_bounds("settings-ai-claude-api-key")
        .expect("drawn");
    cx.simulate_resize(gpui::size(px(2200.), px(900.)));
    draw(cx);
    let wide = cx
        .debug_bounds("settings-ai-claude-api-key")
        .expect("drawn");
    assert_eq!(narrow.size.width, wide.size.width);
    cx.simulate_resize(gpui::size(px(1100.), px(760.)));
    cx.simulate_keystrokes("escape");
    draw(cx);

    // The hint of the Git log's empty details pane breaks inside the pane.
    act("ActivateVersionControlToolWindow", cx);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while cx.debug_bounds("git-log-select-hint").is_none() {
        assert!(std::time::Instant::now() < end, "the Git log shows no hint");
        std::thread::sleep(std::time::Duration::from_millis(20));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(300));
        draw(cx);
    }
    let pane = cx.debug_bounds("git-log-details-empty").expect("drawn");
    let hint = cx.debug_bounds("git-log-select-hint").expect("drawn");
    assert!(
        hint.left() >= pane.left() && hint.right() <= pane.right(),
        "{hint:?} in {pane:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
