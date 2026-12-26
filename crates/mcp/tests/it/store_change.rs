//! `SPEC-0310` AK-19: `change_store_value` over the protocol, against a small Redis of the test's
//! own that knows string keys without expiry. The real servers are in `ferris-idea-nosql`'s
//! `live.rs`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::protocol::{connect_exact, error_message, is_error, json_text};

type Keys = Arc<Mutex<HashMap<String, String>>>;

/// One command: an array of bulk strings.
fn command(from: &mut BufReader<TcpStream>) -> Option<Vec<String>> {
    let mut number = |mark: char| -> Option<usize> {
        let mut line = String::new();
        from.read_line(&mut line).ok()?;
        line.trim().strip_prefix(mark)?.parse().ok()
    };
    let count = number('*')?;
    let mut parts = Vec::new();
    for _ in 0..count {
        let mut line = String::new();
        from.read_line(&mut line).ok()?;
        let len: usize = line.trim().strip_prefix('$')?.parse().ok()?;
        let mut bytes = vec![0; len + 2];
        from.read_exact(&mut bytes).ok()?;
        parts.push(String::from_utf8_lossy(&bytes[..len]).into_owned());
    }
    Some(parts)
}

fn answer(parts: &[String], keys: &Keys) -> String {
    let mut keys = keys.lock().unwrap();
    let value = parts.get(1).and_then(|k| keys.get(k)).cloned();
    match parts[0].to_uppercase().as_str() {
        "PING" => "+PONG\r\n".into(),
        "TYPE" => format!("+{}\r\n", value.map_or("none", |_| "string")),
        "PTTL" => format!(":{}\r\n", value.map_or(-2, |_| -1)),
        "STRLEN" => format!(":{}\r\n", value.map_or(0, |v| v.len())),
        "GET" => value.map_or("$-1\r\n".into(), |v| format!("${}\r\n{v}\r\n", v.len())),
        "SET" => {
            keys.insert(parts[1].clone(), parts[2].clone());
            "+OK\r\n".into()
        }
        _ => "+OK\r\n".into(),
    }
}

fn serve(stream: TcpStream, keys: &Keys) {
    let mut out = stream.try_clone().unwrap();
    let mut from = BufReader::new(stream);
    let mut queued: Option<Vec<Vec<String>>> = None;
    while let Some(parts) = command(&mut from) {
        let name = parts[0].to_uppercase();
        let reply = match (name.as_str(), &mut queued) {
            ("MULTI", _) => {
                queued = Some(Vec::new());
                "+OK\r\n".into()
            }
            ("EXEC", _) => {
                let all = queued.take().unwrap_or_default();
                let replies: String = all.iter().map(|c| answer(c, keys)).collect();
                format!("*{}\r\n{replies}", all.len())
            }
            (_, Some(waiting)) => {
                waiting.push(parts);
                "+QUEUED\r\n".into()
            }
            _ => answer(&parts, keys),
        };
        if out.write_all(reply.as_bytes()).is_err() {
            return;
        }
    }
}

/// A Redis with these keys; the port it listens on.
fn redis(keys: &Keys) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let keys = keys.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let keys = keys.clone();
            std::thread::spawn(move || serve(stream, &keys));
        }
    });
    port
}

#[tokio::test]
async fn a_store_value_changes_only_with_right_apply_and_the_digest_of_now() {
    let keys: Keys = Arc::default();
    let value = || keys.lock().unwrap().get("greeting").cloned().unwrap();
    keys.lock()
        .unwrap()
        .insert("greeting".into(), "hello".into());
    let port = redis(&keys);
    let (mut client, root) = connect_exact(&[ferris_idea_core::Grant::Write], |s, _| s).await;
    let url = format!("redis://127.0.0.1:{port}/0");
    let saved = json!({"name": "Cache", "url": url, "dry_run": false});
    let saved = client.call("save_store", saved).await;
    assert!(!is_error(&saved), "{saved}");
    let set =
        json!({"store": "cache", "key": "greeting", "action": "set", "value": "secret words"});

    // Without the right, also for the preview.
    let refused = client.call("change_store_value", set.clone()).await;
    let message = error_message(&refused);
    assert!(
        message.contains("`modify-data` cannot be given"),
        "{message}"
    );

    let file = root.join(".ferris-idea/stores.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let ai = |rights: &str| format!("{text}ai = [{rights}]\n");
    // Changing without reading is not enough: the preview shows the old value.
    std::fs::write(&file, ai("\"modify-data\"")).unwrap();
    let refused = client.call("change_store_value", set.clone()).await;
    let message = error_message(&refused);
    assert!(message.contains("`read-data` cannot be given"), "{message}");
    std::fs::write(&file, ai("\"read-data\", \"modify-data\"")).unwrap();

    // Without `apply`: words, command, digest, and nothing written.
    let shown = json_text(&client.call("change_store_value", set.clone()).await);
    assert_eq!(shown["applied"], false, "{shown}");
    assert_eq!(shown["database"], "0");
    let words = shown["words"].to_string();
    assert!(
        words.contains("hello") && words.contains("secret words"),
        "{words}"
    );
    let command = shown["command"].as_str().unwrap();
    assert!(
        command.starts_with("SET greeting \"secret words\""),
        "{command}"
    );
    assert_eq!(shown["digest"].as_str().unwrap().len(), 64);
    assert_eq!(value(), "hello");

    let mut apply = set.clone();
    apply["apply"] = json!(true);
    let refused = client.call("change_store_value", apply.clone()).await;
    assert!(
        error_message(&refused).contains("needs the `digest`"),
        "{refused}"
    );

    // The digest of an older value does not overwrite somebody else's change.
    keys.lock()
        .unwrap()
        .insert("greeting".into(), "theirs".into());
    apply["digest"] = shown["digest"].clone();
    let refused = client.call("change_store_value", apply.clone()).await;
    assert!(
        error_message(&refused).contains("somebody changed it"),
        "{refused}"
    );
    assert_eq!(value(), "theirs");

    let shown = json_text(&client.call("change_store_value", set.clone()).await);
    apply["digest"] = shown["digest"].clone();
    let written = json_text(&client.call("change_store_value", apply.clone()).await);
    assert_eq!(written["applied"], true, "{written}");
    assert_eq!(value(), "secret words");

    for (wrong, why) in [
        (
            json!({"store": "cache", "key": "none", "action": "delete"}),
            "does not exist",
        ),
        (
            json!({"store": "cache", "action": "delete"}),
            "`collection` and `id`",
        ),
        (
            json!({"store": "cache", "key": "greeting", "action": "delete", "value": "x"}),
            "neither",
        ),
        (
            json!({"store": "cache", "collection": "c", "id": "1", "action": "set", "at": "n", "value": "1"}),
            "no documents",
        ),
    ] {
        let refused = client.call("change_store_value", wrong).await;
        assert!(error_message(&refused).contains(why), "{refused} / {why}");
    }

    // A read-only store refuses, whatever is granted.
    std::fs::write(
        &file,
        format!("{}read_only = true\n", ai("\"read-data\", \"modify-data\"")),
    )
    .unwrap();
    let refused = client.call("change_store_value", set).await;
    let message = error_message(&refused);
    assert!(message.contains("read-only"), "{message}");
    assert_eq!(value(), "secret words");

    // The log tells previews from writes and holds no value.
    let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
    assert!(
        !log.contains("secret words") && !log.contains("theirs"),
        "{log}"
    );
    let writes = log
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .filter(|l| l["tool"] == "change_store_value" && l["result"] == "ok")
        .filter(|l| l["dry_run"] == false)
        .count();
    assert_eq!(writes, 1, "{log}");
}
