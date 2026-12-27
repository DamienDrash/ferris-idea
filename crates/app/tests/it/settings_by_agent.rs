//! A change an agent makes with the tool `set_ide_settings` while a window is open is still in
//! `settings.toml` after the next change in that window (`SPEC-0129` v9 AK-12). The tool runs in a
//! process of its own, as an agent's server does; the settings folder is the test's own.

#![cfg(target_os = "macos")]

use std::process::Command;

use ferris_idea_core::load_ide_settings;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{self, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::keymaps::UserKeymapFile;
use ferris_idea_workbench::settings_model::Page;
use gpui::{TestAppContext, VisualTestContext, px};

#[gpui::test]
fn a_change_made_with_the_agents_tool_stays(cx: &mut TestAppContext) {
    let base =
        std::env::temp_dir().join(format!("ferris-idea-settings-agent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for folder in ["project", "settings"] {
        std::fs::create_dir_all(base.join(folder)).unwrap();
    }
    let base = base.canonicalize().unwrap();
    let (root, settings) = (base.join("project"), base.join("settings"));
    let file = settings.join("settings.toml");
    std::fs::write(
        settings.join("agent-permissions.toml"),
        format!(
            "[[workspace]]\npath = \"{}\"\nallow = [\"settings\"]\n",
            root.display()
        ),
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(UserKeymapFile(settings.join("keymaps/FerrisIDEA.toml")));
        cx.set_global(IdeSettingsFile(file.clone()));
        cx.set_global(ThemeFile(settings.join("theme")));
        appearance::apply_saved_settings(cx);
    });
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::Editor, window, cx)
    });
    cx.run_until_parked();

    let called = Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .arg("call")
        .arg(&root)
        .arg("set_ide_settings")
        .arg(r#"{"protected_branches": "main, release/*", "allow_force_push": false, "dry_run": false}"#)
        .env("FERRIS_IDEA_CONFIG_DIR", &settings)
        .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
        .output()
        .unwrap();
    assert!(
        called.status.success(),
        "{}",
        String::from_utf8_lossy(&called.stderr)
    );
    let saved = load_ide_settings(&file);
    assert_eq!(saved.vcs.protected_branches, "main, release/*");

    // The first switch of Editor › General, by the keyboard.
    let view = bench.read_with(cx, |b, _| b.settings_dialog()).unwrap();
    view.update_in(cx, |v, window, cx| {
        v.select_row(0, cx);
        window.focus(&v.focus(), cx);
    });
    cx.simulate_keystrokes("space");
    cx.run_until_parked();
    let saved = load_ide_settings(&file);
    assert!(saved.editor.strip_trailing_spaces, "the switch is saved");
    assert_eq!(saved.vcs.protected_branches, "main, release/*");
    assert!(!saved.vcs.allow_force_push);
    let _ = std::fs::remove_dir_all(base);
}
