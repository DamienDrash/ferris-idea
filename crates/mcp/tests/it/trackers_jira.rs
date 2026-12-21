//! SPEC-0380 behaviour 30: Jira issues against the local fake server of [`super::trackers`], never
//! a real account; the token is a test value in the test secrets folder.

use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::workspace_store;
use ferris_idea_mcp::window::{PermissionAnswer, Window};
use serde_json::{Value, json};

use super::protocol::{connect_exact, json_text};
use super::trackers::{Answering, Fake, Mode, TOKEN, grant_file, store_secret};

/// The states of the fake workflow: transition id, name, category. The first way to `done` asks
/// for a field.
const TRANSITIONS: [(&str, &str, &str); 4] = [
    ("11", "Start", "indeterminate"),
    ("21", "Reopen", "new"),
    ("31", "Close with reason", "done"),
    ("41", "Done", "done"),
];

/// A plain Atlassian Document Format text.
fn doc(text: &str) -> Value {
    json!({"type": "doc", "version": 1, "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

/// Percent-decodes a query value.
fn decoded(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

impl Fake {
    /// The next change time in Jira's form.
    fn jira_tick(&self) -> String {
        format!("{}.000+0000", self.tick().trim_end_matches('Z'))
    }

    /// A Jira issue of the project ENG.
    fn jira_issue(&self, number: u64, title: &str, category: &str, description: Value) -> Value {
        json!({"key": format!("ENG-{number}"), "fields": {
            "summary": title, "description": description, "labels": ["bug"],
            "status": {"statusCategory": {"key": category}}, "updated": self.jira_tick()}})
    }

    /// Changes Jira issue `number` as a person in Jira would.
    fn jira_edit(&self, number: usize, change: Value) {
        let at = self.jira_tick();
        let mut issues = self.issues.lock().unwrap();
        for (k, v) in change.as_object().unwrap() {
            issues[number - 1]["fields"][k] = v.clone();
        }
        issues[number - 1]["fields"]["updated"] = json!(at);
    }

    /// Jira's REST API behind the gateway for the project ENG, two issues per page; its clock
    /// stands at noon.
    pub(super) fn jira_answer(
        &self,
        method: &str,
        rest: &str,
        body: &str,
    ) -> (u16, Vec<(String, String)>, String) {
        let ok = |v: Value| (200, vec![], v.to_string());
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let q = |k: &str| {
            query
                .split('&')
                .find_map(|p| p.strip_prefix(&format!("{k}=")))
                .map(decoded)
        };
        if path == "serverInfo" {
            return ok(json!({"baseUrl": "https://acme.atlassian.net",
                "serverTime": "2099-01-01T12:00:00.000+0000"}));
        }
        if path == "search/jql" {
            let jql = q("jql").unwrap();
            assert!(jql.starts_with("project = \"ENG\""), "{jql}");
            let open_only = jql.contains("statusCategory != Done");
            let since = jql.split_once("updated >= \"-").map(|(_, r)| {
                let m: u64 = r.split_once("m\"").unwrap().0.parse().unwrap();
                let at = (12 * 60u64).saturating_sub(m);
                format!("2099-01-01T{:02}:{:02}", at / 60, at % 60)
            });
            let at = |i: &Value| i["fields"]["updated"].as_str().unwrap().to_owned();
            let mut list = self.issues.lock().unwrap().clone();
            list.retain(|i| {
                let done = i["fields"]["status"]["statusCategory"]["key"] == "done";
                !(open_only && done) && since.as_ref().is_none_or(|s| &at(i) >= s)
            });
            list.sort_by_key(at);
            let from: usize = q("nextPageToken").map_or(0, |t| t.parse().unwrap());
            let mut answer = json!({"isLast": list.len() <= from + 2});
            if list.len() > from + 2 {
                answer["nextPageToken"] = json!((from + 2).to_string());
            }
            answer["issues"] = list.into_iter().skip(from).take(2).collect();
            return ok(answer);
        }
        let path = path.strip_prefix("issue/ENG-").unwrap();
        let (number, rest) = path.split_once('/').unwrap_or((path, ""));
        let number: usize = number.parse().unwrap();
        let sent: Value = serde_json::from_str(body).unwrap_or_default();
        match (method, rest) {
            ("GET", "") => ok(self.issues.lock().unwrap()[number - 1].clone()),
            ("PUT", "") => {
                self.jira_edit(number, sent["fields"].clone());
                (204, vec![], String::new())
            }
            ("GET", "transitions") => ok(json!({"transitions": TRANSITIONS
                .iter()
                .map(|(id, name, category)| json!({"id": id, "name": name,
                    "to": {"statusCategory": {"key": category}},
                    "fields": {"resolution": {"required": *id == "31"}}}))
                .collect::<Vec<_>>()})),
            ("POST", "transitions") => {
                let id = &sent["transition"]["id"];
                assert_ne!(id, "31", "asks for a field");
                let (_, _, to) = TRANSITIONS.iter().find(|(t, _, _)| id == t).unwrap();
                self.jira_edit(number, json!({"status": {"statusCategory": {"key": to}}}));
                (204, vec![], String::new())
            }
            _ => panic!("{method} {rest}"),
        }
    }
}

/// SPEC-0380 AK-12: the open Jira issues of one project are imported over two pages through the
/// gateway with Basic authentication; a remote close comes in; a local rename and close go out as
/// one edit and one transition after a person's confirmation; a search that lags behind brings
/// nothing back; a formatted description is not flattened; the token is in no error.
#[tokio::test]
async fn jira_import_sync_and_push() {
    let fake = Fake::new(Vec::new());
    {
        let formatted = json!({"type": "doc", "version": 1, "content": [
            {"type": "heading", "content": [{"type": "text", "text": "Steps"}]}]});
        let mut issues = fake.issues.lock().unwrap();
        issues.push(fake.jira_issue(1, "One", "new", doc("first")));
        issues.push(fake.jira_issue(2, "Two", "indeterminate", Value::Null));
        issues.push(fake.jira_issue(3, "Three", "new", formatted));
        issues.push(fake.jira_issue(4, "Old", "done", Value::Null));
    }
    let port = fake.serve();
    let api = format!("http://127.0.0.1:{port}/ex/jira/c1");
    store_secret(
        "demo-jira",
        "jira",
        &api,
        &format!("me@example.test:{TOKEN}"),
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
    let mut args = json!({"name": "jira", "kind": "jira", "repository": "ENG",
        "api": api, "keychain_entry": "demo-jira"});
    let dry = json_text(&client.call("tracker_connect", args.clone()).await);
    let needs = dry["needs"]["token"].as_str().unwrap();
    assert!(
        needs.contains("only the scope read:jira-work") && !needs.contains("write:jira-work"),
        "{dry}"
    );
    args["dry_run"] = json!(false);
    args["write_back"] = json!(true);
    let on = json_text(&client.call("tracker_connect", args).await);
    assert!(
        on["needs"]["token"]
            .as_str()
            .unwrap()
            .contains("write:jira-work"),
        "{on}"
    );

    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(s["imported"].as_array().unwrap().len(), 3, "{s}");
    {
        let seen = fake.seen.lock().unwrap();
        assert!(seen.iter().all(|r| r.method == "GET"
            && r.authorization.starts_with("Basic ")
            && !r.authorization.contains(TOKEN)));
        let pages = seen.iter().filter(|r| r.target.contains("search/jql"));
        assert_eq!(pages.count(), 2, "{seen:?}");
    }
    let (store, _) = workspace_store(&grant_file(&root), &root);
    let find = |title: &str| {
        let t = store.load().tickets;
        t.into_iter().find(|t| t.item.title == title).unwrap()
    };
    let one = find("One");
    assert_eq!(one.description, "first");
    assert!(
        one.item
            .links
            .iter()
            .any(|l| l.target == "https://acme.atlassian.net/browse/ENG-1")
    );

    // Remote: #2 done comes in, asked for with a span back from the server's time.
    fake.jira_edit(2, json!({"status": {"statusCategory": {"key": "done"}}}));
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(find("Two").item.state.name(), "done");
    {
        let seen = fake.seen.lock().unwrap();
        assert!(
            seen.iter()
                .any(|r| decoded(&r.target).contains("updated >= \"-")),
            "{seen:?}"
        );
    }

    // Local: #1 renamed, described and done goes out as one edit and the transition without fields.
    let before_push = fake.issues.lock().unwrap()[0].clone();
    for upd in [
        json!({"key": one.key, "title": "One more", "description": "a\n\nb", "dry_run": false}),
        json!({"key": one.key, "state": "ready", "dry_run": false}),
        json!({"key": one.key, "state": "in_progress", "dry_run": false}),
        json!({"key": one.key, "state": "in_review", "dry_run": false}),
        json!({"key": one.key, "state": "done", "dry_run": false}),
    ] {
        json_text(&client.call("ticket_update", upd).await);
    }
    let dry = json_text(&client.call("tracker_push", json!({})).await);
    assert_eq!(
        dry["requests"][0]["fields"]["transition_to"], "done",
        "{dry}"
    );
    let asked = allow.1.lock().unwrap().len();
    let pushed = json_text(&client.call("tracker_push", json!({"dry_run": false})).await);
    assert_eq!(
        pushed["sent"][0]["fields"],
        json!(["title", "description", "state"]),
        "{pushed}"
    );
    assert_eq!(allow.1.lock().unwrap().len(), asked + 1);
    let writes = |fake: &Fake| {
        let seen = fake.seen.lock().unwrap();
        let w = seen.iter().filter(|r| r.method != "GET");
        w.map(|r| r.method.clone()).collect::<Vec<_>>()
    };
    assert_eq!(writes(&fake), ["PUT", "POST"]);
    let after_push = fake.issues.lock().unwrap()[0].clone();
    assert_eq!(after_push["fields"]["summary"], "One more");
    assert_eq!(
        after_push["fields"]["status"]["statusCategory"]["key"],
        "done"
    );
    assert_eq!(
        after_push["fields"]["description"]["content"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    // The search still answers the issue as it was before the push: nothing is taken back.
    fake.issues.lock().unwrap()[0] = before_push;
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(s["updated"], json!([]), "{s}");
    assert_eq!(find("One more").item.state.name(), "done");
    fake.issues.lock().unwrap()[0] = after_push;
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let status = json_text(&client.call("tracker_status", json!({})).await);
    let c = &status["connections"][0];
    assert_eq!(
        (c["outgoing"].clone(), c["conflicts"].clone()),
        (json!([]), json!([])),
        "{status}"
    );

    // A formatted description is not replaced with plain text.
    let three = find("Three");
    assert_eq!(three.description, "Steps");
    let upd = json!({"key": three.key, "description": "Other", "dry_run": false});
    json_text(&client.call("ticket_update", upd).await);
    let pushed = json_text(&client.call("tracker_push", json!({"dry_run": false})).await);
    assert!(
        pushed["error"]
            .as_str()
            .unwrap()
            .contains("formatted in Jira"),
        "{pushed}"
    );
    assert_eq!(writes(&fake), ["PUT", "POST"], "nothing more was sent");

    // An error that repeats the token or the whole header shows neither.
    *fake.mode.lock().unwrap() = Mode::EchoToken;
    let r = client
        .call("tracker_sync", json!({"dry_run": false}))
        .await
        .to_string();
    let header = fake
        .seen
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .authorization
        .clone();
    assert!(r.contains("redacted"), "{r}");
    assert!(!r.contains(TOKEN) && !r.contains(header.trim_start_matches("Basic ")));
}
