//! SPEC-0046 v7 AK-17 and AK-19 over MCP: a response handler runs only after a person's approval
//! of exactly its text for the project, the globals it sets go into the next request, no tool
//! approves; cookies come back from memory, are listed without values and can be cleared.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use serde_json::{Value, json};

use super::protocol::{connect_custom, is_error, json_text, tool_names};

/// A local server: `/login` sets a cookie and answers a token as JSON, anything else answers what
/// it got. Each request's first line and `Cookie` header go to the receiver.
fn server() -> (u16, Receiver<(String, Option<String>)>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
            let (mut first, mut cookie, mut line) = (String::new(), None, String::new());
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                if first.is_empty() {
                    first = line.trim_end().to_owned();
                } else if let Some(v) = line.to_ascii_lowercase().strip_prefix("cookie:") {
                    cookie = Some(v.trim().to_owned());
                }
                line.clear();
            }
            let (extra, body) = if first.starts_with("GET /login ") {
                (
                    "Set-Cookie: session=abc; Path=/\r\n",
                    r#"{"token": "t-1"}"#.to_owned(),
                )
            } else {
                ("", r#"{"ok": true}"#.to_owned())
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\n\r\n{body}",
                body.len()
            );
            if tx.send((first, cookie)).is_err() {
                break;
            }
        }
    });
    (port, rx)
}

fn request_file(port: u16, log_line: &str) -> String {
    format!(
        "### login\nGET http://127.0.0.1:{port}/login\n\n> {{%\nclient.test(\"ok\", function () {{ client.assert(response.status === 200, \"status\"); }});\nclient.global.set(\"token\", response.body.token);\nclient.log(\"{log_line}\");\n%}}\n\n### me\nGET http://127.0.0.1:{port}/me?t={{{{token}}}}\n"
    )
}

fn files_of(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.strip_prefix(root).unwrap().to_path_buf());
            }
        }
    }
    out.sort();
    out
}

#[tokio::test]
async fn http_scripts_need_a_persons_approval_and_cookies_stay_in_memory() {
    let (port, seen) = server();
    let approvals = std::env::temp_dir().join(format!(
        "ferris-idea-http-approvals-{}/http-script-approvals.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&approvals);
    let store = approvals.clone();
    let (mut client, root) = connect_custom(&[ferris_idea_core::Grant::Http], move |server, _| {
        server
            .with_script_approvals_file(store)
            .with_script_runner(ferris_idea_http_script::Runner::InProcess)
    })
    .await;
    assert!(
        !approvals.starts_with(&root),
        "the approvals live outside the workspace"
    );
    std::fs::write(root.join("api.http"), request_file(port, "logged in")).unwrap();
    let before: Vec<PathBuf> = files_of(&root);
    let send = |request: &str| json!({"path": "api.http", "request": request, "dry_run": false});

    // Without approval: reported, never run.
    let listed = json_text(
        &client
            .call("http_requests", json!({"path": "api.http"}))
            .await,
    );
    assert_eq!(listed[0]["script"]["status"], "needs approval", "{listed}");
    assert!(
        listed[0]["script"]["reason"]
            .as_str()
            .unwrap()
            .contains("agents cannot")
    );
    assert_eq!(listed[1]["script"], Value::Null);
    let dry = json_text(
        &client
            .call(
                "send_http_request",
                json!({"path": "api.http", "request": "login"}),
            )
            .await,
    );
    assert_eq!(dry["script"]["status"], "needs approval");
    let login = json_text(&client.call("send_http_request", send("login")).await);
    assert_eq!(login["status"], 200);
    assert_eq!(login["script"]["status"], "needs approval", "{login}");
    assert_eq!(
        seen.recv().unwrap(),
        ("GET /login HTTP/1.1".to_owned(), None)
    );
    let me = client.call("send_http_request", send("me")).await;
    assert!(is_error(&me), "the global was never set: {me}");

    // The cookie of the login response, listed without its value.
    let cookies = client.call("http_cookies", json!({})).await;
    assert!(!cookies.to_string().contains("abc"), "{cookies}");
    assert_eq!(json_text(&cookies)["cookies"][0]["name"], "session");

    // A person approves the script in the window: here directly in the store, as the window does.
    let text = std::fs::read_to_string(root.join("api.http")).unwrap();
    let parsed = ferris_idea_http::parse(&text);
    let script = ferris_idea_http::handler_script(
        parsed.requests[0].handler.as_ref().unwrap(),
        &root,
        &root,
    )
    .unwrap();
    ferris_idea_http_script::approval::approve(&approvals, &root, &script, 1).unwrap();
    let stored = std::fs::read(&approvals).unwrap();
    let listed = json_text(
        &client
            .call("http_requests", json!({"path": "api.http"}))
            .await,
    );
    assert_eq!(listed[0]["script"]["status"], "approved");
    let login = json_text(&client.call("send_http_request", send("login")).await);
    let ran = &login["script"];
    assert_eq!(ran["status"], "ran", "{login}");
    assert_eq!(ran["passed"], true);
    assert_eq!(ran["tests"][0]["name"], "ok");
    assert_eq!(ran["log"], json!(["logged in"]));
    assert_eq!(ran["changed"], json!(["token"]));
    assert_eq!(seen.recv().unwrap().1.as_deref(), Some("session=abc"));
    // The global and the cookie go into the next request.
    let me = json_text(&client.call("send_http_request", send("me")).await);
    assert_eq!(me["status"], 200, "{me}");
    assert_eq!(
        seen.recv().unwrap(),
        (
            "GET /me?t=t-1 HTTP/1.1".to_owned(),
            Some("session=abc".to_owned())
        )
    );

    // A changed script needs approval again.
    std::fs::write(root.join("api.http"), request_file(port, "changed")).unwrap();
    let listed = json_text(
        &client
            .call("http_requests", json!({"path": "api.http"}))
            .await,
    );
    assert_eq!(listed[0]["script"]["status"], "needs approval");
    let login = json_text(&client.call("send_http_request", send("login")).await);
    assert_eq!(login["script"]["status"], "needs approval");
    assert!(login["script"].get("log").is_none(), "not run: {login}");
    seen.recv().unwrap();

    // No tool approves, and none changed the store.
    assert!(
        !tool_names()
            .await
            .iter()
            .any(|t| t.contains("script") && (t.contains("approv") || t.contains("allow"))),
        "no MCP tool may approve a script"
    );
    assert_eq!(std::fs::read(&approvals).unwrap(), stored);

    // Clearing forgets the cookie; the global stays unless asked.
    let cleared = json_text(&client.call("clear_http_cookies", json!({})).await);
    assert_eq!(cleared, json!({"cookies": 1, "globals": 0}));
    json_text(&client.call("send_http_request", send("me")).await);
    assert_eq!(
        seen.recv().unwrap(),
        ("GET /me?t=t-1 HTTP/1.1".to_owned(), None)
    );
    let cleared = json_text(
        &client
            .call("clear_http_cookies", json!({"globals": true}))
            .await,
    );
    assert_eq!(cleared, json!({"cookies": 0, "globals": 1}));

    // Nothing of the session reached a file of the workspace but the agent log, which holds no
    // cookie and no token.
    let mut after = files_of(&root);
    // The agent log and the `.gitignore` of its folder are the server's own records.
    after.retain(|p| !before.contains(p) && p != Path::new(".ferris-idea/.gitignore"));
    assert_eq!(after, [PathBuf::from(".ferris-idea/agent-log.jsonl")]);
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(!log.contains("abc") && !log.contains("t-1"), "{log}");
    let _ = std::fs::remove_file(&approvals);
}
