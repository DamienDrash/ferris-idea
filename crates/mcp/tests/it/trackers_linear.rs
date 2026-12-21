//! SPEC-0380 behaviour 29: Linear issues against the local fake server of [`super::trackers`],
//! never a real account; the token is a test value in the test secrets folder.

use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::workspace_store;
use ferris_idea_mcp::window::{PermissionAnswer, Window};
use serde_json::{Value, json};

use super::protocol::{connect_exact, json_text};
use super::trackers::{Answering, Fake, TOKEN, grant_file, store_token};

/// The workflow states of the fake team: id, type, position.
const STATES: [(&str, &str, f64); 4] = [
    ("s-backlog", "backlog", 0.0),
    ("s-todo", "unstarted", 1.0),
    ("s-done", "completed", 3.0),
    ("s-cancel", "canceled", 4.0),
];
/// The fake team's labels and the workspace's.
const LABELS: [(&str, &str); 3] = [
    ("l-bug", "bug"),
    ("l-ui", "ui"),
    ("l-review", "needs review"),
];

impl Fake {
    /// A Linear issue of the team ENG.
    fn linear_issue(&self, number: u64, title: &str, state: &str, labels: &[&str]) -> Value {
        json!({
            "id": format!("uuid-{number}"), "number": number, "title": title, "description": null,
            "url": format!("https://linear.app/acme/issue/ENG-{number}/some-title"),
            "updatedAt": format!("{}.000Z", self.tick().trim_end_matches('Z')),
            "state": {"type": state},
            "labels": {"nodes": labels.iter().map(|l| json!({"name": l})).collect::<Vec<_>>()},
        })
    }

    /// Linear's GraphQL endpoint for the team ENG, two issues per page.
    pub(super) fn linear_answer(&self, body: &str) -> (u16, Vec<(String, String)>, String) {
        let request: Value = serde_json::from_str(body).unwrap_or_default();
        let query = request["query"].as_str().unwrap_or_default();
        let vars = &request["variables"];
        let mut issues = self.issues.lock().unwrap();
        let ident = |i: &Value| format!("ENG-{}", i["number"]);
        let data = if query.contains("issueUpdate") {
            let input = &vars["input"];
            let Some(i) = issues.iter_mut().find(|i| i["id"] == vars["id"]) else {
                return (
                    200,
                    vec![],
                    json!({"errors": [{"message": "Entity not found"}]}).to_string(),
                );
            };
            for k in ["title", "description"] {
                if let Some(v) = input.get(k) {
                    i[k] = v.clone();
                }
            }
            if let Some(s) = input.get("stateId") {
                let (_, t, _) = STATES.iter().find(|(id, _, _)| s == id).unwrap();
                i["state"] = json!({"type": t});
            }
            if let Some(ids) = input.get("labelIds").and_then(Value::as_array) {
                let names: Vec<Value> = ids
                    .iter()
                    .map(|id| json!({"name": LABELS.iter().find(|(l, _)| id == l).unwrap().1}))
                    .collect();
                i["labels"] = json!({"nodes": names});
            }
            let mut c = self.clock.lock().unwrap();
            *c += 1;
            i["updatedAt"] = json!(format!("2099-01-01T10:{:02}:{:02}.000Z", *c / 60, *c % 60));
            json!({"issueUpdate": {"success": true, "issue": i}})
        } else if query.contains("team { states") {
            let i = issues.iter().find(|i| ident(i) == vars["id"]);
            let states: Vec<Value> = STATES
                .iter()
                .map(|(id, t, p)| json!({"id": id, "type": t, "position": p}))
                .collect();
            let label = |(id, name): &(&str, &str)| json!({"id": id, "name": name});
            json!({
                "issue": i.map(|i| json!({"id": i["id"], "team": {"states": {"nodes": states},
                    "labels": {"nodes": LABELS[..1].iter().map(label).collect::<Vec<_>>()}}})),
                "issueLabels": {"nodes": LABELS[1..].iter().map(label).collect::<Vec<_>>()},
            })
        } else if query.contains("issues(") {
            let filter = &vars["filter"];
            assert_eq!(filter["team"]["key"]["eq"], "ENG", "{filter}");
            let open_only = filter["state"]["type"]["nin"] == json!(["completed", "canceled"]);
            let since = filter["updatedAt"]["gte"].as_str();
            let mut list: Vec<Value> = issues
                .iter()
                .filter(|i| {
                    !open_only
                        || !matches!(i["state"]["type"].as_str(), Some("completed" | "canceled"))
                })
                .filter(|i| since.is_none_or(|s| i["updatedAt"].as_str().unwrap() >= s))
                .cloned()
                .collect();
            list.sort_by(|a, b| a["updatedAt"].as_str().cmp(&b["updatedAt"].as_str()));
            let from: usize = vars["after"]
                .as_str()
                .and_then(|a| a.parse().ok())
                .unwrap_or(0);
            let more = list.len() > from + 2;
            let part: Vec<Value> = list.into_iter().skip(from).take(2).collect();
            json!({"issues": {"nodes": part,
                "pageInfo": {"hasNextPage": more, "endCursor": (from + 2).to_string()}}})
        } else {
            json!({"issue": issues.iter().find(|i| ident(i) == vars["id"])})
        };
        (200, vec![], json!({ "data": data }).to_string())
    }
}

impl Fake {
    /// Changes Linear issue `number` as a person in Linear would.
    fn linear_edit(&self, number: u64, change: Value) {
        let at = format!("{}.000Z", self.tick().trim_end_matches('Z'));
        let mut issues = self.issues.lock().unwrap();
        let i = issues.iter_mut().find(|i| i["number"] == number).unwrap();
        for (k, v) in change.as_object().unwrap() {
            i[k] = v.clone();
        }
        i["updatedAt"] = json!(at);
    }
}

/// SPEC-0380 AK-11: Linear issues of one team are imported over two pages with the open ones
/// first; remote renames and cancels come in; a local close and new label go out as one
/// `issueUpdate` with the team's state and label ids after a person's confirmation; a label Linear
/// does not know stops the push, naming it.
#[tokio::test]
async fn linear_import_sync_and_push() {
    let fake = Fake::new(Vec::new());
    {
        let mut issues = fake.issues.lock().unwrap();
        issues.push(fake.linear_issue(1, "One", "unstarted", &["bug", "needs review"]));
        issues.push(fake.linear_issue(2, "Two", "started", &[]));
        issues.push(fake.linear_issue(3, "Three", "backlog", &[]));
        issues.push(fake.linear_issue(4, "Old", "completed", &[]));
    }
    let port = fake.serve();
    store_token(
        "demo-linear",
        "linear",
        &format!("http://127.0.0.1:{port}/graphql"),
    );
    let allow = Arc::new(Answering(
        PermissionAnswer::AllowOnce,
        Mutex::new(Vec::new()),
    ));
    let w: Arc<dyn Window> = allow.clone();
    let grants = [
        Grant::Settings,
        Grant::Http,
        Grant::TicketWrite,
        Grant::Remote,
    ];
    let (mut client, root) = connect_exact(&grants, move |s, _| s.with_window(w)).await;
    let mut args = json!({"name": "lin", "kind": "linear", "repository": "ENG",
        "api": format!("http://127.0.0.1:{port}/graphql"), "keychain_entry": "demo-linear"});
    let dry = json_text(&client.call("tracker_connect", args.clone()).await);
    assert!(
        dry["needs"]["token"].as_str().unwrap().contains("Read"),
        "{dry}"
    );
    args["dry_run"] = json!(false);
    args["write_back"] = json!(true);
    json_text(&client.call("tracker_connect", args).await);

    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(s["imported"].as_array().unwrap().len(), 3, "{s}");
    assert_eq!(
        s["imported"][0]["labels_left_out"],
        json!(["needs review"]),
        "{s}"
    );
    {
        let seen = fake.seen.lock().unwrap();
        assert!(
            seen.iter()
                .all(|r| r.method == "POST" && r.target == "/graphql")
        );
        assert!(
            seen.iter()
                .all(|r| r.authorization == format!("Bearer {TOKEN}"))
        );
        assert_eq!(seen.len(), 2, "two pages: {seen:?}");
    }
    let (store, _) = workspace_store(&grant_file(&root), &root);
    let key = |title: &str| {
        let t = store.load().tickets;
        t.iter()
            .find(|t| t.item.title == title)
            .unwrap()
            .key
            .clone()
    };
    let (one, two) = (key("One"), key("Two"));
    let link = store
        .load()
        .tickets
        .into_iter()
        .find(|t| t.key == one)
        .unwrap();
    assert!(
        link.item
            .links
            .iter()
            .any(|l| l.target == "https://linear.app/acme/issue/ENG-1"),
        "the link holds no title part"
    );

    // Remote: #2 cancelled comes in.
    fake.linear_edit(2, json!({"state": {"type": "canceled"}}));
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let t2 = store
        .load()
        .tickets
        .into_iter()
        .find(|t| t.key == two)
        .unwrap();
    assert_eq!(t2.item.state.name(), "cancelled");

    // Local: #1 done with the label ui goes out with Linear's ids.
    for upd in [
        json!({"key": one, "add_labels": ["ui"], "dry_run": false}),
        json!({"key": one, "state": "ready", "dry_run": false}),
        json!({"key": one, "state": "in_progress", "dry_run": false}),
        json!({"key": one, "state": "in_review", "dry_run": false}),
        json!({"key": one, "state": "done", "dry_run": false}),
    ] {
        json_text(&client.call("ticket_update", upd).await);
    }
    let dry = json_text(&client.call("tracker_push", json!({})).await);
    assert_eq!(dry["requests"][0]["fields"]["state"], "completed", "{dry}");
    let pushed = json_text(&client.call("tracker_push", json!({"dry_run": false})).await);
    assert_eq!(
        pushed["sent"][0]["fields"],
        json!(["state", "labels"]),
        "{pushed}"
    );
    {
        let issues = fake.issues.lock().unwrap();
        assert_eq!(issues[0]["state"]["type"], "completed");
        let names: Vec<&str> = issues[0]["labels"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["bug", "needs review", "ui"]);
    }
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let status = json_text(&client.call("tracker_status", json!({})).await);
    let c = &status["connections"][0];
    assert_eq!(
        (c["outgoing"].clone(), c["conflicts"].clone()),
        (json!([]), json!([])),
        "{status}"
    );

    // A label Linear does not know is not sent.
    let three = key("Three");
    let upd = json!({"key": three, "add_labels": ["nope"], "dry_run": false});
    json_text(&client.call("ticket_update", upd).await);
    let pushed = json_text(&client.call("tracker_push", json!({"dry_run": false})).await);
    assert!(
        pushed["error"]
            .as_str()
            .unwrap()
            .contains("no label \"nope\""),
        "{pushed}"
    );
}
