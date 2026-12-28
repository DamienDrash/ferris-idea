//! `SPEC-0220` v8 behaviour 9 (AK-16): a Git tool that changes the working tree as a whole refuses while
//! text of the repository is not saved, and names every such file.

use std::path::Path;

use ferris_idea_core::Grant;
use serde_json::json;

use super::super::protocol::{error_message, is_error, json_text};
use super::git_stage::scratch::{commit_all, git, isolated, write};
use super::with_editors_granted;

fn state(root: &Path) -> [String; 3] {
    let stash = git(root, &["stash", "list"]);
    let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
    [
        git(root, &["log", "--all", "--format=%H %D"]) + &stash,
        read("a.txt"),
        read("p/b.txt"),
    ]
}

#[test]
fn git_tools_of_the_whole_tree_name_every_unsaved_file() {
    isolated(
        module_path!(),
        "git_tools_of_the_whole_tree_name_every_unsaved_file",
        |_| {
            tokio::runtime::Runtime::new()
                .unwrap()
                .block_on(refused_by_every_tool());
        },
    );
}

async fn refused_by_every_tool() {
    // With every right the tools ask for: the unsaved text alone holds them back.
    let grants = [Grant::VcsHistory, Grant::Remote];
    let (mut client, root, editors) = with_editors_granted(&grants).await;
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.name", "Test Author"]);
    git(&root, &["config", "user.email", "test@example.invalid"]);
    write(&root, "a.txt", "1\n2\n3\n");
    write(&root, "p/b.txt", "b\n");
    commit_all(&root, "first");
    git(&root, &["checkout", "-q", "-b", "other"]);
    write(&root, "a.txt", "1\n2\ndrei\n");
    commit_all(&root, "other");
    git(&root, &["checkout", "-q", "main"]);
    let files = [root.join("a.txt"), root.join("p/b.txt")];
    for file in &files {
        editors.open(file);
        editors.type_at_end(file, "typed\n");
    }
    let before = state(&root);
    let commit = |action: &str, commit: &str| json!({"commit": commit, "action": action, "mode": "hard", "dry_run": false});
    let calls = [
        ("git_merge", json!({"source": "other", "dry_run": false})),
        (
            "git_merge",
            json!({"source": "other", "dry_run": false, "smart": true}),
        ),
        ("git_rebase", json!({"onto": "other", "dry_run": false})),
        ("git_cherry_pick", json!({"rev": "other", "dry_run": false})),
        ("git_commit_action", commit("cherry-pick", "other")),
        ("git_commit_action", commit("reset", "other")),
        ("git_commit_action", commit("revert", "main")),
        ("git_commit_action", commit("drop", "main")),
        ("git_rebase", json!({"action": "continue"})),
        ("git_stash", json!({"action": "push"})),
        ("git_stash", json!({"action": "pop"})),
        ("git_pull", json!({"dry_run": false})),
        ("git_pull", json!({"dry_run": false, "rebase": true})),
        ("git_pull", json!({"dry_run": false, "reset": true})),
        (
            "git_switch_branch",
            json!({"name": "other", "dry_run": false}),
        ),
        (
            "git_branch_action",
            json!({"action": "checkout_and_rebase", "name": "other", "dry_run": false}),
        ),
    ];
    for (tool, args) in calls {
        let refused = client.call(tool, args.clone()).await;
        assert!(is_error(&refused), "{tool} {args}: {refused}");
        let message = error_message(&refused);
        let named = "a.txt, p/b.txt have unsaved changes in an editor: save them first";
        assert!(message.contains(named), "{tool} {args}: {message}");
        assert_eq!(state(&root), before, "{tool} {args}");
    }
    // A repository above the workspace: its other files count, named without their folder.
    let above = root.with_extension("above.txt");
    std::fs::write(&above, "above\n").unwrap();
    editors.open(&above);
    editors.type_at_end(&above, "typed\n");
    let parent = root.parent().unwrap().to_str().unwrap();
    git(&root, &["config", "core.worktree", parent]);
    let refused = client
        .call("git_merge", json!({"source": "other", "dry_run": false}))
        .await;
    git(&root, &["config", "--unset", "core.worktree"]);
    std::fs::remove_file(&above).unwrap();
    let name = above.file_name().unwrap().to_str().unwrap();
    let message = error_message(&refused);
    assert!(message.contains(&format!("…/{name}")), "{message}");
    assert_eq!(state(&root), before);
    for file in &files {
        assert!(editors.text(file).ends_with("typed\n"));
        assert!(editors.undo(file));
    }
    let merged = client
        .call("git_merge", json!({"source": "other", "dry_run": false}))
        .await;
    assert_eq!(json_text(&merged)["merged"], true, "{merged}");
}
