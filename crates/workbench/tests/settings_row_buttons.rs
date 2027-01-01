//! `SPEC-0126` AK-5: the entries of the lists in Settings (plugins, trusted locations, feature
//! registries, dictionaries) are switched off, lose their rights and are removed with the buttons of
//! their rows, once by clicks alone and once by keys alone. The trust file and the dictionaries lie
//! in the process's settings folder (`FERRIS_IDEA_CONFIG_DIR`), so the test runs itself again with
//! a folder of its own; the user's is never read or written.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_core::trust::{TrustKind, add_location, load_locations, trust_file};
use ferris_idea_plugins::{Holder, Permission, Target, grant_network, granted, network_grants};
use ferris_idea_uidriver::tree::{Effect, Reserved, UiNode};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{SettingsView, WorkbenchView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

/// Set in the child: the folder it works in.
const CHILD: &str = "FERRIS_IDEA_TEST_ROW_BUTTONS";

/// Runs `child` of this program with a settings folder of its own.
fn in_own_folder(child: &str) {
    let root = std::env::temp_dir().join(format!(
        "ferris-idea-row-buttons-{child}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("config")).unwrap();
    let root = root.canonicalize().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", child, "--nocapture", "--test-threads=1"])
        .env(CHILD, &root)
        .env("FERRIS_IDEA_CONFIG_DIR", root.join("config"))
        .output()
        .unwrap();
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&root);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("1 passed"), "the child ran: {said}");
}

#[test]
fn entries_are_managed_by_clicks_alone() {
    in_own_folder("clicks_child");
}

#[test]
fn entries_are_managed_by_keys_alone() {
    in_own_folder("keys_child");
}

/// A plugin that asks for two permissions and does nothing.
fn plugin(name: &str) -> Vec<u8> {
    let manifest = format!(
        r#"{{"name":"{name}","version":"1.0","permissions":["project-read","suggest-commands"],"actions":[{{"id":"a","title":"{name} It"}}]}}"#
    );
    let quoted = manifest.replace('"', "\\\"");
    let len = manifest.len();
    wat::parse_str(format!(
        r#"(module
  (memory (export "memory") 2)
  (data (i32.const 16) "{quoted}")
  (func (export "ferris_idea_alloc") (param i32) (result i32) (i32.const 8192))
  (func (export "ferris_idea_manifest") (result i64)
    (i64.or (i64.shl (i64.const 16) (i64.const 32)) (i64.const {len})))
  (func (export "ferris_idea_run") (param i32 i32 i32 i32) (result i64) (i64.const 0)))"#
    ))
    .unwrap()
}

struct Dialog<'a> {
    cx: &'a mut VisualTestContext,
    bench: Entity<WorkbenchView>,
    view: Entity<SettingsView>,
    config: PathBuf,
    plugins: PathBuf,
}

impl Dialog<'_> {
    fn node(&mut self, id: &str) -> Option<UiNode> {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
        self.cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window))?;
            tree.iter()
                .filter(|n| n.test_id() == Some(id))
                .find(|n| n.visible_bounds.is_some_and(|r| r.w > 0. && r.h > 0.))
                .cloned()
        })
    }

    /// The control that has the keys.
    fn focused(&mut self) -> String {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| window.draw(cx).clear(cx));
        self.cx.update(|window, _| {
            semantics::tree(semantics::window_id(window))
                .and_then(|t| t.focused().and_then(|n| n.test_id().map(str::to_owned)))
                .unwrap_or_default()
        })
    }

    fn click(&mut self, id: &str) {
        let n = self.node(id).unwrap_or_else(|| panic!("no {id} in view"));
        let r = n.visible_bounds.unwrap();
        let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.cx.simulate_click(at, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn show(&mut self, page: Page) {
        self.bench
            .update_in(self.cx, |b, window, cx| b.open_settings(page, window, cx));
        self.cx.run_until_parked();
        self.view = self
            .bench
            .read_with(self.cx, |b, _| b.settings_dialog())
            .expect("Settings is open");
        assert_eq!(self.view.read_with(self.cx, |v, _| v.page()), page);
    }

    /// Only the person presses `id`: the UI driver refuses what is reserved.
    fn reserved(&mut self, id: &str) -> (Option<Vec<Effect>>, Option<Reserved>) {
        let n = self.node(id).unwrap_or_else(|| panic!("no {id} in view"));
        (n.effects.clone(), n.reserved)
    }

    fn rights(&self, file: &str) -> [bool; 2] {
        [Permission::ProjectRead, Permission::SuggestCommands]
            .map(|p| granted(&self.plugins, file, p))
    }

    fn trusted(&self) -> Vec<PathBuf> {
        let file = trust_file().unwrap();
        assert!(file.starts_with(&self.config), "the test's own folder");
        (load_locations(&file).unwrap().into_iter())
            .map(|l| l.path)
            .collect()
    }

    fn registries(&self) -> Vec<String> {
        use ferris_idea_containers::devcontainer::{FEATURES_FILE, read_registries};
        read_registries(&self.config.join(FEATURES_FILE))
    }

    fn used(&mut self) -> String {
        self.view
            .read_with(self.cx, |v, _| v.ide().editor.spelling_dictionary.clone())
    }

    fn has(&self, name: &str) -> bool {
        self.plugins.join(name).exists()
    }
}

/// Two plugins, two trusted locations, two registries and a downloaded German dictionary.
fn dialog(root: &Path, cx: &mut TestAppContext, test: impl FnOnce(Dialog<'_>, &[PathBuf; 2])) {
    let config = root.join("config");
    let project = root.join("project");
    let plugins = root.join("plugins");
    let trusted = [root.join("a-first"), root.join("b-second")];
    for d in [&project, &plugins, &trusted[0], &trusted[1]] {
        std::fs::create_dir_all(d).unwrap();
    }
    for (file, name) in [("one", "One"), ("two", "Two")] {
        std::fs::write(plugins.join(format!("{file}.wasm")), plugin(name)).unwrap();
    }
    grant_network(&plugins, "one", &Target::new("db.test", 5432), Holder::User).unwrap();
    for t in &trusted {
        add_location(&trust_file().unwrap(), t, TrustKind::Folder).unwrap();
    }
    {
        use ferris_idea_containers::devcontainer::{FEATURES_FILE, write_registries};
        let list = ["ghcr.io/one".to_owned(), "ghcr.io/two".to_owned()];
        write_registries(&config.join(FEATURES_FILE), &list).unwrap();
    }
    let words = config.join("dictionaries");
    std::fs::create_dir_all(&words).unwrap();
    for (ext, text) in [("dic", "1\nHaus\n"), ("aff", "SET UTF-8\n")] {
        std::fs::write(words.join(format!("{}.{ext}", downloaded().1)), text).unwrap();
    }

    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(config.join("settings.toml")));
        cx.set_global(ThemeFile(config.join("theme")));
        // Named, or the only downloaded dictionary would be the one in use.
        let mut ide = ferris_idea_core::IdeSettings::default();
        ide.editor.spelling_dictionary = "en_US".into();
        cx.set_global(CurrentIdeSettings(ide));
    });
    let at = project.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    let folder = plugins.clone();
    bench.update_in(cx, |b, window, cx| {
        b.set_plugins_dir(folder);
        b.reload_plugins(cx);
        b.open_settings(Page::Plugins, window, cx);
    });
    cx.run_until_parked();
    let view = bench
        .read_with(cx, |b, _| b.settings_dialog())
        .expect("Settings is open");
    let trusted = trusted.map(|t| t.canonicalize().unwrap());
    test(
        Dialog {
            cx,
            bench,
            view,
            config,
            plugins,
        },
        &trusted,
    );
}

/// A dictionary of the catalog that is not built in: its row and code.
fn downloaded() -> (usize, &'static str) {
    use ferris_idea_languages::dictionaries as d;
    (d::CATALOG.iter().enumerate())
        .find(|(_, e)| !d::is_built_in(e.code))
        .map(|(i, e)| (i, e.code))
        .unwrap()
}

#[gpui::test]
fn clicks_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    dialog(&root, cx, |mut d, trusted| {
        // Plugins: switched off and on, rights given and withdrawn, network, the question.
        d.click("settings-row-disable-0");
        assert!(d.has("one.wasm.disabled") && !d.has("one.wasm"));
        d.click("settings-row-enable-0");
        assert!(d.has("one.wasm"));
        assert_eq!(d.rights("one"), [false, false]);
        assert!(d.node("settings-row-withdraw-0").is_none(), "it has none");
        let person = (Some(vec![Effect::Write]), Some(Reserved::Decision));
        for id in ["disable", "grant", "revoke", "remove"] {
            assert_eq!(d.reserved(&format!("settings-row-{id}-0")), person, "{id}");
        }
        d.click("settings-row-grant-0");
        assert_eq!(d.rights("one"), [true, true]);
        assert_eq!(d.rights("two"), [false, false], "only its own row");
        assert!(d.node("settings-row-grant-0").is_none(), "it has them all");
        // With only some of them both are there: withdrawing gives nothing first.
        ferris_idea_plugins::set_granted(&d.plugins, "one", Permission::ProjectRead, false)
            .unwrap();
        d.view.update(d.cx, |_, cx| cx.notify());
        assert!(d.node("settings-row-grant-0").is_some());
        d.click("settings-row-withdraw-0");
        assert_eq!(d.rights("one"), [false, false]);
        d.click("settings-row-revoke-0");
        assert!(network_grants(&d.plugins).is_empty());
        assert!(d.node("settings-row-revoke-0").is_none());

        d.click("settings-row-remove-0");
        assert!(d.has("one.wasm"), "the first click only asks");
        d.click("settings-row-keep-0");
        assert!(d.has("one.wasm"));
        d.click("settings-row-remove-0");
        // A press on another row ends the question.
        d.click("settings-row-grant-1");
        assert!(d.node("settings-row-keep-0").is_none());
        d.click("settings-row-remove-0");
        assert!(d.has("one.wasm"), "asked again");
        d.click("settings-row-remove-0");
        assert!(!d.has("one.wasm"));
        assert!(d.has("two.wasm"));
        assert_eq!(d.rights("two"), [true, true]);

        d.show(Page::TrustedLocations);
        assert_eq!(d.trusted(), trusted);
        assert_eq!(
            d.reserved("settings-row-remove-1"),
            (Some(vec![Effect::Trust]), Some(Reserved::Trust))
        );
        d.click("settings-row-remove-1");
        assert_eq!(d.trusted(), trusted[..1]);
        d.click("settings-row-remove-0");
        assert!(d.trusted().is_empty());

        d.show(Page::DevContainers);
        assert_eq!(
            d.reserved("settings-row-remove-2"),
            (Some(vec![Effect::Trust]), Some(Reserved::Settings))
        );
        d.click("settings-row-remove-2");
        assert_eq!(d.registries(), ["ghcr.io/two"]);

        d.show(Page::NaturalLanguages);
        let (row, code) = downloaded();
        d.click(&format!("settings-row-use-{row}"));
        assert!(d.used().split(',').any(|c| c == code), "{}", d.used());
        d.click(&format!("settings-row-leave-{row}"));
        assert!(!d.used().split(',').any(|c| c == code), "{}", d.used());
        d.click(&format!("settings-row-remove-{row}"));
        assert!(
            !d.config
                .join("dictionaries")
                .join(format!("{code}.dic"))
                .exists()
        );
        assert!(d.node(&format!("settings-row-remove-{row}")).is_none());
    });
}

#[gpui::test]
fn keys_child(cx: &mut TestAppContext) {
    let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    dialog(&root, cx, |mut d, trusted| {
        // Disable, Grant, Revoke, Remove; the second plugin is left as it is.
        d.keys("right enter");
        assert!(d.has("one.wasm.disabled"));
        d.keys("right space");
        assert!(d.has("one.wasm"));
        d.keys("right right");
        assert_eq!(d.focused(), "settings-row-grant-0", "→ stands on it");
        d.keys("enter");
        assert_eq!(d.rights("one"), [true, true]);
        // Now Disable, Withdraw, Revoke, Remove.
        d.keys("right right enter");
        assert_eq!(d.rights("one"), [false, false]);
        d.keys("right right right enter");
        assert!(network_grants(&d.plugins).is_empty());

        // Remove asks and the keys stand on Keep: Enter keeps it, Esc too and stays in Settings.
        d.keys("right right right enter");
        assert_eq!(d.focused(), "settings-row-keep-0");
        d.keys("enter");
        assert!(d.node("settings-row-keep-0").is_none());
        d.keys("delete");
        assert_eq!(d.focused(), "settings-row-keep-0");
        d.keys("escape");
        assert!(d.node("settings-row-keep-0").is_none());
        assert!(
            d.bench
                .read_with(d.cx, |b, _| b.settings_dialog())
                .is_some()
        );
        assert!(d.has("one.wasm"));
        // ← goes to Remove and no further.
        d.keys("delete left left left enter");
        assert!(!d.has("one.wasm"));
        assert!(d.has("two.wasm"));
        assert_eq!(d.rights("two"), [false, false]);

        d.show(Page::TrustedLocations);
        d.keys("down right enter");
        assert_eq!(d.trusted(), trusted[..1]);
        // Enter on the row itself does nothing.
        d.keys("enter");
        assert_eq!(d.trusted(), trusted[..1]);
        d.keys("right space");
        assert!(d.trusted().is_empty());

        d.show(Page::DevContainers);
        d.keys("down down down right enter");
        assert_eq!(d.registries(), ["ghcr.io/one"]);
        // Tab goes from the rows into the field and on to Add (SPEC-0388 behaviour 67).
        d.keys("tab");
        d.cx.simulate_input("ghcr.io/three");
        d.keys("tab");
        assert_eq!(d.focused(), "settings-devc-add");
        d.keys("enter");
        assert_eq!(d.registries(), ["ghcr.io/one", "ghcr.io/three"]);
        d.keys("tab");
        d.cx.simulate_input("ghcr.io/four");
        d.keys("enter");
        assert_eq!(d.registries().len(), 3, "Enter in the field adds");

        d.show(Page::NaturalLanguages);
        let (row, code) = downloaded();
        d.keys(&vec!["down"; row].join(" "));
        // Use, Remove; then Stop Using, Remove.
        d.keys("right enter");
        assert!(d.used().split(',').any(|c| c == code), "{}", d.used());
        d.keys("right enter");
        assert!(!d.used().split(',').any(|c| c == code), "{}", d.used());
        d.keys("right right enter");
        assert!(
            !d.config
                .join("dictionaries")
                .join(format!("{code}.dic"))
                .exists()
        );
    });
}
