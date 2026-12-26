//! A tool window that holds the keyboard focus and stops being painted, as the terminal does when
//! a run takes its place, leaves the focus on an element the window knows: else the menu bar's
//! items are grey and keys reach nothing until a click (`SPEC-0275` v7 behaviour 28a).

#![cfg(target_os = "macos")]

use ferris_idea_ui::tool_windows::ToolWindow;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{IdeSettingsFile, THEME_LOG, ThemeFile, ThemeLog};
use ferris_idea_workbench::menu_bar::IdeAction;
use gpui::{TestAppContext, VisualTestContext, px};

#[gpui::test]
fn menu_actions_stay_available_when_the_focused_tool_window_is_hidden(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("ferris-idea-hidden-focus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "text\n").unwrap();
    let root = root.canonicalize().unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(ThemeLog(dir.join(THEME_LOG)));
    });
    let file = root.join("a.txt");
    let window = {
        let root = root.clone();
        cx.add_window(move |_, cx| WorkbenchView::new(&root, cx))
    };
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.toggle_tool_window(ToolWindow::Problems, window, cx);
    });
    cx.run_until_parked();
    let available = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let action = IdeAction {
                id: "CompactMode".into(),
            };
            window.is_action_available(&action, cx)
        })
    };
    assert!(
        bench.update_in(cx, |b, window, cx| b.tool_window_focused(
            ToolWindow::Problems,
            window,
            cx
        )),
        "the tool window has the focus"
    );
    assert!(available(cx));

    // Gone from the window without anybody moving the focus.
    bench.update(cx, |b, cx| {
        let _hidden = b.hide_bottom_windows(cx);
    });
    cx.run_until_parked();
    assert!(available(cx), "the menu's actions reach the window");
    let _ = std::fs::remove_dir_all(&dir);
}
