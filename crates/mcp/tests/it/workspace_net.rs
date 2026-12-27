//! SPEC-0387 AK-13: `workspace_network_check`, `preview_host`, `server_previews` and `plugin_allowlist` answer as the
//! gateway, the preview domain and the plugin policy decide, and change nothing.

use std::path::Path;

use serde_json::json;

use super::protocol::{connect_exact, error_message, json_text};

#[tokio::test]
async fn workspace_network_check_decides_as_the_gateway() {
    let (mut client, _root) = connect_exact(&[], |s, _| s).await;
    let mut check = async |allow: serde_json::Value, dest: &str| {
        json_text(
            &client
                .call(
                    "workspace_network_check",
                    json!({"egress_allow": allow, "destination": dest}),
                )
                .await,
        )
    };
    let none = check(json!([]), "crates.io:443").await;
    assert_eq!(none["default"], "deny");
    assert_eq!(none["destination"]["allowed"], false, "{none}");
    let ok = check(json!(["crates.io:443"]), "Crates.io:443").await;
    assert_eq!(ok["entries"][0]["valid"], true, "{ok}");
    assert_eq!(ok["rules"], json!(["crates.io:443"]));
    assert_eq!(ok["destination"]["allowed"], true, "{ok}");
    for other in ["static.crates.io:443", "crates.io:80"] {
        let no = check(json!(["crates.io:443"]), other).await;
        assert_eq!(no["destination"]["reason"], "not in the allowlist", "{no}");
    }
    // An entry that names a metadata address gives no rule, also when it is written as an
    // IPv4-mapped address, and the destination stays refused.
    for metadata in [
        "169.254.169.254:80",
        "[fd00:ec2::254]:80",
        "[::ffff:169.254.169.254]:80",
        "metadata.google.internal:80",
    ] {
        let m = check(json!([metadata]), metadata).await;
        assert_eq!(m["entries"][0]["metadata"], true, "{m}");
        assert_eq!(m["entries"][0]["valid"], false, "{m}");
        assert_eq!(m["rules"], json!([]), "{m}");
        assert_eq!(m["destination"]["allowed"], false, "{m}");
    }
    let bad = check(json!(["*.example.com:443", "127.0.0.1:80"]), "x").await;
    assert_eq!(bad["entries"][0]["valid"], false, "{bad}");
    assert_eq!(bad["entries"][1]["valid"], false, "{bad}");
    assert_eq!(bad["entries"][1]["metadata"], false, "{bad}");
    assert_eq!(bad["destination"]["reason"], "not host:port", "{bad}");
}

#[tokio::test]
async fn preview_host_builds_and_reads_hosts_of_a_separate_domain() {
    let (mut client, _root) = connect_exact(&[], |s, _| s).await;
    let mut ask =
        async |args: serde_json::Value| json_text(&client.call("preview_host", args).await);
    let host = "p3000-k3x9q2m7ab.ferris-preview.net";
    let built = ask(json!({
        "preview_domain": "ferris-preview.net", "ide_host": "ide.example.org",
        "workspace": "k3x9q2m7ab", "port": 3000, "host": host,
    }))
    .await;
    assert_eq!(built["valid"], true, "{built}");
    assert_eq!(built["host"], host);
    assert_eq!(
        built["preview"],
        json!({"workspace": "k3x9q2m7ab", "port": 3000})
    );
    let near =
        ask(json!({"preview_domain": "preview.example.org", "ide_host": "ide.example.org"})).await;
    assert_eq!(near["valid"], false, "{near}");
    assert!(near["problem"].is_string(), "{near}");
    let bad = ask(json!({
        "preview_domain": "ferris-preview.net", "ide_host": "ide.example.org",
        "workspace": "no", "port": 3000,
    }))
    .await;
    assert_eq!(bad["valid"], false, "{bad}");
    let alone = ask(json!({
        "preview_domain": "ferris-preview.net", "ide_host": "ide.example.org", "port": 3000,
    }))
    .await;
    assert_eq!(alone["valid"], false, "{alone}");
}

/// Writes the allowlist as its owner's file: one that others can change would be refused.
fn write_list(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
}

/// The files below `dir` with their contents.
fn tree(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(tree(&p));
        } else {
            out.push((p.clone(), std::fs::read(&p).unwrap()));
        }
    }
    out.sort();
    out
}

/// A server's control socket answers one line; the tool asks for the previews and for nothing else,
/// and only with the `ssh` right.
#[cfg(unix)]
#[tokio::test]
async fn server_previews_reads_them_from_the_control_socket() {
    use std::io::{BufRead, BufReader, Write};
    let dir = std::env::temp_dir().join(format!("fi-previews-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let run = json!({"run_folder": dir});
    let (mut client, _) = connect_exact(&[], |s, _| s).await;
    let refused = client.call("server_previews", run.clone()).await;
    assert!(error_message(&refused).contains("`ssh` right"), "{refused}");

    let (mut client, _) = connect_exact(&[ferris_idea_core::Grant::Ssh], |s, _| s).await;
    let none = client.call("server_previews", run.clone()).await;
    assert!(error_message(&none).contains("no running"), "{none}");

    let path = ferris_idea_session::control::socket_path(&dir, 8443);
    let listener = std::os::unix::net::UnixListener::bind(path).unwrap();
    let port = json!({"project": "shop", "port": 3000, "by": "Ada", "visibility": "private",
        "host": "p3000-k3x9q2m7ab.ferris-preview.net"});
    let shown = json!({"ok": true, "on": true, "previews": [port.clone()]});
    let server = std::thread::spawn(move || {
        let answers = [shown, json!({"ok": false, "error": "unknown command"})];
        answers.map(|answer| {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            writeln!(stream, "{answer}").unwrap();
            line
        })
    });
    let got = json_text(&client.call("server_previews", run.clone()).await);
    assert_eq!(got, json!({"on": true, "previews": [port]}));
    let old = client.call("server_previews", run).await;
    assert!(error_message(&old).contains("does not show"), "{old}");
    for line in server.join().unwrap() {
        assert_eq!(line, "{\"previews\":true}\n");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn plugin_allowlist_shows_pins_and_moves_nothing() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let plugins = root.join(".test-plugins");
    std::fs::create_dir_all(plugins.join("quarantine")).unwrap();
    let open = json_text(&client.call("plugin_allowlist", json!({})).await);
    assert_eq!(open["policy"]["mode"], "open", "{open}");

    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/plugins/status.wasm");
    let bytes = std::fs::read(&sample).unwrap();
    std::fs::write(plugins.join("sample.wasm"), &bytes).unwrap();
    let list = root.join("plugin-allowlist.json");
    let shown = json_text(&client.call("plugins", json!({})).await);
    let (name, version) = (
        shown["plugins"][0]["name"].as_str().unwrap(),
        shown["plugins"][0]["version"].as_str().unwrap(),
    );
    let pin = |sha: String| json!([{"name": name, "version": version, "sha256": sha}]).to_string();

    // Pinned with another hash: shown as not admitted, and the file stays where it is.
    write_list(&list, &pin("0".repeat(64)));
    let before = tree(&plugins);
    let no = json_text(&client.call("plugin_allowlist", json!({})).await);
    assert_eq!(no["policy"]["mode"], "allowlist", "{no}");
    assert_eq!(no["plugins"][0]["admitted"], false, "{no}");
    assert!(
        no["plugins"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("differs from its pinned SHA-256"),
        "{no}"
    );
    assert_eq!(no["quarantine"], json!([]), "{no}");
    assert_eq!(tree(&plugins), before);

    write_list(&list, &pin(ferris_idea_core::sha256_hex(&bytes)));
    let yes = json_text(&client.call("plugin_allowlist", json!({})).await);
    assert_eq!(yes["plugins"][0]["admitted"], true, "{yes}");
}
