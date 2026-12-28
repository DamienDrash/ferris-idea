//! SPEC-0231 AK-1 – AK-3, SPEC-0036 v2 AK-7, SPEC-0106 v2 AK-7: smart checkout and merge, merge that stops, skip.

use std::path::{Path, PathBuf};
use std::process::Command;

use ferris_idea_vcs::{Act, HERE, Operation, Repo, ResetMode, SwitchTo};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// A repository with `readme.txt` committed on `main`.
fn repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-smart-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.name", "Test Author"]);
    git(&dir, &["config", "user.email", "test@example.invalid"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    write(&dir, "readme.txt", "one\n");
    commit(&dir, "first");
    dir
}

fn write(dir: &Path, file: &str, text: &str) {
    std::fs::write(dir.join(file), text).unwrap();
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}

fn read(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap()
}

/// `main` with `readme.txt` = `one`; `other` changes `notes.txt`'s first line.
fn branches(tag: &str) -> PathBuf {
    let dir = repo(tag);
    write(&dir, "notes.txt", "a\nb\nc\nd\ne\n");
    commit(&dir, "notes");
    git(&dir, &["checkout", "-q", "-b", "other"]);
    write(&dir, "notes.txt", "A\nb\nc\nd\ne\n");
    commit(&dir, "upper a");
    git(&dir, &["checkout", "-q", "main"]);
    dir
}

#[test]
fn smart_checkout_puts_changes_aside_and_back() {
    let dir = branches("checkout");
    let r = Repo::discover(&dir).unwrap();
    write(&dir, "notes.txt", "a\nb\nc\nd\nE\n");
    write(&dir, "new.txt", "untracked\n");
    assert!(
        r.checkout("other", false).is_err(),
        "plain checkout refuses"
    );
    let done = r.smart_checkout("other", false).unwrap();
    assert_eq!(done.result.branch, "other");
    let stash = done.stash.unwrap();
    assert!(stash.restored, "{stash:?}");
    assert!(
        stash
            .message
            .ends_with("Ferris IDEA smart checkout: main → other")
    );
    assert_eq!(read(&dir, "notes.txt"), "A\nb\nc\nd\nE\n");
    assert_eq!(read(&dir, "new.txt"), "untracked\n");
    assert!(
        r.stashes().unwrap().is_empty(),
        "the stash is dropped again"
    );
    assert_eq!(r.pending_smart_stash(), None);
    // Nothing to put aside: a plain checkout.
    git(&dir, &["checkout", "-q", "--", "notes.txt"]);
    std::fs::remove_file(dir.join("new.txt")).unwrap();
    let done = r.smart_checkout("main", false).unwrap();
    assert!(done.stash.is_none());
}

#[test]
fn smart_checkout_keeps_a_conflicting_stash() {
    let dir = branches("keep");
    let r = Repo::discover(&dir).unwrap();
    write(&dir, "notes.txt", "x\nb\nc\nd\ne\n");
    let done = r.smart_checkout("other", false).unwrap();
    let stash = done.stash.unwrap();
    assert!(!stash.restored);
    assert_eq!(stash.conflicts, vec!["notes.txt".to_owned()]);
    assert!(read(&dir, "notes.txt").contains("<<<<<<<"));
    assert_eq!(r.stashes().unwrap().len(), 1, "kept in the list");
    assert_eq!(r.conflicts().unwrap().len(), 1);
}

#[test]
fn merge_stops_on_conflicts_and_continues() {
    let dir = branches("stop");
    let r = Repo::discover(&dir).unwrap();
    write(&dir, "notes.txt", "a1\nb\nc\nd\ne\n");
    commit(&dir, "a1 on main");
    let done = r.merge_stopping("other").unwrap();
    assert!(!done.ok);
    assert_eq!(done.conflicts, vec!["notes.txt".to_owned()]);
    assert_eq!(done.in_progress, Some(Operation::Merge));
    assert!(dir.join(".git/MERGE_HEAD").is_file());
    assert!(r.skip_operation().is_err(), "a merge cannot be skipped");
    r.resolve_conflict("notes.txt", "A1\nb\nc\nd\ne\n").unwrap();
    let done = r.continue_operation().unwrap();
    assert!(done.ok && done.in_progress.is_none(), "{done:?}");
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%P"])
            .split_whitespace()
            .count(),
        2,
        "a merge commit"
    );
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%s"]).trim(),
        "Merge branch 'other'"
    );
}

#[test]
fn smart_merge_waits_with_the_stash_until_the_merge_is_done() {
    let dir = branches("merge");
    let r = Repo::discover(&dir).unwrap();
    write(&dir, "notes.txt", "a1\nb\nc\nd\ne\n");
    commit(&dir, "a1 on main");
    write(&dir, "notes.txt", "a1\nb\nc\nd\nlocal\n");
    // The preview names the local change in the way although the merge itself conflicts, so
    // the IDE asks for a smart merge (SPEC-0231 v2 behaviour 7, OBS-0022 L2).
    let preview = r.merge("other", true).unwrap();
    assert_eq!(preview.merge_conflicts, vec!["notes.txt".to_string()]);
    assert_eq!(preview.local_conflicts, vec!["notes.txt".to_string()]);
    assert!(
        r.merge_stopping("other").is_err(),
        "local change in the way"
    );
    let done = r.smart_merge("other").unwrap();
    assert_eq!(done.result.in_progress, Some(Operation::Merge));
    let stash = done.stash.unwrap();
    assert!(!stash.restored);
    assert!(r.pending_smart_stash().is_some());
    r.resolve_conflict("notes.txt", "A1\nb\nc\nd\ne\n").unwrap();
    let done = r.continue_operation().unwrap();
    assert!(done.ok && done.conflicts.is_empty(), "{done:?}");
    assert_eq!(read(&dir, "notes.txt"), "A1\nb\nc\nd\nlocal\n");
    assert_eq!(r.pending_smart_stash(), None);
    assert!(r.stashes().unwrap().is_empty());
}

#[test]
fn skip_drops_the_stopped_commit() {
    let dir = branches("skip");
    let r = Repo::discover(&dir).unwrap();
    assert!(r.skip_operation().is_err(), "nothing to skip");
    write(&dir, "notes.txt", "a1\nb\nc\nd\ne\n");
    commit(&dir, "a1 on main");
    git(&dir, &["checkout", "-q", "other"]);
    let done = r.rebase("main").unwrap();
    assert_eq!(done.in_progress, Some(Operation::Rebase));
    let state = r.branch_state();
    assert_eq!(state.operation, Some(Operation::Rebase));
    assert_eq!(state.rebasing.as_deref(), Some("other"));
    let done = r.skip_operation().unwrap();
    assert!(done.ok && done.in_progress.is_none(), "{done:?}");
    assert_eq!(
        git(&dir, &["rev-parse", "other"]),
        git(&dir, &["rev-parse", "main"]),
        "the only commit was skipped"
    );
}

#[test]
fn branch_state_counts_ahead_and_behind_the_upstream() {
    let dir = branches("ahead");
    let r = Repo::discover(&dir).unwrap();
    let state = r.branch_state();
    assert_eq!(
        (state.branch.as_deref(), state.ahead, state.behind),
        (Some("main"), 0, 0)
    );
    git(&dir, &["branch", "--set-upstream-to", "other"]);
    write(&dir, "readme.txt", "two\n");
    commit(&dir, "two");
    let state = r.branch_state();
    assert_eq!((state.ahead, state.behind), (1, 1));
    assert_eq!(state.operation, None);
}

#[test]
fn merging_a_remote_tracking_branch_uses_gits_message() {
    // SPEC-0144 v3 behaviour 6, OBS-0022 L19: an update by merge names the remote-tracking branch
    // as Git does.
    let dir = branches("remote-msg");
    let r = Repo::discover(&dir).unwrap();
    let other = git(&dir, &["rev-parse", "other"]);
    git(
        &dir,
        &["update-ref", "refs/remotes/origin/other", other.trim()],
    );
    write(&dir, "readme.txt", "two\n");
    commit(&dir, "two on main");
    r.merge("origin/other", false).unwrap();
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%s"]).trim(),
        "Merge remote-tracking branch 'origin/other'"
    );
}

// SPEC-0068 AK-24: a new branch from another one and a revision, beside changes.
#[test]
fn a_new_branch_and_a_revision_look_at_changes_first() {
    let dir = branches("ways");
    let r = Repo::discover(&dir).unwrap();
    let (name, start) = ("mine".to_owned(), Some("other".to_owned()));
    let from = SwitchTo::New { name, start };
    let ways = [from.clone(), SwitchTo::Revision("other".into())];
    let other = git(&dir, &["rev-parse", "other"]);
    for to in &ways {
        let out = r.switch_to(to, &["notes.txt".into()]).unwrap();
        assert_eq!(
            (out.switched, out.conflicts),
            (false, vec!["notes.txt".to_owned()])
        );
        assert_eq!(r.switch_source(to).unwrap(), other.trim());
        assert_eq!(git(&dir, &["branch", "--show-current"]), "main\n");
        assert_eq!(git(&dir, &["branch", "--list", "mine"]), "");
    }
    for to in &ways {
        let out = r.switch_to(to, &["readme.txt".into()]).unwrap();
        assert!(out.switched && out.conflicts.is_empty(), "{out:?}");
        assert_eq!(git(&dir, &["rev-parse", "HEAD"]), other);
    }
    assert_eq!(git(&dir, &["branch", "--show-current"]), "", "detached");
    let again = r.switch_to(&from, &["notes.txt".into()]).unwrap_err();
    assert!(again.to_string().contains("already exists"), "{again}");
}

// SPEC-0068 AK-25, SPEC-0231 AK-11: a rebase starts only without changes; when it stops, they come
// back once it is finished.
#[test]
fn a_rebase_waits_for_changes_and_brings_them_back() {
    let dir = branches("rebase");
    let r = Repo::discover(&dir).unwrap();
    write(&dir, "notes.txt", "a1\nb\nc\nd\ne\n");
    commit(&dir, "a1 on main");
    let (branch, onto) = ("other".to_owned(), "main".to_owned());
    let to = SwitchTo::Rebase { branch, onto };
    let held = |unsaved: &[&str], files: &[&str]| {
        let unsaved: Vec<String> = unsaved.iter().map(|f| (*f).to_owned()).collect();
        let out = r.switch_to(&to, &unsaved).unwrap();
        assert_eq!((out.switched, &out.rebase), (false, &None));
        assert_eq!(out.conflicts, files);
        assert_eq!(git(&dir, &["branch", "--show-current"]), "main\n");
    };
    // Any text that is not saved, and any changed file Git tracks, whatever the branches have of it.
    held(&["readme.txt"], &["readme.txt"]);
    write(&dir, "readme.txt", "mine\n");
    held(&[], &["readme.txt"]);
    git(&dir, &["config", "rebase.autoStash", "true"]);
    held(&["x.txt"], &["readme.txt", "x.txt"]);
    // An untracked file only where a branch has it.
    write(&dir, "free.txt", "untracked\n");
    held(&[], &["readme.txt"]);
    let done = r.smart_switch(&to).unwrap();
    let rebase = done.result.rebase.unwrap();
    assert_eq!(rebase.in_progress, Some(Operation::Rebase), "{rebase:?}");
    assert_eq!(rebase.conflicts, ["notes.txt"]);
    assert!(!done.stash.unwrap().restored);
    assert_eq!(read(&dir, "readme.txt"), "one\n", "put aside");
    r.resolve_conflict("notes.txt", "A1\nb\nc\nd\ne\n").unwrap();
    let done = r.continue_operation().unwrap();
    assert!(done.ok && done.in_progress.is_none(), "{done:?}");
    assert_eq!(git(&dir, &["branch", "--show-current"]), "other\n");
    assert_eq!(read(&dir, "readme.txt"), "mine\n");
    assert_eq!(read(&dir, "free.txt"), "untracked\n");
    assert_eq!(r.pending_smart_stash(), None);
}

#[test]
fn an_untracked_file_a_branch_has_holds_a_rebase_back() {
    let dir = branches("untracked");
    git(&dir, &["checkout", "-q", "other"]);
    write(&dir, "added.txt", "other\n");
    commit(&dir, "added");
    git(&dir, &["checkout", "-q", "main"]);
    let r = Repo::discover(&dir).unwrap();
    write(&dir, "added.txt", "mine\n");
    write(&dir, "free.txt", "untracked\n");
    let (branch, onto) = ("other".to_owned(), "main".to_owned());
    let to = SwitchTo::Rebase { branch, onto };
    assert_eq!(r.switch_to(&to, &[]).unwrap().conflicts, ["added.txt"]);
    std::fs::remove_file(dir.join("added.txt")).unwrap();
    let out = r.switch_to(&to, &[]).unwrap();
    assert!(out.switched && out.rebase.unwrap().ok);
    assert_eq!(read(&dir, "free.txt"), "untracked\n");
}

/// `branches` with one more commit on `main`.
fn acts(tag: &str) -> (PathBuf, Repo) {
    let dir = branches(tag);
    write(&dir, "more.txt", "more\n");
    commit(&dir, "more");
    let r = Repo::discover(&dir).unwrap();
    (dir, r)
}

fn here(act: Act, rev: &str) -> SwitchTo {
    let rev = rev.to_owned();
    SwitchTo::Here { act, rev }
}

// SPEC-0068 AK-26: what each action on the branch here would write is looked at first.
#[test]
fn an_action_here_waits_for_changes_in_the_files_it_writes() {
    let (keep, hard) = (Act::Reset(ResetMode::Keep), Act::Reset(ResetMode::Hard));
    for act in [Act::Merge, Act::CherryPick, keep, hard] {
        let (dir, r) = acts(&format!("act-{}-{}", act.word(), act == hard));
        let to = here(act, "other");
        let head = git(&dir, &["rev-parse", "HEAD"]);
        let unsaved = ["notes.txt".to_owned(), "readme.txt".to_owned()];
        let out = r.switch_to(&to, &unsaved).unwrap();
        assert_eq!((out.switched, out.rebase), (false, None), "{act:?}");
        assert_eq!(
            (out.conflicts, out.branch.as_str()),
            (vec!["notes.txt".to_owned()], "main")
        );
        // A saved change: a hard reset keeps it in a stash and goes on, the others wait.
        let mine = read(&dir, "notes.txt").replace('e', "E");
        write(&dir, "notes.txt", &mine);
        if act != hard {
            assert_eq!(r.switch_to(&to, &[]).unwrap().conflicts, ["notes.txt"]);
        }
        assert_eq!(git(&dir, &["rev-parse", "HEAD"]), head);
        assert_eq!(read(&dir, "notes.txt"), mine);
        let done = r.smart_switch(&to).unwrap();
        assert!(done.result.rebase.unwrap().ok && done.stash.unwrap().restored);
        let both = git(&dir, &["show", "other:notes.txt"]).replace('e', "E");
        assert_eq!(read(&dir, "notes.txt"), both, "{act:?}");
        assert_ne!(git(&dir, &["rev-parse", "HEAD"]), head);
        // Text of a file it does not write: it runs.
        git(&dir, &["reset", "-q", "--hard", head.trim()]);
        let out = r.switch_to(&to, &["readme.txt".into()]).unwrap();
        assert!(out.switched && out.conflicts.is_empty(), "{out:?}");
    }
    // These write no file.
    let (_, r) = acts("act-soft");
    for mode in [ResetMode::Soft, ResetMode::Mixed] {
        let to = here(Act::Reset(mode), "other");
        let out = r.switch_to(&to, &["notes.txt".into()]).unwrap();
        assert!(out.switched && out.conflicts.is_empty(), "{out:?}");
    }
}

#[test]
fn a_hard_reset_waits_for_text_over_a_saved_change() {
    let (dir, r) = acts("act-dirty");
    write(&dir, "readme.txt", "mine\n");
    let to = here(Act::Reset(ResetMode::Hard), "other");
    let out = r.switch_to(&to, &["readme.txt".into()]).unwrap();
    assert_eq!(out.conflicts, ["readme.txt"]);
    assert_eq!(read(&dir, "readme.txt"), "mine\n");
}

// No stash keeps an untracked file, and `git reset --hard` replaces one the commit has.
#[test]
fn a_hard_reset_waits_for_an_untracked_file_the_commit_has() {
    let (dir, r) = acts("act-untracked");
    git(&dir, &["checkout", "-q", "-b", "with-file"]);
    write(&dir, "added.txt", "theirs\n");
    commit(&dir, "added");
    git(&dir, &["checkout", "-q", "main"]);
    write(&dir, "added.txt", "mine\n");
    write(&dir, "free.txt", "untracked\n");
    let to = here(Act::Reset(ResetMode::Hard), "with-file");
    let out = r.switch_to(&to, &[]).unwrap();
    assert_eq!(
        (out.switched, out.conflicts),
        (false, vec!["added.txt".to_owned()])
    );
    assert_eq!(read(&dir, "added.txt"), "mine\n");
    std::fs::remove_file(dir.join("added.txt")).unwrap();
    assert!(r.switch_to(&to, &[]).unwrap().switched);
    assert_eq!(read(&dir, "free.txt"), "untracked\n");
}

// SPEC-0231 AK-12: what stops keeps the changes aside, what is taken back brings them at once.
#[test]
fn changes_come_back_after_an_action_that_stops() {
    let (dir, r) = acts("act-stop");
    write(&dir, "notes.txt", "x\nb\nc\nd\ne\n");
    commit(&dir, "x on main");
    // The commit would stop on this file: text in it waits.
    let pick = here(Act::CherryPick, "other");
    let out = r.switch_to(&pick, &["notes.txt".into()]).unwrap();
    assert_eq!(out.conflicts, ["notes.txt"]);
    write(&dir, "readme.txt", "mine\n");
    let done = r.smart_switch(&pick).unwrap();
    let ran = done.result.rebase.unwrap();
    assert_eq!(ran.in_progress, Some(Operation::CherryPick), "{ran:?}");
    assert!(!done.stash.unwrap().restored);
    assert_eq!(read(&dir, "readme.txt"), "one\n", "put aside");
    r.resolve_conflict("notes.txt", "done\n").unwrap();
    assert!(r.continue_operation().unwrap().ok);
    assert_eq!(read(&dir, "readme.txt"), "mine\n");
    assert_eq!(r.pending_smart_stash(), None);

    // Taking "x on main" back conflicts with what came after it.
    let head = git(&dir, &["rev-parse", "HEAD"]);
    let done = r.smart_switch(&here(Act::Revert, "HEAD~1")).unwrap();
    assert!(!done.result.switched && done.stash.unwrap().restored);
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        (read(&dir, "notes.txt"), read(&dir, "readme.txt")),
        ("done\n".into(), "mine\n".into())
    );
    // Leaving a commit out is a rebase: any text waits, a saved change does not.
    let was = git(&dir, &["rev-parse", "HEAD~1"]);
    git(&dir, &["branch", "kept"]);
    let drop = here(Act::Drop, "HEAD");
    let out = r.switch_to(&drop, &["free.txt".into()]).unwrap();
    assert_eq!(
        (out.switched, out.conflicts),
        (false, vec!["free.txt".to_owned()])
    );
    assert!(r.switch_to(&drop, &[]).unwrap().rebase.unwrap().ok);
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), was);
    assert_eq!(read(&dir, "readme.txt"), "mine\n");
    git(&dir, &["reset", "-q", "--hard", "kept"]);
    // The last commit is taken back beside text of another file, not beside text of its own.
    let back = here(Act::Revert, "HEAD");
    let out = r.switch_to(&back, &["notes.txt".into()]).unwrap();
    assert_eq!(out.conflicts, ["notes.txt"]);
    let out = r.switch_to(&back, &["readme.txt".into()]).unwrap();
    assert!(out.switched, "{out:?}");
    assert_eq!(read(&dir, "notes.txt"), "x\nb\nc\nd\ne\n");
}

// SPEC-0068 behaviour 38: a rebase of what is checked out, also without a branch.
#[test]
fn a_rebase_here_waits_and_keeps_head_where_it_was() {
    let (dir, r) = acts("act-rebase");
    let to = SwitchTo::Rebase {
        branch: HERE.into(),
        onto: "other".into(),
    };
    let out = r.switch_to(&to, &["readme.txt".into()]).unwrap();
    assert_eq!(
        (out.conflicts, out.branch.as_str()),
        (vec!["readme.txt".to_owned()], "main")
    );
    write(&dir, "readme.txt", "mine\n");
    let done = r.smart_switch(&to).unwrap();
    assert!(done.result.rebase.unwrap().ok && done.stash.unwrap().restored);
    assert_eq!(git(&dir, &["branch", "--show-current"]), "main\n");
    git(&dir, &["merge-base", "--is-ancestor", "other", "main"]);
    write(&dir, "readme.txt", "one\n");
    git(&dir, &["checkout", "-q", "--detach", "HEAD~1"]);
    assert!(r.switch_to(&to, &[]).unwrap().switched);
}
