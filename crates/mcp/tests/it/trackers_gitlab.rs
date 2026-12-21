//! SPEC-0380 behaviour 28: GitLab issues against the local fake server of [`super::trackers`],
//! never a real account; the token is a test value in the test secrets folder.

use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::workspace_store;
use ferris_idea_mcp::window::{PermissionAnswer, Window};
use serde_json::{Value, json};

use super::protocol::{connect_exact, json_text};
use super::trackers::{Answering, Fake, TOKEN, grant_file, store_token};

const PROJECT: &str = "/api/v4/projects/group%2Fsub%2Fdemo/issues";

impl Fake {
    /// A GitLab issue of `group/sub/demo`.
    fn gitlab_issue(&self, iid: u64, title: &str, state: &str, labels: &[&str]) -> Value {
        json!({
            "iid": iid, "title": title, "description": null, "state": state, "labels": labels,
            "updated_at": format!("{}.000Z", self.tick().trim_end_matches('Z')),
            "web_url": format!("https://gitlab.example/group/sub/demo/-/issues/{iid}"),
        })
    }

    /// GitLab's issue endpoints of `group/sub/demo`, two issues per page.
    pub(super) fn gitlab_answer(
        &self,
        method: &str,
        target: &str,
        body: &str,
    ) -> (u16, Vec<(String, String)>, String) {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let q = |k: &str| {
            query
                .split('&')
                .find_map(|p| p.strip_prefix(&format!("{k}=")))
                .map(|v| v.replace("%3A", ":"))
        };
        let Some(rest) = path.strip_prefix(PROJECT) else {
            return (
                404,
                vec![],
                json!({"message": "404 Project Not Found"}).to_string(),
            );
        };
        let mut issues = self.issues.lock().unwrap();
        if rest.is_empty() && method == "GET" {
            let state = q("state").unwrap_or_default();
            let after = q("updated_after");
            let mut list: Vec<Value> = issues
                .iter()
                .filter(|i| state == "all" || i["state"] == state.as_str())
                .filter(|i| {
                    after
                        .as_deref()
                        .is_none_or(|a| i["updated_at"].as_str().unwrap() >= a)
                })
                .cloned()
                .collect();
            list.sort_by(|a, b| a["updated_at"].as_str().cmp(&b["updated_at"].as_str()));
            let page: usize = q("page").and_then(|p| p.parse().ok()).unwrap_or(1);
            let next = if list.len() > page * 2 {
                (page + 1).to_string()
            } else {
                String::new()
            };
            let part: Vec<Value> = list.into_iter().skip((page - 1) * 2).take(2).collect();
            return (
                200,
                vec![("x-next-page".into(), next)],
                Value::Array(part).to_string(),
            );
        }
        let iid: u64 = rest.trim_start_matches('/').parse().unwrap_or(0);
        let Some(i) = issues.iter_mut().find(|i| i["iid"] == iid) else {
            return (404, vec![], json!({"message": "404 Not found"}).to_string());
        };
        if method == "PUT" {
            let change: Value = serde_json::from_str(body).unwrap();
            for (k, v) in change.as_object().unwrap() {
                match k.as_str() {
                    "state_event" => {
                        i["state"] = json!(if v == "close" { "closed" } else { "opened" });
                    }
                    "labels" => {
                        let l: Vec<&str> = v.as_str().unwrap().split(',').collect();
                        i["labels"] = json!(l);
                    }
                    _ => i[k] = v.clone(),
                }
            }
            let mut c = self.clock.lock().unwrap();
            *c += 1;
            i["updated_at"] = json!(format!("2099-01-01T10:{:02}:{:02}.000Z", *c / 60, *c % 60));
        }
        (200, vec![], i.to_string())
    }

    /// Changes GitLab issue `iid` as a person on GitLab would.
    fn gitlab_edit(&self, iid: u64, change: Value) {
        let at = format!("{}.000Z", self.tick().trim_end_matches('Z'));
        let mut issues = self.issues.lock().unwrap();
        let i = issues.iter_mut().find(|i| i["iid"] == iid).unwrap();
        for (k, v) in change.as_object().unwrap() {
            i[k] = v.clone();
        }
        i["updated_at"] = json!(at);
    }
}

/// SPEC-0380 AK-10: a GitLab project with a nested path is imported over two pages with the
/// token as a Bearer header and the least scope named; remote changes come in, a local change goes
/// out as a `PUT` after a person's confirmation, and a cancelled item matches a closed issue.
#[tokio::test]
async fn gitlab_import_sync_and_push() {
    let fake = Fake::new(Vec::new());
    {
        let mut issues = fake.issues.lock().unwrap();
        issues.push(fake.gitlab_issue(1, "One", "opened", &["bug", "needs review"]));
        issues.push(fake.gitlab_issue(2, "Two", "opened", &[]));
        issues.push(fake.gitlab_issue(3, "Three", "opened", &[]));
        issues.push(fake.gitlab_issue(4, "Old", "closed", &[]));
    }
    let port = fake.serve();
    store_token(
        "demo-gitlab",
        "gitlab",
        &format!("http://127.0.0.1:{port}/api/v4"),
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
    let mut args = json!({"name": "gl", "kind": "gitlab", "repository": "group/sub/demo",
        "api": format!("http://127.0.0.1:{port}/api/v4"), "keychain_entry": "demo-gitlab"});
    let dry = json_text(&client.call("tracker_connect", args.clone()).await);
    assert!(
        dry["needs"]["token"]
            .as_str()
            .unwrap()
            .contains("scope read_api"),
        "{dry}"
    );
    args["dry_run"] = json!(false);
    args["write_back"] = json!(true);
    let on = json_text(&client.call("tracker_connect", args).await);
    assert!(
        on["needs"]["token"].as_str().unwrap().contains("scope api"),
        "{on}"
    );

    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(s["imported"].as_array().unwrap().len(), 3, "{s}");
    assert_eq!(s["imported"][0]["kind"], "bug");
    assert_eq!(
        s["imported"][0]["labels_left_out"],
        json!(["needs review"]),
        "{s}"
    );
    {
        let seen = fake.seen.lock().unwrap();
        assert!(
            seen[0]
                .target
                .starts_with(&format!("{PROJECT}?state=opened")),
            "{seen:?}"
        );
        assert!(seen.iter().any(|r| r.target.contains("page=2")));
        assert!(
            seen.iter()
                .all(|r| r.authorization == format!("Bearer {TOKEN}"))
        );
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

    // Remote: #1 renamed, #2 closed; a later sync asks with `updated_after`.
    fake.gitlab_edit(1, json!({"title": "One, renamed"}));
    fake.gitlab_edit(2, json!({"state": "closed"}));
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert!(
        fake.seen
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.target.contains("updated_after=2099"))
    );
    assert_eq!(s["updated"].as_array().unwrap().len(), 2, "{s}");
    let loaded = store.load();
    let t2 = loaded.tickets.iter().find(|t| t.key == two).unwrap();
    assert_eq!(t2.item.state.name(), "done");
    assert_eq!(key("One, renamed"), one);

    // Local: a new title of #1 and #3 cancelled go out as one PUT each.
    let upd = json!({"key": one, "title": "One, mine", "dry_run": false});
    json_text(&client.call("ticket_update", upd).await);
    let three = key("Three");
    let upd = json!({"key": three, "state": "cancelled", "dry_run": false});
    json_text(&client.call("ticket_update", upd).await);
    let dry = json_text(&client.call("tracker_push", json!({})).await);
    assert_eq!(dry["requests"][0]["method"], "PUT", "{dry}");
    let pushed = json_text(&client.call("tracker_push", json!({"dry_run": false})).await);
    assert_eq!(pushed["sent"].as_array().unwrap().len(), 2, "{pushed}");
    {
        let issues = fake.issues.lock().unwrap();
        assert_eq!(issues[0]["title"], "One, mine");
        assert_eq!(issues[2]["state"], "closed");
        let puts = fake.seen.lock().unwrap();
        assert_eq!(puts.iter().filter(|r| r.method == "PUT").count(), 2);
    }

    // A cancelled item and a closed issue agree: nothing goes out, no conflict.
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let status = json_text(&client.call("tracker_status", json!({})).await);
    let c = &status["connections"][0];
    assert_eq!(
        (c["outgoing"].clone(), c["conflicts"].clone()),
        (json!([]), json!([])),
        "{status}"
    );
    let loaded = store.load();
    let t3 = loaded.tickets.iter().find(|t| t.key == three).unwrap();
    assert_eq!(t3.item.state.name(), "cancelled");
}
