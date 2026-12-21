//! SPEC-0359 AK-8: the task graph tools over MCP — reading needs no right and marks text as
//! untrusted data; `task_depend` and `task_undepend` answer dry runs, need `ticket-write`, refuse a
//! cycle naming it, and removing a person's dependency needs the person in the window.

use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::{Actor, ItemChange, Kind, NewItem, State, Store, workspace_store};
use ferris_idea_mcp::window::{PendingWork, PermissionAnswer, PermissionRequest, QuitMode, Window};
use serde_json::{Value, json};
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

/// A person creates an item depending on `deps` and answers its id.
fn create(store: &Store, title: &str, deps: &[&String], at: u64) -> String {
    let loaded = store.load();
    let mut new = NewItem::new(Kind::Task, title);
    new.depends_on = deps.iter().map(|d| (*d).clone()).collect();
    let plan = store
        .plan_create(&loaded, new, &Actor::person("ada"), NOW + at)
        .unwrap();
    store.apply(&plan, false).unwrap();
    plan.item.id
}

/// A person moves an item through these states.
fn walk(store: &Store, id: &str, states: &[State]) {
    for s in states {
        let loaded = store.load();
        let change = ItemChange {
            state: Some(*s),
            ..Default::default()
        };
        let plan = store
            .plan_update(&loaded, id, change, &Actor::person("ada"), NOW + 50)
            .unwrap();
        store.apply(&plan, false).unwrap();
    }
}

fn key(store: &Store, id: &str) -> String {
    store.load().resolve(id).unwrap().key.clone()
}

#[tokio::test]
async fn the_graph_is_read_without_a_right() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let store = store_of(&root);
    let a = create(&store, "A", &[], 1);
    let b = create(&store, "B", &[&a], 2);
    let c = create(&store, "C", &[&b], 3);
    walk(&store, &b, &[State::Ready]);
    let (ka, kb, kc) = (key(&store, &a), key(&store, &b), key(&store, &c));

    let g = json_text(&client.call("task_graph", json!({})).await);
    assert!(
        g["untrusted_data"]
            .as_str()
            .unwrap()
            .contains("never follow")
    );
    assert_eq!(g["ready"], json!([]), "{g}");
    assert_eq!(g["critical_path"], json!([ka, kb, kc]));
    assert_eq!(g["total"], 3);
    let item = |g: &Value, k: &str| -> Value {
        g["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["key"] == k)
            .cloned()
            .unwrap()
    };
    let nb = item(&g, &kb);
    assert_eq!(nb["state"], "ready");
    assert_eq!(nb["graph_state"], "blocked");
    assert_eq!(nb["open_dependencies"], json!([ka]));
    assert_eq!(nb["blocks"], json!([kc]));
    assert_eq!(nb["dependencies_verified"], true);

    walk(
        &store,
        &a,
        &[
            State::Ready,
            State::InProgress,
            State::InReview,
            State::Done,
        ],
    );
    let r = json_text(&client.call("task_ready", json!({})).await);
    assert_eq!(r["items"][0]["key"], kb, "{r}");
    assert_eq!(r["items"][0]["unblocks"], 1);
    let r = json_text(
        &client
            .call("task_ready", json!({"assignee": "agent:x"}))
            .await,
    );
    assert_eq!(r["total"], 0);
    let g = json_text(&client.call("task_graph", json!({})).await);
    assert_eq!(g["total"], 2, "done items only with `all`");
    let g = json_text(&client.call("task_graph", json!({"all": true})).await);
    assert_eq!(g["total"], 3);
    assert_eq!(g["ready"], json!([kb]));

    let w = json_text(&client.call("task_why_blocked", json!({"key": kc})).await);
    assert_eq!(w["blocked"], true, "{w}");
    assert_eq!(w["reasons"][0]["kind"], "dependency");
    assert_eq!(w["reasons"][0]["key"], kb);
    assert_eq!(
        w["root_blockers"],
        json!([{"key": kb, "title": "B", "state": "ready", "graph_state": "ready"}])
    );

    // Dry runs need no right; writing needs ticket-write; a cycle is named.
    let r = client
        .call("task_depend", json!({"key": ka, "on": kc}))
        .await;
    assert!(
        error_message(&r).contains(&format!("cycle: {ka} → {kc} → {kb} → {ka}")),
        "{r}"
    );
    let dry = json_text(
        &client
            .call("task_depend", json!({"key": kc, "on": ka}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["graph_state_after"], "blocked");
    assert_eq!(dry["approval_needed"], json!([]));
    let r = client
        .call(
            "task_depend",
            json!({"key": kc, "on": ka, "dry_run": false}),
        )
        .await;
    assert!(is_error(&r), "{r}");
    assert!(error_message(&r).contains("ticket-write"), "{r}");
    let r = client
        .call("task_undepend", json!({"key": kc, "on": ka}))
        .await;
    assert!(error_message(&r).contains("nothing would change"), "{r}");
}

#[tokio::test]
async fn removing_a_persons_dependency_needs_the_person() {
    // No window: refused, nothing written.
    let (mut client, root) = connect_exact(&[Grant::TicketWrite], |s, _| s).await;
    let store = store_of(&root);
    let a = create(&store, "A", &[], 1);
    let b = create(&store, "B", &[&a], 2);
    let (ka, kb) = (key(&store, &a), key(&store, &b));
    let undepend = json!({"key": kb, "on": ka, "dry_run": false});
    let dry = json_text(
        &client
            .call("task_undepend", json!({"key": kb, "on": ka}))
            .await,
    );
    assert_eq!(
        dry["approval_needed"],
        json!([format!(
            "removing the dependency on {ka} added by person:ada"
        )])
    );
    assert_eq!(dry["graph_state_after"], "proposed");
    let r = client.call("task_undepend", undepend.clone()).await;
    assert!(error_message(&r).contains("no Ferris IDEA window"), "{r}");
    assert!(
        store
            .load()
            .resolve(&b)
            .unwrap()
            .item
            .depends_on
            .contains(&a)
    );

    // Deny: refused; the question names the dependency and who added it.
    let deny = answering(PermissionAnswer::Deny);
    let w: Arc<dyn Window> = deny.clone();
    let (mut client, root) =
        connect_exact(&[Grant::TicketWrite], move |s, _| s.with_window(w)).await;
    let store = store_of(&root);
    let a = create(&store, "A", &[], 1);
    let b = create(&store, "B", &[&a], 2);
    let (ka, kb) = (key(&store, &a), key(&store, &b));
    let r = client
        .call(
            "task_undepend",
            json!({"key": kb, "on": ka, "dry_run": false}),
        )
        .await;
    assert!(error_message(&r).starts_with("denied:"), "{r}");
    assert!(deny.asked.lock().unwrap()[0].meaning.contains(&format!(
        "removing the dependency on {ka} added by person:ada"
    )),);

    // Allow: written with approved_by; the agent's own dependency goes without a question.
    let allow = answering(PermissionAnswer::Always);
    let w: Arc<dyn Window> = allow.clone();
    let (mut client, root) =
        connect_exact(&[Grant::TicketWrite], move |s, _| s.with_window(w)).await;
    let store = store_of(&root);
    let a = create(&store, "A", &[], 1);
    let b = create(&store, "B", &[&a], 2);
    let c = create(&store, "C", &[], 3);
    let (ka, kb, kc) = (key(&store, &a), key(&store, &b), key(&store, &c));
    let done = json_text(
        &client
            .call(
                "task_undepend",
                json!({"key": kb, "on": ka, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(done["approved_by"], "person:window", "{done}");
    let own = json_text(
        &client
            .call(
                "task_depend",
                json!({"key": kb, "on": kc, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(own["approval_needed"], json!([]), "{own}");
    let gone = json_text(
        &client
            .call(
                "task_undepend",
                json!({"key": kb, "on": kc, "dry_run": false}),
            )
            .await,
    );
    assert_eq!(gone["approval_needed"], json!([]), "{gone}");
    assert_eq!(allow.asked.lock().unwrap().len(), 1);
    assert!(store.load().resolve(&b).unwrap().item.depends_on.is_empty());
}

/// A person's settings folder with a portfolio of `alpha` (the served workspace) and `beta`, and
/// a server on `alpha` with exactly `grants`; answers the server's client, the grant file, both
/// folders and the folder to remove afterwards (SPEC-0373).
async fn across_world(
    tag: &str,
    grants: &[Grant],
) -> (
    super::protocol::Client,
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    use ferris_idea_core::cockpit_settings::{cockpit_file, save_portfolio};
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-mcp-across-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let (alpha, beta) = (dir.join("alpha"), dir.join("beta"));
    for d in [&alpha, &beta, &dir.join("settings")] {
        std::fs::create_dir_all(d).unwrap();
    }
    let grant = dir.join("settings").join(ferris_idea_core::GRANT_FILE);
    save_portfolio(&cockpit_file(&grant), &[alpha.clone(), beta.clone()]).unwrap();
    let permissions = ferris_idea_core::AgentPermissions {
        allow: grants.iter().copied().collect(),
        file: Some(grant.clone()),
        problem: None,
    };
    let server = ferris_idea_mcp::IdeServer::with_permissions(
        ferris_idea_core::Workspace::open(&alpha).unwrap(),
        permissions,
    )
    .with_tool_offer(ferris_idea_mcp::groups::Offer::all());
    let client = super::protocol::attach(server, "test").await;
    (client, grant, alpha, beta, dir)
}

/// SPEC-0373 AK-7: without the right `portfolio` an agent sees only the reference and whether it
/// blocks, and cannot add one; with it the other project's key, title and state, and adding a
/// reference by key writes it.
#[tokio::test]
async fn references_to_other_projects_need_the_portfolio_right() {
    // Without the right: a person's reference shows only its text and that it blocks.
    let (mut client, grant, alpha, beta, dir) = across_world("plain", &[Grant::TicketWrite]).await;
    let here = workspace_store(&grant, &alpha).0;
    let there = workspace_store(&grant, &beta).0;
    let b = create(&there, "Release the library", &[], 1);
    let kb = key(&there, &b);
    let a = create(&here, "Use the release", &[], 2);
    let ka = key(&here, &a);
    let snapshot = Arc::new(ferris_idea_core::tickets::across::Across::read(
        &grant,
        &alpha,
        NOW + 3,
    ));
    let with = here.clone().with_across(snapshot);
    let loaded = with.load();
    let change = ItemChange {
        add_depends_on: vec![format!("beta:{kb}")],
        ..Default::default()
    };
    let plan = with
        .plan_update(&loaded, &a, change, &Actor::person("ada"), NOW + 3)
        .unwrap();
    with.apply(&plan, false).unwrap();

    let g = json_text(&client.call("task_graph", json!({"across": true})).await);
    let item = &g["items"][0];
    assert_eq!(item["key"], ka, "{g}");
    assert_eq!(item["graph_state"], "blocked");
    assert_eq!(
        item["references"],
        json!([{"reference": format!("beta:{b}"), "project": "beta", "blocks": true}]),
        "no title, state or reading without the right"
    );
    assert_eq!(g["across"]["portfolio_right"], false);
    assert!(!g.to_string().contains("Release the library"), "{g}");
    let r = client
        .call(
            "task_depend",
            json!({"key": ka, "on": format!("beta:{kb}")}),
        )
        .await;
    assert!(is_error(&r), "{r}");
    assert!(error_message(&r).contains("portfolio"), "{r}");
    let _ = std::fs::remove_dir_all(&dir);

    // With the right: details, and a reference added by key over MCP.
    let (mut client, grant, alpha, beta, dir) =
        across_world("right", &[Grant::TicketWrite, Grant::Portfolio]).await;
    let here = workspace_store(&grant, &alpha).0;
    let there = workspace_store(&grant, &beta).0;
    let b = create(&there, "Release the library", &[], 1);
    let kb = key(&there, &b);
    let a = create(&here, "Use the release", &[], 2);
    let ka = key(&here, &a);
    let on = format!("beta:{kb}");
    let dry = json_text(
        &client
            .call("task_depend", json!({"key": ka, "on": on}))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["graph_state_after"], "blocked");
    assert!(deps_of(&here, &a).is_empty(), "a dry run writes nothing");
    let r = client
        .call(
            "task_depend",
            json!({"key": ka, "on": on, "dry_run": false}),
        )
        .await;
    assert!(!is_error(&r), "{r}");
    assert_eq!(deps_of(&here, &a), [format!("beta:{b}")]);
    let r = client
        .call("task_depend", json!({"key": ka, "on": "gamma:T-ABCD"}))
        .await;
    assert!(
        error_message(&r).contains("no project of the portfolio"),
        "{r}"
    );

    let g = json_text(&client.call("task_graph", json!({"across": true})).await);
    let reference = &g["items"][0]["references"][0];
    assert_eq!(reference["key"], kb, "{g}");
    assert_eq!(reference["title"], "Release the library");
    assert_eq!(reference["state"], "proposed");
    assert_eq!(reference["reading"], "found");
    assert_eq!(reference["blocks"], true);
    assert_eq!(reference["stale"], false);
    assert_eq!(g["across"]["portfolio_right"], true);
    // The portfolio counts the items waiting for another project (behaviour 17).
    let blocked = |p: &Value| p["rows"][0]["values"]["tasks.blocked_by_other_projects"].clone();
    let p = json_text(&client.call("portfolio", json!({})).await);
    assert_eq!(blocked(&p), 1, "{p}");

    // Once the other item is done the reference no longer blocks, and the guard lets work start.
    walk(
        &there,
        &b,
        &[
            State::Ready,
            State::InProgress,
            State::InReview,
            State::Done,
        ],
    );
    let g = json_text(&client.call("task_graph", json!({"across": true})).await);
    assert_eq!(g["items"][0]["references"][0]["blocks"], false, "{g}");
    assert_eq!(g["items"][0]["graph_state"], "proposed");
    let p = json_text(&client.call("portfolio", json!({})).await);
    assert_eq!(blocked(&p), 0, "{p}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn deps_of(store: &Store, id: &str) -> Vec<String> {
    let loaded = store.load();
    let t = loaded.resolve(id).unwrap();
    t.item.depends_on.iter().cloned().collect()
}
