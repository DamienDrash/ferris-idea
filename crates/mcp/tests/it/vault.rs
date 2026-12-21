//! SPEC-0353 AK-5 to AK-8: the internal vault over MCP — handles and never values, the `vault`
//! right, the question in the window before a use, redaction of the program's output, the
//! binding of a database connection, and removal. Every vault here lies in a temporary folder
//! with an in-memory key store; no test touches the system's key store. Values are generated
//! dummies, never real credentials.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_mcp::window::{PermissionAnswer, PermissionRequest, Scope, Window};
use ferris_idea_vault::{KeyStore, MemoryKeyStore};
use serde_json::{Value, json};

use super::protocol::{connect_exact, error_message, is_error, json_text, text};

/// A local server for `send_http_request`: `/go` redirects to `/landed`, anything else answers
/// with the `X-Api-Key` header it got. Each request's first line and that header go to the
/// receiver.
fn echo_server() -> (u16, std::sync::mpsc::Receiver<(String, String)>) {
    use std::io::{BufRead, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
            let (mut first, mut key, mut line) = (String::new(), String::new(), String::new());
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                if first.is_empty() {
                    first = line.trim_end().to_owned();
                } else if let Some((name, v)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("x-api-key")
                {
                    key = v.trim().to_owned();
                }
                line.clear();
            }
            let reply = if first.starts_with("GET /go ") {
                format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{port}/landed\r\nContent-Length: 0\r\n\r\n"
                )
            } else {
                let body = format!("got {key}");
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
            };
            let _ = stream.write_all(reply.as_bytes());
            if tx.send((first, key)).is_err() {
                break;
            }
        }
    });
    (port, rx)
}

/// A window that answers from a script; without a scripted answer the question goes unanswered.
#[derive(Default)]
struct ScriptedWindow {
    answers: Mutex<VecDeque<PermissionAnswer>>,
    asked: Mutex<Vec<PermissionRequest>>,
}

impl ScriptedWindow {
    fn answer(&self, a: PermissionAnswer) {
        self.answers.lock().unwrap().push_back(a);
    }
    fn asked(&self) -> Vec<PermissionRequest> {
        self.asked.lock().unwrap().clone()
    }
}

impl Window for ScriptedWindow {
    fn ask(
        &self,
        request: PermissionRequest,
        reply: tokio::sync::oneshot::Sender<PermissionAnswer>,
    ) {
        self.asked.lock().unwrap().push(request);
        if let Some(a) = self.answers.lock().unwrap().pop_front() {
            let _ = reply.send(a);
        }
    }
    fn pending_work(&self, _: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PendingWork>) {}
    fn quit(
        &self,
        _: ferris_idea_mcp::window::QuitMode,
        _: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
    }
}

/// The vault folder of a test workspace: beside it, never inside.
fn vault_dir(root: &Path) -> PathBuf {
    root.with_extension("vault")
}

/// A value made up for the test (not a credential of anything).
fn dummy(tag: &str) -> String {
    format!("dummy-{tag}-value-0123456789")
}

async fn connect_vault(
    grants: &[Grant],
    window: Option<Arc<ScriptedWindow>>,
    keys: Arc<MemoryKeyStore>,
) -> (super::protocol::Client, PathBuf) {
    connect_exact(grants, move |server, root| {
        let server = server.with_vault(vault_dir(root), keys as Arc<dyn KeyStore>);
        match window {
            Some(w) => server.with_window(w as Arc<dyn Window>),
            None => server,
        }
    })
    .await
}

fn audit_results(audit: &Value) -> Vec<String> {
    audit["records"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|r| r["result"].as_str().unwrap().to_owned())
        .collect()
}

/// SPEC-0353 AK-5: handles and metadata, never a value; bounds; the `vault` right.
#[tokio::test]
async fn agents_store_and_generate_but_never_read_back() {
    let keys = Arc::new(MemoryKeyStore::default());
    let (mut client, _) = connect_vault(&[], None, keys.clone()).await;
    for (tool, args) in [
        ("vault_list", json!({})),
        ("vault_audit", json!({})),
        (
            "vault_store",
            json!({"name": "a", "value": dummy("a"), "uses": ["process-env"]}),
        ),
        (
            "vault_generate",
            json!({"name": "b", "uses": ["process-env"]}),
        ),
        (
            "vault_remove",
            json!({"handle": "vlt_aaaaaaaaaaaaaaaaaaaaaaaaaa"}),
        ),
    ] {
        let refused = client.call(tool, args).await;
        assert!(is_error(&refused), "{tool}: {refused}");
        assert!(
            error_message(&refused).contains("not granted"),
            "{tool}: {refused}"
        );
    }

    let (mut client, root) = connect_vault(&[Grant::Vault], None, keys).await;
    let value = dummy("store");
    let stored = client
        .call(
            "vault_store",
            json!({"name": "api-token", "value": value, "kind": "token", "uses": ["process-env"]}),
        )
        .await;
    assert!(!is_error(&stored), "{stored}");
    assert!(
        !stored.to_string().contains(&value),
        "no value in the answer"
    );
    let stored = json_text(&stored);
    let handle = stored["handle"].as_str().unwrap().to_owned();
    assert!(handle.starts_with("vlt_") && handle.len() == 30, "{handle}");
    assert_eq!(stored["entry"]["seen_by_agent"], true);

    let generated = json_text(
        &client
            .call(
                "vault_generate",
                json!({"name": "db-pass", "uses": ["database"], "hosts": ["DB.Example.test:5432"], "length": 32}),
            )
            .await,
    );
    assert_eq!(generated["entry"]["seen_by_agent"], false);
    assert_eq!(generated["entry"]["hosts"], json!(["db.example.test:5432"]));

    let list = client.call("vault_list", json!({})).await;
    assert!(!list.to_string().contains(&value));
    let list = json_text(&list);
    let names: Vec<&str> = list["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["api-token", "db-pass"]);
    assert_eq!(list["key_store"], "memory (tests)");
    assert_eq!(list["elsewhere"], 0);

    for (args, why) in [
        (
            json!({"name": "api-token", "value": dummy("x"), "uses": ["process-env"]}),
            "exists",
        ),
        (
            json!({"name": "short", "value": "1234567", "uses": ["process-env"]}),
            "8 to 4096",
        ),
        (
            json!({"name": "db", "value": dummy("y"), "uses": ["database"]}),
            "names its hosts",
        ),
        (
            json!({"name": "w", "value": dummy("z"), "uses": ["database"], "hosts": ["*.example.test"]}),
            "no wildcards",
        ),
        (
            json!({"name": "u", "value": dummy("u"), "uses": ["ftp"]}),
            "no use",
        ),
    ] {
        let refused = client.call("vault_store", args).await;
        assert!(error_message(&refused).contains(why), "{why}: {refused}");
    }

    let audit = json_text(&client.call("vault_audit", json!({})).await);
    assert_eq!(audit["intact"], true);
    assert_eq!(audit_results(&audit), ["stored", "generated"]);

    // The agent log records the value by its length only (SPEC-0053 v7 behaviour 11), and the
    // vault file holds no value.
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(
        log.contains("vault_store") && !log.contains(&value),
        "{log}"
    );
    let file = std::fs::read_to_string(vault_dir(&root).join("vault.json")).unwrap();
    assert!(!file.contains(&value));
}

/// SPEC-0353 v8 AK-6: `run_command` runs outside the sandbox, so `env_from_vault` is refused
/// with the reason, in a dry run too, before anybody is asked or anything runs; the audit log
/// holds no use; a malformed variable name is still named as such.
#[tokio::test]
async fn run_command_takes_no_vault_value_outside_the_sandbox() {
    let keys = Arc::new(MemoryKeyStore::default());
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, root) =
        connect_vault(&[Grant::Vault, Grant::Run], Some(window.clone()), keys).await;
    let handle = json_text(
        &client
            .call(
                "vault_generate",
                json!({"name": "api-token", "uses": ["process-env"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    let marker = root.join("ran");
    window.answer(PermissionAnswer::AllowOnce);
    for dry_run in [true, false] {
        let refused = client
            .call(
                "run_command",
                json!({"command": ["touch", marker.to_str().unwrap()], "env_from_vault": {"API_TOKEN": handle}, "dry_run": dry_run}),
            )
            .await;
        let message = error_message(&refused);
        assert!(
            message.starts_with("refused:") && message.contains("sandbox"),
            "{refused}"
        );
    }
    assert!(!marker.exists(), "nothing ran");
    assert!(window.asked().is_empty(), "nobody was asked");
    let bad = client
        .call(
            "run_command",
            json!({"command": ["true"], "env_from_vault": {"1X": handle}}),
        )
        .await;
    assert!(
        error_message(&bad).contains("no environment variable name"),
        "{bad}"
    );
    let plain = json_text(
        &client
            .call("run_command", json!({"command": ["true"]}))
            .await,
    );
    assert_eq!(plain["dry_run"], true, "{plain}");
    let audit = json_text(&client.call("vault_audit", json!({})).await);
    assert_eq!(audit_results(&audit), ["generated"]);
}

/// SPEC-0353 AK-7: a connection is bound to a vault entry only for a matching host and port,
/// and an agent's connection asks before the value reaches the driver.
#[tokio::test]
async fn a_connection_takes_a_vault_entry_only_for_its_host() {
    let keys = Arc::new(MemoryKeyStore::default());
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, root) =
        connect_vault(&[Grant::Vault, Grant::Write], Some(window.clone()), keys).await;
    let handle = json_text(
        &client
            .call(
                "vault_generate",
                json!({"name": "pg-agent", "uses": ["database"], "hosts": ["127.0.0.1:9"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    let connection = |port: u16| {
        json!({"name": "pg", "dialect": "postgresql", "host": "127.0.0.1", "port": port,
               "database": "shop", "user": "agent", "ssl": "disable", "vault": handle, "dry_run": false})
    };
    let refused = client.call("save_connection", connection(5432)).await;
    assert!(
        error_message(&refused).contains("not for 127.0.0.1:5432"),
        "{refused}"
    );
    assert!(
        !root.join(".ferris-idea/connections.toml").exists(),
        "nothing written"
    );

    let saved = json_text(&client.call("save_connection", connection(9)).await);
    assert_eq!(saved["vault"], handle);
    let file = std::fs::read_to_string(root.join(".ferris-idea/connections.toml")).unwrap();
    assert!(
        file.contains("ferris-idea-vault") && file.contains(&handle),
        "{file}"
    );

    // Connecting asks the window; without an answer nothing reaches the driver.
    let id = saved["id"].as_str().unwrap().to_owned();
    let test = client
        .call("test_connection", json!({"connection": id}))
        .await;
    assert!(error_message(&test).starts_with("not granted:"), "{test}");
    let asked = window.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].meaning.contains("127.0.0.1:9"));

    // Allowed: the value goes to the driver (nothing listens on port 9, so the test fails), and
    // the use is recorded with its destination.
    window.answer(PermissionAnswer::AllowOnce);
    let test = client
        .call("test_connection", json!({"connection": id}))
        .await;
    assert!(!is_error(&test), "{test}");
    assert_eq!(json_text(&test)["ok"], false);
    let audit = json_text(&client.call("vault_audit", json!({})).await);
    let last = &audit["records"][0];
    assert_eq!(last["result"], "used");
    assert_eq!(last["form"], "database");
    assert_eq!(last["destination"], "127.0.0.1:9");
    assert_eq!(last["tool"], "test_connection");
}

/// SPEC-0353 AK-8: an entry this session created and never used goes without asking; one
/// another session created asks the window and, unanswered, stays.
#[tokio::test]
async fn removal_asks_unless_the_entry_is_this_sessions_own() {
    let keys = Arc::new(MemoryKeyStore::default());
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, root) =
        connect_vault(&[Grant::Vault], Some(window.clone()), keys.clone()).await;
    let own = json_text(
        &client
            .call(
                "vault_generate",
                json!({"name": "mine", "uses": ["process-env"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    let removed = json_text(&client.call("vault_remove", json!({"handle": own})).await);
    assert_eq!(removed["approval"], "own entry");
    assert!(window.asked().is_empty());

    // An entry another session stored in this project.
    let vault = ferris_idea_vault::Vault::new(vault_dir(&root), keys as Arc<dyn KeyStore>);
    let project = std::fs::canonicalize(&root)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let other = vault
        .put(
            ferris_idea_vault::NewEntry {
                name: "theirs".into(),
                kind: ferris_idea_vault::Kind::Token,
                scope: ferris_idea_vault::Scope {
                    projects: vec![project],
                    uses: vec![ferris_idea_vault::Use::ProcessEnv],
                    hosts: vec![],
                },
                created_by: ferris_idea_vault::Agent {
                    session: "another".into(),
                    client: "other client".into(),
                },
                expires_in_days: None,
            },
            &dummy("theirs"),
            1,
        )
        .unwrap();
    let refused = client
        .call("vault_remove", json!({"handle": other.handle}))
        .await;
    assert!(
        error_message(&refused).starts_with("not granted:"),
        "{refused}"
    );
    assert_eq!(window.asked().len(), 1);
    assert_eq!(window.asked()[0].scope, Scope::Vault("theirs".into()));
    window.answer(PermissionAnswer::AllowOnce);
    let removed = json_text(
        &client
            .call("vault_remove", json!({"handle": other.handle}))
            .await,
    );
    assert_eq!(removed["approval"], "window");
    let list = json_text(&client.call("vault_list", json!({})).await);
    assert_eq!(list["entries"], json!([]));
    assert!(text(&client.call("vault_audit", json!({})).await).contains("removed"));
}

/// SPEC-0353 v3 AK-9: `{{vault:<handle>}}` in a header of `send_http_request` is put in place
/// only when sent, after the person's approval, for the scope's host only, never in the URL or
/// the body, never over plain http to another machine, and without following redirects.
#[tokio::test]
async fn an_http_header_takes_a_vault_value_only_for_its_host() {
    let (port, seen) = echo_server();
    let keys = Arc::new(MemoryKeyStore::default());
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, root) =
        connect_vault(&[Grant::Vault, Grant::Http], Some(window.clone()), keys).await;
    let value = dummy("http");
    let handle = json_text(
        &client
            .call(
                "vault_store",
                json!({"name": "api-key", "value": value, "uses": ["http"], "hosts": ["127.0.0.1"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    let mark = format!("{{{{vault:{handle}}}}}");
    std::fs::write(
        root.join("api.http"),
        format!(
            "### echo\nGET http://127.0.0.1:{port}/echo\nX-Api-Key: {mark}\n\n\
             ### go\nGET http://127.0.0.1:{port}/go\nX-Api-Key: {mark}\n\n\
             ### in-url\nGET http://127.0.0.1:{port}/echo?k={mark}\n\n\
             ### in-body\nPOST http://127.0.0.1:{port}/echo\nContent-Type: text/plain\n\n{mark}\n\n\
             ### other-host\nGET http://localhost:{port}/echo\nX-Api-Key: {mark}\n\n\
             ### plain-remote\nGET http://example.test/echo\nX-Api-Key: {mark}\n"
        ),
    )
    .unwrap();
    let send = |request: &str| json!({"path": "api.http", "request": request, "dry_run": false});

    // The dry run shows the placeholder, resolved otherwise, and asks nobody.
    let dry = client
        .call(
            "send_http_request",
            json!({"path": "api.http", "request": "echo"}),
        )
        .await;
    assert!(!is_error(&dry), "{dry}");
    let dry = json_text(&dry);
    assert_eq!(dry["request"]["unresolved"], json!([]), "{dry}");
    assert!(dry["request"]["headers"].to_string().contains(&handle));
    assert!(window.asked().is_empty());

    // Allowed for the session: the server gets the value, the agent its redacted echo.
    window.answer(PermissionAnswer::Always);
    let sent = client.call("send_http_request", send("echo")).await;
    assert!(!sent.to_string().contains(&value), "{sent}");
    let sent = json_text(&sent);
    assert_eq!(sent["status"], 200, "{sent}");
    assert_eq!(sent["body"], "got «vault:api-key»");
    assert_eq!(
        seen.recv().unwrap(),
        ("GET /echo HTTP/1.1".to_owned(), value.clone())
    );
    let asked = window.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].scope, Scope::Vault("api-key".into()));
    assert!(asked[0].meaning.contains(&format!("127.0.0.1:{port}")));
    assert!(!format!("{:?}", asked[0]).contains(&value));

    // The session grant holds; a redirect is not followed.
    let go = json_text(&client.call("send_http_request", send("go")).await);
    assert_eq!(go["status"], 302, "{go}");
    assert!(
        go["notes"]
            .to_string()
            .contains("redirects are not followed"),
        "{go}"
    );
    assert_eq!(seen.recv().unwrap().0, "GET /go HTTP/1.1");
    assert_eq!(window.asked().len(), 1);

    // Refused: the URL, the body, a host outside the scope, plain http to another machine.
    for (request, why) in [
        ("in-url", "only into a header value"),
        ("in-body", "only into a header value"),
        ("other-host", "is not for localhost"),
        ("plain-remote", "plain http"),
    ] {
        let refused = client.call("send_http_request", send(request)).await;
        assert!(
            error_message(&refused).starts_with("refused:"),
            "{request}: {refused}"
        );
        assert!(
            error_message(&refused).contains(why),
            "{request}: {refused}"
        );
    }
    assert!(
        seen.recv_timeout(std::time::Duration::from_millis(200))
            .is_err(),
        "nothing else was sent, not even the redirect's target"
    );

    let audit = json_text(&client.call("vault_audit", json!({})).await);
    assert_eq!(audit["intact"], true);
    assert_eq!(audit_results(&audit), ["stored", "used", "used", "refused"]);
    assert_eq!(audit["records"][1]["form"], "http");
    assert_eq!(audit["records"][1]["tool"], "send_http_request");

    // A denial sends nothing.
    let other = json_text(
        &client
            .call(
                "vault_generate",
                json!({"name": "other-key", "uses": ["http"], "hosts": ["127.0.0.1"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    std::fs::write(
        root.join("deny.http"),
        format!("GET http://127.0.0.1:{port}/echo\nX-Api-Key: {{{{vault:{other}}}}}\n"),
    )
    .unwrap();
    window.answer(PermissionAnswer::Deny);
    let denied = client
        .call(
            "send_http_request",
            json!({"path": "deny.http", "request": "1", "dry_run": false}),
        )
        .await;
    assert!(error_message(&denied).starts_with("denied:"), "{denied}");
    assert!(
        seen.recv_timeout(std::time::Duration::from_millis(200))
            .is_err()
    );
    assert_eq!(window.asked().len(), 2);
}

/// SPEC-0353 v3 AK-10: the session history never records `vault_store`'s value, also when the
/// call is refused and the value was never registered for redaction.
#[tokio::test]
async fn the_session_history_never_holds_a_stored_value() {
    use ferris_idea_core::session_history::{history_dir, workspace_dir};
    let keys = Arc::new(MemoryKeyStore::default());
    let value = dummy("history");
    for grants in [&[][..], &[Grant::Vault][..]] {
        let keys = keys.clone();
        let (mut client, root) = connect_exact(grants, move |server, root| {
            server
                .with_vault(vault_dir(root), keys as Arc<dyn KeyStore>)
                .recording_sessions()
        })
        .await;
        let store = json!({"name": "dup", "value": value, "uses": ["process-env"]});
        if !grants.is_empty() {
            let first = json!({"name": "dup", "value": dummy("first"), "uses": ["process-env"]});
            assert!(!is_error(&client.call("vault_store", first).await));
        }
        let refused = client.call("vault_store", store).await;
        assert!(is_error(&refused), "{refused}");
        let folder = workspace_dir(
            &history_dir(&root.with_extension("agent-permissions.toml")),
            &root,
        );
        let mut text = String::new();
        for file in std::fs::read_dir(&folder).unwrap().flatten() {
            text.push_str(&std::fs::read_to_string(file.path()).unwrap());
        }
        assert!(text.contains("vault_store"), "{text}");
        assert!(!text.contains(&value), "{text}");
        assert!(!text.contains("dummy-first"), "{text}");
    }
}

/// A server that answers every HTTP request with 401 and Basic authentication; the number of
/// connections goes to the counter.
fn basic_auth_server() -> (u16, Arc<Mutex<usize>>) {
    use std::io::{BufRead, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let count = Arc::new(Mutex::new(0));
    let seen = Arc::clone(&count);
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            *seen.lock().unwrap() += 1;
            let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                line.clear();
            }
            let _ = stream.write_all(
                b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"t\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    (port, count)
}

/// SPEC-0353 v4 AK-11 (behaviours 8, 12c, 20): `vault` of the Git tools. The dry run asks
/// nobody; SSH, plain http to another machine and a host outside the scope are refused before
/// Git runs; *Deny* runs no Git command; an allowed use starts Git with the helper and reports
/// whether Git took the credential. The successful exchange with a Git server is tested in
/// `crates/vault/tests/git_credential.rs`, where the helper program exists.
#[tokio::test]
async fn git_takes_a_vault_credential_only_for_https_remotes_in_its_scope() {
    // No helper program in this test binary: one that answers nothing.
    ferris_idea_vault::git_credential::set_helper(ferris_idea_vault::git_credential::Helper::new(
        "true",
        &[],
    ));
    let (port, connections) = basic_auth_server();
    let keys = Arc::new(MemoryKeyStore::default());
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, root) = connect_vault(
        &[Grant::Vault, Grant::Remote, Grant::VcsWrite],
        Some(window.clone()),
        keys,
    )
    .await;
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .current_dir(&root)
            .args(["-c", "user.name=T", "-c", "user.email=t@example.test"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["commit", "-q", "--allow-empty", "-m", "one"]);
    let local = format!("http://127.0.0.1:{port}/repo.git");
    for (name, url) in [
        ("origin", local.as_str()),
        ("ssh", "git@example.test:org/repo.git"),
        ("plain", "http://example.test/repo.git"),
        ("other", "https://other.example.test/repo.git"),
    ] {
        git(&["remote", "add", name, url]);
    }
    let value = dummy("git");
    let handle = json_text(
        &client
            .call(
                "vault_store",
                json!({"name": "git-token", "value": value, "uses": ["git"], "hosts": ["127.0.0.1"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();

    let dry = client.call("git_push", json!({"vault": handle})).await;
    assert_eq!(json_text(&dry)["vault"], handle.as_str(), "{dry}");
    let all = client.call("git_fetch", json!({"vault": handle})).await;
    assert!(error_message(&all).contains("name `remote`"), "{all}");
    for (remote, why) in [
        ("ssh", "is not for example.test:22"),
        ("plain", "plain http"),
        ("other", "is not for other.example.test:443"),
    ] {
        let refused = client
            .call("git_fetch", json!({"remote": remote, "vault": handle}))
            .await;
        assert!(error_message(&refused).contains(why), "{remote}: {refused}");
    }
    assert!(window.asked().is_empty());

    window.answer(PermissionAnswer::Deny);
    let denied = client
        .call("git_fetch", json!({"remote": "origin", "vault": handle}))
        .await;
    assert!(error_message(&denied).starts_with("denied:"), "{denied}");
    assert_eq!(*connections.lock().unwrap(), 0, "no Git command ran");
    let asked = window.asked();
    assert_eq!(asked[0].scope, Scope::Vault("git-token".into()));
    assert!(asked[0].meaning.contains(&format!("127.0.0.1:{port}")));
    assert!(asked[0].meaning.contains("credential helper"));

    // A new session: the earlier denial holds only for its own.
    let window = Arc::new(ScriptedWindow::default());
    let keys = Arc::new(MemoryKeyStore::default());
    drop(client);
    let (mut client, root) = connect_vault(
        &[Grant::Vault, Grant::Remote, Grant::VcsWrite],
        Some(window.clone()),
        keys,
    )
    .await;
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap()
    };
    git(&["init", "-q"]);
    git(&["remote", "add", "origin", &local]);
    let handle = json_text(
        &client
            .call(
                "vault_generate",
                json!({"name": "git-token", "uses": ["git"], "hosts": ["127.0.0.1"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    window.answer(PermissionAnswer::AllowOnce);
    let fetched = client
        .call("git_fetch", json!({"remote": "origin", "vault": handle}))
        .await;
    let fetched = json_text(&fetched);
    assert_eq!(fetched["ok"], false, "{fetched}");
    assert_eq!(fetched["auth_required"], true, "{fetched}");
    assert_eq!(fetched["vault"], "not asked", "{fetched}");
    assert!(*connections.lock().unwrap() > 0);
    let audit = json_text(&client.call("vault_audit", json!({})).await);
    assert_eq!(audit_results(&audit), ["generated", "used"]);
    assert_eq!(audit["records"][0]["form"], "git");
    assert_eq!(audit["records"][0]["tool"], "git_fetch");
}

/// SPEC-0353 v5 AK-12 (behaviours 8, 12d, 20): `vault` of `clone_repository`. The dry run shows
/// the handle and asks nobody; plain http without `vault` or to another machine, SSH and a host
/// outside the scope are refused before Git runs; *Deny* runs no Git command and makes no folder;
/// an allowed clone the server refuses leaves no folder and says whether Git took the
/// credential. The successful clone, and that it keeps nothing, is tested in
/// `crates/vault/tests/git_credential.rs`, where the helper program exists.
#[tokio::test]
async fn a_clone_takes_a_vault_credential_only_for_its_address_in_scope() {
    // No helper program in this test binary: one that answers nothing.
    ferris_idea_vault::git_credential::set_helper(ferris_idea_vault::git_credential::Helper::new(
        "true",
        &[],
    ));
    let (port, connections) = basic_auth_server();
    let keys = Arc::new(MemoryKeyStore::default());
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, root) = connect_vault(
        &[Grant::Vault, Grant::Remote, Grant::Write],
        Some(window.clone()),
        keys,
    )
    .await;
    let location = root.canonicalize().unwrap();
    let location = location.to_str().unwrap();
    let value = dummy("clone");
    let handle = json_text(
        &client
            .call(
                "vault_store",
                json!({"name": "clone-token", "value": value, "uses": ["git"], "hosts": ["127.0.0.1"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    let local = format!("http://127.0.0.1:{port}/repo.git");
    let clone = |url: &str, vault: Option<&str>, dry_run: bool| json!({"url": url, "location": location, "vault": vault, "dry_run": dry_run});

    let dry = client
        .call("clone_repository", clone(&local, Some(&handle), true))
        .await;
    let dry = json_text(&dry);
    assert_eq!(
        (dry["vault"].as_str(), dry["transport"].as_str()),
        (Some(handle.as_str()), Some("http")),
        "{dry}"
    );
    let plain = client
        .call("clone_repository", clone(&local, None, true))
        .await;
    assert!(error_message(&plain).contains("Only HTTPS"), "{plain}");
    // SPEC-0353 v7 behaviour 12f: an SSH address takes a key; outside the scope it is refused.
    let ssh = "git@example.test:org/repo.git";
    let dry_ssh = json_text(
        &client
            .call("clone_repository", clone(ssh, Some(&handle), true))
            .await,
    );
    assert_eq!(dry_ssh["transport"], "ssh", "{dry_ssh}");
    let ssh_out = client
        .call("clone_repository", clone(ssh, Some(&handle), false))
        .await;
    assert!(
        error_message(&ssh_out).contains("is not for example.test:22"),
        "{ssh_out}"
    );
    for (url, why) in [("http://example.test/repo.git", "only from this machine")] {
        let refused = client
            .call("clone_repository", clone(url, Some(&handle), true))
            .await;
        assert!(error_message(&refused).contains(why), "{url}: {refused}");
    }
    let other = client
        .call(
            "clone_repository",
            clone("https://other.example.test/repo.git", Some(&handle), false),
        )
        .await;
    assert!(
        error_message(&other).contains("is not for other.example.test:443"),
        "{other}"
    );
    assert!(window.asked().is_empty());

    window.answer(PermissionAnswer::Deny);
    let denied = client
        .call("clone_repository", clone(&local, Some(&handle), false))
        .await;
    assert!(error_message(&denied).starts_with("denied:"), "{denied}");
    assert_eq!(*connections.lock().unwrap(), 0, "no Git command ran");
    assert!(!root.join("repo").exists());
    let asked = window.asked();
    assert_eq!(asked[0].scope, Scope::Vault("clone-token".into()));
    assert!(asked[0].meaning.contains(&format!("127.0.0.1:{port}")));

    // A new session: the earlier denial holds only for its own.
    drop(client);
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, root) = connect_vault(
        &[Grant::Vault, Grant::Remote, Grant::Write],
        Some(window.clone()),
        Arc::new(MemoryKeyStore::default()),
    )
    .await;
    let location = root.canonicalize().unwrap();
    let location = location.to_str().unwrap();
    let handle = json_text(
        &client
            .call(
                "vault_store",
                json!({"name": "clone-token", "value": value, "uses": ["git"], "hosts": ["127.0.0.1"]}),
            )
            .await,
    )["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    window.answer(PermissionAnswer::AllowOnce);
    let failed = client
        .call(
            "clone_repository",
            json!({"url": local, "location": location, "vault": handle, "dry_run": false}),
        )
        .await;
    let message = error_message(&failed);
    assert!(message.contains("(vault: not asked)"), "{failed}");
    assert!(*connections.lock().unwrap() > 0);
    assert!(
        !root.join("repo").exists(),
        "a failed clone leaves no folder"
    );
    let audit = json_text(&client.call("vault_audit", json!({})).await);
    assert_eq!(audit["records"][0]["result"], "used", "{audit}");
    assert_eq!(audit["records"][0]["form"], "git");
    assert_eq!(audit["records"][0]["tool"], "clone_repository");
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(log.contains(&handle) && !log.contains(&value), "{log}");
}

/// SPEC-0353 v9 AK-15: a password manager's entry is added as a reference; each use asks the
/// person, naming the reference, and reads the value through the manager's program, which gets
/// `read` and never a write; the agent sees neither the value nor the program's output.
#[cfg(unix)]
#[tokio::test]
async fn a_password_manager_entry_is_read_at_use_and_never_written() {
    use std::os::unix::fs::PermissionsExt;
    let (port, seen) = echo_server();
    let keys = Arc::new(MemoryKeyStore::default());
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, root) =
        connect_vault(&[Grant::Vault, Grant::Http], Some(window.clone()), keys).await;
    let value = dummy("manager");
    let program = root.with_extension("op");
    let calls = root.with_extension("calls");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\nprintf '%s ' \"$@\" >> '{}'\nprintf '{value}\\n'\n",
            calls.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    ferris_idea_vault::password_manager::use_program_for_tests(Some(program));

    let bad = client
        .call(
            "vault_reference",
            json!({"name": "api-key", "manager": "keepass", "reference": "op://Work/api/key", "uses": ["http"], "hosts": ["127.0.0.1"]}),
        )
        .await;
    assert!(error_message(&bad).contains("no password manager"), "{bad}");
    let propose = json!({"name": "api-key", "manager": "1password", "reference": "op://Work/api/key", "uses": ["http"], "hosts": ["127.0.0.1"]});
    // Not confirmed: nothing is stored.
    window.answer(PermissionAnswer::Deny);
    let denied = client.call("vault_reference", propose.clone()).await;
    assert!(
        error_message(&denied).contains("nothing was stored"),
        "{denied}"
    );
    let asked = window.asked();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0]
            .meaning
            .contains("1Password entry op://Work/api/key"),
        "{}",
        asked[0].meaning
    );
    let listed = json_text(&client.call("vault_list", json!({})).await);
    assert_eq!(listed["entries"], json!([]), "{listed}");
    // Confirmed: stored.
    window.answer(PermissionAnswer::AllowOnce);
    let stored = json_text(&client.call("vault_reference", propose).await);
    let handle = stored["handle"].as_str().unwrap().to_owned();
    assert_eq!(stored["entry"]["seen_by_agent"], false, "{stored}");
    assert_eq!(
        stored["entry"]["source"],
        json!({"manager": "1password", "reference": "op://Work/api/key"})
    );
    assert!(!calls.exists(), "adding a reference reads nothing");

    std::fs::write(
        root.join("api.http"),
        format!("### echo\nGET http://127.0.0.1:{port}/echo\nX-Api-Key: {{{{vault:{handle}}}}}\n"),
    )
    .unwrap();
    let send = json!({"path": "api.http", "request": "echo", "dry_run": false});

    // Allowed once: the server gets the manager's value, the agent its redacted echo.
    window.answer(PermissionAnswer::AllowOnce);
    let sent = client.call("send_http_request", send.clone()).await;
    assert!(!sent.to_string().contains(&value), "{sent}");
    assert_eq!(json_text(&sent)["body"], "got «vault:api-key»");
    assert_eq!(seen.recv().unwrap().1, value);
    let asked = window.asked();
    assert!(
        asked[2]
            .meaning
            .contains("read now from 1Password (op://Work/api/key), nothing written there"),
        "{}",
        asked[0].meaning
    );
    let read_once = "read --no-newline -- op://Work/api/key ";
    assert_eq!(std::fs::read_to_string(&calls).unwrap(), read_once);

    // Denied: the manager is not asked.
    window.answer(PermissionAnswer::Deny);
    let denied = client.call("send_http_request", send).await;
    assert!(is_error(&denied), "{denied}");
    assert_eq!(std::fs::read_to_string(&calls).unwrap(), read_once);
    ferris_idea_vault::password_manager::use_program_for_tests(None);

    let audit = json_text(&client.call("vault_audit", json!({})).await);
    assert_eq!(
        audit_results(&audit),
        ["stored", "used", "denied"],
        "{audit}"
    );
}

/// SPEC-0370 AK-1, AK-2: every rotation asks the person; denied, unanswered or for an entry the
/// connection does not use, nothing changes; an allowed rotation that cannot reach the database
/// leaves the entry as it was.
#[tokio::test]
async fn a_rotation_asks_every_time_and_changes_nothing_without_the_database() {
    let keys = Arc::new(MemoryKeyStore::default());
    let window = Arc::new(ScriptedWindow::default());
    let (mut client, _root) =
        connect_vault(&[Grant::Vault, Grant::Write], Some(window.clone()), keys).await;
    let generate =
        |name: &str| json!({"name": name, "uses": ["database"], "hosts": ["127.0.0.1:9"]});
    let handle = json_text(&client.call("vault_generate", generate("pg-agent")).await)["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    let other = json_text(&client.call("vault_generate", generate("pg-other")).await)["handle"]
        .as_str()
        .unwrap()
        .to_owned();
    let saved = json_text(
        &client
            .call(
                "save_connection",
                json!({"name": "pg", "dialect": "postgresql", "host": "127.0.0.1", "port": 9,
                       "database": "shop", "user": "agent", "ssl": "disable", "vault": handle,
                       "dry_run": false}),
            )
            .await,
    );
    let id = saved["id"].as_str().unwrap().to_owned();
    let rotate = |h: &str| json!({"handle": h, "connection": id});
    let version = |listed: &Value| listed["entries"][0]["version"].clone();
    let before = json_text(&client.call("vault_list", json!({})).await);

    // An entry the connection does not use: refused before anybody is asked.
    let wrong = client.call("vault_rotate", rotate(&other)).await;
    assert!(error_message(&wrong).contains("does not use"), "{wrong}");
    assert!(window.asked().is_empty());

    // Denied: nothing changes.
    window.answer(PermissionAnswer::Deny);
    let denied = client.call("vault_rotate", rotate(&handle)).await;
    assert!(
        error_message(&denied).contains("nothing changed"),
        "{denied}"
    );
    let asked = window.asked();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0]
            .meaning
            .contains("rotate the password of the database role of connection `pg` at 127.0.0.1:9"),
        "{}",
        asked[0].meaning
    );

    // Allowed for the session counts once: the next rotation asks again. Nothing listens on
    // port 9, so the database is never changed and neither is the entry.
    window.answer(PermissionAnswer::Always);
    let failed = client.call("vault_rotate", rotate(&handle)).await;
    assert!(is_error(&failed), "{failed}");
    window.answer(PermissionAnswer::Deny);
    let again = client.call("vault_rotate", rotate(&handle)).await;
    assert!(is_error(&again), "{again}");
    assert_eq!(window.asked().len(), 3, "every rotation asks");
    let after = json_text(&client.call("vault_list", json!({})).await);
    assert_eq!(version(&after), version(&before), "{after}");

    let audit = json_text(&client.call("vault_audit", json!({})).await);
    let results = audit_results(&audit);
    assert_eq!(
        results[results.len() - 3..],
        ["denied", "used", "denied"],
        "{audit}"
    );
}
