//! Starting and stopping local model servers (SPEC-0350 v2 AK-7) with a fake `ollama` and a fake
//! `llama-server`: small Python HTTP servers named like the real programs, so no real Ollama or
//! llama.cpp and no model is needed.

#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ferris_idea_core::Grant;
use serde_json::{Value, json};

use super::protocol::{connect_exact, error_message, is_error, json_text};

const SECRET: &str = "sk-ant-abcdefghijklmnopqrstuvwxyz0123";

/// The servers started here are one list per process; `stop_all` must not end the other test's.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Serves `/api/tags` (as `ollama`) or `/v1/models` (as `llama-server`) on the host and port it
/// was given, writes what it was started with beside itself, and fails or ends early when a flag
/// file says so. Like the real servers it listens first and loads afterwards: the port is bound
/// with the light modules only, and the slow import of `http.server` follows. With the flag file
/// `slow` it is loading (503 on its health and model requests, `loading-seen` written beside it)
/// until the test writes the flag file `ready`; no clock decides it.
const FAKE: &str = r#"#!/usr/bin/env python3
import json, os, socket, sys
here = os.path.dirname(os.path.abspath(__file__))
name = os.path.basename(__file__)
flag = lambda f: os.path.exists(os.path.join(here, f))
key = os.environ.get("LLAMA_API_KEY")
if name == "ollama":
    host, port = os.environ["OLLAMA_HOST"].rsplit(":", 1)
    answers = {"/api/tags": {"models": [{"name": "fake-llama:1b"}]}, "/api/version": {"version": "0"}}
    health, guarded = "/api/version", set()
else:
    a = sys.argv[1:]
    host, port = a[a.index("--host") + 1], a[a.index("--port") + 1]
    answers = {"/v1/models": {"data": [{"id": a[a.index("--alias") + 1]}]}, "/health": {"status": "ok"}}
    health, guarded = "/health", {"/v1/models"}
with open(os.path.join(here, name + ".started"), "w") as f:
    json.dump({"argv": sys.argv[1:], "host": host, "pid": os.getpid(), "has_key": bool(key) and len(key) == 64,
               "key_in_argv": bool(key) and any(key in x for x in sys.argv)}, f)
if flag("crash"):
    sys.stderr.write("fake failure, key SECRET\n")
    sys.stderr.flush()
    sys.exit(3)
listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
listener.bind((host, int(port)))
listener.listen(16)
import http.server, threading
if flag("exit-soon"):
    threading.Timer(1.0, lambda: os._exit(0)).start()
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = answers.get(self.path)
        if flag("slow") and not flag("ready") and self.path in (health, "/v1/models"):
            open(os.path.join(here, "loading-seen"), "w").close()
            self.send_response(503)
            self.end_headers()
            return
        if self.path in guarded and self.headers.get("Authorization") != "Bearer " + str(key):
            self.send_response(401)
            self.end_headers()
            return
        if body is None:
            self.send_response(404)
            self.end_headers()
            return
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    def log_message(self, *a):
        pass
server = http.server.HTTPServer((host, int(port)), H, bind_and_activate=False)
server.socket.close()
server.socket = listener
server.serve_forever()
"#;

fn fakes(name: &str, flag: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-model-servers-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    for program in ["ollama", "llama-server"] {
        let p = dir.join(program);
        std::fs::write(&p, FAKE.replace("SECRET", SECRET)).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(dir.join("tiny.gguf"), b"GGUF").unwrap();
    if let Some(flag) = flag {
        std::fs::write(dir.join(flag), b"").unwrap();
    }
    dir
}

fn alive(pid: u64) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn start_args(dir: &Path, kind: &str) -> Value {
    let program = if kind == "ollama" {
        "ollama"
    } else {
        "llama-server"
    };
    let mut args = json!({
        "kind": kind,
        "program": dir.join(program),
        "wait_seconds": 20,
        "dry_run": false,
    });
    if kind == "llamacpp" {
        args["model"] = json!(dir.join("tiny.gguf"));
    }
    args
}

/// SPEC-0350 v2 AK-7.
#[tokio::test]
async fn start_and_stop_own_servers_only() {
    if Command::new("python3").arg("--version").output().is_err() {
        eprintln!("skipped: no python3");
        return;
    }
    let _serial = SERIAL.lock().await;
    let dir = fakes("main", None);

    // A dry run starts nothing; without `run` nothing starts either.
    let (mut client, _) = connect_exact(&[], |s, _| s).await;
    let mut dry = start_args(&dir, "ollama");
    dry["dry_run"] = json!(true);
    let plan = json_text(&client.call("model_server_start", dry).await);
    assert_eq!(plan["dry_run"], json!(true));
    assert_eq!(plan["plan"]["args"], json!(["serve"]));
    let host = plan["plan"]["env"][0].clone();
    assert_eq!(host[0], "OLLAMA_HOST");
    assert!(
        host[1].as_str().unwrap().starts_with("127.0.0.1:"),
        "{host}"
    );
    let refused = client
        .call("model_server_start", start_args(&dir, "ollama"))
        .await;
    assert!(is_error(&refused), "{refused}");
    assert!(error_message(&refused).contains("run"), "{refused}");
    assert!(!dir.join("ollama.started").exists());
    let other = client
        .call(
            "model_server_start",
            json!({"kind": "ollama", "program": "/bin/sh", "dry_run": true}),
        )
        .await;
    assert!(
        error_message(&other).contains("only a program named"),
        "{other}"
    );

    // With `run`: Ollama starts on a free loopback port, is listed and detected as our own.
    let (mut client, _) = connect_exact(&[Grant::Run], |s, _| s).await;
    let started = json_text(
        &client
            .call("model_server_start", start_args(&dir, "ollama"))
            .await,
    );
    let server = &started["server"];
    let (id, port, pid) = (
        server["id"].as_u64().unwrap(),
        server["port"].as_u64().unwrap(),
        server["pid"].as_u64().unwrap(),
    );
    assert_eq!(server["state"], "running");
    assert_eq!(
        server["endpoint"],
        json!(format!("http://127.0.0.1:{port}/v1"))
    );
    assert_eq!(started["provider"]["kind"], "ollama");
    assert_eq!(started["provider"]["models"], json!(["fake-llama:1b"]));
    assert_eq!(started["registered"], json!(false));
    let seen: Value =
        serde_json::from_slice(&std::fs::read(dir.join("ollama.started")).unwrap()).unwrap();
    assert_eq!(seen["argv"], json!(["serve"]));
    assert_eq!(seen["host"], "127.0.0.1");
    let listed = json_text(&client.call("model_servers", json!({})).await);
    assert!(
        listed["servers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == json!(id) && s["state"] == "running"),
        "{listed}"
    );
    let detected = json_text(
        &client
            .call("model_detect_local", json!({"ports": [port]}))
            .await,
    );
    assert_eq!(
        detected["servers"][0]["started_id"],
        json!(id),
        "{detected}"
    );
    // A provider id needs `settings` as well; nothing more starts.
    let mut with_provider = start_args(&dir, "llamacpp");
    with_provider["provider"] = json!("llama");
    let refused = client
        .call("model_server_start", with_provider.clone())
        .await;
    assert!(error_message(&refused).contains("settings"), "{refused}");
    assert!(!dir.join("llama-server.started").exists());

    // With `settings` the llama.cpp server is registered as a provider.
    let (mut admin, _) = connect_exact(&[Grant::Run, Grant::Settings], |s, _| s).await;
    let llama = json_text(&admin.call("model_server_start", with_provider).await);
    assert_eq!(llama["registered"], json!(true), "{llama}");
    let seen: Value =
        serde_json::from_slice(&std::fs::read(dir.join("llama-server.started")).unwrap()).unwrap();
    assert_eq!(seen["argv"][0], "-m");
    assert_eq!(seen["host"], "127.0.0.1");
    // v3: a new key in the environment only, the alias is the file stem, `ready` means usable.
    assert_eq!(seen["has_key"], json!(true), "{seen}");
    assert_eq!(seen["key_in_argv"], json!(false), "{seen}");
    assert_eq!(seen["argv"][2], "--alias");
    assert_eq!(seen["argv"][3], "tiny");
    assert_eq!(llama["server"]["state"], "running");
    assert_eq!(llama["provider"]["key"], "started");
    let providers = json_text(&admin.call("model_providers", json!({})).await);
    assert_eq!(providers["providers"][0]["id"], "llama");
    assert_eq!(providers["providers"][0]["kind"], "llamacpp");
    assert_eq!(providers["providers"][0]["key"], "started");
    assert_eq!(providers["providers"][0]["models"], json!(["tiny"]));
    let listed = json_text(&admin.call("model_list", json!({"provider": "llama"})).await);
    assert_eq!(listed["models"], json!(["tiny"]), "{listed}");
    assert_eq!(listed["key_sent"], json!(true));
    let llama_pid = llama["server"]["pid"].as_u64().unwrap();

    // A server that listens but still loads is `loading` after a short wait, then `running`;
    // with a long enough wait the start answers only once it is ready (SPEC-0350 v3). The fake
    // loads until the test writes its flag file `ready`.
    let slow = fakes("slow", Some("slow"));
    let mut short_wait = start_args(&slow, "llamacpp");
    short_wait["wait_seconds"] = json!(1);
    let loading = json_text(&client.call("model_server_start", short_wait).await);
    assert_eq!(loading["server"]["state"], "loading", "{loading}");
    let loading_id = loading["server"]["id"].as_u64().unwrap();
    std::fs::write(slow.join("ready"), b"").unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let listed = json_text(&client.call("model_servers", json!({})).await);
        let state = listed["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == json!(loading_id))
            .map(|s| s["state"].clone());
        if state == Some(json!("running")) {
            break;
        }
        assert!(Instant::now() < until, "{listed}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    json_text(
        &client
            .call("model_server_stop", json!({"id": loading_id}))
            .await,
    );
    // The second one is made ready only after it has answered a health request as loading, while
    // the start still waits.
    let slow2 = fakes("slow2", Some("slow"));
    let make_ready = async {
        let until = Instant::now() + Duration::from_secs(20);
        while !slow2.join("loading-seen").exists() {
            assert!(Instant::now() < until, "the fake never answered as loading");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        std::fs::write(slow2.join("ready"), b"").unwrap();
    };
    let (waited, ()) = tokio::join!(
        client.call("model_server_start", start_args(&slow2, "llamacpp")),
        make_ready
    );
    let waited = json_text(&waited);
    assert_eq!(waited["server"]["state"], "running", "{waited}");
    assert_eq!(waited["provider"]["models"], json!(["tiny"]), "{waited}");
    json_text(
        &client
            .call("model_server_stop", json!({"id": waited["server"]["id"]}))
            .await,
    );

    // A server that fails at the start reports its exit and masked error output.
    let crash = fakes("crash", Some("crash"));
    let failed = client
        .call("model_server_start", start_args(&crash, "ollama"))
        .await;
    assert!(is_error(&failed), "{failed}");
    assert!(
        error_message(&failed).contains("ended before it listened"),
        "{failed}"
    );
    assert!(!failed.to_string().contains(SECRET), "{failed}");

    // A server that ends by itself is listed as exited.
    let short = fakes("short", Some("exit-soon"));
    let ending = json_text(
        &client
            .call("model_server_start", start_args(&short, "ollama"))
            .await,
    );
    let ending_id = ending["server"]["id"].as_u64().unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let listed = json_text(&client.call("model_servers", json!({})).await);
        let state = listed["servers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == json!(ending_id))
            .map(|s| s["state"].clone());
        if state == Some(json!("exited")) {
            break;
        }
        assert!(Instant::now() < until, "{listed}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    json_text(
        &client
            .call("model_server_stop", json!({"id": ending_id}))
            .await,
    );

    // Stop ends the process; an unknown id is refused.
    let stopped = json_text(&client.call("model_server_stop", json!({"id": id})).await);
    assert_eq!(stopped["stopped"]["state"], "exited");
    assert!(!alive(pid));
    let again = client.call("model_server_stop", json!({"id": id})).await;
    assert!(error_message(&again).contains("no server"), "{again}");

    // Quitting stops what Ferris IDEA started and leaves another server running.
    let foreign_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut foreign = Command::new(dir.join("ollama"))
        .arg("serve")
        .env("OLLAMA_HOST", format!("127.0.0.1:{foreign_port}"))
        .spawn()
        .unwrap();
    assert!(alive(llama_pid));
    assert!(ferris_idea_core::local_model_server::stop_all(Duration::from_secs(5)) >= 1);
    assert!(!alive(llama_pid));
    assert!(foreign.try_wait().unwrap().is_none());
    foreign.kill().unwrap();
    foreign.wait().unwrap();
    for d in [dir, crash, short, slow, slow2] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// SPEC-0350 v2 AK-7 with the real program, only where Ollama is installed: nothing is
/// downloaded, the models already in its store are listed (possibly none).
#[tokio::test]
async fn a_real_ollama_when_installed() {
    let _serial = SERIAL.lock().await;
    let (mut client, _) = connect_exact(&[Grant::Run], |s, _| s).await;
    let started = client
        .call(
            "model_server_start",
            json!({"kind": "ollama", "wait_seconds": 60, "dry_run": false}),
        )
        .await;
    if is_error(&started) && error_message(&started).contains("not on the PATH") {
        eprintln!("skipped: no ollama on PATH");
        return;
    }
    let started = json_text(&started);
    let server = &started["server"];
    assert_eq!(server["state"], "running", "{started}");
    assert_eq!(started["provider"]["kind"], "ollama", "{started}");
    let (id, pid) = (
        server["id"].as_u64().unwrap(),
        server["pid"].as_u64().unwrap(),
    );
    let stopped = json_text(&client.call("model_server_stop", json!({"id": id})).await);
    assert_eq!(stopped["stopped"]["state"], "exited");
    assert!(!alive(pid));
}
