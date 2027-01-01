//! The Scrum, Gantt and Eisenhower boards of the Tickets window speak the window's language
//! (`SPEC-0369` behaviours 1 to 4). The language is one value for the whole process, so this test
//! has a process of its own.
//!
//! Window tests need gpui's test support, which the workspace enables on macOS only.

#![cfg(target_os = "macos")]

use ferris_idea_core::tickets::{Actor, Kind, NewItem, State, Store, StoreKind, private_store_dir};
use ferris_idea_workbench::{TicketsToolView, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};
use std::path::PathBuf;

const NOW: u64 = 1_795_000_000;
fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-tickets-win-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn fill(settings: &std::path::Path, root: &std::path::Path) {
    let grant_file = settings.join(ferris_idea_core::GRANT_FILE);
    let store = Store::new(private_store_dir(&grant_file, root), StoreKind::Private);
    let ada = Actor::person("ada");
    let mut bug = NewItem::new(Kind::Bug, "Login fails on Safari");
    bug.description = "Steps: open [the page](https://example.invalid) and sign in".into();
    let plan = store.plan_create(&store.load(), bug, &ada, NOW).unwrap();
    store.apply(&plan, false).unwrap();
    let bug_id = plan.item.id;
    let plan = store
        .plan_comment(&store.load(), &bug_id, "Seen on Safari 19", &ada, NOW + 60)
        .unwrap();
    store.apply(&plan, false).unwrap();
    let plan = store
        .plan_create(
            &store.load(),
            NewItem::new(Kind::Task, "Write the login page"),
            &ada,
            NOW + 120,
        )
        .unwrap();
    store.apply(&plan, false).unwrap();
    let task = plan.item.id;
    for state in [
        State::Ready,
        State::InProgress,
        State::InReview,
        State::Done,
    ] {
        let change = ferris_idea_core::tickets::ItemChange {
            state: Some(state),
            ..Default::default()
        };
        let plan = store
            .plan_update(&store.load(), &task, change, &ada, NOW + 180)
            .unwrap();
        store.apply(&plan, false).unwrap();
    }
}

fn day(d: &str) -> ferris_idea_core::tickets::planning::Day {
    ferris_idea_core::tickets::planning::Day::parse(d).unwrap()
}

fn until(
    tool: &Entity<TicketsToolView>,
    cx: &mut VisualTestContext,
    done: impl Fn(&TicketsToolView) -> bool,
) {
    for _ in 0..80 {
        cx.run_until_parked();
        if tool.read_with(cx, |t, _| done(t)) {
            return;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
    panic!("the Tickets window did not get there");
}

fn open(
    cx: &mut TestAppContext,
    tag: &str,
    view: ferris_idea_core::tickets::board::View,
    prep: impl FnOnce(&Store, &str),
) -> (
    &'static mut VisualTestContext,
    Entity<TicketsToolView>,
    PathBuf,
    PathBuf,
    Store,
    String,
) {
    let root = temp(&format!("{tag}-root"));
    let settings = temp(&format!("{tag}-settings"));
    fill(&settings, &root);
    let grant_file = settings.join(ferris_idea_core::GRANT_FILE);
    let store = Store::new(private_store_dir(&grant_file, &root), StoreKind::Private);
    let bug = store
        .load()
        .tickets
        .iter()
        .find(|t| t.item.kind == Kind::Bug)
        .unwrap()
        .item
        .id
        .clone();
    prep(&store, &bug);
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update(cx, |b, _| b.use_ticket_settings(settings.clone()));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Tickets", window, cx)
    });
    let tool = bench
        .read_with(cx, |b, _| b.tickets_tool())
        .expect("the Tickets window");
    until(&tool, cx, |t| t.model().read());
    tool.update(cx, |t, cx| {
        t.set_today(day("2026-11-20"), cx);
        t.set_view(view, cx);
    });
    cx.run_until_parked();
    (cx, tool, root, settings, store, bug)
}

fn semantic(cx: &mut VisualTestContext) -> Vec<(String, String, String)> {
    use ferris_idea_workbench::semantics;
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let tree = cx
        .update(|window, _| semantics::tree(semantics::window_id(window)))
        .expect("a tree is built");
    tree.iter()
        .filter_map(|n| {
            Some((
                n.test_id()?.to_owned(),
                n.name().unwrap_or_default().to_owned(),
                n.node.description().unwrap_or_default().to_owned(),
            ))
        })
        .collect()
}

/// The name of the control `id` as the frame just drawn has it.
fn named(cx: &mut VisualTestContext, id: &str) -> String {
    semantic(cx)
        .iter()
        .find(|(i, ..)| i == id)
        .map(|(_, n, _)| n.clone())
        .unwrap_or_else(|| panic!("{id} is shown"))
}

#[gpui::test]
fn the_planning_boards_speak_german(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::View;
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    ferris_idea_i18n::set_language("de");
    let (cx, tool, ..) = open(cx, "language-boards", View::Scrum, |_, _| {});
    assert_eq!(named(cx, "tickets-iteration-new"), "Neue Iteration");
    assert_eq!(named(cx, "tickets-backlog"), "Backlog");
    tool.update(cx, |t, cx| t.set_view(View::Gantt, cx));
    assert_eq!(named(cx, "tickets-gantt"), "Gantt");
    tool.update(cx, |t, cx| t.set_view(View::Eisenhower, cx));
    assert_eq!(named(cx, "tickets-quadrant-do_now"), "Sofort tun");
    ferris_idea_i18n::set_language("en");
    cx.update(|window, _| window.refresh());
    assert_eq!(named(cx, "tickets-quadrant-do_now"), "Do now");
}
