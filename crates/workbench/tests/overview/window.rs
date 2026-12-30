//! The windows of these tests: opened, drawn, pressed.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size};

static TURN: Mutex<()> = Mutex::new(());

/// The agents of one test at a time stand in the overview.
pub fn alone() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// A workspace and a settings folder of its own.
pub fn own_folders(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("ferris-idea-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, settings) = (base.join("ws"), base.join("settings"));
    for d in [&root, &settings] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(root.join("notes.txt"), "hello\n").unwrap();
    std::fs::write(settings.join("agent-host.toml"), "").unwrap();
    (
        root.canonicalize().unwrap(),
        settings.canonicalize().unwrap(),
    )
}

/// Settings of the test's own, with AI on.
pub fn settings_of(settings: &Path, cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        let mut ide = ferris_idea_core::IdeSettings::default();
        ide.ai.enabled = true;
        cx.set_global(CurrentIdeSettings(ide));
    });
}

pub fn window(
    root: &Path,
    settings: &Path,
    (w, h): (f32, f32),
    cx: &mut TestAppContext,
) -> (Entity<WorkbenchView>, &'static mut VisualTestContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    settings_of(settings, cx);
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(w), px(h)));
    cx.run_until_parked();
    (bench, cx)
}

pub fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Waits up to `secs` for `done`, moving the window's clock on between two looks. The limit is
/// asked only after a look, so what came during a slow redraw counts.
pub fn until(
    cx: &mut VisualTestContext,
    secs: u64,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        let late = Instant::now() >= end;
        draw(cx);
        if done(cx) {
            return;
        }
        assert!(!late, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(300));
    }
}

/// The node with test id `name` in the frame just drawn, if any of it is in view.
pub fn node(cx: &mut VisualTestContext, name: &str) -> Option<UiNode> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter()
            .filter(|n| n.test_id() == Some(name))
            .find(|n| n.visible_bounds.is_some_and(|r| r.w > 0. && r.h > 0.))
            .cloned()
    })
}

/// Presses `key` and lets it go; a focused button is pressed by both.
pub fn press(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_keystrokes(key);
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    draw(cx);
}

/// Whether the node with test id `name` has the focus.
pub fn focused(cx: &mut VisualTestContext, name: &str) -> bool {
    let Some(n) = node(cx, name) else {
        return false;
    };
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window)).is_some_and(|t| t.is_focused(n.id))
    })
}

pub fn click(cx: &mut VisualTestContext, name: &str) {
    let n = node(cx, name).unwrap_or_else(|| panic!("{name} is drawn and in view"));
    let r = n.visible_bounds.unwrap();
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_click(at, Modifiers::none());
    draw(cx);
}
