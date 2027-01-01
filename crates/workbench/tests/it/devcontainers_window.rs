//! `SPEC-0371` v7 AK-14: Settings › Build, Execution, Deployment › Dev Containers in a window. The
//! person switches Debugger and sudo for this project and edits the allow list of feature
//! registries with real clicks, keys and typing; both files land in the test's own settings
//! folder, never in the project; every control declares the effect reserved for the person, so UI
//! automation cannot change them. Nothing is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_containers::devcontainer::{
    FEATURES_FILE, HARDENING_FILE, Switches, read_registries, read_switches,
};
use ferris_idea_uidriver::tree::Reserved;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics::{self, Effect};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{SettingsView, WorkbenchView};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-devc-window-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn node(cx: &mut VisualTestContext, name: &str) -> Option<ferris_idea_uidriver::tree::UiNode> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window))?;
        tree.iter()
            .filter(|n| n.test_id() == Some(name))
            .find(|n| n.visible_bounds.is_some_and(|r| r.w > 0. && r.h > 0.))
            .cloned()
    })
}

fn click(cx: &mut VisualTestContext, name: &str) {
    let n = node(cx, name).unwrap_or_else(|| panic!("{name} is drawn and in view"));
    let r = n.visible_bounds.unwrap();
    cx.simulate_click(
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.)),
        Modifiers::none(),
    );
    draw(cx);
}

fn dialog(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Entity<SettingsView> {
    bench
        .read_with(cx, |b, _| b.settings_dialog())
        .expect("Settings is open")
}

/// The control is the person's: the effect the UI driver refuses and the reserved mark.
fn persons(cx: &mut VisualTestContext, name: &str) {
    let n = node(cx, name).unwrap_or_else(|| panic!("{name} is drawn"));
    assert_eq!(n.effects, Some(vec![Effect::Trust]), "{name}");
    if name != "settings-devc-0" && name != "settings-devc-1" {
        assert_eq!(n.reserved, Some(Reserved::Settings), "{name}");
    }
}

#[gpui::test]
fn dev_container_switches_and_registries_are_the_persons(cx: &mut TestAppContext) {
    let settings = folder("settings");
    let root = folder("project");
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(900.)));
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::DevContainers, window, cx)
    });
    draw(cx);
    assert_eq!(
        dialog(&bench, cx).read_with(cx, |v, _| v.page()),
        Page::DevContainers
    );
    assert_eq!(
        Page::DevContainers.group(),
        Some("Build, Execution, Deployment")
    );

    // Both switches start off; the notes say what that keeps.
    let hardening = settings.join(HARDENING_FILE);
    assert_eq!(read_switches(&hardening, &root), Switches::default());
    for id in [
        "settings-devc-0",
        "settings-devc-1",
        "settings-devc-add",
        "settings-devc-registry-field",
    ] {
        persons(cx, id);
    }
    let note = node(cx, "settings-devc-sudo-note").unwrap();
    assert!(
        note.name().unwrap().starts_with("Off:"),
        "{:?}",
        note.name()
    );

    // A click switches Debugger on and stores it for this project only.
    click(cx, "settings-devc-0");
    assert_eq!(read_switches(&hardening, &root), Switches::default());
    persons(cx, "settings-exposes-turn-on");
    click(cx, "settings-exposes-turn-on");
    let on = Switches {
        debugger: true,
        sudo: false,
    };
    assert_eq!(read_switches(&hardening, &root), on);
    // Space on the selected row switches sudo; the note warns.
    dialog(&bench, cx).update(cx, |v, cx| v.select_row(1, cx));
    cx.simulate_keystrokes("space");
    draw(cx);
    assert_eq!(read_switches(&hardening, &root), on, "asks first");
    cx.simulate_keystrokes("right enter");
    draw(cx);
    assert_eq!(
        read_switches(&hardening, &root),
        Switches {
            debugger: true,
            sudo: true
        }
    );
    let note = node(cx, "settings-devc-sudo-note").unwrap();
    assert!(note.name().unwrap().starts_with("On:"), "{:?}", note.name());
    click(cx, "settings-devc-0");
    click(cx, "settings-devc-1");
    assert_eq!(read_switches(&hardening, &root), Switches::default());
    assert!(!root.join(HARDENING_FILE).exists() && !root.join(FEATURES_FILE).exists());

    // The allow list: typed into the field, added with Enter and with Add; a bad entry is refused.
    let features = settings.join(FEATURES_FILE);
    click(cx, "settings-devc-registry-field");
    cx.simulate_input("ghcr.io/devcontainers/features/");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        read_registries(&features),
        ["ghcr.io/devcontainers/features"]
    );
    click(cx, "settings-devc-registry-field");
    cx.simulate_input("Not A Registry");
    click(cx, "settings-devc-add");
    assert_eq!(read_registries(&features).len(), 1, "refused");
    let shown =
        dialog(&bench, cx).read_with(cx, |v, _| v.note().map(str::to_owned).unwrap_or_default());
    assert!(shown.starts_with("Not added"), "{shown}");
    click(cx, "settings-devc-registry-field");
    cx.simulate_keystrokes("cmd-a backspace");
    cx.simulate_input("localhost:5000");
    click(cx, "settings-devc-add");
    assert_eq!(
        read_registries(&features),
        ["ghcr.io/devcontainers/features", "localhost:5000"]
    );
    persons(cx, "settings-devc-registry-0");

    // Delete removes the selected entry.
    click(cx, "settings-devc-registry-0");
    cx.simulate_keystrokes("delete");
    draw(cx);
    assert_eq!(read_registries(&features), ["localhost:5000"]);
    let _ = std::fs::remove_dir_all(&settings);
    let _ = std::fs::remove_dir_all(&root);
}
