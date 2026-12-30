//! SPEC-0039 v11 AK-19 through MCP: looking for debug adapters runs nothing of a project.

use ferris_idea_core::Grant;
use ferris_idea_core::trust::TrustSettings;
use serde_json::json;

use super::protocol::{connect_custom, error_message, is_error, json_text, skip};

#[path = "../../../debugger/tests/planted/mod.rs"]
mod planted;

#[tokio::test]
async fn looking_for_debug_adapters_runs_nothing_of_the_project() {
    let Some(settings) = planted::project() else {
        if !planted::has_python() {
            skip("python3 is missing");
            return;
        }
        let folder = planted::folder("mcp-adapters");
        planted::run_in(
            &folder,
            "safe_mode_debug::looking_for_debug_adapters_runs_nothing_of_the_project",
            false,
        );
        std::fs::remove_dir_all(folder).unwrap();
        return;
    };
    let trust = TrustSettings::with_file(&settings.join("trusted-projects.toml"));
    let (mut client, root) = connect_custom(&[Grant::Debug], move |s, _| s.with_trust(trust)).await;
    let root = std::fs::canonicalize(root).unwrap();
    planted::plant(&root);
    // This process runs only this test.
    std::env::set_current_dir(&root).unwrap();
    let list = json_text(&client.call("debug_adapters", json!({})).await);
    assert!(list["adapters"].is_array(), "{list}");
    for (tool, args) in [
        (
            "debug_start",
            json!({"program": "src/app.py", "dry_run": false}),
        ),
        (
            "debug_attach",
            json!({"runtime": "python", "pid": std::process::id(), "dry_run": false}),
        ),
    ] {
        let answer = client.call(tool, args).await;
        assert!(is_error(&answer), "{tool}: {answer}");
        assert!(error_message(&answer).contains("afe mode"), "{answer}");
    }
    assert_eq!(planted::ran(&root), Vec::<String>::new());

    // A trusted project, while the current folder is still the other one. Whether debugpy is
    // installed decides the answer, not what ran.
    let (mut trusted, _root) = connect_custom(&[Grant::Debug], |s, _| s).await;
    trusted
        .call(
            "debug_start",
            json!({"program": "src/app.py", "dry_run": false, "wait_seconds": 5}),
        )
        .await;
    assert_eq!(planted::ran(&root), Vec::<String>::new());
}

/// SPEC-0054 v8 AK-9: `debug_start` takes debugpy from the project's own environment, names it
/// when debugpy is missing, and asks it nothing while the project is not trusted.
#[tokio::test]
async fn python_is_debugged_with_the_environment_of_the_project() {
    let start = || json!({"program": "src/app.py", "dry_run": false, "wait_seconds": 5});
    let folder = planted::folder("mcp-environment");
    let trust = TrustSettings::with_file(&folder.join("trusted-projects.toml"));
    let (mut client, root) = connect_custom(&[Grant::Debug], move |s, _| s.with_trust(trust)).await;
    planted::environment(&root);
    std::fs::write(root.join("has-debugpy"), "").unwrap();
    let answer = client.call("debug_start", start()).await;
    assert!(error_message(&answer).contains("afe mode"), "{answer}");
    client.call("debug_adapters", json!({})).await;
    assert_eq!(planted::asked(&root), Vec::<String>::new());

    let (mut client, root) = connect_custom(&[Grant::Debug], |s, _| s).await;
    let python = planted::environment(&root);
    std::fs::write(root.join("has-debugpy"), "").unwrap();
    // The environment's adapter is started; this one ends at once.
    assert!(is_error(&client.call("debug_start", start()).await));
    let asked = planted::asked(&root);
    assert_eq!(asked, ["-c import debugpy", "-m debugpy.adapter"]);

    std::fs::remove_file(root.join("has-debugpy")).unwrap();
    let answer = client.call("debug_start", start()).await;
    assert_eq!(planted::asked(&root), ["-c import debugpy"]);
    let on_path = ferris_idea_debugger::known_adapters();
    if on_path
        .iter()
        .any(|a| a.name == "debugpy" && a.command.is_none())
    {
        let python = std::fs::canonicalize(python.parent().unwrap())
            .unwrap()
            .join("python");
        let command = format!("{} -m pip install debugpy", python.display());
        assert!(error_message(&answer).contains(&command), "{answer}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}
