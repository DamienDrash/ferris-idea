//! SPEC-0389 AK-1, AK-4, AK-5 (discard), AK-18 through the tool `git_stage`. The tests run in processes of their
//! own that do not see the user's Git configuration.

use std::path::Path;

use serde_json::json;

use super::super::protocol::{connect_exact, error_message, is_error, json_text};
use super::with_editors;

#[allow(dead_code)]
#[path = "../../../../vcs/tests/it/scratch.rs"]
pub(super) mod scratch;

use scratch::{commit_all, git, isolated, write};

fn run(name: &str, body: impl Future<Output = ()>) {
    isolated(module_path!(), name, |_| {
        tokio::runtime::Runtime::new().unwrap().block_on(body);
    });
}

fn repository(root: &Path) {
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "Test Author"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    write(root, "a.txt", "1\n2\n3\n4\n");
    commit_all(root, "first");
    write(root, "a.txt", "1\nzwei\n3\n4\n5\n");
}

fn cached(root: &Path) -> String {
    git(root, &["diff", "--cached", "--numstat", "--", "a.txt"])
}

#[test]
fn an_agent_stages_and_unstages_single_lines() {
    run("an_agent_stages_and_unstages_single_lines", async {
        let (mut client, root, editors) = with_editors().await;
        repository(&root);
        let list = json_text(&client.call("git_stage", json!({"path": "a.txt"})).await);
        assert_eq!(
            (&list["state"], &list["changed_lines"]),
            (&json!("none"), &json!(3))
        );
        assert_eq!(
            list["unstaged"][1],
            json!({"side": "new", "line": 2, "block": 0, "text": "zwei"})
        );
        let mut args = json!({"path": "a.txt", "action": "stage", "version": list["version"],
            "lines": [{"side": "old", "line": 2}, {"side": "new", "line": 2}]});
        // A dry run by default.
        let dry = json_text(&client.call("git_stage", args.clone()).await);
        assert_eq!(
            (&dry["dry_run"], cached(&root).as_str()),
            (&json!(true), "")
        );
        args["dry_run"] = json!(false);
        let done = json_text(&client.call("git_stage", args.clone()).await);
        assert_eq!(
            (&done["file"]["state"], &done["file"]["staged_lines"]),
            (&json!("partly"), &json!(2))
        );
        assert_eq!(cached(&root), "1\t1\ta.txt\n");
        let status = json_text(&client.call("git_status", json!({})).await);
        let row = status
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == "a.txt");
        assert_eq!(row.unwrap()["staged_state"], "partly", "{status}");

        // The same call again names lines of a state that is gone.
        let again = client.call("git_stage", args).await;
        assert!(error_message(&again).contains("changed since"), "{again}");
        let missing =
            json!({"path": "a.txt", "action": "stage", "lines": [{"side": "new", "line": 5}]});
        let missing = client.call("git_stage", missing).await;
        assert!(error_message(&missing).contains("version"), "{missing}");

        // Unsaved edits: the editor shows other lines than the disk.
        let file = root.join("a.txt");
        editors.open(&file);
        editors.type_at_end(&file, "6\n");
        let whole = json!({"path": "a.txt", "action": "unstage", "dry_run": false});
        let refused = client.call("git_stage", whole.clone()).await;
        assert!(
            error_message(&refused).contains("unsaved changes"),
            "{refused}"
        );
        assert_eq!(cached(&root), "1\t1\ta.txt\n");
        assert!(editors.undo(&file));
        let done = json_text(&client.call("git_stage", whole).await);
        assert_eq!(
            (&done["file"]["state"], cached(&root).as_str()),
            (&json!("none"), "")
        );
        for path in ["../a.txt", "/etc/hosts"] {
            assert!(is_error(
                &client.call("git_stage", json!({"path": path})).await
            ));
        }
    });
}

#[test]
fn staging_needs_the_right_reading_does_not() {
    run("staging_needs_the_right_reading_does_not", async {
        let (mut client, root) = connect_exact(&[], |server, _| server).await;
        repository(&root);
        let list = client.call("git_stage", json!({"path": "a.txt"})).await;
        assert!(!is_error(&list), "{list}");
        for action in ["stage", "unstage", "discard"] {
            let call = json!({"path": "a.txt", "action": action, "dry_run": false,
                "version": json_text(&list)["version"], "lines": [{"side": "new", "line": 5}]});
            let refused = client.call("git_stage", call).await;
            assert!(error_message(&refused).contains("vcs-write"), "{refused}");
        }
        assert_eq!(cached(&root), "");
        assert_eq!(
            std::fs::read_to_string(root.join("a.txt")).unwrap(),
            "1\nzwei\n3\n4\n5\n"
        );
        // Lines of a file that commonly holds secrets are its content (SPEC-0053 behaviour 10).
        write(&root, ".env", "TOKEN=1\n");
        commit_all(&root, "env");
        write(&root, ".env", "TOKEN=2\n");
        let secret = client.call("git_stage", json!({"path": ".env"})).await;
        assert!(error_message(&secret).contains("secret-read"), "{secret}");
    });
}

/// Behaviour 17: a dry run names the lines; the change goes through the open editor as one undo
/// step or straight to the disk, and `git_undo` brings the lines back either way.
#[test]
fn an_agent_discards_single_lines_and_brings_them_back() {
    run(
        "an_agent_discards_single_lines_and_brings_them_back",
        async {
            let (mut client, root, editors) = with_editors().await;
            repository(&root);
            let file = root.join("a.txt");
            let disk = || std::fs::read_to_string(&file).unwrap();
            let (typed, kept) = ("1\nzwei\n3\n4\n5\n", "1\nzwei\n3\n4\n");
            for open in [false, true] {
                if open {
                    editors.open(&file);
                }
                let list = json_text(&client.call("git_stage", json!({"path": "a.txt"})).await);
                let mut args = json!({"path": "a.txt", "action": "discard",
                "version": list["version"], "lines": [{"side": "new", "line": 5}]});
                let dry = json_text(&client.call("git_stage", args.clone()).await);
                assert_eq!(
                    (&dry["dry_run"], &dry["path"], &dry["count"]),
                    (&json!(true), &json!("a.txt"), &json!(1))
                );
                assert_eq!(dry["discarded"][0]["text"], "5");
                assert_eq!(disk(), typed);
                args["dry_run"] = json!(false);

                if open {
                    // Unsaved edits: the editor shows other lines than the disk.
                    editors.type_at_end(&file, "6\n");
                    let refused = client.call("git_stage", args.clone()).await;
                    assert!(
                        error_message(&refused).contains("unsaved changes"),
                        "{refused}"
                    );
                    assert_eq!(disk(), typed);
                    assert!(editors.undo(&file));
                }
                let done = json_text(&client.call("git_stage", args.clone()).await);
                assert_eq!(done["count"], 1, "{done}");
                assert_eq!(disk(), kept);
                if open {
                    assert_eq!(editors.text(&file), kept);
                }
                // The numbers belong to the state before.
                let again = client.call("git_stage", args).await;
                assert!(error_message(&again).contains("changed since"), "{again}");

                let undo = json!({"action": "undo", "entry": done["entry"], "dry_run": false});
                if open {
                    editors.type_at_end(&file, "6\n");
                    let refused = client.call("git_undo", undo.clone()).await;
                    assert!(
                        error_message(&refused).contains("unsaved changes"),
                        "{refused}"
                    );
                    assert!(editors.undo(&file));
                    // The discard is one step of the editor.
                    assert!(editors.undo(&file));
                    assert_eq!(editors.text(&file), typed);
                } else {
                    json_text(&client.call("git_undo", undo).await);
                    assert_eq!(disk(), typed);
                }
            }
            for missing in [
                json!({"path": "a.txt", "action": "discard"}),
                json!({"path": "a.txt", "action": "discard", "lines": [{"side": "new", "line": 5}]}),
            ] {
                let refused = client.call("git_stage", missing).await;
                assert!(error_message(&refused).contains("version"), "{refused}");
            }
        },
    );
}
