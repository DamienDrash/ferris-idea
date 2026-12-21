//! SPEC-0352 v4 AK-24 (first part): planning over MCP — `iteration_save` and the planning fields
//! of `ticket_update` are dry runs by default and need `ticket-write` and a person's confirmation;
//! `ticket_board` keeps the board choice under `settings`.

use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::{Actor, Kind, NewItem, Store, workspace_store};
use ferris_idea_mcp::window::{PendingWork, PermissionAnswer, PermissionRequest, QuitMode, Window};
use serde_json::json;
use tokio::sync::oneshot;

use super::protocol::{connect_exact, error_message, is_error, json_text};

const NOW: u64 = 1_795_000_000;

struct Answering {
    answer: PermissionAnswer,
    asked: Mutex<Vec<PermissionRequest>>,
}

impl Window for Answering {
    fn ask(&self, request: PermissionRequest, reply: oneshot::Sender<PermissionAnswer>) {
        self.asked.lock().unwrap().push(request);
        let _ = reply.send(self.answer);
    }
    fn pending_work(&self, reply: oneshot::Sender<PendingWork>) {
        let _ = reply.send(PendingWork::default());
    }
    fn quit(&self, _: QuitMode, reply: oneshot::Sender<Result<(), String>>) {
        let _ = reply.send(Ok(()));
    }
}

fn store_of(root: &std::path::Path) -> Store {
    workspace_store(&root.with_extension("agent-permissions.toml"), root).0
}

fn create(store: &Store, title: &str) -> String {
    let loaded = store.load();
    let plan = store
        .plan_create(
            &loaded,
            NewItem::new(Kind::Task, title),
            &Actor::person("ada"),
            NOW,
        )
        .unwrap();
    store.apply(&plan, false).unwrap();
    store.load().resolve(&plan.item.id).unwrap().key.clone()
}

#[tokio::test]
async fn planning_needs_the_right_and_a_person() {
    // Without a right: dry runs answer, writing is refused.
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let key = create(&store, "Plan login");
    let sprint = json!({"name": "S1", "start": "2026-11-16", "end": "2026-11-29", "goal": "Login"});
    let dry = json_text(&client.call("iteration_save", sprint.clone()).await);
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["created"], true, "{dry}");
    assert_eq!(dry["iteration"]["end"], "2026-11-29", "{dry}");
    let mut write = sprint.clone();
    write["dry_run"] = json!(false);
    let r = client.call("iteration_save", write.clone()).await;
    assert!(
        is_error(&r) && error_message(&r).contains("ticket-write"),
        "{r}"
    );
    let r = client
        .call(
            "iteration_save",
            json!({"name": "S1", "start": "2026-11-30", "end": "2026-11-29"}),
        )
        .await;
    assert!(error_message(&r).contains("`end`"), "{r}");
    let r = client
        .call("ticket_update", json!({"key": key, "due": "2026-02-30"}))
        .await;
    assert!(error_message(&r).contains("`due` is a date"), "{r}");
    let dry = json_text(
        &client
            .call(
                "ticket_update",
                json!({"key": key, "estimate": 5, "due": "2026-11-27", "urgent": true}),
            )
            .await,
    );
    assert_eq!(
        dry["approval_needed"],
        json!(["changing estimate, due, urgent"]),
        "{dry}"
    );
    // The board choice: a dry run, then refused without `settings`.
    let b = json_text(
        &client
            .call("ticket_board", json!({"set_view": "gantt"}))
            .await,
    );
    assert_eq!(b["view"], "gantt", "{b}");
    assert_eq!(b["dry_run"], true, "{b}");
    let r = client
        .call(
            "ticket_board",
            json!({"set_view": "gantt", "dry_run": false}),
        )
        .await;
    assert!(error_message(&r).contains("settings"), "{r}");
    let r = client
        .call("ticket_board", json!({"set_view": "pert"}))
        .await;
    assert!(error_message(&r).contains("no board"), "{r}");

    // With the right and a person who allows: written with approved_by.
    let allow = Arc::new(Answering {
        answer: PermissionAnswer::Always,
        asked: Mutex::new(Vec::new()),
    });
    let w: Arc<dyn Window> = allow.clone();
    let (mut client, root) = connect_exact(&[Grant::TicketWrite, Grant::Settings], move |s, _| {
        s.with_window(w)
    })
    .await;
    let store = store_of(&root);
    let key = create(&store, "Plan login");
    let saved = json_text(&client.call("iteration_save", write).await);
    assert_eq!(saved["approved_by"], "person:window", "{saved}");
    assert!(
        allow.asked.lock().unwrap()[0]
            .meaning
            .contains("creating the iteration S1")
    );
    let done = json_text(
        &client
            .call(
                "ticket_update",
                json!({"key": key, "estimate": 3, "iteration": "S1", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(done["approved_by"], "person:window", "{done}");
    let t = store.load().resolve(&key).unwrap().clone();
    assert_eq!(t.item.planning.estimate, Some(3));
    assert_eq!(t.item.planning.iteration.as_deref(), Some("S1"));
    let cleared = json_text(
        &client
            .call(
                "ticket_update",
                json!({"key": key, "estimate": 0, "iteration": "", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(cleared["approved_by"], "person:window", "{cleared}");
    assert!(store.load().resolve(&key).unwrap().item.planning.is_empty());
    let b = json_text(
        &client
            .call(
                "ticket_board",
                json!({"set_view": "scrum", "set_estimate_unit": "hours", "set_urgent_days": 5, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(
        (&b["view"], &b["estimate_unit"], &b["urgent_days"]),
        (&json!("scrum"), &json!("hours"), &json!(5)),
        "{b}"
    );
    let again = json_text(&client.call("ticket_board", json!({})).await);
    assert_eq!(again["view"], "scrum", "{again}");
}

/// AK-24 (second part): the Scrum board, the Gantt schedule and the Eisenhower matrix answer
/// without a right and mark ticket text as untrusted data.
#[tokio::test]
async fn the_boards_read_without_a_right() {
    use ferris_idea_core::tickets::ItemChange;
    use ferris_idea_core::tickets::planning::{Day, Iteration, PlanningChange, save_iteration};

    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let day = |s: &str| Day::parse(s).unwrap();
    save_iteration(
        store.root(),
        &Iteration {
            name: "S1".into(),
            start: day("2026-11-16"),
            end: day("2026-11-29"),
            goal: "Login".into(),
        },
    )
    .unwrap();
    let a = create(&store, "Design login");
    let b = create(&store, "Build login");
    let person = Actor::person("ada");
    let set = |key: &str, c: ItemChange| {
        let loaded = store.load();
        let plan = store
            .plan_update(&loaded, key, c, &person, NOW + 60)
            .unwrap();
        store.apply(&plan, false).unwrap();
    };
    set(
        &a,
        ItemChange {
            planning: PlanningChange {
                estimate: Some(Some(3)),
                iteration: Some(Some("S1".into())),
                duration: Some(Some(2)),
                urgent: Some(true),
                ..Default::default()
            },
            priority: Some(ferris_idea_core::tickets::Priority::High),
            ..Default::default()
        },
    );
    set(
        &b,
        ItemChange {
            add_depends_on: vec![store.load().resolve(&a).unwrap().item.id.clone()],
            ..Default::default()
        },
    );

    let s = json_text(
        &client
            .call("ticket_scrum", json!({"today": "2026-11-25"}))
            .await,
    );
    assert_eq!(s["iteration"]["name"], "S1", "{s}");
    assert_eq!(s["days_left"], 5, "{s}");
    assert_eq!(s["groups"][0]["points"], 3, "{s}");
    assert_eq!(s["backlog"][0]["key"], b, "{s}");
    assert_eq!(s["days"].as_array().unwrap().len(), 10, "{s}");
    assert_eq!(s["velocity_mean"], json!(null), "{s}");
    assert!(s["untrusted_data"].is_string());
    let r = client
        .call("ticket_scrum", json!({"iteration": "S9"}))
        .await;
    assert!(
        is_error(&r) && error_message(&r).contains("no iteration `S9`"),
        "{r}"
    );

    let g = json_text(
        &client
            .call("gantt_schedule", json!({"today": "2026-11-25"}))
            .await,
    );
    assert_eq!(g["critical_path"], json!([a, b]), "{g}");
    assert_eq!(g["finish"], "2026-11-28", "{g}");
    assert_eq!(g["items"][1]["start"], "2026-11-27", "{g}");
    assert_eq!(g["items"][1]["depends_on"], json!([a]), "{g}");
    assert!(g["untrusted_data"].is_string());
    let r = client
        .call("gantt_schedule", json!({"today": "25.11.2026"}))
        .await;
    assert!(error_message(&r).contains("`today`"), "{r}");

    let e = json_text(
        &client
            .call("ticket_eisenhower", json!({"today": "2026-11-25"}))
            .await,
    );
    assert_eq!(e["urgent_days"], 3, "{e}");
    assert_eq!(e["quadrants"][0]["quadrant"], "do_now", "{e}");
    assert_eq!(e["quadrants"][0]["items"][0]["key"], a, "{e}");
    assert_eq!(e["quadrants"][3]["items"][0]["key"], b, "{e}");
    let r = client
        .call("ticket_eisenhower", json!({"urgent_days": 91}))
        .await;
    assert!(error_message(&r).contains("`urgent_days`"), "{r}");
}

/// SPEC-0352 v6 AK-28: `ticket_flow` answers the cumulative flow diagram without a right, refuses
/// a period out of bounds, and `ticket_board` takes `flow` as a board.
#[tokio::test]
async fn the_flow_reads_without_a_right() {
    use ferris_idea_core::tickets::{ItemChange, State};

    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let a = create(&store, "Design login");
    let _b = create(&store, "Build login");
    let loaded = store.load();
    let plan = store
        .plan_update(
            &loaded,
            &a,
            ItemChange {
                state: Some(State::Ready),
                ..Default::default()
            },
            &Actor::person("ada"),
            NOW + 86_400,
        )
        .unwrap();
    store.apply(&plan, false).unwrap();
    // NOW is 2026-11-18 (UTC); a week later both items exist, one of them ready.
    let f = json_text(
        &client
            .call("ticket_flow", json!({"today": "2026-11-25", "days": 7}))
            .await,
    );
    assert_eq!(f["period_days"], 7, "{f}");
    assert_eq!(f["days"].as_array().unwrap().len(), 7, "{f}");
    assert_eq!(f["states"][0], "proposed", "{f}");
    assert_eq!(f["last"]["proposed"], 1, "{f}");
    assert_eq!(f["last"]["ready"], 1, "{f}");
    assert_eq!(f["done_in_period"], 0, "{f}");
    assert!(
        f["states"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s != "cancelled")
    );
    assert!(f["untrusted_data"].is_string());
    let closed = json_text(
        &client
            .call(
                "ticket_flow",
                json!({"today": "2026-11-25", "show_closed": true, "query": "design"}),
            )
            .await,
    );
    assert_eq!(closed["days"].as_array().unwrap().len(), 30, "{closed}");
    assert_eq!(closed["last"]["ready"], 1, "{closed}");
    assert_eq!(closed["last"]["proposed"], 0, "{closed}");
    assert_eq!(closed["last"]["cancelled"], 0, "{closed}");
    for days in [6, 366] {
        let r = client.call("ticket_flow", json!({"days": days})).await;
        assert!(is_error(&r) && error_message(&r).contains("`days`"), "{r}");
    }
    let r = client
        .call("ticket_board", json!({"set_view": "flow"}))
        .await;
    assert!(!is_error(&r), "{r}");
    let r = client
        .call("ticket_board", json!({"set_view": "portfolio"}))
        .await;
    assert!(error_message(&r).contains("flow"), "{r}");
}

/// SPEC-0352 v6 AK-31 (MCP): `board_export` answers every board and the cockpit in both formats
/// without a right, guards formulas, and writes nothing.
#[tokio::test]
async fn board_export_answers_text_without_a_right() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let _a = create(&store, "=HYPERLINK(\"https://x.invalid\")");
    let _b = create(&store, "Build [login](https://y.invalid)");
    let before: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    for board in [
        "list",
        "kanban",
        "scrum",
        "gantt",
        "eisenhower",
        "flow",
        "cockpit",
        "scrumban",
        "lean",
        "roadmap",
    ] {
        for format in ["csv", "markdown"] {
            let r = json_text(
                &client
                    .call(
                        "board_export",
                        json!({"board": board, "format": format, "today": "2026-11-25"}),
                    )
                    .await,
            );
            let text = r["text"].as_str().unwrap_or_default();
            assert!(!text.is_empty(), "{board} {format}: {r}");
            assert!(r["untrusted_data"].is_string());
            if board == "list" && format == "csv" {
                assert!(
                    text.contains("\"'=HYPERLINK(\"\"https://x.invalid\"\")\""),
                    "{text}"
                );
                assert_eq!(r["rows"], 2, "{r}");
            }
            if board == "list" && format == "markdown" {
                assert!(
                    text.contains("Build \\[login\\](https://y.invalid)"),
                    "{text}"
                );
            }
            if board == "cockpit" {
                assert!(text.contains("Values"), "{text}");
                assert!(!text.contains(&*root.to_string_lossy()), "{text}");
            }
        }
    }
    // SPEC-0352 v9 AK-45: PDF as Base64 of the file the core writes, without a right.
    let r = json_text(
        &client
            .call(
                "board_export",
                json!({"board": "list", "format": "pdf", "today": "2026-11-25"}),
            )
            .await,
    );
    let b64 = r["pdf_base64"].as_str().unwrap_or_default();
    assert!(b64.starts_with("JVBERi0xLjQK"), "%PDF-1.4: {r}");
    assert_eq!(r["pages"], 1, "{r}");
    assert_eq!(r["rows"], 2, "{r}");
    assert_eq!(
        r["bytes"].as_u64().unwrap().div_ceil(3) * 4,
        b64.len() as u64
    );
    assert!(r.get("text").is_none() && r["untrusted_data"].is_string());
    for (args, why) in [
        (json!({"board": "timesheet", "format": "csv"}), "no board"),
        (json!({"board": "list", "format": "docx"}), "no format"),
        (
            json!({"board": "flow", "format": "csv", "days": 3}),
            "`days`",
        ),
    ] {
        let r = client.call("board_export", args).await;
        assert!(is_error(&r) && error_message(&r).contains(why), "{r}");
    }
    let after: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(before, after, "nothing is written in the workspace");
}

/// SPEC-0352 v7 AK-37 (MCP part): `ticket_roadmap` answers epics, milestones and unscheduled
/// epics without a right.
#[tokio::test]
async fn the_roadmap_reads_without_a_right() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let loaded = store.load();
    for (kind, title) in [(Kind::Epic, "Login"), (Kind::Milestone, "Beta")] {
        let plan = store
            .plan_create(
                &loaded,
                NewItem::new(kind, title),
                &Actor::person("ada"),
                NOW,
            )
            .unwrap();
        store.apply(&plan, false).unwrap();
    }
    let r = json_text(
        &client
            .call("ticket_roadmap", json!({"today": "2026-11-20"}))
            .await,
    );
    assert_eq!(r["unscheduled"][0]["title"], "Login", "{r}");
    assert_eq!(r["milestones"][0]["title"], "Beta", "{r}");
    assert_eq!(r["milestones"][0]["day"], "2026-11-20", "{r}");
    assert!(r["epics"].as_array().unwrap().is_empty(), "{r}");
}

/// SPEC-0352 v7 AK-38 (MCP part): `gantt_baseline` lists, saves only with `dry_run: false` and
/// `ticket-write`, refuses a used name, and `gantt_schedule` answers the variance.
#[tokio::test]
async fn baselines_need_the_right_and_never_change() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    create(&store, "Plan login");
    let dry = json_text(
        &client
            .call("gantt_baseline", json!({"name": "", "today": "2026-11-20"}))
            .await,
    );
    assert_eq!(
        (&dry["name"], &dry["dry_run"]),
        (&json!("baseline-2026-11-20"), &json!(true)),
        "{dry}"
    );
    let r = client
        .call("gantt_baseline", json!({"name": "v1", "dry_run": false}))
        .await;
    assert!(error_message(&r).contains("ticket-write"), "{r}");

    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let store = store_of(&root);
    create(&store, "Plan login");
    let save = json!({"name": "v1", "today": "2026-11-20", "dry_run": false});
    let saved = json_text(&client.call("gantt_baseline", save.clone()).await);
    assert_eq!(saved["items"], 1, "{saved}");
    let r = client.call("gantt_baseline", save).await;
    assert!(error_message(&r).contains("exists already"), "{r}");
    let list = json_text(&client.call("gantt_baseline", json!({})).await);
    assert_eq!(list["baselines"][0]["name"], "v1", "{list}");
    let g = json_text(
        &client
            .call(
                "gantt_schedule",
                json!({"today": "2026-11-22", "baseline": "v1"}),
            )
            .await,
    );
    assert_eq!(g["items"][0]["variance_days"], 2, "{g}");
    assert_eq!(g["finish_variance_days"], 2, "{g}");
    let r = client
        .call("gantt_schedule", json!({"baseline": "nope"}))
        .await;
    assert!(error_message(&r).contains("no baseline"), "{r}");
}

/// SPEC-0352 v7 AK-35 (MCP part): `ticket_lean` answers without a right and refuses `days` out of
/// bounds.
#[tokio::test]
async fn the_lean_board_reads_without_a_right() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let loaded = store.load();
    let plan = store
        .plan_create(
            &loaded,
            NewItem::new(Kind::Improvement, "Shorter builds"),
            &Actor::person("ada"),
            NOW,
        )
        .unwrap();
    store.apply(&plan, false).unwrap();
    let l = json_text(
        &client
            .call("ticket_lean", json!({"today": "2026-11-25", "days": 14}))
            .await,
    );
    assert_eq!(l["period_days"], 14, "{l}");
    assert_eq!(l["value_stream"].as_array().unwrap().len(), 6, "{l}");
    assert_eq!(l["kaizen"]["to_do"][0]["title"], "Shorter builds", "{l}");
    assert!(
        l["cycle_p50"].is_null() && l["flow"]["throughput"] == 0,
        "{l}"
    );
    for days in [6, 366] {
        let r = client.call("ticket_lean", json!({"days": days})).await;
        assert!(error_message(&r).contains("`days`"), "{r}");
    }
}

/// SPEC-0352 v7 AK-33 (MCP part): `rank_before` and `rank_after` place an item next to another;
/// a dry run names the confirmation, writing asks a person once.
#[tokio::test]
async fn ranking_needs_a_person() {
    use ferris_idea_core::tickets::plan_boards::backlog_order;
    let allow = Arc::new(Answering {
        answer: PermissionAnswer::Always,
        asked: Mutex::new(Vec::new()),
    });
    let w: Arc<dyn Window> = allow.clone();
    let (mut client, root) =
        connect_exact(&[Grant::TicketWrite], move |s, _| s.with_window(w)).await;
    let store = store_of(&root);
    let keys: Vec<String> = ["a", "b", "c"].iter().map(|t| create(&store, t)).collect();
    let order = |store: &Store| {
        let loaded = store.load();
        let mut v: Vec<_> = loaded.tickets.iter().collect();
        v.sort_by(|a, b| backlog_order(a, b));
        v.iter().map(|t| t.key.clone()).collect::<Vec<_>>()
    };
    let dry = json_text(
        &client
            .call(
                "ticket_update",
                json!({"key": keys[2], "rank_before": keys[0]}),
            )
            .await,
    );
    assert!(
        dry["approval_needed"][0].as_str().unwrap().contains("rank"),
        "{dry}"
    );
    let r = client
        .call(
            "ticket_update",
            json!({"key": keys[2], "rank_before": keys[0], "rank_after": keys[1]}),
        )
        .await;
    assert!(error_message(&r).contains("not both"), "{r}");
    for (key, arg, next) in [
        (&keys[2], "rank_before", &keys[0]),
        (&keys[1], "rank_after", &keys[0]),
    ] {
        let done = json_text(
            &client
                .call(
                    "ticket_update",
                    json!({"key": key, arg: next, "dry_run": false}),
                )
                .await,
        );
        assert_eq!(done["approved_by"], "person:window", "{done}");
        let o = order(&store);
        let (i, j) = (
            o.iter().position(|k| k == key).unwrap(),
            o.iter().position(|k| k == next).unwrap(),
        );
        assert_eq!(if arg == "rank_before" { j - 1 } else { j + 1 }, i, "{o:?}");
    }
    assert_eq!(allow.asked.lock().unwrap().len(), 2);
}

/// SPEC-0352 v7 AK-34 (MCP part): `set_ready_trigger` is a dry run without `settings` and refused
/// above 99; with view scrumban `ticket_board` answers the iteration's columns, the backlog,
/// `planning_due` and the days left.
#[tokio::test]
async fn scrumban_answers_the_backlog_and_the_planning_trigger() {
    let (mut client, root) = connect_exact(&[Grant::Settings], |s, _| s).await;
    let store = store_of(&root);
    let it = ferris_idea_core::tickets::planning::Iteration {
        name: "S1".into(),
        start: ferris_idea_core::tickets::planning::Day::parse("2026-12-01").unwrap(),
        end: ferris_idea_core::tickets::planning::Day::parse("2026-12-14").unwrap(),
        goal: String::new(),
    };
    ferris_idea_core::tickets::planning::save_iteration(store.root(), &it).unwrap();
    let _open = create(&store, "Not planned");
    let r = client
        .call("ticket_board", json!({"set_ready_trigger": 100}))
        .await;
    assert!(error_message(&r).contains("ready_trigger"), "{r}");
    let dry = json_text(
        &client
            .call("ticket_board", json!({"set_ready_trigger": 2}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    let set = json_text(
        &client
            .call(
                "ticket_board",
                json!({"set_ready_trigger": 2, "set_view": "scrumban", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(set["ready_trigger"], 2, "{set}");
    let b = json_text(
        &client
            .call("ticket_board", json!({"today": "2026-12-10"}))
            .await,
    );
    assert_eq!(b["view"], "scrumban", "{b}");
    assert_eq!(b["iteration"], "S1");
    assert_eq!(b["backlog"][0]["title"], "Not planned");
    assert_eq!(b["backlog_total"], 1);
    assert_eq!(b["planning_due"], json!({"ready": 0, "trigger": 2}));
    assert_eq!(b["days_left"], 5);
    let r = client
        .call("ticket_board", json!({"iteration": "S9"}))
        .await;
    assert!(error_message(&r).contains("S9"), "{r}");
}

/// SPEC-0352 v7 behaviour 101 (MCP part): `set_lean_days` takes 14, 30 or 90 under `settings`,
/// and `ticket_lean` without `days` answers that period.
#[tokio::test]
async fn the_lean_period_is_a_board_setting() {
    let (mut client, _) = connect_exact(&[Grant::Settings], |s, _| s).await;
    let r = client
        .call("ticket_board", json!({"set_lean_days": 45}))
        .await;
    assert!(error_message(&r).contains("lean_days"), "{r}");
    let set = json_text(
        &client
            .call(
                "ticket_board",
                json!({"set_lean_days": 90, "set_view": "lean", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(
        (set["lean_days"].as_u64(), set["view"].as_str()),
        (Some(90), Some("lean")),
        "{set}"
    );
    let l = json_text(&client.call("ticket_lean", json!({})).await);
    assert_eq!(l["period_days"], 90, "{l}");
}

/// SPEC-0352 v7 behaviour 111 (MCP part): `set_roadmap_scale` takes months or quarters under
/// `settings`; `set_view` takes `roadmap`.
#[tokio::test]
async fn the_roadmap_scale_is_a_board_setting() {
    let (mut client, _) = connect_exact(&[Grant::Settings], |s, _| s).await;
    let r = client
        .call("ticket_board", json!({"set_roadmap_scale": "weeks"}))
        .await;
    assert!(error_message(&r).contains("months or quarters"), "{r}");
    let set = json_text(
        &client
            .call(
                "ticket_board",
                json!({"set_roadmap_scale": "quarters", "set_view": "roadmap", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(set["roadmap_scale"], "quarters", "{set}");
    let b = json_text(&client.call("ticket_board", json!({})).await);
    assert_eq!(
        (b["view"].as_str(), b["roadmap_scale"].as_str()),
        (Some("roadmap"), Some("quarters"))
    );
}
