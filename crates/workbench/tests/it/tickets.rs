//! Window checks of the Tickets tool window (`SPEC-0352` v2 AK-12): the action shows it at the
//! bottom with the workspace store's items, the detail shows the selected item's description and
//! comments as plain text, Show Closed and the typed filter; v3 AK-14: New, Edit, Comment and
//! Move to by a person write the store; v4 AK-25: the Scrum, Gantt and Eisenhower boards. Nothing
//! is drawn on a screen.

#![cfg(target_os = "macos")]

use std::path::PathBuf;

use ferris_idea_core::tickets::{Actor, Kind, NewItem, State, Store, StoreKind, private_store_dir};
use ferris_idea_ui::tool_windows::{Side, ToolWindow};
use ferris_idea_workbench::{FormField, TicketsToolView, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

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

/// The private store of `root` with an open bug that has a comment, and a done task.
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

fn labels(tool: &Entity<TicketsToolView>, cx: &mut VisualTestContext) -> Vec<String> {
    tool.read_with(cx, |t, _| {
        t.model()
            .rows()
            .iter()
            .map(|r| format!("{} {}", r.kind, r.title))
            .collect()
    })
}

/// SPEC-0352 v2 AK-12.
#[gpui::test]
fn the_tickets_window_lists_the_store_and_shows_the_detail(cx: &mut TestAppContext) {
    let root = temp("root");
    let settings = temp("settings");
    fill(&settings, &root);
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    bench.update(cx, |b, _| b.use_ticket_settings(settings.clone()));

    assert_eq!(ToolWindow::from_id("tickets"), Some(ToolWindow::Tickets));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Tickets", window, cx)
    });
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Tickets)));
    assert_eq!(
        bench.read_with(cx, |b, _| b
            .tool_layout()
            .placement(ToolWindow::Tickets)
            .side),
        Side::Bottom
    );
    let tool = bench
        .read_with(cx, |b, _| b.tickets_tool())
        .expect("the Tickets window");
    for _ in 0..50 {
        cx.run_until_parked();
        if tool.read_with(cx, |t, _| t.model().read()) {
            break;
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
    }
    // Open items only, the bug selected with its detail as plain text.
    assert_eq!(labels(&tool, cx), ["bug Login fails on Safari"]);
    let (fields, comments, description) = tool.read_with(cx, |t, _| {
        let m = t.model();
        (
            m.fields(),
            m.comments(),
            m.selected().unwrap().description.clone(),
        )
    });
    assert_eq!(fields[0], ("Kind", "bug".to_owned()));
    assert_eq!(fields[1], ("State", "proposed".to_owned()));
    assert!(description.contains("[the page](https://example.invalid)"));
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].1, "Seen on Safari 19");

    // Show Closed adds the done task, newest first; the typed filter searches.
    tool.update(cx, |t, cx| t.set_show_closed(true, cx));
    assert_eq!(
        labels(&tool, cx),
        ["task Write the login page", "bug Login fails on Safari"]
    );
    tool.update(cx, |t, cx| t.take_committed("safari", cx));
    assert_eq!(labels(&tool, cx), ["bug Login fails on Safari"]);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(labels(&tool, cx).len(), 2);

    // The action hides it again.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.Tickets", window, cx)
    });
    cx.run_until_parked();
    assert!(!bench.read_with(cx, |b, _| b.tool_window_shown(ToolWindow::Tickets)));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// Runs the window until `done` holds for its view, advancing the clock between reads.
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

/// SPEC-0352 v3 AK-14.
#[gpui::test]
fn a_person_edits_tickets_in_the_window(cx: &mut TestAppContext) {
    let root = temp("edit-root");
    let settings = temp("edit-settings");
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
    assert!(tool.read_with(cx, |t, _| {
        t.model().message().unwrap().contains("No tickets")
    }));

    // New: an epic with high priority, as the person.
    tool.update_in(cx, |t, window, cx| {
        t.new_ticket(window, cx);
        t.set_form_kind(ferris_idea_core::tickets::Kind::Epic, cx);
        t.set_form_priority(ferris_idea_core::tickets::Priority::High, cx);
        t.set_form_text(FormField::Title, "Checkout", cx);
        t.set_form_text(FormField::Labels, "web, pay", cx);
        t.set_form_text(FormField::Description, "Line one\nline two", cx);
        t.save_form(cx);
    });
    until(&tool, cx, |t| !t.form_open() && t.model().rows().len() == 1);
    let grant_file = settings.join(ferris_idea_core::GRANT_FILE);
    let store = Store::new(private_store_dir(&grant_file, &root), StoreKind::Private);
    let item = store.load().tickets.remove(0);
    assert_eq!(item.item.title, "Checkout");
    assert_eq!(item.description, "Line one\nline two");
    assert!(item.item.created_by.to_string().starts_with("person:"));

    // Edit the title; a secret is refused with a note and the form stays.
    tool.update_in(cx, |t, window, cx| {
        t.edit_ticket(window, cx);
        t.set_form_text(
            FormField::Title,
            "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            cx,
        );
        t.save_form(cx);
    });
    until(&tool, cx, |t| t.note().is_some());
    assert!(tool.read_with(cx, |t, _| t.form_open()
        && t.note().unwrap().contains("`title`")));
    tool.update(cx, |t, cx| {
        t.set_form_text(FormField::Title, "Checkout page", cx);
        t.save_form(cx);
    });
    until(&tool, cx, |t| {
        !t.form_open()
            && t.model()
                .rows()
                .first()
                .is_some_and(|r| r.title == "Checkout page")
    });

    // Comment and Move to; a refused move explains itself.
    tool.update(cx, |t, cx| {
        t.set_comment_input("Plain text only", cx);
        t.send_comment(cx);
    });
    until(&tool, cx, |t| t.model().comments().len() == 1);
    tool.update(cx, |t, cx| t.move_to(State::Done, cx));
    until(&tool, cx, |t| t.note().is_some());
    assert!(tool.read_with(cx, |t, _| t.note().unwrap().contains("can go to")));
    tool.update(cx, |t, cx| t.move_to(State::Ready, cx));
    until(&tool, cx, |t| t.model().fields()[1].1 == "ready");
    let item = store.load().tickets.remove(0);
    assert_eq!(item.item.state, State::Ready);
    assert!(item.state_verified);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v3 AK-15 to AK-17 in the window: the board shows a column per state, a drop on an
/// allowed column moves the item, a refused drop explains itself, WIP limits and swimlanes are
/// kept in the person's settings.
#[gpui::test]
fn the_kanban_board_moves_cards_along_the_table(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::{self, Lanes, View};
    let root = temp("board-root");
    let settings = temp("board-settings");
    fill(&settings, &root);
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
        t.set_view(View::Board, cx);
        t.step_wip(State::Proposed, true, cx);
        t.set_lanes(Lanes::Kind, cx);
    });
    cx.run_until_parked();
    let (columns, proposed, done_hidden, bug) = tool.read_with(cx, |t, _| {
        let b = t.model().board().unwrap();
        (
            b.columns.len(),
            b.columns[0].count(),
            b.columns[6].hidden,
            b.columns[0].cards[0].item.id.clone(),
        )
    });
    assert_eq!((columns, proposed.as_str(), done_hidden), (9, "1 / 1", 1));

    // A refused drop explains itself and writes nothing; an allowed one moves the item.
    tool.update(cx, |t, cx| t.drop_card(&bug, State::Done, cx));
    assert!(tool.read_with(cx, |t, _| t.note().unwrap().contains("it can go to: ready")));
    tool.update(cx, |t, cx| t.drop_card(&bug, State::Ready, cx));
    until(&tool, cx, |t| {
        t.model()
            .board()
            .is_some_and(|b| b.columns[1].cards.len() == 1)
    });
    let grant_file = settings.join(ferris_idea_core::GRANT_FILE);
    let store = Store::new(private_store_dir(&grant_file, &root), StoreKind::Private);
    let moved = store.load().resolve(&bug).unwrap().item.state;
    assert_eq!(moved, State::Ready);

    // The settings were kept for this workspace.
    let file = board::boards_file(&grant_file);
    until(&tool, cx, |_| {
        board::load_board_settings(&file, &root).0.lanes == Lanes::Kind
    });
    let (kept, problem) = board::load_board_settings(&file, &root);
    assert_eq!(problem, None);
    assert_eq!(kept.view, View::Board);
    assert_eq!(kept.lanes, Lanes::Kind);
    assert_eq!(kept.wip.get(&State::Proposed), Some(&1));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

fn day(d: &str) -> ferris_idea_core::tickets::planning::Day {
    ferris_idea_core::tickets::planning::Day::parse(d).unwrap()
}

/// The window over the store of [`fill`] changed by `prep`, read once, on `today`, with the
/// board `view`; answers the context, the window, the folders, the store and the bug's id.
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

/// Writes `change` of the item `id` as a person, as another window would.
fn change(store: &Store, id: &str, change: ferris_idea_core::tickets::ItemChange) {
    let plan = store
        .plan_update(&store.load(), id, change, &Actor::person("bob"), NOW + 300)
        .unwrap();
    store.apply(&plan, false).unwrap();
}

/// SPEC-0352 v4 AK-25, Scrum: New Iteration writes the iteration, dragging the backlog row onto
/// it plans the item into it as the person, dragging it back clears it, and the board choice is
/// kept for the workspace.
#[gpui::test]
fn the_scrum_board_plans_items_into_the_iteration(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::{self, View};
    let (cx, tool, root, settings, store, bug) = open(cx, "scrum", View::Scrum, |_, _| {});
    let backlog = |t: &TicketsToolView| {
        t.model()
            .scrum()
            .and_then(Result::ok)
            .map(|s| s.backlog.len())
    };
    assert_eq!(tool.read_with(cx, |t, _| backlog(t)), Some(1));
    tool.update_in(cx, |t, window, cx| {
        t.open_iteration_form(None, window, cx);
        t.set_iteration_text(0, "S1", cx);
        t.set_iteration_text(1, "2026-11-16", cx);
        t.set_iteration_text(2, "2026-11-27", cx);
        t.save_iteration_form(cx);
    });
    until(&tool, cx, |t| {
        !t.iteration_form_open() && t.model().iterations().len() == 1
    });
    tool.update(cx, |t, cx| t.plan(&bug, Some("S1".into()), cx));
    until(&tool, cx, |t| backlog(t) == Some(0));
    let (to_do, days_left) = tool.read_with(cx, |t, _| {
        let s = t.model().scrum().unwrap().unwrap();
        (s.groups[0].tickets.len(), s.days_left)
    });
    assert_eq!((to_do, days_left), (1, Some(8)));
    let planned = store.load().resolve(&bug).unwrap().clone();
    assert_eq!(planned.item.planning.iteration.as_deref(), Some("S1"));
    assert!(planned.events.last().unwrap().actor.starts_with("person:"));
    tool.update(cx, |t, cx| t.plan(&bug, None, cx));
    until(&tool, cx, |t| backlog(t) == Some(1));
    assert_eq!(
        store.load().resolve(&bug).unwrap().item.planning.iteration,
        None
    );

    let file = board::boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
    until(&tool, cx, |_| {
        board::load_board_settings(&file, &root).0.view == View::Scrum
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v4 AK-25, Gantt: a bar per item as the schedule computes it, the open item past
/// its due date critical and late; a click on a bar selects its item.
#[gpui::test]
fn the_gantt_board_shows_the_schedule(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::ItemChange;
    use ferris_idea_core::tickets::board::View;
    use ferris_idea_core::tickets::planning::PlanningChange;
    let (cx, tool, root, settings, _, bug) = open(cx, "gantt", View::Gantt, |store, bug| {
        let due = PlanningChange {
            due: Some(Some(day("2026-11-19"))),
            ..PlanningChange::default()
        };
        change(
            store,
            bug,
            ItemChange {
                planning: due,
                ..ItemChange::default()
            },
        );
    });
    let (bars, critical, late, path) = tool.read_with(cx, |t, _| {
        let s = t.model().schedule().unwrap();
        let b = s.bars.iter().find(|b| b.ticket.item.id == bug).unwrap();
        (s.bars.len(), b.critical, b.late_by, s.critical_path.len())
    });
    assert_eq!((bars, critical, path), (2, true, 1));
    assert!(late.is_some_and(|n| n > 0), "{late:?}");
    let task = tool.read_with(cx, |t, _| {
        let s = t.model().schedule().unwrap();
        s.bars
            .iter()
            .find(|b| b.done)
            .unwrap()
            .ticket
            .item
            .id
            .clone()
    });
    tool.update(cx, |t, cx| t.select_item(&task, cx));
    assert!(tool.read_with(cx, |t, _| t.model().selected().unwrap().item.id == task));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v4 AK-25, Eisenhower: a card dropped on Do now becomes high and urgent as the
/// person; a card urgent by its due date cannot go to a not urgent quadrant and the note says
/// why.
#[gpui::test]
fn the_eisenhower_matrix_moves_cards_between_quadrants(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::View;
    use ferris_idea_core::tickets::plan_boards::Quadrant;
    use ferris_idea_core::tickets::{ItemChange, Priority};
    let (cx, tool, root, settings, store, bug) = open(cx, "matrix", View::Eisenhower, |_, _| {});
    let count = |t: &TicketsToolView, q: Quadrant| {
        t.model()
            .matrix()
            .unwrap()
            .iter()
            .find(|(x, _)| *x == q)
            .map_or(0, |(_, v)| v.len())
    };
    assert_eq!(tool.read_with(cx, |t, _| count(t, Quadrant::Later)), 1);
    tool.update(cx, |t, cx| t.drop_quadrant(&bug, Quadrant::DoNow, cx));
    until(&tool, cx, |t| count(t, Quadrant::DoNow) == 1);
    let item = store.load().resolve(&bug).unwrap().item.clone();
    assert_eq!(item.priority, Priority::High);
    assert!(item.planning.urgent);

    let mut due = ItemChange::default();
    due.planning.due = Some(Some(day("2026-11-21")));
    due.planning.urgent = Some(false);
    change(&store, &bug, due);
    until(&tool, cx, |t| {
        t.model()
            .ticket(&bug)
            .is_some_and(|x| x.item.planning.due.is_some())
    });
    tool.update(cx, |t, cx| t.drop_quadrant(&bug, Quadrant::Plan, cx));
    let note = tool.read_with(cx, |t, _| t.note().map(str::to_owned));
    assert_eq!(
        note.as_deref(),
        Some("urgent by its due date 2026-11-21; change the date in Edit")
    );
    assert_eq!(tool.read_with(cx, |t, _| count(t, Quadrant::DoNow)), 1);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// The semantic tree of the window as `(test id, name, description)`. The tree is built only
/// while a consumer asks for it, so the helper asks itself instead of relying on another test
/// of the same process having done so (run alone, the tests found no tree).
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

/// SPEC-0352 v6 AK-29: the Scrum board's burnup chart names done and scope per day, the Gantt
/// board draws the dependency as an arrow named critical on the critical path, and the Flow board
/// shows a band per state with its legend and keeps its period for the workspace.
#[gpui::test]
fn the_burnup_the_gantt_arrows_and_the_flow_board(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::ItemChange;
    use ferris_idea_core::tickets::board::{self, View};
    use ferris_idea_core::tickets::planning::{Iteration, PlanningChange, save_iteration};
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    let (cx, tool, root, settings, store, bug) = open(cx, "flow", View::Scrum, |store, bug| {
        save_iteration(
            store.root(),
            &Iteration {
                name: "S1".into(),
                start: day("2026-11-16"),
                end: day("2026-11-27"),
                goal: String::new(),
            },
        )
        .unwrap();
        let loaded = store.load();
        let task = loaded
            .tickets
            .iter()
            .find(|t| t.item.kind == Kind::Task)
            .unwrap()
            .item
            .id
            .clone();
        for (id, estimate) in [(bug, 3), (task.as_str(), 2)] {
            change(
                store,
                id,
                ItemChange {
                    planning: PlanningChange {
                        estimate: Some(Some(estimate)),
                        iteration: Some(Some("S1".into())),
                        due: Some(Some(day("2026-11-24"))),
                        ..PlanningChange::default()
                    },
                    ..ItemChange::default()
                },
            );
        }
        // The bug depends on the done task.
        change(
            store,
            bug,
            ItemChange {
                add_depends_on: vec![task],
                ..ItemChange::default()
            },
        );
    });
    tool.update(cx, |t, cx| t.choose_iteration(Some("S1".into()), cx));
    let tree = semantic(cx);
    let burnup = tree
        .iter()
        .find(|(id, ..)| id == "tickets-burnup")
        .expect("the burnup chart");
    assert_eq!(burnup.1, "Burnup");
    assert!(
        burnup.2.contains("2026-11-20 done 2, scope 5"),
        "{}",
        burnup.2
    );

    tool.update(cx, |t, cx| t.set_view(View::Gantt, cx));
    let (task_key, bug_key, critical) = tool.read_with(cx, |t, _| {
        let s = t.model().schedule().unwrap();
        let to = s.bars.iter().position(|b| b.ticket.item.id == bug).unwrap();
        let from = s.bars[to].depends_on[0];
        let (a, b) = (&s.bars[from], &s.bars[to]);
        let path = |i: usize| s.critical_path.contains(&i);
        (
            a.ticket.key.clone(),
            b.ticket.key.clone(),
            a.critical && b.critical && path(from) && path(to),
        )
    });
    let tree = semantic(cx);
    let arrow = tree
        .iter()
        .find(|(id, ..)| *id == format!("tickets-arrow-{task_key}-{bug_key}"))
        .expect("the dependency's arrow");
    assert!(
        arrow.1.starts_with(&format!("{task_key} → {bug_key}")),
        "{}",
        arrow.1
    );
    assert_eq!(arrow.1.contains("critical"), critical, "{}", arrow.1);

    tool.update(cx, |t, cx| t.set_view(View::Flow, cx));
    let tree = semantic(cx);
    let chart = tree
        .iter()
        .find(|(id, ..)| id == "tickets-flow-chart")
        .expect("the flow chart");
    // The task was done on 2026-11-18, the bug stays proposed.
    assert!(
        chart.2.contains("2026-11-20: proposed 1, ready 0, assigned 0, in_progress 0, in_review 0, blocked 0, done 1"),
        "{}",
        chart.2
    );
    for state in ["proposed", "done"] {
        assert!(
            tree.iter()
                .any(|(id, ..)| *id == format!("tickets-flow-legend-{state}")),
            "legend {state}"
        );
    }
    assert!(
        !tree
            .iter()
            .any(|(id, ..)| id == "tickets-flow-legend-cancelled")
    );
    let days = |cx: &mut VisualTestContext| {
        tool.read_with(cx, |t, _| t.model().flow().unwrap().days.len())
    };
    assert_eq!(days(cx), 30);
    tool.update(cx, |t, cx| t.set_flow_days(14, cx));
    assert_eq!(days(cx), 14);
    let file = board::boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
    until(&tool, cx, |_| {
        let s = board::load_board_settings(&file, &root).0;
        s.view == View::Flow && s.flow_days == 14
    });
    let _ = store;
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v6 AK-31 (window): Export › Copy as CSV and Copy as Markdown put the board shown on
/// the clipboard; Save writes the file the person chose.
#[gpui::test]
fn export_copies_and_saves_the_board_shown(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::View;
    use ferris_idea_core::tickets::export::Format;
    let (cx, tool, root, settings, _, _) = open(cx, "export", View::Board, |_, _| {});
    tool.update(cx, |t, cx| {
        t.set_exporting(true, cx);
        t.copy_export(Format::Csv, cx);
    });
    let csv = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .expect("CSV on the clipboard");
    assert!(csv.starts_with("column,key,kind,title"), "{csv}");
    assert!(csv.contains("proposed,"), "{csv}");
    assert!(csv.contains("Login fails on Safari"), "{csv}");
    assert!(!tool.read_with(cx, |t, _| t.exporting()));

    tool.update(cx, |t, cx| t.copy_export(Format::Markdown, cx));
    let md = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .expect("Markdown on the clipboard");
    assert!(md.starts_with("# Tickets — Kanban\n"), "{md}");
    assert!(md.contains("| column | key | kind | title |"), "{md}");

    let target = settings.join("board.md");
    tool.update(cx, |t, cx| t.save_export_to(Format::Markdown, &target, cx));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), md);

    // SPEC-0352 v9 AK-45 (window): Save as PDF… writes the file the core makes of the same board.
    let pdf = settings.join("board.pdf");
    tool.update(cx, |t, cx| t.save_pdf_to(&pdf, cx));
    let want = tool.read_with(cx, |t, _| {
        ferris_idea_core::tickets::pdf::pdf(&t.model().export().unwrap()).unwrap()
    });
    assert_eq!(std::fs::read(&pdf).unwrap(), want.bytes);
    assert_eq!(want.pages, 1);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v7 AK-36 and AK-39, To do: the open items as a checklist with a box per row, the add
/// line writes a task ranked first, ticking walks the bug to `done` one step at a time as the
/// person, and Show timeline is kept for the workspace.
#[gpui::test]
fn the_to_do_list_adds_and_ticks(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::{self, View};
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    let (cx, tool, root, settings, store, bug) = open(cx, "todo", View::Todo, |_, _| {});
    let titles = |t: &TicketsToolView| -> Vec<String> {
        t.model()
            .todo()
            .unwrap_or_default()
            .iter()
            .map(|r| r.ticket.item.title.clone())
            .collect()
    };
    assert_eq!(
        tool.read_with(cx, |t, _| titles(t)),
        ["Login fails on Safari"]
    );
    let key = store.load().resolve(&bug).unwrap().key.clone();
    let ids = semantic(cx);
    assert!(ids.iter().any(|(id, ..)| id == "tickets-todo-add"));
    assert!(ids.iter().any(
        |(id, name, _)| *id == format!("tickets-todo-tick-{key}") && name.starts_with("Done: ")
    ));

    tool.update(cx, |t, cx| {
        t.set_todo_input("Buy milk", cx);
        t.add_todo(cx);
    });
    until(&tool, cx, |t| titles(t).len() == 2);
    assert_eq!(tool.read_with(cx, |t, _| titles(t))[0], "Buy milk");
    let loaded = store.load();
    let milk = loaded
        .tickets
        .iter()
        .find(|t| t.item.title == "Buy milk")
        .unwrap();
    assert_eq!(milk.item.kind, Kind::Task);
    assert!(milk.item.planning.rank.is_some());

    let before = store.load().resolve(&bug).unwrap().events.len();
    tool.update(cx, |t, cx| t.tick_todo(&bug, cx));
    until(&tool, cx, |t| titles(t) == ["Buy milk"]);
    let ticked = store.load().resolve(&bug).unwrap().clone();
    assert_eq!(ticked.item.state, State::Done);
    let steps = &ticked.events[before..];
    assert_eq!(steps.len(), 4, "ready, in progress, in review, done");
    assert!(steps.iter().all(|e| e.actor.starts_with("person:")));

    tool.update(cx, |t, cx| t.set_todo_timeline(false, cx));
    let file = board::boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
    until(&tool, cx, |_| {
        let s = board::load_board_settings(&file, &root).0;
        s.view == View::Todo && !s.todo_timeline
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v8 AK-43: Attach File… copies the chosen file into the item as the person, the
/// detail lists it with Reveal and Copy Path, and Cost and tests names the linked test run in
/// words and the linked session that the history does not have.
#[gpui::test]
fn the_detail_lists_attachments_and_cost_and_tests(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::View;
    use ferris_idea_core::tickets::{ItemChange, Link, LinkKind, rfc3339};
    let time = 1_795_000_500;
    let (cx, tool, root, settings, store, bug) = open(cx, "extras", View::List, |store, bug| {
        let links = vec![
            Link {
                kind: LinkKind::TestRun,
                target: format!("cargo test@{}", rfc3339(time)),
            },
            Link {
                kind: LinkKind::AgentSession,
                target: "1795000200000-0123abcd".into(),
            },
        ];
        let change = ItemChange {
            add_links: links,
            ..Default::default()
        };
        let ada = Actor::person("ada");
        let plan = store
            .plan_update(&store.load(), bug, change, &ada, NOW + 300)
            .unwrap();
        store.apply(&plan, false).unwrap();
    });
    let junit = "<testsuites><testsuite name=\"s\"><testcase name=\"a\"/><testcase name=\"b\"><failure message=\"x\"/></testcase></testsuite></testsuites>";
    let report = ferris_idea_core::parse_report(junit, None).unwrap();
    let runs = ferris_idea_core::history_dir(&settings);
    ferris_idea_core::record_history(&runs, &root, "cargo test", &report, time).unwrap();
    let file = root.join("crash.log");
    std::fs::write(&file, "panic at save\n").unwrap();

    tool.update(cx, |t, cx| t.select(0, cx));
    tool.update(cx, |t, cx| t.attach(file.clone(), cx));
    until(&tool, cx, |t| {
        t.model().extras().is_some_and(|x| x.attachments.len() == 1)
    });
    let nodes = semantic(cx);
    let has = |id: &str, name: &str| nodes.iter().any(|(i, n, _)| i == id && n.starts_with(name));
    assert!(
        has("tickets-attachment-0", "crash.log · 14 bytes · text"),
        "{nodes:?}"
    );
    assert!(has("tickets-attachment-reveal-0", "Reveal"));
    assert!(has("tickets-attachment-copy-0", "Copy Path"));
    assert!(has("tickets-attach", "Attach File…"));
    assert!(
        has(
            "tickets-cost-0",
            "No linked session is in the session history"
        ),
        "{nodes:?}"
    );
    assert!(has(
        "tickets-cost-1",
        "1795000200000-0123abcd · not in the session history"
    ));
    assert!(
        has("tickets-cost-2", "cargo test · 2026-")
            && nodes
                .iter()
                .any(|(_, n, _)| n.ends_with("1 passed, 1 failed, 0 ignored")),
        "{nodes:?}"
    );
    let t = store.load();
    let t = t.resolve(&bug).unwrap();
    assert_eq!(store.attachments(t).0[0].name, "crash.log");
    assert!(
        t.events
            .iter()
            .any(|e| e.field == "attachment" && e.actor.starts_with("person:"))
    );
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v7 AK-39 (Scrumban part): the board shows the iteration beside the backlog with its
/// days left; + raises the planning trigger and the `ready` column says it is below; a card
/// dragged from the backlog is pulled into the iteration with its state, a refused state still
/// plans it and names why, and a card dragged onto the Backlog leaves the iteration.
#[gpui::test]
fn the_scrumban_board_pulls_from_the_backlog(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::{self, View};
    use ferris_idea_core::tickets::planning::{Iteration, save_iteration};
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    let (cx, tool, root, settings, store, bug) = open(cx, "scrumban", View::Scrumban, |s, _| {
        let it = Iteration {
            name: "S1".into(),
            start: day("2026-11-16"),
            end: day("2026-11-27"),
            goal: String::new(),
        };
        save_iteration(s.root(), &it).unwrap();
    });
    let backlog = |t: &TicketsToolView| {
        t.model()
            .scrumban()
            .and_then(Result::ok)
            .map(|s| s.backlog.len())
    };
    assert_eq!(tool.read_with(cx, |t, _| backlog(t)), Some(1));
    tool.update(cx, |t, cx| t.step_ready_trigger(true, cx));
    let ids = semantic(cx);
    let name = |id: &str| {
        ids.iter()
            .find(|(i, ..)| i == id)
            .map(|(_, n, _)| n.clone())
            .unwrap_or_default()
    };
    assert_eq!(name("tickets-scrumban-days"), "8 days left");
    assert_eq!(name("tickets-ready-trigger"), "Planning trigger 1");
    assert!(
        name("tickets-column-ready").contains("below the planning trigger: 0 of 1"),
        "{ids:?}"
    );
    assert!(ids.iter().any(|(i, ..)| i == "tickets-scrumban-backlog"));

    // A refused state: planned anyway, the note says why.
    tool.update(cx, |t, cx| t.drop_card(&bug, State::Done, cx));
    until(&tool, cx, |t| backlog(t) == Some(0));
    until(&tool, cx, |t| {
        t.note().is_some_and(|n| n.contains("cannot go to"))
    });
    let t = store.load().resolve(&bug).unwrap().clone();
    assert_eq!(t.item.planning.iteration.as_deref(), Some("S1"));
    assert_eq!(t.item.state, State::Proposed);
    assert!(t.events.last().unwrap().actor.starts_with("person:"));
    // Back to the backlog, then pulled onto `ready`: iteration and state in one change.
    tool.update(cx, |t, cx| t.plan(&bug, None, cx));
    until(&tool, cx, |t| backlog(t) == Some(1));
    tool.update(cx, |t, cx| t.drop_card(&bug, State::Ready, cx));
    until(&tool, cx, |t| backlog(t) == Some(0));
    let t = store.load().resolve(&bug).unwrap().clone();
    assert_eq!(
        (t.item.planning.iteration.as_deref(), t.item.state),
        (Some("S1"), State::Ready)
    );
    assert_eq!(tool.read_with(cx, |t, _| t.note().map(str::to_owned)), None);

    let file = board::boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
    until(&tool, cx, |_| {
        let s = board::load_board_settings(&file, &root).0;
        s.view == View::Scrumban && s.ready_trigger == 1
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v7 AK-39 (Lean part): the Lean board names its flow numbers, value stream and cycle
/// times in words, says when there is not enough data, lists the improvement items on the Kaizen
/// board, refuses a drop the table does not allow with the reason, keeps its period and opens
/// New Improvement with the kind set.
#[gpui::test]
fn the_lean_board_shows_flow_and_kaizen(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::{self, View};
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    let (cx, tool, root, settings, store, _) = open(cx, "lean", View::Lean, |s, _| {
        let plan = s
            .plan_create(
                &s.load(),
                NewItem::new(Kind::Improvement, "Shorter builds"),
                &Actor::person("ada"),
                NOW + 400,
            )
            .unwrap();
        s.apply(&plan, false).unwrap();
    });
    let loaded = store.load();
    let idea = loaded
        .tickets
        .iter()
        .find(|t| t.item.kind == Kind::Improvement)
        .unwrap()
        .clone();
    let ids = semantic(cx);
    let name = |id: &str| {
        ids.iter()
            .find(|(i, ..)| i == id)
            .map(|(_, n, _)| n.clone())
            .unwrap_or_default()
    };
    assert!(name("tickets-lean-flow").contains("Throughput"), "{ids:?}");
    assert!(name("tickets-lean-stream").starts_with("Value stream: proposed wait"));
    assert!(name("tickets-lean-cycles").starts_with("Not enough data"));
    assert_eq!(name("tickets-kaizen-to-do"), "Kaizen To do");
    assert!(
        ids.iter()
            .any(|(i, ..)| *i == format!("tickets-card-{}", idea.key))
    );

    // `proposed` cannot go to the Doing column: nothing is written, the note says why.
    tool.update(cx, |t, cx| t.drop_kaizen(&idea.item.id, 1, cx));
    assert!(
        tool.read_with(cx, |t, _| t.note().map(str::to_owned))
            .is_some_and(|n| n.contains("cannot go to"))
    );
    assert_eq!(
        store.load().resolve(&idea.item.id).unwrap().item.state,
        State::Proposed
    );

    tool.update_in(cx, |t, window, cx| t.new_improvement(window, cx));
    assert!(tool.read_with(cx, |t, _| t.form_open()));
    tool.update(cx, |t, cx| t.set_lean_days(14, cx));
    let file = board::boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
    until(&tool, cx, |_| {
        let s = board::load_board_settings(&file, &root).0;
        s.view == View::Lean && s.lean_days == 14
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v7 AK-39 (Roadmap part): the roadmap draws an epic's bar with its progress and
/// dates in words, a milestone as a diamond with its day, lists the selected epic's children in
/// the detail and keeps its scale.
#[gpui::test]
fn the_roadmap_shows_epics_and_milestones(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::{self, RoadmapScale, View};
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    let (cx, tool, root, settings, store, _) = open(cx, "roadmap", View::Roadmap, |s, _| {
        let ada = Actor::person("ada");
        let mut epic = NewItem::new(Kind::Epic, "Sign-in");
        epic.planning.start = Some(day("2026-11-16"));
        epic.planning.due = Some(day("2026-11-30"));
        let plan = s.plan_create(&s.load(), epic, &ada, NOW + 400).unwrap();
        s.apply(&plan, false).unwrap();
        let mut kid = NewItem::new(Kind::Task, "Password form");
        kid.parent = Some(plan.item.id.clone());
        let p = s.plan_create(&s.load(), kid, &ada, NOW + 401).unwrap();
        s.apply(&p, false).unwrap();
        let mut ms = NewItem::new(Kind::Milestone, "Beta");
        ms.planning.due = Some(day("2026-11-25"));
        let p = s.plan_create(&s.load(), ms, &ada, NOW + 402).unwrap();
        s.apply(&p, false).unwrap();
    });
    let loaded = store.load();
    let key = |kind: Kind| {
        loaded
            .tickets
            .iter()
            .find(|t| t.item.kind == kind)
            .unwrap()
            .clone()
    };
    let (epic, kid, ms) = (key(Kind::Epic), key(Kind::Task), key(Kind::Milestone));
    let ids = semantic(cx);
    let name = |id: String| {
        ids.iter()
            .find(|(i, ..)| *i == id)
            .map(|(_, n, _)| n.clone())
            .unwrap_or_default()
    };
    assert_eq!(
        name(format!("tickets-epic-{}", epic.key)),
        format!(
            "{} Sign-in from 2026-11-16 to 2026-11-30, 0 of 1 done",
            epic.key
        ),
        "{ids:?}"
    );
    assert_eq!(
        name(format!("tickets-milestone-{}", ms.key)),
        format!("Milestone {} Beta on 2026-11-25", ms.key)
    );
    tool.update(cx, |t, cx| t.select_item(&epic.item.id, cx));
    let ids = semantic(cx);
    let children = ids
        .iter()
        .find(|(i, ..)| i == "tickets-epic-children")
        .map(|(_, n, _)| n.clone())
        .unwrap_or_default();
    assert!(children.contains(&kid.key), "{children}");

    tool.update(cx, |t, cx| t.set_roadmap_scale(RoadmapScale::Quarters, cx));
    let file = board::boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
    until(&tool, cx, |_| {
        let s = board::load_board_settings(&file, &root).0;
        s.view == View::Roadmap && s.roadmap_scale == RoadmapScale::Quarters
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v7 AK-39 (baseline part): Save Baseline… saves today's schedule as the person, a used
/// name is refused with the reason, and the Baseline choice names each bar's variance and the
/// finish's, and is kept for the workspace.
#[gpui::test]
fn the_gantt_board_saves_and_compares_baselines(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::{self, View};
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    let (cx, tool, root, settings, store, bug) = open(cx, "baseline", View::Gantt, |_, _| {});
    let key = store.load().resolve(&bug).unwrap().key.clone();
    tool.update_in(cx, |t, window, cx| t.open_baseline_form(window, cx));
    assert!(tool.read_with(cx, |t, _| t.baseline_form_open()));
    assert!(
        semantic(cx)
            .iter()
            .any(|(i, ..)| i == "tickets-baseline-name")
    );
    tool.update(cx, |t, cx| {
        t.set_baseline_name("sprint-1", cx);
        t.save_baseline(cx);
    });
    until(&tool, cx, |t| t.model().baselines().len() == 1);
    assert!(store.root().join("baselines/sprint-1.toml").is_file());

    // A used name: nothing changes, the note says why.
    tool.update_in(cx, |t, window, cx| {
        t.open_baseline_form(window, cx);
        t.set_baseline_name("sprint-1", cx);
        t.save_baseline(cx);
    });
    until(&tool, cx, |t| {
        t.note().is_some_and(|n| n.contains("exists already"))
    });

    tool.update(cx, |t, cx| t.choose_baseline(Some("sprint-1".into()), cx));
    let ids = semantic(cx);
    let name = |id: String| {
        ids.iter()
            .find(|(i, ..)| *i == id)
            .map(|(_, n, _)| n.clone())
            .unwrap_or_default()
    };
    assert!(
        name(format!("tickets-bar-{key}")).ends_with("as in baseline"),
        "{ids:?}"
    );
    assert!(name("tickets-baseline-variance".into()).starts_with("Finish "));
    let file = board::boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
    until(&tool, cx, |_| {
        board::load_board_settings(&file, &root)
            .0
            .baseline
            .as_deref()
            == Some("sprint-1")
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v7 AK-39 (Kanban part): Stages… joins columns under a name and refuses a stage the
/// rules do not allow, the stage's header names its states, a drop on the stage takes the first
/// state the table allows, and a card dropped on another card of its column is ranked above it
/// as the person.
#[gpui::test]
fn stages_join_columns_and_cards_are_reordered(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::{self, View};
    ferris_idea_workbench::semantics::set_consumer(
        ferris_idea_workbench::semantics::Consumer::SelfTest,
        true,
    );
    let (cx, tool, root, settings, store, bug) = open(cx, "stages", View::Board, |s, _| {
        let plan = s
            .plan_create(
                &s.load(),
                NewItem::new(Kind::Task, "Second"),
                &Actor::person("ada"),
                NOW + 400,
            )
            .unwrap();
        s.apply(&plan, false).unwrap();
    });
    let second = store
        .load()
        .tickets
        .iter()
        .find(|t| t.item.title == "Second")
        .unwrap()
        .item
        .id
        .clone();

    // A card dropped on another card of its column is ranked above it.
    tool.update(cx, |t, cx| t.drop_on_card(&second, &bug, cx));
    until(&tool, cx, |_| {
        store
            .load()
            .resolve(&second)
            .unwrap()
            .item
            .planning
            .rank
            .is_some()
    });
    let s = store.load().resolve(&second).unwrap().clone();
    assert!(s.events.last().unwrap().actor.starts_with("person:"));
    assert_eq!(store.load().resolve(&bug).unwrap().item.planning.rank, None);
    let first = tool.read_with(cx, |t, _| {
        t.model().board().unwrap().columns[0].cards[0]
            .item
            .id
            .clone()
    });
    assert_eq!(first, second);

    // Stages…: a stage over ready to assigned; a stage over a closed state is refused.
    tool.update_in(cx, |t, window, cx| {
        t.open_stages(window, cx);
        t.add_stage_row(cx);
        t.set_stage_name(0, "Next", cx);
        t.step_stage_state(0, true, true, cx);
        t.step_stage_state(0, false, true, cx);
        t.step_stage_state(0, true, true, cx);
    });
    assert!(
        semantic(cx)
            .iter()
            .any(|(i, n, _)| i == "tickets-stage-0" && n == "Stage 1: ready to assigned, no limit")
    );
    tool.update(cx, |t, cx| t.set_stage_name(0, "has space", cx));
    tool.update(cx, |t, cx| t.save_stages(cx));
    assert!(tool.read_with(cx, |t, _| t.stages_open() && t.note().is_some()));
    tool.update(cx, |t, cx| {
        t.set_stage_name(0, "Next", cx);
        t.save_stages(cx);
    });
    assert!(!tool.read_with(cx, |t, _| t.stages_open()));
    let ids = semantic(cx);
    assert!(
        ids.iter().any(
            |(i, n, _)| i == "tickets-column-ready" && n.starts_with("Next (ready · assigned)")
        ),
        "{ids:?}"
    );
    // A drop on the stage takes `ready`, the first state the table allows from `proposed`.
    tool.update(cx, |t, cx| t.drop_card(&bug, State::Ready, cx));
    until(&tool, cx, |_| {
        store.load().resolve(&bug).unwrap().item.state == State::Ready
    });
    let file = board::boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
    until(&tool, cx, |_| {
        board::load_board_settings(&file, &root).0.stages.len() == 1
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v7 AK-39, to-do list and Scrum backlog: a row or card dragged onto another is ranked
/// above it as the person; the other item keeps its place.
#[gpui::test]
fn the_todo_list_and_the_backlog_are_reordered_by_dragging(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::View;
    let (cx, tool, root, settings, store, _) = open(cx, "reorder", View::Todo, |s, _| {
        let plan = s
            .plan_create(
                &s.load(),
                NewItem::new(Kind::Task, "Second"),
                &Actor::person("ada"),
                NOW + 400,
            )
            .unwrap();
        s.apply(&plan, false).unwrap();
    });
    let todo = |t: &TicketsToolView| -> Vec<String> {
        t.model()
            .todo()
            .unwrap()
            .iter()
            .map(|r| r.ticket.item.id.clone())
            .collect()
    };
    let before = tool.read_with(cx, |t, _| todo(t));
    assert_eq!(before.len(), 2);
    tool.update(cx, |t, cx| t.drop_on_todo(&before[1], &before[0], cx));
    until(&tool, cx, |t| {
        todo(t) == vec![before[1].clone(), before[0].clone()]
    });
    let moved = store.load().resolve(&before[1]).unwrap().clone();
    assert!(moved.item.planning.rank.is_some());
    assert!(moved.events.last().unwrap().actor.starts_with("person:"));
    assert_eq!(
        store.load().resolve(&before[0]).unwrap().item.planning.rank,
        None
    );

    // The Scrum backlog: the last card dragged onto the first one is ranked above it.
    tool.update(cx, |t, cx| t.set_view(View::Scrum, cx));
    let backlog = |t: &TicketsToolView| -> Vec<String> {
        t.model()
            .scrum()
            .and_then(Result::ok)
            .map(|s| s.backlog.iter().map(|r| r.ticket.item.id.clone()).collect())
            .unwrap_or_default()
    };
    until(&tool, cx, |t| backlog(t).len() == 2);
    let before = tool.read_with(cx, |t, _| backlog(t));
    tool.update(cx, |t, cx| t.drop_on_backlog(&before[1], &before[0], cx));
    until(&tool, cx, |t| {
        backlog(t) == vec![before[1].clone(), before[0].clone()]
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0352 v7 AK-33 (window part, behaviour 96): a card dropped on a card of another column
/// moves there along the table and is then ranked above that card, the unranked card above it
/// ranked first, all as the person.
#[gpui::test]
fn a_card_dropped_on_a_card_of_another_column_moves_and_is_ranked(cx: &mut TestAppContext) {
    use ferris_idea_core::tickets::board::View;
    let (cx, tool, root, settings, store, bug) = open(cx, "drop-across", View::Board, |s, _| {
        let ada = Actor::person("ada");
        for (n, title) in ["One", "Two"].into_iter().enumerate() {
            let plan = s
                .plan_create(
                    &s.load(),
                    NewItem::new(Kind::Task, title),
                    &ada,
                    NOW + 400 + n as u64,
                )
                .unwrap();
            s.apply(&plan, false).unwrap();
            let ready = ferris_idea_core::tickets::ItemChange {
                state: Some(State::Ready),
                ..Default::default()
            };
            let plan = s
                .plan_update(&s.load(), &plan.item.id, ready, &ada, NOW + 410)
                .unwrap();
            s.apply(&plan, false).unwrap();
        }
    });
    let ready = |t: &TicketsToolView| -> Vec<String> {
        let board = t.model().board().unwrap();
        let col = board
            .columns
            .iter()
            .find(|c| c.state == State::Ready)
            .unwrap();
        col.cards.iter().map(|c| c.item.id.clone()).collect()
    };
    let before = tool.read_with(cx, |t, _| ready(t));
    assert_eq!(before.len(), 2, "{before:?}");

    tool.update(cx, |t, cx| t.drop_on_card(&bug, &before[1], cx));
    until(&tool, cx, |_| {
        store
            .load()
            .resolve(&bug)
            .unwrap()
            .item
            .planning
            .rank
            .is_some()
    });
    let loaded = store.load();
    let moved = loaded.resolve(&bug).unwrap();
    assert_eq!(moved.item.state, State::Ready);
    assert!(
        moved
            .events
            .iter()
            .rev()
            .take(2)
            .all(|e| e.actor.starts_with("person:")),
        "{:?}",
        moved.events
    );
    assert!(
        loaded
            .resolve(&before[0])
            .unwrap()
            .item
            .planning
            .rank
            .is_some()
    );
    assert_eq!(loaded.resolve(&before[1]).unwrap().item.planning.rank, None);
    until(&tool, cx, |t| {
        ready(t) == [before[0].clone(), bug.clone(), before[1].clone()]
    });
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&settings);
}

/// SPEC-0373 AK-8 (Tickets window): the detail lists the selected item's references to items of
/// other projects of the person's portfolio, as the guard names them, open ones in the warning
/// colour, and reads them again after the other item is done.
#[gpui::test]
fn the_detail_lists_references_to_other_projects(cx: &mut TestAppContext) {
    use ferris_idea_core::cockpit_settings::{cockpit_file, save_portfolio};
    use ferris_idea_core::tickets::ItemChange;
    use ferris_idea_core::tickets::across::Across;
    use ferris_idea_core::tickets::board::View;
    use ferris_idea_workbench::semantics;
    // The tree is built only for a consumer; this test does not rely on another one's switch.
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let (cx, tool, root, settings, store, bug) = open(cx, "across", View::List, |_, _| {});
    let other = temp("across-other");
    let grant_file = settings.join(ferris_idea_core::GRANT_FILE);
    save_portfolio(&cockpit_file(&grant_file), &[root.clone(), other.clone()]).unwrap();
    let there = Store::new(private_store_dir(&grant_file, &other), StoreKind::Private);
    let ada = Actor::person("ada");
    let plan = there
        .plan_create(
            &there.load(),
            NewItem::new(Kind::Task, "Release the library"),
            &ada,
            NOW,
        )
        .unwrap();
    there.apply(&plan, false).unwrap();
    let b = plan.item.id;
    let kb = there.load().resolve(&b).unwrap().key.clone();
    let name = other.file_name().unwrap().to_string_lossy().into_owned();
    let with =
        store
            .clone()
            .with_across(std::sync::Arc::new(Across::read(&grant_file, &root, NOW)));
    let change = ItemChange {
        add_depends_on: vec![format!("{name}:{kb}")],
        ..Default::default()
    };
    let plan = with
        .plan_update(&with.load(), &bug, change, &ada, NOW)
        .unwrap();
    with.apply(&plan, false).unwrap();

    tool.update(cx, |t, cx| t.select(0, cx));
    until(&tool, cx, |t| {
        t.model().extras().is_some_and(|x| x.references.len() == 1)
    });
    let x = tool.read_with(cx, |t, _| t.model().extras().cloned().unwrap());
    assert_eq!(x.references, [(format!("{name}:{kb} (proposed)"), true)]);
    let nodes = semantic(cx);
    assert!(
        nodes
            .iter()
            .any(|(i, n, _)| i == "tickets-reference-0" && n == &format!("{name}:{kb} (proposed)")),
        "{nodes:?}"
    );

    for state in [
        State::Ready,
        State::InProgress,
        State::InReview,
        State::Done,
    ] {
        let change = ItemChange {
            state: Some(state),
            ..Default::default()
        };
        let plan = there
            .plan_update(&there.load(), &b, change, &ada, NOW + 10)
            .unwrap();
        there.apply(&plan, false).unwrap();
    }
    tool.update(cx, |t, cx| t.select(0, cx));
    until(&tool, cx, |t| {
        t.model()
            .extras()
            .is_some_and(|x| x.references.first().is_some_and(|r| !r.1))
    });
    for dir in [&root, &settings, &other] {
        let _ = std::fs::remove_dir_all(dir);
    }
}
