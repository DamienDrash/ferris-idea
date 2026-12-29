//! SPEC-0035 AK-7 and AK-8, SPEC-0034 AK-9: the Git index is read as it is on disk, however close
//! together it was written, and an own write hides no change. File times are set, not waited for.

use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

use ferris_idea_vcs::{ChangeKind, FileStatus, Repo};

use crate::scratch::{commit_all, git, isolated, write};

const INDEX: &str = ".git/index";

fn time_of(dir: &Path, file: &str) -> SystemTime {
    dir.join(file).metadata().unwrap().modified().unwrap()
}

fn set_time(dir: &Path, file: &str, time: SystemTime) {
    let file = File::options().write(true).open(dir.join(file)).unwrap();
    file.set_modified(time).unwrap();
}

/// `main` and `topic`, which has another `change.txt` and one file more.
fn two_branches(dir: &Path) {
    write(dir, "change.txt", "main\n");
    write(dir, "other.txt", "other\n");
    commit_all(dir, "main");
    git(dir, &["switch", "-q", "-c", "topic"]);
    write(dir, "change.txt", "topic\n");
    write(dir, "new.txt", "new\n");
    commit_all(dir, "topic");
    git(dir, &["switch", "-q", "main"]);
}

/// Another program stages `text` for `file` and leaves the working file as it was, within the
/// tick of the clock in which the index was written before.
fn staged_in_the_same_tick(dir: &Path, file: &str, text: &str) {
    let tick = time_of(dir, INDEX);
    let was = std::fs::read(dir.join(file)).unwrap();
    write(dir, file, text);
    git(dir, &["add", file]);
    write(dir, file, was);
    set_time(dir, INDEX, tick);
}

fn modified(path: &str) -> FileStatus {
    FileStatus {
        path: path.into(),
        staged: None,
        unstaged: Some(ChangeKind::Modified),
    }
}

// SPEC-0035 AK-7: our own switch is seen by the next one.
#[test]
fn two_switches_in_one_clock_tick() {
    let name = "two_switches_in_one_clock_tick";
    isolated(module_path!(), name, |dir| {
        two_branches(dir);
        let repo = Repo::discover(dir).unwrap();
        assert_eq!(repo.status().unwrap(), []);
        let tick = time_of(dir, INDEX);
        for branch in ["topic", "main", "topic", "main"] {
            assert!(repo.checkout(branch, false).unwrap().switched);
            set_time(dir, INDEX, tick);
            assert_eq!(repo.status().unwrap(), [], "after the switch to {branch}");
        }
    });
}

// SPEC-0035 AK-2: a file in a folder that cannot be read is not taken for absent and overwritten.
#[cfg(unix)]
#[test]
fn a_switch_does_not_write_into_a_folder_it_cannot_read() {
    use std::os::unix::fs::PermissionsExt;
    let name = "a_switch_does_not_write_into_a_folder_it_cannot_read";
    isolated(module_path!(), name, |dir| {
        write(dir, "a.txt", "a\n");
        commit_all(dir, "main");
        git(dir, &["switch", "-q", "-c", "topic"]);
        write(dir, "closed/new.txt", "topic\n");
        commit_all(dir, "topic");
        git(dir, &["switch", "-q", "main"]);
        write(dir, "closed/new.txt", "mine\n");
        let closed = dir.join("closed");
        let allow = |mode| {
            std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        // Files in it can be opened, written and removed, but not listed.
        allow(0o300);
        let repo = Repo::discover(dir).unwrap();
        let switched = repo.checkout("topic", false).is_ok_and(|out| out.switched);
        allow(0o700);
        assert!(!switched);
        let mine = std::fs::read_to_string(closed.join("new.txt")).unwrap();
        assert_eq!(mine, "mine\n");
        assert_eq!(repo.current_branch().unwrap().as_deref(), Some("main"));
    });
}

// SPEC-0035 AK-7: what another program staged is not overwritten.
#[test]
fn a_switch_sees_what_was_staged_in_the_same_clock_tick() {
    let name = "a_switch_sees_what_was_staged_in_the_same_clock_tick";
    isolated(module_path!(), name, |dir| {
        two_branches(dir);
        let repo = Repo::discover(dir).unwrap();
        assert_eq!(repo.status().unwrap(), []);
        staged_in_the_same_tick(dir, "change.txt", "mine, only staged\n");
        let refused = repo.checkout("topic", false).unwrap_err().to_string();
        assert!(refused.contains("change.txt"), "{refused}");
        assert_eq!(git(dir, &["show", ":change.txt"]), "mine, only staged\n");
        assert_eq!(git(dir, &["branch", "--show-current"]), "main\n");
    });
}

// SPEC-0034 AK-9: a commit keeps what another program staged for other files.
#[test]
fn a_commit_keeps_what_was_staged_in_the_same_clock_tick() {
    let name = "a_commit_keeps_what_was_staged_in_the_same_clock_tick";
    isolated(module_path!(), name, |dir| {
        two_branches(dir);
        let repo = Repo::discover(dir).unwrap();
        assert_eq!(repo.status().unwrap(), []);
        staged_in_the_same_tick(dir, "change.txt", "mine, only staged\n");
        write(dir, "other.txt", "changed\n");
        repo.commit("other", &["other.txt".into()], false).unwrap();
        assert_eq!(git(dir, &["show", ":change.txt"]), "mine, only staged\n");
        assert_eq!(git(dir, &["show", "HEAD:change.txt"]), "main\n");
    });
}

// SPEC-0034 AK-9, SPEC-0035 AK-8: a file changed to text of the same length within the second of
// the index looks unchanged by its times. An index written later must not vouch for it.
#[test]
fn an_own_write_of_the_index_hides_no_change() {
    let name = "an_own_write_of_the_index_hides_no_change";
    isolated(module_path!(), name, |dir| {
        // The change time cannot be set, so it stays out of the comparison here.
        git(dir, &["config", "core.trustctime", "false"]);
        git(dir, &["config", "core.autocrlf", "input"]);
        two_branches(dir);
        write(dir, "lines.txt", "same\r\n");
        let then = SystemTime::now() - Duration::from_secs(3600);
        for file in ["change.txt", "lines.txt"] {
            set_time(dir, file, then);
        }
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", "lines"]);
        write(dir, "change.txt", "mine\n");
        set_time(dir, "change.txt", then);
        set_time(dir, INDEX, then);
        let repo = Repo::discover(dir).unwrap();
        assert_eq!(repo.status().unwrap(), [modified("change.txt")]);
        write(dir, "other.txt", "changed\n");
        repo.commit("other", &["other.txt".into()], false).unwrap();
        assert_eq!(repo.status().unwrap(), [modified("change.txt")]);
        assert_eq!(git(dir, &["status", "--porcelain"]), " M change.txt\n");
        let refused = repo.checkout("topic", false).unwrap_err().to_string();
        assert!(refused.contains("change.txt"), "{refused}");
        assert_eq!(std::fs::read(dir.join("change.txt")).unwrap(), b"mine\n");
    });
}

// SPEC-0034 AK-9, SPEC-0035 AK-8: while another Git process changes the index nothing is written,
// neither a commit nor a file.
#[test]
fn a_held_index_stops_a_commit_and_a_switch_before_they_write() {
    let name = "a_held_index_stops_a_commit_and_a_switch_before_they_write";
    isolated(module_path!(), name, |dir| {
        two_branches(dir);
        let head = git(dir, &["rev-parse", "HEAD"]);
        let repo = Repo::discover(dir).unwrap();
        write(dir, "other.txt", "changed\n");
        write(dir, ".git/index.lock", "");
        let refused = [
            repo.commit("other", &["other.txt".into()], false)
                .unwrap_err(),
            repo.checkout("topic", false).unwrap_err(),
        ];
        for why in refused {
            assert!(why.to_string().contains("index.lock"), "{why}");
        }
        assert!(dir.join(".git/index.lock").exists(), "their lock stays");
        std::fs::remove_file(dir.join(".git/index.lock")).unwrap();
        assert_eq!(git(dir, &["rev-parse", "HEAD"]), head);
        assert_eq!(std::fs::read(dir.join("change.txt")).unwrap(), b"main\n");
        assert!(!dir.join("new.txt").exists());
        assert_eq!(repo.status().unwrap(), [modified("other.txt")]);
    });
}

/// While the program looks for local changes, another one stages text for `change.txt`: a clean
/// filter runs just then. It notes whether it could; what it could stage must still be there.
#[cfg(unix)]
fn staged_during_the_look(name: &str, go: impl Fn(&Repo)) {
    isolated(module_path!(), name, |dir| {
        write(dir, "probe.txt", "probe\n");
        two_branches(dir);
        write(dir, "mine", "mine, only staged\n");
        let blob = git(dir, &["hash-object", "-w", "mine"]);
        std::fs::remove_file(dir.join("mine")).unwrap();
        let (tree, log) = (dir.display(), dir.join(".git/looks"));
        let script = format!(
            "cat; git -C '{tree}' update-index --cacheinfo 100644,{},change.txt 2>/dev/null; \
             echo $? >> '{}'",
            blob.trim(),
            log.display()
        );
        write(dir, ".git/probe.sh", script);
        write(dir, ".git/info/attributes", "probe.txt filter=probe\n");
        let run = format!("sh '{tree}/.git/probe.sh'");
        git(dir, &["config", "filter.probe.clean", &run]);
        // Another time and the same text: the look reads the file.
        let then = SystemTime::now() - Duration::from_secs(3600);
        set_time(dir, "probe.txt", then);
        go(&Repo::discover(dir).unwrap());
        let looks = std::fs::read_to_string(log).unwrap();
        if looks.lines().any(|l| l == "0") {
            let staged = git(dir, &["show", ":change.txt"]);
            assert_eq!(staged, "mine, only staged\n", "staged and lost: {looks:?}");
        }
    });
}

// SPEC-0035 AK-10: nothing is staged unseen between the look for local changes and the write.
#[cfg(unix)]
#[test]
fn a_switch_looks_while_it_holds_the_index() {
    let name = "a_switch_looks_while_it_holds_the_index";
    staged_during_the_look(name, |repo| {
        let _ = repo.checkout("topic", false);
    });
}

// SPEC-0035 AK-10: the same for a merge.
#[cfg(unix)]
#[test]
fn a_merge_looks_while_it_holds_the_index() {
    let name = "a_merge_looks_while_it_holds_the_index";
    staged_during_the_look(name, |repo| {
        let _ = repo.merge("topic", false);
    });
}

// SPEC-0035 AK-10: a preview takes no lock, and a refused checkout leaves no new branch.
#[test]
fn a_held_index_allows_a_preview_and_leaves_no_new_branch() {
    let name = "a_held_index_allows_a_preview_and_leaves_no_new_branch";
    isolated(module_path!(), name, |dir| {
        two_branches(dir);
        git(dir, &["update-ref", "refs/remotes/origin/far", "topic"]);
        let repo = Repo::discover(dir).unwrap();
        write(dir, ".git/index.lock", "");
        assert_eq!(repo.switch_branch("topic", true).unwrap().changes.len(), 2);
        assert_eq!(repo.merge("topic", true).unwrap().changes.len(), 2);
        for (branch, create) in [("origin/far", false), ("fresh", true)] {
            let why = repo.checkout(branch, create).unwrap_err().to_string();
            assert!(why.contains("index.lock"), "{why}");
        }
        assert_eq!(git(dir, &["branch", "--list", "far", "fresh"]), "");
        std::fs::remove_file(dir.join(".git/index.lock")).unwrap();
        assert!(repo.checkout("origin/far", false).unwrap().switched);
        assert!(repo.checkout("fresh", true).unwrap().switched);
    });
}
