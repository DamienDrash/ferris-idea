//! SPEC-0138 AK-16 and AK-17: over plain http nothing goes to another computer, on any way that
//! uses the key, and a redirect never takes the key along. Made-up keys and servers of the test's
//! own on the loopback address only.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ferris_idea_ai::providers::{KeySource, Kind, Provider, provider_models};
use ferris_idea_ai::{chat, chat_stream, inline_completion, key_ref, list_models};
use ferris_idea_core::{AiSettings, CompletionApi};
use ferris_idea_database::{MemoryStore, Secret, SecretStore};

const KEY: &str = "sk-made-up-0123456789";

/// A server on the loopback address that notes what it receives and answers with `head`; its port and the notes.
fn recorder(head: &str) -> (u16, Arc<Mutex<Vec<String>>>) {
    let head = head.to_owned();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let (mut text, mut length) = (String::new(), 0);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap_or(0);
                }
                text.push_str(&line);
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);
            text.push_str(&String::from_utf8_lossy(&body));
            log.lock().unwrap().push(text);
            let _ = write!(
                reader.into_inner(),
                "{head}Content-Length: 2\r\nConnection: close\r\n\r\n{{}}"
            );
        }
    });
    (port, seen)
}

fn on(endpoint: &str) -> AiSettings {
    AiSettings {
        enabled: true,
        endpoint: endpoint.into(),
        model: "m".into(),
        ..Default::default()
    }
}

/// Every way that asks an endpoint, with its name and what it answered.
fn every_way(endpoint: &str, key: Option<&str>) -> Vec<(&'static str, String)> {
    let said = |r: Result<String, _>| match r {
        Ok(text) => format!("answered: {text}"),
        Err::<_, ferris_idea_ai::AiError>(e) => e.to_string(),
    };
    let s = on(endpoint);
    let mut own = on("https://api.example.invalid/v1");
    own.completion_endpoint = endpoint.into();
    let mut fim = own.clone();
    fim.completion_api = CompletionApi::Fim;
    let store = MemoryStore::default();
    if let Some(k) = key {
        store
            .set(&key_ref(endpoint).unwrap(), &Secret::new(k))
            .unwrap();
    }
    let registered = Provider {
        id: "p".into(),
        kind: Kind::Openai,
        endpoint: endpoint.into(),
        key: KeySource::Keychain,
        models: Vec::new(),
        enabled: true,
    };
    let names = |r: Result<Vec<String>, _>| said(r.map(|m| m.join(",")));
    vec![
        ("chat", said(chat(&s, key, &[]))),
        ("stream", said(chat_stream(&s, key, &[], &mut |_| true))),
        (
            "completion",
            said(inline_completion(&own, key, "rust", "let a", ";")),
        ),
        (
            "fill in the middle",
            said(inline_completion(&fim, key, "rust", "let a", ";")),
        ),
        ("models", names(list_models(endpoint, key))),
        (
            "registered provider",
            names(provider_models(&registered, &store)),
        ),
    ]
}

/// AK-16: an http address that is not this computer by its own text gets nothing, with a key or
/// without. `127.1` only resolves to the loopback address, so the server would be reached.
#[test]
fn nothing_goes_over_plain_http_to_another_address() {
    let (port, seen) = recorder("HTTP/1.1 200 OK\r\n");
    let address = format!("http://127.1:{port}");
    let mut wrong = Vec::new();
    for key in [Some(KEY), None] {
        for (way, said) in every_way(&format!("{address}/v1"), key) {
            if !said.contains(&address) || !said.contains("use https") {
                wrong.push(format!("{way}: {said}"));
            }
        }
    }
    let seen = seen.lock().unwrap();
    assert!(seen.is_empty(), "sent over http:\n{}", seen.join("\n---\n"));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// AK-16: this computer keeps working over http, with the key.
#[test]
fn this_computer_is_asked_over_http() {
    let (port, seen) = recorder("HTTP/1.1 200 OK\r\n");
    let ways = every_way(&format!("http://127.0.0.1:{port}/v1"), Some(KEY)).len();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), ways);
    assert!(seen.iter().all(|s| s.contains(KEY)));
}

/// AK-17: a redirect to another address is not followed on any way.
#[test]
fn a_redirect_never_takes_the_key_along() {
    let (target, reached) = recorder("HTTP/1.1 200 OK\r\n");
    for status in [302, 307, 308] {
        let head =
            format!("HTTP/1.1 {status} Moved\r\nLocation: http://localhost:{target}/v1/x\r\n");
        let (port, seen) = recorder(&head);
        let ways = every_way(&format!("http://127.0.0.1:{port}/v1"), Some(KEY)).len();
        assert_eq!(seen.lock().unwrap().len(), ways, "{status}: each way asked");
    }
    assert!(
        reached.lock().unwrap().is_empty(),
        "a redirect was followed"
    );
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for p in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// AK-18: only `endpoint_request.rs` sends to an endpoint. No other file of this crate sends an
/// HTTP request, and no file of another crate that reads the key names a header that carries one.
#[test]
fn every_request_with_the_key_goes_through_the_one_check() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for c in std::fs::read_dir(crates).unwrap().flatten() {
        if c.path().join("src").is_dir() {
            rust_files(&c.path().join("src"), &mut files);
        }
    }
    let own = crates.join("ai/src");
    let gate = own.join("endpoint_request.rs");
    assert!(files.contains(&gate), "the one place exists");
    let sends = ["resolvedrequest", "send_", "http::send", "tcpstream"];
    let headers = ["authorization", "bearer ", "x-api-key"];
    let (mut readers, mut around) = (0, Vec::new());
    for f in files.iter().filter(|f| **f != gate) {
        let code = std::fs::read_to_string(f).unwrap().to_lowercase();
        let looked_for: &[&str] = if f.starts_with(&own) {
            &sends
        } else if ["stored_key(", "completion_key("]
            .iter()
            .any(|r| code.contains(&format!("ferris_idea_ai::{r}")))
        {
            readers += 1;
            &headers
        } else {
            continue;
        };
        let found = looked_for.iter().filter(|s| code.contains(**s));
        around.extend(found.map(|s| format!("{}: {s}", f.display())));
    }
    assert!(readers >= 4, "the files that read the key: {readers}");
    assert!(around.is_empty(), "{around:#?}");
}
