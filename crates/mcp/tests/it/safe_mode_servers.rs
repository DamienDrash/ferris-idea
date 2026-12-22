//! `SPEC-0278` AK-14: over MCP a language server that can be made to run a program of the project
//! does not start in safe mode, the answer says why, and `language_servers` names only servers that
//! would start; trusting the project starts them. Stand-ins for the servers leave their name when
//! they are started. The test runs itself again in a process of its own, because safe mode is
//! switched on for the whole process and the servers are looked up on its `PATH`.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::protocol::connect_exact;

const CHILD: &str = "FERRIS_IDEA_TEST_SAFE_MODE_SERVERS";

/// A file per language, its server, and whether that one starts in safe mode.
const FILES: &[(&str, &str, bool)] = &[
    ("a.rs", "rust-analyzer", false),
    ("A.java", "jdtls", false),
    ("a.vue", "vue-language-server", false),
    ("a.svelte", "svelteserver", false),
    ("a.py", "basedpyright-langserver", false),
    ("a.rb", "solargraph", false),
    ("a.php", "phpactor", false),
    ("a.groovy", "groovy-language-server", false),
    ("a.c", "clangd", true),
    ("a.go", "gopls", true),
];

/// What was started since the last call.
fn taken(ran: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for e in std::fs::read_dir(ran).unwrap().flatten() {
        names.push(e.file_name().to_string_lossy().into_owned());
        let _ = std::fs::remove_file(e.path());
    }
    names.sort();
    names
}

#[tokio::test]
async fn servers_that_can_run_project_programs_wait_for_trust() {
    let Some(base) = std::env::var_os(CHILD).map(PathBuf::from) else {
        let base = std::env::temp_dir().join(format!("ferris-idea-mcp-ls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for dir in ["ran", "bin"] {
            std::fs::create_dir_all(base.join(dir)).unwrap();
        }
        for (_, server, _) in FILES {
            let file = base.join("bin").join(server);
            let mark = base.join("ran").join(server);
            std::fs::write(&file, format!("#!/bin/sh\n: > '{}'\n", mark.display())).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let name = "safe_mode_servers::servers_that_can_run_project_programs_wait_for_trust";
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture"])
            .env(CHILD, &base)
            .env("PATH", base.join("bin"))
            .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains("1 passed"),
            "{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let _ = std::fs::remove_dir_all(&base);
        return;
    };
    let ran = base.join("ran");
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    for (file, _, _) in FILES {
        std::fs::write(root.join(file), "x\n").unwrap();
    }
    ferris_idea_core::trust::enforce();
    for trusted in [false, true] {
        if trusted {
            ferris_idea_core::trust::trust_for_process(&root);
        }
        let servers = client.call("language_servers", json!({})).await.to_string();
        for (file, server, safe) in FILES {
            let said: Value = client
                .call(
                    "file_diagnostics",
                    json!({ "path": file, "timeout_seconds": 5 }),
                )
                .await;
            let started = taken(&ran);
            let expected = trusted || *safe;
            assert_eq!(
                started.contains(&(*server).to_owned()),
                expected,
                "{server}, trusted {trusted}: {started:?} {said}"
            );
            let refused = said
                .to_string()
                .contains(&format!("{server} is not started in safe mode: "));
            assert_eq!(refused, !expected, "{server}, trusted {trusted}: {said}");
            let selected = [
                format!("\"selected\":\"{server}\""),
                format!("\\\"selected\\\":\\\"{server}\\\""),
                format!("\\\"selected\\\": \\\"{server}\\\""),
            ];
            assert_eq!(
                selected.iter().any(|s| servers.contains(s)),
                expected,
                "{server}, trusted {trusted}: {servers}"
            );
        }
    }
}
