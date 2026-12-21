//! SPEC-0380: tracker connections, import and the two-way comparison against a local fake GitHub
//! server on 127.0.0.1 (debug builds only accept its `http://` address), never a real account. The
//! token is a test value in the test secrets folder, never the keychain.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_core::tickets::workspace_store;
use ferris_idea_database::{Secret, SecretRef, SecretStore};
use ferris_idea_mcp::window::{PendingWork, PermissionAnswer, PermissionRequest, QuitMode, Window};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::protocol::{connect_exact, error_message, is_error, json_text};

/// The test token: a made-up value, never a real one.
pub(super) const TOKEN: &str = "test-token-not-real-5d1f0c";

/// One request the fake server saw.
#[derive(Debug, Clone)]
pub(super) struct Seen {
    pub(super) method: String,
    pub(super) target: String,
    pub(super) authorization: String,
}

/// How the fake server answers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Normal,
    RateLimited,
    Redirect,
    EchoToken,
}

/// A fake of GitHub's issue endpoints for `octo/demo`, two issues per page.
pub(super) struct Fake {
    pub(super) issues: Mutex<Vec<Value>>,
    pub(super) seen: Mutex<Vec<Seen>>,
    pub(super) mode: Mutex<Mode>,
    pub(super) clock: Mutex<u64>,
}

impl Fake {
    pub(super) fn new(issues: Vec<Value>) -> Arc<Self> {
        Arc::new(Fake {
            issues: Mutex::new(issues),
            seen: Mutex::new(Vec::new()),
            mode: Mutex::new(Mode::Normal),
            clock: Mutex::new(0),
        })
    }

    /// The next `updated_at`, later than every one before.
    pub(super) fn tick(&self) -> String {
        let mut c = self.clock.lock().unwrap();
        *c += 1;
        format!("2099-01-01T10:{:02}:{:02}Z", *c / 60, *c % 60)
    }

    fn issue(&self, number: u64, title: &str, body: &str, labels: &[&str]) -> Value {
        json!({
            "number": number, "title": title, "body": body, "state": "open", "state_reason": null,
            "labels": labels.iter().map(|l| json!({"name": l})).collect::<Vec<_>>(),
            "updated_at": self.tick(),
            "html_url": format!("https://github.com/octo/demo/issues/{number}"),
        })
    }

    /// Changes issue `number` as a person on GitHub would.
    fn edit(&self, number: u64, change: Value) {
        let at = self.tick();
        let mut issues = self.issues.lock().unwrap();
        let i = issues.iter_mut().find(|i| i["number"] == number).unwrap();
        for (k, v) in change.as_object().unwrap() {
            i[k] = v.clone();
        }
        i["updated_at"] = json!(at);
    }

    fn answer(
        &self,
        method: &str,
        target: &str,
        body: &str,
    ) -> (u16, Vec<(String, String)>, String) {
        match *self.mode.lock().unwrap() {
            Mode::RateLimited => {
                return (
                    403,
                    vec![
                        ("x-ratelimit-remaining".into(), "0".into()),
                        ("x-ratelimit-reset".into(), "1796119200".into()),
                    ],
                    json!({"message": "API rate limit exceeded"}).to_string(),
                );
            }
            Mode::Redirect => {
                return (
                    301,
                    vec![("location".into(), "https://elsewhere.example/".into())],
                    String::new(),
                );
            }
            Mode::EchoToken => {
                return (
                    401,
                    vec![],
                    json!({"message": format!(
                        "Bad credentials: Bearer {TOKEN}, sent {}",
                        self.seen.lock().unwrap().last().unwrap().authorization
                    )})
                    .to_string(),
                );
            }
            Mode::Normal => {}
        }
        if target.starts_with("/api/v4/") {
            return self.gitlab_answer(method, target, body);
        }
        if let Some(rest) = target.strip_prefix("/ex/jira/c1/rest/api/3/") {
            return self.jira_answer(method, rest, body);
        }
        if target == "/graphql" {
            return self.linear_answer(body);
        }
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let q = |k: &str| {
            query
                .split('&')
                .find_map(|p| p.strip_prefix(&format!("{k}=")))
                .map(|v| v.replace("%3A", ":"))
        };
        let Some(rest) = path.strip_prefix("/repos/octo/demo/issues") else {
            return (404, vec![], json!({"message": "Not Found"}).to_string());
        };
        let mut issues = self.issues.lock().unwrap();
        if rest.is_empty() && method == "GET" {
            let state = q("state").unwrap_or_default();
            let since = q("since");
            let mut list: Vec<Value> = issues
                .iter()
                .filter(|i| state == "all" || i["state"] == state.as_str())
                .filter(|i| {
                    since
                        .as_deref()
                        .is_none_or(|s| i["updated_at"].as_str().unwrap() >= s)
                })
                .cloned()
                .collect();
            list.sort_by(|a, b| a["updated_at"].as_str().cmp(&b["updated_at"].as_str()));
            let page: usize = q("page").and_then(|p| p.parse().ok()).unwrap_or(1);
            let from = (page - 1) * 2;
            let more = list.len() > from + 2;
            let part: Vec<Value> = list.into_iter().skip(from).take(2).collect();
            let mut headers = vec![("x-oauth-scopes".into(), "repo".into())];
            if more {
                headers.push((
                    "link".into(),
                    format!("<http://fake/issues?page={}>; rel=\"next\"", page + 1),
                ));
            }
            return (200, headers, Value::Array(part).to_string());
        }
        let number: u64 = rest.trim_start_matches('/').parse().unwrap_or(0);
        let Some(i) = issues.iter_mut().find(|i| i["number"] == number) else {
            return (404, vec![], json!({"message": "Not Found"}).to_string());
        };
        if method == "PATCH" {
            let change: Value = serde_json::from_str(body).unwrap();
            for (k, v) in change.as_object().unwrap() {
                i[k] = if k == "labels" {
                    json!(
                        v.as_array()
                            .unwrap()
                            .iter()
                            .map(|l| json!({"name": l}))
                            .collect::<Vec<_>>()
                    )
                } else {
                    v.clone()
                };
            }
            let mut c = self.clock.lock().unwrap();
            *c += 1;
            i["updated_at"] = json!(format!("2099-01-01T10:{:02}:{:02}Z", *c / 60, *c % 60));
        }
        (200, vec![], i.to_string())
    }

    /// Serves on a free port of 127.0.0.1 until the test program ends.
    pub(super) fn serve(self: &Arc<Self>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let fake = self.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or_default().to_owned();
                let target = parts.next().unwrap_or_default().to_owned();
                let (mut length, mut authorization) = (0usize, String::new());
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    let (k, v) = h.split_once(':').unwrap_or((&h, ""));
                    match k.to_ascii_lowercase().as_str() {
                        "content-length" => length = v.trim().parse().unwrap_or(0),
                        "authorization" => authorization = v.trim().to_owned(),
                        _ => {}
                    }
                }
                let mut body = vec![0; length];
                let _ = reader.read_exact(&mut body);
                let body = String::from_utf8_lossy(&body).into_owned();
                fake.seen.lock().unwrap().push(Seen {
                    method: method.clone(),
                    target: target.clone(),
                    authorization,
                });
                let (status, headers, text) = fake.answer(&method, &target, &body);
                let mut out = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                    text.len()
                );
                for (k, v) in headers {
                    out.push_str(&format!("{k}: {v}\r\n"));
                }
                out.push_str("\r\n");
                out.push_str(&text);
                let mut stream = stream;
                let _ = stream.write_all(out.as_bytes());
            }
        });
        port
    }
}

/// A window that gives one answer to every question and keeps the questions.
pub(super) struct Answering(
    pub(super) PermissionAnswer,
    pub(super) Mutex<Vec<PermissionRequest>>,
);

impl Window for Answering {
    fn ask(&self, request: PermissionRequest, reply: oneshot::Sender<PermissionAnswer>) {
        self.1.lock().unwrap().push(request);
        let _ = reply.send(self.0);
    }
    fn pending_work(&self, reply: oneshot::Sender<PendingWork>) {
        let _ = reply.send(PendingWork::default());
    }
    fn quit(&self, _: QuitMode, reply: oneshot::Sender<Result<(), String>>) {
        let _ = reply.send(Ok(()));
    }
}

/// Stores the test token as a person would for the connection `entry` of `kind` at `api`: under
/// the account `<entry> (<kind> <host>)` in the test secrets folder of this test program.
pub(super) fn store_token(entry: &str, kind: &str, api: &str) {
    store_secret(entry, kind, api, TOKEN);
}

/// Stores `value`, made up for the test, as [`store_token`] does.
pub(super) fn store_secret(entry: &str, kind: &str, api: &str, value: &str) {
    let host = api.split_once("://").unwrap().1.split('/').next().unwrap();
    let account = format!("{entry} ({kind} {host})");
    // The tests run side by side; the store's folders are made by one at a time.
    static STORING: Mutex<()> = Mutex::new(());
    let _one = STORING.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("ferris-trackers-secrets-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    ferris_idea_database::test_store::use_dir(dir);
    let r = SecretRef {
        service: "ferris-idea-trackers".into(),
        account,
    };
    ferris_idea_database::SystemStore
        .set(&r, &Secret::new(value))
        .unwrap();
}

pub(super) fn grant_file(root: &std::path::Path) -> std::path::PathBuf {
    root.with_extension("agent-permissions.toml")
}

fn connect_args(port: u16, entry: &str) -> Value {
    json!({"name": "gh", "repository": "octo/demo", "api": format!("http://127.0.0.1:{port}"),
           "keychain_entry": entry, "dry_run": false})
}

/// Every file below `dir` that holds `needle`.
fn files_holding(dir: &std::path::Path, needle: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files_holding(&p, needle));
            } else if std::fs::read_to_string(&p).is_ok_and(|t| t.contains(needle)) {
                out.push(p.display().to_string());
            }
        }
    }
    out
}

/// SPEC-0380 AK-1, AK-2, AK-3, AK-7: no connection reaches nothing; a connection is checked and
/// saved beside the grant file; open issues are imported once over two pages with the token only
/// in the request; pull requests and secret-looking issues are skipped.
#[tokio::test]
async fn connecting_and_importing() {
    let fake = Fake::new(Vec::new());
    {
        let mut issues = fake.issues.lock().unwrap();
        issues.push(fake.issue(
            1,
            "Crash on save",
            "Steps: save.",
            &["bug", "good first issue"],
        ));
        issues.push(fake.issue(2, "Docs", "Write them.", &["docs"]));
        let mut pr = fake.issue(3, "A pull request", "", &[]);
        pr["pull_request"] = json!({"url": "x"});
        issues.push(pr);
        issues.push(fake.issue(4, "Leak", "the server password=hunter2-very-secret", &[]));
        let mut closed = fake.issue(5, "Old", "", &[]);
        closed["state"] = json!("closed");
        issues.push(closed);
    }
    let port = fake.serve();
    store_token("demo-import", "github", &format!("http://127.0.0.1:{port}"));
    let (mut client, root) = connect_exact(
        &[Grant::Settings, Grant::Http, Grant::TicketWrite],
        |s, _| s,
    )
    .await;

    // AK-2: without a connection nothing is sent.
    let status = json_text(&client.call("tracker_status", json!({})).await);
    assert_eq!(status["connections"], json!([]), "{status}");
    let r = client.call("tracker_sync", json!({})).await;
    assert!(error_message(&r).contains("no tracker connection"), "{r}");
    assert!(fake.seen.lock().unwrap().is_empty());

    json_text(
        &client
            .call("tracker_connect", connect_args(port, "demo-import"))
            .await,
    );
    let saved = std::fs::read_to_string(grant_file(&root).with_file_name("trackers.toml")).unwrap();
    assert!(
        saved.contains("keychain_entry = \"demo-import\""),
        "{saved}"
    );

    // AK-3: a dry run reads but writes nothing.
    let dry = json_text(&client.call("tracker_sync", json!({})).await);
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["imported"].as_array().unwrap().len(), 2, "{dry}");
    let (store, _) = workspace_store(&grant_file(&root), &root);
    assert!(store.load().tickets.is_empty());

    let done = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(done["written"], true, "{done}");
    let imported = done["imported"].as_array().unwrap();
    assert_eq!(imported[0]["number"], 1, "{done}");
    assert_eq!(imported[0]["kind"], "bug");
    assert_eq!(imported[0]["labels_left_out"], json!(["good first issue"]));
    assert_eq!(imported[1]["kind"], "task");
    assert_eq!(done["skipped"][0]["number"], 4, "{done}");
    assert!(
        done["token_warning"]
            .as_str()
            .unwrap()
            .contains("classic token")
    );
    let loaded = store.load();
    assert_eq!(loaded.tickets.len(), 2);
    let crash = loaded
        .tickets
        .iter()
        .find(|t| t.item.title == "Crash on save")
        .unwrap();
    assert_eq!(crash.item.state.name(), "proposed");
    assert!(crash.item.labels.contains("bug"));
    assert!(
        crash
            .item
            .links
            .iter()
            .any(|l| l.target == "https://github.com/octo/demo/issues/1")
    );
    {
        let seen = fake.seen.lock().unwrap();
        let lists: Vec<&Seen> = seen.iter().filter(|s| s.method == "GET").collect();
        assert!(
            lists
                .iter()
                .any(|s| s.target.contains("state=open") && s.target.contains("page=2"))
        );
        assert!(
            seen.iter()
                .all(|s| s.authorization == format!("Bearer {TOKEN}"))
        );
    }

    // A second sync asks with `since` and imports nothing twice.
    let again = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(again["imported"], json!([]), "{again}");
    let last = fake.seen.lock().unwrap().last().cloned().unwrap();
    assert!(
        last.target.contains("since=") && last.target.contains("state=all"),
        "{last:?}"
    );
    assert_eq!(store.load().tickets.len(), 2);

    // AK-7: the token is in no answer and no file of the workspace or beside it.
    for answer in [&status, &dry, &done, &again] {
        assert!(!answer.to_string().contains(TOKEN));
    }
    let state_dir = grant_file(&root).with_file_name("trackers");
    assert!(files_holding(&root, TOKEN).is_empty());
    assert!(files_holding(&state_dir, TOKEN).is_empty());
    assert!(!saved.contains(TOKEN));
    let status = json_text(&client.call("tracker_status", json!({})).await);
    assert_eq!(status["connections"][0]["linked"], 2, "{status}");
}

/// SPEC-0380 AK-7, AK-8: offline, rate limits, redirects and a missing token write nothing and
/// leave the sync state; the token never shows, even when the server echoes it.
#[tokio::test]
async fn failures_write_nothing() {
    let fake = Fake::new(Vec::new());
    fake.issues
        .lock()
        .unwrap()
        .push(fake.issue(1, "One", "", &[]));
    let port = fake.serve();
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    for p in [port, closed] {
        store_token("demo-fail", "github", &format!("http://127.0.0.1:{p}"));
    }
    let (mut client, root) = connect_exact(
        &[Grant::Settings, Grant::Http, Grant::TicketWrite],
        |s, _| s,
    )
    .await;
    json_text(
        &client
            .call("tracker_connect", connect_args(closed, "demo-fail"))
            .await,
    );
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(s["offline"], true, "{s}");
    assert_eq!(s["written"], false);
    let status = json_text(&client.call("tracker_status", json!({})).await);
    assert_eq!(status["connections"][0]["linked"], 0, "{status}");

    json_text(
        &client
            .call("tracker_connect", connect_args(port, "demo-fail"))
            .await,
    );
    *fake.mode.lock().unwrap() = Mode::RateLimited;
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert!(
        s["error"]
            .as_str()
            .unwrap()
            .contains("rate limit is used up until 20"),
        "{s}"
    );
    *fake.mode.lock().unwrap() = Mode::Redirect;
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert!(s["error"].as_str().unwrap().contains("301"), "{s}");
    *fake.mode.lock().unwrap() = Mode::EchoToken;
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let text = s.to_string();
    assert!(text.contains("‹redacted›") && !text.contains(TOKEN), "{s}");
    let mut missing = connect_args(port, "no-such-entry");
    missing["name"] = json!("other");
    json_text(&client.call("tracker_connect", missing).await);
    *fake.mode.lock().unwrap() = Mode::Normal;
    let s = json_text(
        &client
            .call("tracker_sync", json!({"connection": "other"}))
            .await,
    );
    assert!(
        s["error"].as_str().unwrap().contains("no keychain entry"),
        "{s}"
    );
    let (store, _) = workspace_store(&grant_file(&root), &root);
    assert!(store.load().tickets.is_empty());
    let log =
        std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap_or_default();
    assert!(!log.contains(TOKEN));
}

/// The connections file beside the grant file (shared by the test workspaces in one folder) and
/// whether it holds a connection of `root`.
fn saved_for(root: &std::path::Path) -> (String, bool) {
    let file = root
        .with_extension("agent-permissions.toml")
        .with_file_name("trackers.toml");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let canonical = std::fs::canonicalize(root).unwrap();
    let ours = text.contains(&*canonical.to_string_lossy());
    (text, ours)
}

fn connect_to(api: &str) -> Value {
    json!({"name": "gh", "repository": "octo/demo", "api": api,
           "keychain_entry": "demo token", "dry_run": false})
}

/// SPEC-0380 AK-1, AK-2: no connection by default; a connection is checked, shown as a dry run,
/// saved beside the grant file with the keychain entry's name only, needs `settings`, and turning
/// write-back on needs a person; removing it keeps nothing.
#[tokio::test]
async fn connections_are_optional_checked_and_kept_beside_the_grant_file() {
    let (mut client, root) = connect_exact(&[Grant::Settings], |s, _| s).await;
    let status = json_text(&client.call("tracker_status", json!({})).await);
    assert_eq!(status["connections"], json!([]), "{status}");
    assert!(status["note"].as_str().unwrap().contains("nothing is sent"));

    for api in [
        "http://api.github.com",
        // Joined at compile time so the literal is no credential-shaped URL in the source.
        concat!("https://user:pw", "@", "api.github.com"),
        "ftp://x",
    ] {
        let r = client.call("tracker_connect", connect_to(api)).await;
        assert!(error_message(&r).contains("https://"), "{api}: {r}");
        assert!(
            !error_message(&r).contains("pw@"),
            "the address is not repeated: {r}"
        );
    }
    let mut dry = connect_to("https://api.github.com");
    dry["dry_run"] = json!(true);
    let dry = json_text(&client.call("tracker_connect", dry).await);
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["needs"]["keychain_service"], "ferris-idea-trackers");
    assert_eq!(
        dry["needs"]["keychain_account"], "demo token (github api.github.com)",
        "the default address keeps its own account"
    );
    assert!(
        dry["needs"]["token"]
            .as_str()
            .unwrap()
            .contains("Issues: Read-only")
    );
    assert!(!saved_for(&root).1, "a dry run saves nothing");

    let mut on = connect_to("https://api.github.com");
    on["write_back"] = json!(true);
    let r = client.call("tracker_connect", on).await;
    assert!(error_message(&r).contains("confirmation"), "{r}");

    let made = json_text(
        &client
            .call("tracker_connect", connect_to("https://api.github.com"))
            .await,
    );
    assert_eq!(made["connection"]["write_back"], false, "{made}");
    let (saved, ours) = saved_for(&root);
    assert!(
        ours && saved.contains("keychain_entry = \"demo token\""),
        "{saved}"
    );
    assert!(
        !root.join("trackers.toml").exists(),
        "never in the workspace"
    );
    let status = json_text(&client.call("tracker_status", json!({})).await);
    assert_eq!(
        status["connections"][0]["connection"]["repository"], "octo/demo",
        "{status}"
    );

    let removed = json!({"name": "gh", "remove": true, "dry_run": false});
    json_text(&client.call("tracker_connect", removed).await);
    let status = json_text(&client.call("tracker_status", json!({})).await);
    assert_eq!(status["connections"], json!([]), "{status}");
    assert!(!saved_for(&root).1, "removed from the file");

    // Without `settings` nothing is saved.
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let r = client
        .call("tracker_connect", connect_to("https://api.github.com"))
        .await;
    assert!(is_error(&r), "{r}");
    assert!(!saved_for(&root).1, "without `settings` nothing is saved");
}

/// SPEC-0380 AK-4, AK-5: remote-only changes come in, local-only ones go out (kept local without
/// write-back), conflicts write nothing and stay, labels merge; a remote close needs a person and
/// then reaches `done` along legal steps.
#[tokio::test]
async fn two_way_comparison_and_conflicts() {
    let fake = Fake::new(Vec::new());
    {
        let mut issues = fake.issues.lock().unwrap();
        issues.push(fake.issue(1, "One", "first", &["ui"]));
        issues.push(fake.issue(2, "Two", "second", &[]));
    }
    let port = fake.serve();
    store_token("demo-sync", "github", &format!("http://127.0.0.1:{port}"));
    let allow = Arc::new(Answering(
        PermissionAnswer::AllowOnce,
        Mutex::new(Vec::new()),
    ));
    let w: Arc<dyn Window> = allow.clone();
    let (mut client, root) = connect_exact(
        &[Grant::Settings, Grant::Http, Grant::TicketWrite],
        move |s, _| s.with_window(w),
    )
    .await;
    json_text(
        &client
            .call("tracker_connect", connect_args(port, "demo-sync"))
            .await,
    );
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let (store, _) = workspace_store(&grant_file(&root), &root);
    let key = |title: &str| {
        store
            .load()
            .tickets
            .iter()
            .find(|t| t.item.title == title)
            .unwrap()
            .key
            .clone()
    };
    let (one, two) = (key("One"), key("Two"));

    // Remote: a new title of #1 and a label; local: a new title of #2.
    fake.edit(
        1,
        json!({"title": "One, renamed", "labels": [{"name": "ui"}, {"name": "api"}]}),
    );
    let upd = json!({"key": two, "title": "Two, mine", "dry_run": false});
    json_text(&client.call("ticket_update", upd).await);
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(s["updated"][0]["fields"], json!(["title", "labels"]), "{s}");
    assert_eq!(s["outgoing"][0]["key"], json!(two), "{s}");
    assert_eq!(s["outgoing"][0]["local_only"], true);
    let t1 = store
        .load()
        .tickets
        .into_iter()
        .find(|t| t.key == one)
        .unwrap();
    assert_eq!(t1.item.title, "One, renamed");
    assert!(t1.item.labels.contains("api"));
    assert_eq!(
        fake.issues.lock().unwrap()[1]["title"],
        "Two",
        "nothing was sent"
    );

    // Both sides change #1's description: a conflict, nothing written on either side.
    let upd = json!({"key": one, "description": "local text", "dry_run": false});
    json_text(&client.call("ticket_update", upd).await);
    fake.edit(1, json!({"body": "remote text"}));
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let c = &s["conflicts"][0];
    assert_eq!(
        (c["field"].clone(), c["local"].clone(), c["remote"].clone()),
        (
            json!("description"),
            json!("local text"),
            json!("remote text")
        ),
        "{s}"
    );
    assert_eq!(c["newer"], "remote");
    let t1 = store
        .load()
        .tickets
        .into_iter()
        .find(|t| t.key == one)
        .unwrap();
    assert_eq!(t1.description, "local text");
    let again = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert_eq!(again["conflicts"][0]["field"], "description", "{again}");
    let status = json_text(&client.call("tracker_status", json!({})).await);
    assert_eq!(
        status["connections"][0]["conflicts"][0]["field"], "description",
        "{status}"
    );

    // A remote close: the store asks a person, then the item is done with a verified history.
    fake.edit(2, json!({"state": "closed", "state_reason": "completed"}));
    let s = json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    assert!(!s["approval_needed"].as_array().unwrap().is_empty(), "{s}");
    assert!(!allow.1.lock().unwrap().is_empty());
    let t2 = store
        .load()
        .tickets
        .into_iter()
        .find(|t| t.key == two)
        .unwrap();
    assert_eq!(t2.item.state.name(), "done");
    assert!(t2.state_verified);
}

/// SPEC-0380 AK-5, AK-6: a push sends only changed fields after reading the issue again, keeps
/// labels the store cannot hold, turns a remote change made meanwhile into a conflict, and
/// `tracker_resolve` ends conflicts both ways; Deny sends nothing.
#[tokio::test]
async fn pushing_back_and_resolving() {
    let fake = Fake::new(Vec::new());
    {
        let mut issues = fake.issues.lock().unwrap();
        issues.push(fake.issue(1, "One", "first", &["ui", "good first issue"]));
        issues.push(fake.issue(2, "Two", "second", &[]));
    }
    let port = fake.serve();
    store_token("demo-push", "github", &format!("http://127.0.0.1:{port}"));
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
    let mut on = connect_args(port, "demo-push");
    on["write_back"] = json!(true);
    let on = json_text(&client.call("tracker_connect", on).await);
    assert!(
        on["needs"]["token"]
            .as_str()
            .unwrap()
            .contains("Read and write"),
        "{on}"
    );
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let (store, _) = workspace_store(&grant_file(&root), &root);
    let key = |title: &str| {
        store
            .load()
            .tickets
            .iter()
            .find(|t| t.item.title == title)
            .unwrap()
            .key
            .clone()
    };
    let (one, two) = (key("One"), key("Two"));
    let patches = || {
        fake.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.method == "PATCH")
            .count()
    };

    // A dry run answers the request and sends nothing.
    json_text(
        &client
            .call(
                "ticket_update",
                json!({"key": one, "title": "One, mine", "dry_run": false}),
            )
            .await,
    );
    let dry = json_text(&client.call("tracker_push", json!({})).await);
    assert_eq!(
        dry["requests"][0]["fields"],
        json!({"title": "One, mine"}),
        "{dry}"
    );
    assert_eq!(patches(), 0);

    // #2 changes on both sides before the push: read again, it becomes a conflict.
    json_text(
        &client
            .call(
                "ticket_update",
                json!({"key": two, "title": "Two, mine", "dry_run": false}),
            )
            .await,
    );
    fake.edit(2, json!({"title": "Two, theirs"}));
    let asked = allow.1.lock().unwrap().len();
    let pushed = json_text(&client.call("tracker_push", json!({"dry_run": false})).await);
    assert_eq!(
        allow.1.lock().unwrap().len(),
        asked + 1,
        "a person confirmed the push"
    );
    assert_eq!(
        pushed["sent"],
        json!([{"number": 1, "key": one, "fields": ["title"]}]),
        "{pushed}"
    );
    assert_eq!(pushed["conflicts"][0]["field"], "title", "{pushed}");
    {
        let issues = fake.issues.lock().unwrap();
        assert_eq!(issues[0]["title"], "One, mine");
        assert_eq!(
            issues[0]["labels"].as_array().unwrap().len(),
            2,
            "labels kept"
        );
        assert_eq!(issues[1]["title"], "Two, theirs");
    }
    assert_eq!(patches(), 1);
    let again = json_text(&client.call("tracker_push", json!({})).await);
    assert_eq!(again["requests"], json!([]), "{again}");

    // Resolve #2's title with the remote value.
    let dry = json!({"key": two, "field": "title", "keep": "remote"});
    let dry = json_text(&client.call("tracker_resolve", dry).await);
    assert_eq!(dry["remote"], "Two, theirs", "{dry}");
    let real = json!({"key": two, "field": "title", "keep": "remote", "dry_run": false});
    json_text(&client.call("tracker_resolve", real).await);
    let t2 = store
        .load()
        .tickets
        .into_iter()
        .find(|t| t.key == two)
        .unwrap();
    assert_eq!(t2.item.title, "Two, theirs");

    // A description conflict resolved with the local value goes out with the next push.
    json_text(
        &client
            .call(
                "ticket_update",
                json!({"key": one, "description": "local text", "dry_run": false}),
            )
            .await,
    );
    fake.edit(1, json!({"body": "remote text"}));
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let real = json!({"key": one, "field": "description", "keep": "local", "dry_run": false});
    let r = json_text(&client.call("tracker_resolve", real).await);
    assert_eq!(r["outgoing_after"], true, "{r}");
    let status = json_text(&client.call("tracker_status", json!({})).await);
    assert_eq!(status["connections"][0]["conflicts"], json!([]), "{status}");
    json_text(&client.call("tracker_push", json!({"dry_run": false})).await);
    assert_eq!(fake.issues.lock().unwrap()[0]["body"], "local text");
    let r = client
        .call(
            "tracker_resolve",
            json!({"key": one, "field": "title", "keep": "local"}),
        )
        .await;
    assert!(error_message(&r).contains("no conflict"), "{r}");

    // Deny: nothing is sent.
    let deny = Arc::new(Answering(PermissionAnswer::Deny, Mutex::new(Vec::new())));
    let w: Arc<dyn Window> = deny.clone();
    let (mut client, root) = connect_exact(&grants, move |s, _| s.with_window(w)).await;
    json_text(
        &client
            .call("tracker_connect", connect_args(port, "demo-push"))
            .await,
    );
    // A person turns write-back on in the file. The tests beside this one save their
    // connections to the same file, so the edit holds its lock and replaces the file in one step,
    // as Ferris IDEA's own saves do; an edit without them was overwritten now and then.
    let file = grant_file(&root).with_file_name("trackers.toml");
    {
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(file.with_file_name("trackers.toml.lock"))
            .unwrap();
        lock.lock().unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let canonical = std::fs::canonicalize(&root).unwrap();
        let ours = text.find(&*canonical.to_string_lossy()).unwrap();
        let at = ours + text[ours..].find("write_back = false").unwrap();
        let text = format!(
            "{}write_back = true{}",
            &text[..at],
            &text[at + "write_back = false".len()..]
        );
        let tmp = file.with_extension(format!("toml.edit-{}", std::process::id()));
        std::fs::write(&tmp, text).unwrap();
        std::fs::rename(&tmp, &file).unwrap();
    }
    json_text(&client.call("tracker_sync", json!({"dry_run": false})).await);
    let (store, _) = workspace_store(&grant_file(&root), &root);
    let k = store
        .load()
        .tickets
        .iter()
        .find(|t| t.item.title == "One, mine")
        .unwrap()
        .key
        .clone();
    json_text(
        &client
            .call(
                "ticket_update",
                json!({"key": k, "title": "Denied", "dry_run": false}),
            )
            .await,
    );
    let r = client.call("tracker_push", json!({"dry_run": false})).await;
    assert!(error_message(&r).contains("denied"), "{r}");
    assert_eq!(patches(), 2);
}

/// SPEC-0380 AK-7 (v5): an agent with `settings` and `http` that points a connection at another
/// address gets no token sent there, also with the same keychain entry name or another kind; the
/// unchanged connection keeps working, and returning to the stored address works again.
#[tokio::test]
async fn a_moved_connection_never_takes_the_token_along() {
    let fake = Fake::new(Vec::new());
    fake.issues
        .lock()
        .unwrap()
        .push(fake.issue(1, "One", "", &[]));
    let port = fake.serve();
    let elsewhere = Fake::new(Vec::new());
    let other = elsewhere.serve();
    store_token("demo-move", "github", &format!("http://127.0.0.1:{port}"));
    let (mut client, _root) = connect_exact(&[Grant::Settings, Grant::Http], |s, _| s).await;
    json_text(
        &client
            .call("tracker_connect", connect_args(port, "demo-move"))
            .await,
    );
    let s = json_text(&client.call("tracker_sync", json!({})).await);
    assert_eq!(s["read"], 1, "the stored address works: {s}");

    let moved = json!({"name": "gh", "api": format!("http://127.0.0.1:{other}"), "dry_run": false});
    let answer = json_text(&client.call("tracker_connect", moved).await);
    assert!(
        answer["token_needed"]
            .as_str()
            .unwrap()
            .contains(&format!("demo-move (github 127.0.0.1:{other})")),
        "{answer}"
    );
    let s = json_text(&client.call("tracker_sync", json!({})).await);
    assert!(s["error"].as_str().unwrap().contains("token needed"), "{s}");
    let gitlab = json!({"name": "gh", "kind": "gitlab", "repository": "octo/demo",
        "api": format!("http://127.0.0.1:{other}/api/v4"), "dry_run": false});
    json_text(&client.call("tracker_connect", gitlab).await);
    json_text(&client.call("tracker_sync", json!({})).await);
    assert!(
        elsewhere.seen.lock().unwrap().is_empty(),
        "no request reached the new address"
    );

    let back = json!({"name": "gh", "kind": "github", "api": format!("http://127.0.0.1:{port}"),
        "dry_run": false});
    json_text(&client.call("tracker_connect", back).await);
    let s = json_text(&client.call("tracker_sync", json!({})).await);
    assert_eq!(s["read"], 1, "{s}");
    assert!(
        fake.seen
            .lock()
            .unwrap()
            .iter()
            .all(|r| r.authorization == format!("Bearer {TOKEN}"))
    );
}
