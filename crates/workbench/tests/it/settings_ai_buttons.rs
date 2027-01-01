//! The buttons of the AI Assistant page (`SPEC-0138` AK-21) and the controls beside the rows of
//! Advanced Settings (`SPEC-0388` behaviours 67 and 68), by keys alone and by clicks alone. The
//! settings folder is the test's own; no program is found and none is started.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_uidriver::tree::{Effect, Reserved};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

use super::ai_assistant_handtests::{click, keys, settings};

pub(super) type Bench = Entity<WorkbenchView>;

/// A window with `page` open; the folder holds `settings` and the project `ws`.
pub(super) fn dialog<'a>(
    tag: &str,
    page: Page,
    cx: &'a mut TestAppContext,
) -> (PathBuf, Bench, &'a mut VisualTestContext) {
    let base = std::env::temp_dir().join(format!("ferris-idea-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("ws")).unwrap();
    std::fs::create_dir_all(base.join("settings")).unwrap();
    let base = base.canonicalize().unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let mut ide = ferris_idea_core::IdeSettings::default();
    // A path without a program: Claude Code is not installed, on any computer.
    ide.ai.claude_program = base.join("none/claude").display().to_string();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(base.join("settings/settings.toml")));
        cx.set_global(ThemeFile(base.join("settings/theme")));
        cx.set_global(CurrentIdeSettings(ide));
    });
    let root = base.join("ws");
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(3200.)));
    bench.update_in(cx, |b, window, cx| b.open_settings(page, window, cx));
    cx.run_until_parked();
    (base, bench, cx)
}

/// The control with the keys, as a screen reader hears it.
pub(super) fn focused(cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .and_then(|t| t.announced().and_then(|n| n.test_id().map(str::to_owned)))
            .unwrap_or_default()
    })
}

pub(super) fn shown(
    cx: &mut VisualTestContext,
    id: &str,
) -> Option<(Option<Vec<Effect>>, Option<Reserved>)> {
    focused(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
        tree.iter()
            .find(|n| n.test_id() == Some(id))
            .map(|n| (n.effects.clone(), n.reserved))
    })
}

fn is_open(bench: &Bench, cx: &mut VisualTestContext) -> bool {
    bench.read_with(cx, |b, _| b.settings_dialog().is_some())
}

/// ↓ from the first row to the row whose first button is `id`, then → to it.
pub(super) fn go_to(bench: &Bench, cx: &mut VisualTestContext, row: usize, id: &str) {
    settings(bench, cx).update(cx, |v, cx| v.select_row(0, cx));
    for _ in 0..30 {
        if settings(bench, cx).read_with(cx, |v, _| v.selected()) == row {
            break;
        }
        keys(cx, "down");
    }
    for _ in 0..12 {
        if focused(cx) == id {
            return;
        }
        keys(cx, "right");
    }
    panic!("the arrows never reach {id}, but {}", focused(cx));
}

const FILE: &str = "settings/agent-host.toml";
const CREATE: &str = "settings-ai-agents-create-config";
const EDIT: &str = "settings-ai-agents-edit-config";

fn check_file(base: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let file = base.join(FILE);
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let host = ferris_idea_core::agent_host::load_host_config(&file, &base.join("ws"));
    assert_eq!((host.problem, host.config.agent.len()), (None, 0));
}

/// SPEC-0138 AK-21, by keys alone.
#[gpui::test]
fn the_buttons_of_the_ai_page_by_keys(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("ai-buttons-keys", Page::Ai, cx);
    // Details opens and closes, and keeps the keys.
    go_to(&bench, cx, 7, "settings-ai-claude-details");
    let first = shown(cx, "settings-ai-claude-check").is_some();
    keys(cx, "enter");
    assert_eq!(focused(cx), "settings-ai-claude-details");
    assert!(shown(cx, "settings-ai-claude-check").is_some());
    keys(cx, "space");
    assert_eq!(shown(cx, "settings-ai-claude-check").is_some(), first);
    // ← goes back to the row, where the keys change how Claude is used, not a button.
    keys(cx, "left left left left");
    assert_eq!(focused(cx), "settings-ai-7");

    // The missing file: said in the dialog; Esc writes nothing and the dialog stays.
    go_to(&bench, cx, 19, EDIT);
    keys(cx, "enter");
    assert!(is_open(&bench, cx), "Settings stays open");
    assert_eq!(focused(cx), CREATE);
    let said = settings(&bench, cx).read_with(cx, |v, cx| v.status_text(cx).0);
    assert!(
        said.contains("agent-host.toml does not exist yet"),
        "{said}"
    );
    keys(cx, "escape");
    assert!(is_open(&bench, cx) && shown(cx, CREATE).is_none());
    assert!(!base.join(FILE).exists());
    // Leaving the row takes the offer back too.
    go_to(&bench, cx, 19, EDIT);
    keys(cx, "enter down");
    assert!(shown(cx, CREATE).is_none() && !base.join(FILE).exists());

    go_to(&bench, cx, 19, EDIT);
    keys(cx, "enter enter");
    assert!(!is_open(&bench, cx), "the file is open instead");
    assert_eq!(
        bench.read_with(cx, |b, _| b.active_file()),
        Some(base.join(FILE))
    );
    check_file(&base);
    let _ = std::fs::remove_dir_all(&base);
}

/// SPEC-0138 AK-21, by clicks alone.
#[gpui::test]
fn the_buttons_of_the_ai_page_by_clicks(cx: &mut TestAppContext) {
    let (base, bench, cx) = dialog("ai-buttons-clicks", Page::Ai, cx);
    click(cx, "settings-ai-claude-details");
    assert!(shown(cx, "settings-ai-claude-check").is_some());
    click(cx, EDIT);
    assert!(is_open(&bench, cx), "Settings stays open");
    assert_eq!(
        shown(cx, CREATE),
        Some((Some(vec![Effect::Trust]), Some(Reserved::Settings))),
        "the person's own"
    );
    // What came meanwhile is never written over.
    std::fs::write(base.join(FILE), "max_agents = 3\n").unwrap();
    click(cx, CREATE);
    assert!(!is_open(&bench, cx));
    assert_eq!(
        std::fs::read_to_string(base.join(FILE)).unwrap(),
        "max_agents = 3\n"
    );
    std::fs::remove_file(base.join(FILE)).unwrap();
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    click(cx, EDIT);
    click(cx, CREATE);
    assert!(!is_open(&bench, cx));
    check_file(&base);
    let _ = std::fs::remove_dir_all(&base);
}

/// SPEC-0388 behaviours 67 and 68: Tab goes into the search of Advanced Settings, on to "Show
/// modified only" and then to the rows.
#[gpui::test]
fn the_search_of_advanced_settings_by_keys(cx: &mut TestAppContext) {
    use ferris_idea_workbench::KeyZone;
    let (base, bench, cx) = dialog("advanced-by-keys", Page::Advanced, cx);
    let zone = |cx: &mut VisualTestContext| settings(&bench, cx).read_with(cx, |v, _| v.key_zone());
    let rows = |cx: &mut VisualTestContext| {
        focused(cx);
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
            tree.iter()
                .filter(|n| {
                    (n.test_id()).is_some_and(|id| id.starts_with("settings-advanced-row-"))
                })
                .count()
        })
    };
    let all = rows(cx);
    assert!(all > 1);
    keys(cx, "shift-tab shift-tab");
    assert_eq!(zone(cx), KeyZone::Tool(0));
    cx.simulate_input("zzz");
    assert_eq!(rows(cx), 0, "typed into the page's own search");
    keys(cx, "backspace backspace backspace tab");
    assert_eq!(zone(cx), KeyZone::Tool(1));
    assert_eq!(focused(cx), "settings-advanced-modified-only");
    keys(cx, "space");
    assert_eq!(rows(cx), 0, "nothing is modified");
    keys(cx, "enter");
    assert_eq!(rows(cx), all);
    keys(cx, "tab");
    assert_eq!(zone(cx), KeyZone::Page);
    let _ = std::fs::remove_dir_all(&base);
}
