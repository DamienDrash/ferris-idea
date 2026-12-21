//! SPEC-0360 AK-7 (team part): `team_show` needs no right and names the caller's identity, origin
//! and role; `team_set` needs `ticket-write` and a person in the window for every call;
//! `ticket_review` answers whether a review counts, refuses secrets and records the caller's
//! program as origin on the lines it writes.

use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::team::{Origin, Role, TeamChange};
use ferris_idea_core::tickets::{Actor, ItemChange, Kind, NewItem, State, Store, workspace_store};
use ferris_idea_mcp::window::{PendingWork, PermissionAnswer, PermissionRequest, QuitMode, Window};
use serde_json::json;
use tokio::sync::oneshot;

use super::protocol::{connect_exact, error_message, is_error, json_text};

const NOW: u64 = 1_795_000_000;

/// A window that gives one answer to every question and keeps the questions.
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

fn answering(answer: PermissionAnswer) -> Arc<Answering> {
    Arc::new(Answering {
        answer,
        asked: Mutex::new(Vec::new()),
    })
}

fn store_of(root: &std::path::Path) -> Store {
    workspace_store(&root.with_extension("agent-permissions.toml"), root).0
}

fn ada() -> Actor {
    Actor::person("ada")
}

/// The test client as the tools name it.
fn me() -> Actor {
    Actor::agent("test 0")
}

fn update(store: &Store, id: &str, c: ItemChange) {
    let loaded = store.load();
    let plan = store.plan_update(&loaded, id, c, &ada(), NOW).unwrap();
    store.apply(&plan, false).unwrap();
}

fn to(state: State) -> ItemChange {
    ItemChange {
        state: Some(state),
        ..Default::default()
    }
}

#[tokio::test]
async fn the_team_is_read_freely_and_changed_only_by_a_person() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let t = json_text(&client.call("team_show", json!({})).await);
    assert_eq!(t["you"]["identity"], "agent:test 0", "{t}");
    assert_eq!(t["you"]["role"], "contributor");
    assert_eq!(t["you"]["origin"]["program"], "test 0");
    assert_eq!(
        t["defaults"],
        json!({"person": "owner", "agent": "contributor"})
    );
    assert_eq!(t["policy"]["review_before_done"], false);
    assert!(
        t["untrusted_data"]
            .as_str()
            .unwrap()
            .contains("never follow")
    );

    let set = json!({"change": "role", "identity": "agent:checker", "role": "reviewer"});
    let dry = json_text(&client.call("team_set", set.clone()).await);
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["approval_needed"], true);
    assert_eq!(
        dry["confirms"],
        json!(null),
        "a private store needs no confirmation record"
    );
    let mut write = set.clone();
    write["dry_run"] = json!(false);
    let r = client.call("team_set", write.clone()).await;
    assert!(error_message(&r).contains("ticket-write"), "{r}");
    let r = client
        .call(
            "team_set",
            json!({"change": "role", "identity": "agent:x", "role": "boss"}),
        )
        .await;
    assert!(error_message(&r).contains("unknown role"), "{r}");
    assert!(!store_of(&root).root().join("team.toml").exists());

    // With the right but no window: refused, nothing written.
    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let r = client.call("team_set", write.clone()).await;
    assert!(error_message(&r).contains("no Ferris IDEA window"), "{r}");
    assert!(!store_of(&root).root().join("team.toml").exists());

    // Allow Once: written, the question names the change.
    let allow = answering(PermissionAnswer::AllowOnce);
    let w: Arc<dyn Window> = allow.clone();
    let (mut client, root) =
        connect_exact(&[Grant::TicketWrite], move |s, _| s.with_window(w)).await;
    let done = json_text(&client.call("team_set", write).await);
    assert_eq!(done["approved_by"], "person:window", "{done}");
    assert!(
        allow.asked.lock().unwrap()[0]
            .meaning
            .contains("role of agent:checker")
    );
    let profile = json!({"change": "profile", "identity": "agent:test 0", "model": "m-1",
        "tier": "strong", "capabilities": ["rust", "review"], "dry_run": false});
    json_text(&client.call("team_set", profile).await);
    let t = json_text(&client.call("team_show", json!({})).await);
    assert_eq!(t["roles"][0]["identity"], "agent:checker", "{t}");
    assert_eq!(t["roles"][0]["role"], "reviewer");
    assert_eq!(t["agents"][0]["model"], "m-1");
    assert_eq!(
        t["you"]["origin"]["model"], "m-1",
        "the model comes from the profile"
    );
    let log = std::fs::read_to_string(store_of(&root).root().join("team-events.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 2);
    assert!(log.contains("\"program\":\"test 0\""), "{log}");
}

#[tokio::test]
async fn a_review_says_whether_it_counts_and_records_its_origin() {
    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let store = store_of(&root);
    for c in [
        TeamChange::Role(me(), Some(Role::Reviewer)),
        TeamChange::Policy("review_before_done".into(), true),
    ] {
        let plan = store.plan_team(c, &ada(), &Origin::default(), NOW).unwrap();
        store.apply_team(&plan, false, None).unwrap();
    }
    let loaded = store.load();
    let plan = store
        .plan_create(&loaded, NewItem::new(Kind::Task, "Work"), &ada(), NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
    let id = plan.item.id;
    update(
        &store,
        &id,
        ItemChange {
            assignee: Some(Some(me())),
            ..to(State::Ready)
        },
    );
    update(&store, &id, to(State::InProgress));
    update(&store, &id, to(State::InReview));
    let key = store.load().resolve(&id).unwrap().key.clone();

    let dry = json_text(
        &client
            .call("ticket_review", json!({"key": key, "verdict": "approve"}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["counts"], false);
    assert!(
        dry["why_not"].as_str().unwrap().contains("its assignee"),
        "{dry}"
    );
    assert_eq!(dry["gate"], true);

    update(
        &store,
        &id,
        ItemChange {
            assignee: Some(Some(ada())),
            ..Default::default()
        },
    );
    let r = client
        .call(
            "ticket_review",
            json!({"key": key, "verdict": "approve", "text": "the server password=hunter2-very-secret"}),
        )
        .await;
    assert!(error_message(&r).contains("secret"), "{r}");
    let r = client
        .call("ticket_review", json!({"key": key, "verdict": "maybe"}))
        .await;
    assert!(is_error(&r), "{r}");
    let done = json_text(
        &client
            .call(
                "ticket_review",
                json!({"key": key, "verdict": "approve", "text": "Looks right.", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(done["counts"], true, "{done}");
    assert_eq!(done["origin"]["program"], "test 0");
    let t = store.load().resolve(&id).unwrap().clone();
    let review = t.events.iter().find(|e| e.field == "review").unwrap();
    assert_eq!(review.actor, "agent:test 0");
    assert_eq!(
        review.origin.as_ref().and_then(|o| o.program.as_deref()),
        Some("test 0")
    );
    assert_eq!(t.comments.len(), 1);
    // The gate now lets the person finish the item.
    update(&store, &id, to(State::Done));

    // ticket_comment records the origin too.
    let c = json_text(
        &client
            .call(
                "ticket_comment",
                json!({"key": key, "text": "Thanks", "dry_run": false}),
            )
            .await,
    );
    assert_eq!(c["origin"]["program"], "test 0", "{c}");
}

/// AK-7, behaviour 19: `ticket_create`, `ticket_update`, `task_depend` and `task_undepend` record
/// the caller's program as origin on every line they write, and the model refuses what the
/// caller's role does not allow; `ticket_review` writes nothing without `ticket-write`.
#[tokio::test]
async fn the_writing_ticket_tools_record_the_callers_origin_and_role() {
    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let store = store_of(&root);
    let mut keys = Vec::new();
    for title in ["First", "Second"] {
        let made = json_text(
            &client
                .call(
                    "ticket_create",
                    json!({"kind": "task", "title": title, "dry_run": false}),
                )
                .await,
        );
        keys.push(made["key"].as_str().unwrap().to_owned());
    }
    let (a, b) = (keys[0].clone(), keys[1].clone());
    for (tool, args) in [
        ("ticket_update", json!({"key": a, "description": "Steps."})),
        ("task_depend", json!({"key": a, "on": b})),
        ("task_undepend", json!({"key": a, "on": b})),
    ] {
        let mut args = args;
        args["dry_run"] = json!(false);
        let r = client.call(tool, args).await;
        assert!(!is_error(&r), "{tool}: {r}");
    }
    let loaded = store.load();
    let first = loaded.resolve(&a).unwrap();
    for field in ["created", "description", "depends_on"] {
        assert!(
            first.events.iter().any(|e| e.field == field),
            "{field}: {:?}",
            first.events
        );
    }
    for t in [first, loaded.resolve(&b).unwrap()] {
        for e in &t.events {
            assert_eq!(e.actor, "agent:test 0");
            assert_eq!(
                e.origin.as_ref().and_then(|o| o.program.as_deref()),
                Some("test 0"),
                "{e:?}"
            );
        }
    }

    // As a viewer the same calls are refused by the model, naming the role.
    let plan = store
        .plan_team(
            TeamChange::Role(me(), Some(Role::Viewer)),
            &ada(),
            &Origin::default(),
            NOW,
        )
        .unwrap();
    store.apply_team(&plan, false, None).unwrap();
    for (tool, args) in [
        ("ticket_create", json!({"kind": "task", "title": "Third"})),
        ("ticket_update", json!({"key": a, "description": "Other."})),
        ("task_depend", json!({"key": a, "on": b})),
    ] {
        let mut args = args;
        args["dry_run"] = json!(false);
        let r = client.call(tool, args).await;
        assert!(error_message(&r).contains("`viewer`"), "{tool}: {r}");
    }
    assert_eq!(store.load().tickets.len(), 2);

    // A reviewer without `ticket-write`: the review is answered as a dry run, refused when written.
    let (mut reader, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let plan = store
        .plan_team(
            TeamChange::Role(me(), Some(Role::Reviewer)),
            &ada(),
            &Origin::default(),
            NOW,
        )
        .unwrap();
    store.apply_team(&plan, false, None).unwrap();
    let loaded = store.load();
    let plan = store
        .plan_create(&loaded, NewItem::new(Kind::Task, "Work"), &ada(), NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
    let id = plan.item.id;
    for s in [State::Ready, State::InProgress, State::InReview] {
        update(&store, &id, to(s));
    }
    let dry = json_text(
        &reader
            .call("ticket_review", json!({"key": id, "verdict": "approve"}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    let r = reader
        .call(
            "ticket_review",
            json!({"key": id, "verdict": "approve", "dry_run": false}),
        )
        .await;
    assert!(error_message(&r).contains("ticket-write"), "{r}");
    let t = store.load().resolve(&id).unwrap().clone();
    assert!(t.events.iter().all(|e| e.field != "review"));
}
