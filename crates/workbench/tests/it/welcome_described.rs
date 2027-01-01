//! `SPEC-0355` v9 behaviour 11a (AK-11, AK-12): the Welcome window says what it shows, with the keyboard
//! alone and with the mouse alone. In a window of the test harness, with the test's own files.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;

use ferris_idea_uidriver::Role;
use ferris_idea_uidriver::tree::UiNode;
use ferris_idea_workbench::welcome_model::Section;
use ferris_idea_workbench::welcome_view::{show, welcome_window};
use ferris_idea_workbench::{WelcomeView, semantics};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use super::{welcome_ssh, welcome_window as window};

type Said = BTreeMap<String, UiNode>;

fn open(cx: &mut TestAppContext) -> (Entity<WelcomeView>, &mut VisualTestContext) {
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(show);
    cx.run_until_parked();
    let handle = cx.update(|cx| welcome_window(cx)).unwrap();
    let view = handle.root(cx).unwrap();
    (
        view,
        VisualTestContext::from_window(handle.into(), cx).into_mut(),
    )
}

/// What the parts of the window say, by test id: each has a role and a name, and none is there twice.
#[track_caller]
fn said(cx: &mut VisualTestContext) -> Said {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let mut all = BTreeMap::new();
        for node in tree.iter() {
            let id = node.test_id().unwrap_or_default().to_owned();
            if !id.starts_with("welcome-") {
                continue;
            }
            assert_ne!(node.role(), Role::GenericContainer, "no role: {id}");
            let words = node.name().or(node.raw_value()).unwrap_or_default();
            assert!(!words.trim().is_empty(), "no name: {id}");
            assert!(
                all.insert(id.clone(), node.clone()).is_none(),
                "twice: {id}"
            );
        }
        all
    })
}

fn told(node: &UiNode) -> &str {
    node.node.description().unwrap_or_default()
}

fn words(node: &UiNode) -> &str {
    node.name().or(node.raw_value()).unwrap_or_default()
}

/// The part a screen reader reads at the focus.
fn announced(cx: &mut VisualTestContext) -> Option<String> {
    said(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let node = tree.announced().or(tree.around_focus())?;
        node.test_id().map(str::to_owned)
    })
}

/// Presses and releases each key: a focused control acts on the release.
fn keys(cx: &mut VisualTestContext, keys: &'static str) {
    for key in keys.split(' ') {
        let keystroke = gpui::Keystroke::parse(key).unwrap().with_simulated_ime();
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        cx.run_until_parked();
    }
}

#[track_caller]
fn click(cx: &mut VisualTestContext, id: &str) {
    let all = said(cx);
    let node = all.get(id).unwrap_or_else(|| panic!("no {id}"));
    let (x, y) = node.visible_bounds.expect("in view").centre();
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    cx.run_until_parked();
}

/// Tab until a screen reader reads `id`.
#[track_caller]
fn tab_to(cx: &mut VisualTestContext, id: &str) {
    for _ in 0..60 {
        if announced(cx).as_deref() == Some(id) {
            return;
        }
        keys(cx, "tab");
    }
    panic!("Tab does not reach {id}");
}

/// AK-11: the projects, their search, the menu and the answers.
#[gpui::test]
fn the_welcome_window_says_its_projects(cx: &mut TestAppContext) {
    let dir = window::folder("described");
    window::isolate(cx, &dir);
    let shop = dir.join("shop");
    std::fs::create_dir_all(shop.join(".git")).unwrap();
    std::fs::write(shop.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let list = format!("{}\n{}\n", shop.display(), dir.join("gone").display());
    std::fs::write(dir.join("recent-projects"), list).unwrap();
    let (view, cx) = open(cx);

    let all = said(cx);
    let field = &all["welcome-search"];
    assert_eq!(field.role(), Role::SearchInput);
    assert_eq!(announced(cx).as_deref(), Some("welcome-search"));
    assert_eq!(all["welcome-recent"].role(), Role::List);
    let row = &all["welcome-project-0"];
    assert_eq!((row.role(), words(row)), (Role::ListItem, "shop"));
    assert!(told(row).starts_with("main, "), "{}", told(row));
    assert!(told(row).ends_with("shop"), "{}", told(row));
    assert_eq!(row.selected(), Some(true));
    assert!(told(&all["welcome-project-1"]).starts_with("missing, "));
    assert_eq!(told(&all["welcome-remove-0"]), "shop");
    assert_eq!(all["welcome-gear"].expanded(), Some(false));

    // The focus stays in the field: the chosen row is spoken when it changes.
    let chosen = |all: &Said| {
        let node = &all["welcome-chosen"];
        assert_eq!(node.live(), Some("polite"));
        words(node).to_owned()
    };
    assert!(chosen(&all).starts_with("shop, main, "));
    keys(cx, "down");
    assert!(chosen(&said(cx)).starts_with("gone, missing, "));
    // So is the answer.
    keys(cx, "enter");
    let note = said(cx)["welcome-note"].clone();
    assert_eq!(note.live(), Some("polite"));
    assert!(words(&note).contains("no longer exists"));
    keys(cx, "z z z");
    let all = said(cx);
    assert_eq!(all["welcome-search"].raw_value(), Some("zzz"));
    assert!(all["welcome-recent-no-match"].live().is_some());
    assert!(!all.contains_key("welcome-chosen"));
    keys(cx, "escape");

    // In the list the row itself is read.
    for id in ["welcome-new-project", "welcome-open", "welcome-clone"] {
        tab_to(cx, id);
        assert_eq!(said(cx)[id].role(), Role::Button);
    }
    tab_to(cx, "welcome-project-0");
    keys(cx, "down");
    assert_eq!(announced(cx).as_deref(), Some("welcome-project-1"));
    tab_to(cx, "welcome-remove-1");
    keys(cx, "enter");
    assert!(!said(cx).contains_key("welcome-project-1"));

    // The menu by keyboard, then by mouse.
    tab_to(cx, "welcome-gear");
    keys(cx, "enter");
    let all = said(cx);
    assert_eq!(all["welcome-gear"].expanded(), Some(true));
    assert_eq!(all["welcome-gear-menu"].role(), Role::Menu);
    assert_eq!(announced(cx).as_deref(), Some("welcome-gear-item-0"));
    keys(cx, "down");
    assert_eq!(announced(cx).as_deref(), Some("welcome-gear-item-1"));
    keys(cx, "escape");
    assert!(!said(cx).contains_key("welcome-gear-menu"));
    click(cx, "welcome-gear");
    click(cx, "welcome-gear-item-0");
    assert!(view.read_with(cx, |v, _| v.settings_dialog().is_some()));
    keys(cx, "escape");

    // No agent presses what declares no effect.
    let all = said(cx);
    for id in ["welcome-open", "welcome-project-0", "welcome-remove-0"] {
        assert!(all[id].actionable() && all[id].effects.is_none(), "{id}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-11: Customize, Plugins and Learn.
#[gpui::test]
fn the_welcome_window_says_its_sections(cx: &mut TestAppContext) {
    let dir = window::folder("sections");
    window::isolate(cx, &dir);
    let (view, cx) = open(cx);
    assert!(said(cx)["welcome-recent-empty"].live().is_some());

    click(cx, "welcome-section-customize");
    let chosen = |cx: &mut VisualTestContext, of: &str| -> Vec<String> {
        let all = said(cx);
        let chips = all.iter().filter(|(id, _)| id.starts_with(of));
        chips
            .filter(|(_, n)| n.role() == Role::RadioButton && n.checked() == Some(true))
            .map(|(id, _)| id.clone())
            .collect()
    };
    assert_eq!(chosen(cx, "welcome-theme-").len(), 1);
    assert_eq!(chosen(cx, "welcome-scheme-"), ["welcome-scheme-own"]);
    // By keyboard and by mouse.
    tab_to(cx, "welcome-scheme-0");
    keys(cx, "enter");
    assert_eq!(chosen(cx, "welcome-scheme-"), ["welcome-scheme-0"]);
    click(cx, "welcome-scheme-1");
    assert_eq!(chosen(cx, "welcome-scheme-"), ["welcome-scheme-1"]);
    for id in ["welcome-sync", "welcome-compact"] {
        let before = said(cx)[id].checked();
        assert!(before.is_some(), "{id}");
        tab_to(cx, id);
        keys(cx, "space");
        assert_ne!(said(cx)[id].checked(), before, "{id} by keyboard");
        click(cx, id);
        assert_eq!(said(cx)[id].checked(), before, "{id} by mouse");
    }
    let size = words(&said(cx)["welcome-font-size"]).to_owned();
    tab_to(cx, "welcome-font-larger");
    keys(cx, "enter");
    let all = said(cx);
    assert_ne!(words(&all["welcome-font-size"]), size);
    assert_eq!(all["welcome-font-size"].live(), Some("polite"));
    assert_eq!(words(&all["welcome-font-larger"]), "Larger font");
    click(cx, "welcome-font-smaller");
    assert_eq!(words(&said(cx)["welcome-font-size"]), size);
    for id in ["welcome-keymap", "welcome-import", "welcome-all-settings"] {
        tab_to(cx, id);
    }

    click(cx, "welcome-section-plugins");
    assert!(said(cx).contains_key("welcome-plugins-none"));
    tab_to(cx, "welcome-manage-plugins");
    click(cx, "welcome-section-learn");
    let entry = said(cx)["welcome-learn-0"].clone();
    assert_eq!(entry.role(), Role::Link);
    assert!(told(&entry).contains("Every action and its keys"));
    tab_to(cx, "welcome-learn-0");
    keys(cx, "enter");
    assert!(view.read_with(cx, |v, _| v.settings_dialog().is_some()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// AK-12: the SSH section, its list and its form.
#[gpui::test]
fn the_welcome_window_says_its_ssh_section(cx: &mut TestAppContext) {
    let dir = welcome_ssh::folder("described");
    welcome_ssh::isolate(cx, &dir);
    let recent = ferris_idea_remote::recent_remote_file(&dir.join("remote"));
    ferris_idea_remote::remember_remote(&recent, "build", "/srv/shop").unwrap();
    let (view, cx) = open(cx);
    keys(cx, "cmd-2");
    assert_eq!(view.read_with(cx, |v, _| v.section()), Section::Ssh);

    let all = said(cx);
    assert_eq!(all["welcome-ssh-search"].role(), Role::SearchInput);
    assert_eq!(announced(cx).as_deref(), Some("welcome-ssh-search"));
    let row = &all["welcome-ssh-row-0"];
    assert_eq!((row.role(), words(row)), (Role::ListItem, "shop"));
    assert_eq!(told(row), "build:/srv/shop");
    assert!(told(&all["welcome-ssh-row-1"]).starts_with("host, "));
    assert_eq!(told(&all["welcome-ssh-remove-0"]), "shop");
    assert!(words(&all["welcome-ssh-chosen"]).starts_with("shop, "));
    keys(cx, "down");
    let chosen = words(&said(cx)["welcome-ssh-chosen"]).to_owned();
    assert!(chosen.starts_with("staging, host, "), "{chosen}");

    // The form by keyboard: its fields say their names, a wrong port is spoken at once.
    keys(cx, "enter");
    let all = said(cx);
    let host = &all["welcome-ssh-host"];
    assert_eq!(
        (host.role(), host.name(), host.raw_value()),
        (Role::TextInput, Some("Host"), Some("staging"))
    );
    assert!(!told(host).is_empty());
    // The host is known, so the user is asked for first.
    assert_eq!(announced(cx).as_deref(), Some("welcome-ssh-user"));
    keys(cx, "shift-tab");
    assert_eq!(announced(cx).as_deref(), Some("welcome-ssh-host"));
    keys(cx, "tab tab");
    assert_eq!(announced(cx).as_deref(), Some("welcome-ssh-port"));
    cx.simulate_input("70000");
    keys(cx, "enter");
    let error = said(cx)["welcome-ssh-error"].clone();
    assert_eq!(error.live(), Some("assertive"));
    assert!(words(&error).starts_with("Port"));
    keys(cx, "escape");
    assert!(said(cx).contains_key("welcome-ssh-list"));

    // And by mouse.
    click(cx, "welcome-ssh-new");
    click(cx, "welcome-ssh-cancel");
    assert!(said(cx).contains_key("welcome-ssh-list"));
    keys(cx, "up");
    click(cx, "welcome-ssh-remove-0");
    assert!(!said(cx).values().any(|n| told(n) == "build:/srv/shop"));
    let _ = std::fs::remove_dir_all(&dir);
}
