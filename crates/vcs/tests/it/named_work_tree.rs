//! A repository that keeps its files in another folder (`core.worktree`): every action that starts
//! the `git` program works on that repository, never on one `git` would find from the files' folder.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_vcs::{Repo, Side};

use crate::scratch::{commit_all, git, git_bytes, isolated, write};

const WAIT: Duration = Duration::from_secs(60);

/// Branches `main` and `topic`, which changed different files since they parted, and `clash`,
/// which changed the same line as `main`.
fn history(dir: &Path) {
    write(dir, "base.txt", "base\n");
    commit_all(dir, "base");
    for (branch, file, text) in [
        ("topic", "topic.txt", "topic\n"),
        ("clash", "base.txt", "clash\n"),
    ] {
        git(dir, &["checkout", "-q", "-b", branch, "main"]);
        write(dir, file, text);
        commit_all(dir, branch);
    }
    git(dir, &["checkout", "-q", "main"]);
    write(dir, "base.txt", "main\n");
    commit_all(dir, "main");
}

/// Lets `repo` keep its files in `files`.
fn move_files(repo: &Path, files: &Path) {
    std::fs::create_dir_all(files).unwrap();
    git(repo, &["config", "core.worktree", files.to_str().unwrap()]);
    git(repo, &["checkout", "-q", "-f", "main"]);
}

/// Another repository with the same branches, so that an action meant for the first one would
/// succeed in it.
fn other(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.name", "Other"]);
    git(dir, &["config", "user.email", "other@example.invalid"]);
    history(dir);
    write(dir, "base.txt", "changed in the other one\n");
    dir.to_owned()
}

/// Everything an action could change in the repository `dir`.
fn state(dir: &Path) -> (String, Vec<u8>, Vec<u8>, String) {
    let read = |file: &str| std::fs::read(dir.join(file)).unwrap();
    (
        git(dir, &["for-each-ref"]) + &git(dir, &["stash", "list"]),
        read(".git/HEAD"),
        read(".git/index"),
        String::from_utf8(read("base.txt")).unwrap(),
    )
}

/// Runs the actions on `repo`, whose files are in `files`.
fn act(repo: &Path, files: &Path) {
    let open = || Repo::discover(repo).unwrap();
    let text = |file: &str| std::fs::read_to_string(files.join(file)).unwrap();
    assert_eq!(open().workdir().unwrap().canonicalize().unwrap(), files);

    write(files, "base.txt", "unsaved work\n");
    let done = open().stash_push(Some("mine"), false).unwrap();
    assert!(done.ok, "{done:?}");
    assert_eq!(text("base.txt"), "main\n");
    assert_eq!(open().stashes().unwrap().len(), 1);
    let done = open().stash_apply(0, true).unwrap();
    assert!(done.ok, "{done:?}");
    assert_eq!(text("base.txt"), "unsaved work\n");
    git(repo, &["checkout", "-q", "--", "."]);

    let done = open().merge_stopping("topic").unwrap();
    assert!(done.ok, "{done:?}");
    assert_eq!(text("topic.txt"), "topic\n");
    git(repo, &["reset", "-q", "--hard", "HEAD~1"]);
    let done = open().rebase("topic").unwrap();
    assert!(done.ok, "{done:?}");
    assert_eq!(text("topic.txt"), "topic\n");
    let base = git(repo, &["merge-base", "main", "topic"]);
    assert_eq!(base, git(repo, &["rev-parse", "topic"]));

    // Two conflicts, resolved in both ways.
    for by_side in [true, false] {
        let done = open().merge_stopping("clash").unwrap();
        assert_eq!(done.conflicts, ["base.txt"]);
        if by_side {
            let side = Side::Theirs;
            assert!(open().resolve_conflict_with_side("base.txt", side).unwrap());
        } else {
            open().resolve_conflict("base.txt", "clash\n").unwrap();
        }
        assert_eq!(git(repo, &["ls-files", "-u"]), "");
        assert_eq!(text("base.txt"), "clash\n");
        assert!(open().abort_operation().unwrap().ok);
        assert_eq!(text("base.txt"), "main\n");
    }

    // A pull from a repository that is one commit ahead.
    let far = repo.with_file_name("far");
    git(repo, &["push", "-q", far.to_str().unwrap(), "main"]);
    git(repo, &["remote", "add", "origin", far.to_str().unwrap()]);
    git(repo, &["fetch", "-q", "origin"]);
    git(repo, &["branch", "-q", "-u", "origin/main"]);
    let tip = git(repo, &["rev-parse", "main"]);
    for rebase in [false, true] {
        git(repo, &["reset", "-q", "--hard", "HEAD~1"]);
        let pulled = if rebase {
            open().pull_rebase(false, WAIT).unwrap()
        } else {
            open().pull(false, WAIT).unwrap()
        };
        assert!(pulled.fetch.ok, "{pulled:?}");
        assert_eq!(git(repo, &["rev-parse", "main"]), tip, "{pulled:?}");
        assert_eq!(text("base.txt"), "main\n");
    }
}

fn far(home: &Path) {
    git(home, &["init", "-q", "--bare", "-b", "main", "far"]);
}

#[test]
fn an_action_leaves_the_repository_above_the_files_alone() {
    isolated(
        module_path!(),
        "an_action_leaves_the_repository_above_the_files_alone",
        |repo| {
            let home = repo.parent().unwrap();
            let above = other(&home.join("above"));
            let files = above.join("deep/files");
            far(home);
            history(repo);
            move_files(repo, &files);
            let before = state(&above);
            act(repo, &files);
            assert_eq!(state(&above), before);
        },
    );
}

#[test]
fn an_action_leaves_a_repository_beside_the_files_alone() {
    isolated(
        module_path!(),
        "an_action_leaves_a_repository_beside_the_files_alone",
        |repo| {
            let home = repo.parent().unwrap();
            far(home);
            history(repo);
            // The folder with the files has a `.git` of its own; what is outside of it stays the same.
            let files = home.join("files");
            move_files(repo, &files);
            git(&files, &["init", "-q", "-b", "main"]);
            git(&files, &["config", "user.name", "Other"]);
            git(&files, &["config", "user.email", "other@example.invalid"]);
            git(&files, &["commit", "-q", "--allow-empty", "-m", "other"]);
            let refs = |dir: &Path| git_bytes(dir, &["for-each-ref"]);
            let before = refs(&files);
            act(repo, &files);
            assert_eq!(refs(&files), before);
            assert_eq!(git(&files, &["ls-files"]), "");
        },
    );
}

#[test]
fn an_action_works_without_a_repository_around_the_files() {
    isolated(
        module_path!(),
        "an_action_works_without_a_repository_around_the_files",
        |repo| {
            let home = repo.parent().unwrap();
            let files = home.join("files");
            far(home);
            history(repo);
            move_files(repo, &files);
            act(repo, &files);
        },
    );
}

/// What the hook `pre-commit` of `repo` sees when `path` is committed in `at`: the variable that
/// names the repository, and the repository `git` finds.
#[cfg(unix)]
fn seen_by_a_hook(repo: &Path, at: &Path, path: &str) -> (String, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let out = repo.with_file_name("seen");
    let hooks = git(at, &["rev-parse", "--git-path", "hooks"]);
    let hook = at.join(hooks.trim()).join("pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    let text = format!(
        "#!/bin/sh\necho \"${{GIT_DIR-none}}\" > '{0}'\ngit rev-parse --absolute-git-dir >> '{0}'\n",
        out.display()
    );
    std::fs::write(&hook, text).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let done = Repo::discover(at).unwrap();
    let done = done.commit("by the test", &[path.to_owned()], false);
    done.unwrap();
    let seen = std::fs::read_to_string(&out).unwrap();
    let (named, found) = seen.trim_end().split_once('\n').unwrap();
    (named.to_owned(), PathBuf::from(found))
}

/// A hook inherits the name of the repository where `git` could not find it, as from `git` itself.
#[cfg(unix)]
#[test]
fn a_hook_finds_the_repository_of_its_commit() {
    isolated(
        module_path!(),
        "a_hook_finds_the_repository_of_its_commit",
        |repo| {
            let above = other(&repo.with_file_name("above"));
            let files = above.join("files");
            history(repo);
            move_files(repo, &files);
            let before = state(&above);
            write(&files, "base.txt", "committed\n");
            let (_, found) = seen_by_a_hook(repo, repo, "base.txt");
            assert_eq!(found, repo.join(".git"));
            assert_eq!(state(&above), before);
            assert_eq!(git(repo, &["show", "HEAD:base.txt"]), "committed\n");
        },
    );
}

/// Where `git` finds the repository by itself nothing is named, so a hook that works in another
/// repository goes on doing so.
#[cfg(unix)]
#[test]
fn a_repository_git_finds_by_itself_is_not_named() {
    isolated(
        module_path!(),
        "a_repository_git_finds_by_itself_is_not_named",
        |repo| {
            history(repo);
            let home = repo.parent().unwrap();
            write(repo, "base.txt", "plain\n");
            let plain = seen_by_a_hook(repo, repo, "base.txt");
            assert_eq!(plain, ("none".into(), repo.join(".git")));

            let linked = home.join("linked");
            let args = ["worktree", "add", "-q", linked.to_str().unwrap(), "topic"];
            git(repo, &args);
            write(&linked, "topic.txt", "linked\n");
            let seen = seen_by_a_hook(repo, &linked, "topic.txt");
            assert_eq!(seen, ("none".into(), repo.join(".git/worktrees/linked")));
            // The main repository keeping its files elsewhere says nothing about the linked one.
            move_files(repo, &home.join("files"));
            write(&linked, "topic.txt", "linked again\n");
            let seen = seen_by_a_hook(repo, &linked, "topic.txt");
            assert_eq!(seen, ("none".into(), repo.join(".git/worktrees/linked")));

            // A submodule names its working tree in `core.worktree` as well.
            let outer = other(&home.join("outer"));
            let add = ["submodule", "add", "-q", repo.to_str().unwrap(), "sub"];
            let allowed = [&["-c", "protocol.file.allow=always"][..], &add].concat();
            git(&outer, &allowed);
            let sub = outer.join("sub");
            git(&sub, &["config", "user.name", "Sub"]);
            git(&sub, &["config", "user.email", "sub@example.invalid"]);
            assert!(git(&sub, &["config", "core.worktree"]).contains("sub"));
            write(&sub, "base.txt", "in the submodule\n");
            let seen = seen_by_a_hook(repo, &sub, "base.txt");
            assert_eq!(seen, ("none".into(), outer.join(".git/modules/sub")));
        },
    );
}
