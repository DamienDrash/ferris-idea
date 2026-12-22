//! SPEC-0389 behaviours 19 and 20: what the journal of Git actions records and keeps.

use std::path::Path;

use ferris_idea_vcs::{
    Actor, CommitOptions, EntryState, JOURNAL_ENTRIES, JournalAction, JournalEntry, Repo,
};

use crate::scratch::{commit_all, git, isolated, write};

const FILE: &str = ".git/ferris-idea/journal.jsonl";

fn repo(dir: &Path) -> Repo {
    Repo::discover(dir).unwrap()
}

fn journal(dir: &Path) -> Vec<JournalEntry> {
    repo(dir).journal().unwrap()
}

fn commit(dir: &Path, path: &str, text: &str) {
    write(dir, path, text);
    repo(dir).commit("change", &[path.into()], false).unwrap();
}

fn rev(dir: &Path, name: &str) -> String {
    git(dir, &["rev-parse", name]).trim().to_owned()
}

#[test]
fn actions_are_recorded_with_actor_references_and_head() {
    isolated(
        module_path!(),
        "actions_are_recorded_with_actor_references_and_head",
        |dir| {
            commit(dir, "a.txt", "1\n");
            let first = rev(dir, "HEAD");
            let mut agent = repo(dir);
            agent.set_actor(Actor {
                agent: Some("Claude Code".into()),
                session: Some("s1".into()),
                model: Some("model".into()),
                task: Some("T-1".into()),
            });
            let options = CommitOptions {
                amend: true,
                ..Default::default()
            };
            agent.commit_opts("better", &[], false, &options).unwrap();
            let second = rev(dir, "HEAD");
            // Creates the branch and checks it out: two actions.
            repo(dir).checkout("topic", true).unwrap();
            commit(dir, "a.txt", "2\n");
            let third = rev(dir, "HEAD");
            repo(dir).switch_branch("main", false).unwrap();
            git(dir, &["merge", "-q", "--ff-only", "topic"]);
            git(dir, &["config", "branch.topic.description", "a\nb"]);
            repo(dir).delete_branch("topic").unwrap();

            use JournalAction::*;
            let all = journal(dir);
            let actions: Vec<_> = all.iter().map(|e| e.action).collect();
            let expected = [
                Commit,
                Amend,
                CreateBranch,
                Switch,
                Commit,
                Switch,
                DeleteBranch,
            ];
            assert_eq!(actions, expected);
            assert!(all.iter().enumerate().all(|(n, e)| e.id == n as u64 + 1
                && e.state == EntryState::Done
                && e.no_undo.is_none()
                && e.worktree.is_empty()));

            assert_eq!(all[0].who, Actor::default());
            assert_eq!((&all[0].before.id, &all[0].refs[0].old), (&None, &None));
            assert_eq!(all[0].refs[0].name, "refs/heads/main");
            assert_eq!(all[1].who.task.as_deref(), Some("T-1"));
            let moved = |e: &JournalEntry| (e.refs[0].old.clone(), e.refs[0].new.clone());
            assert_eq!(moved(&all[1]), (Some(first.clone()), Some(second.clone())));
            assert_eq!(moved(&all[2]), (None, Some(second.clone())));
            assert_eq!(all[4].refs[0].name, "refs/heads/topic");
            assert_eq!(all[5].before.branch.as_deref(), Some("refs/heads/topic"));
            assert_eq!(all[5].before.id.as_ref(), Some(&third));
            assert_eq!(all[5].after.branch.as_deref(), Some("refs/heads/main"));
            assert_eq!(moved(&all[6]), (Some(third.clone()), None));
            let description = ("branch.topic.description".to_owned(), "a\nb".to_owned());
            assert_eq!(all[6].settings, [description]);

            // What the amended commit and the deleted branch pointed to stays reachable.
            let parents = |n: u64| rev(dir, &format!("refs/ferris-idea/undo/{n}^@"));
            assert_eq!((parents(2), parents(7)), (first, third));
            // The switch kept its file as it was in the working tree and in the index.
            let kept = |part: &str| git(dir, &["show", &format!("refs/ferris-idea/undo/6:{part}")]);
            assert_eq!(kept("before/work/a.txt"), "2\n");
            assert_eq!(kept("before/index/a.txt"), "2\n");
            assert_eq!(kept("after/work/a.txt"), "1\n");
            // Nothing of the journal is a branch, a change, or a child of a commit.
            assert_eq!(git(dir, &["status", "--porcelain"]), "");
            assert_eq!(repo(dir).branches().unwrap().branches.len(), 1);
            assert_eq!(repo(dir).log_all(10).unwrap().len(), 2);
            assert!(!repo(dir).commit_facts("HEAD").unwrap().has_child);
        },
    );
}

#[test]
fn an_address_in_the_settings_of_a_deleted_branch_is_not_written_down() {
    isolated(
        module_path!(),
        "an_address_in_the_settings_of_a_deleted_branch_is_not_written_down",
        |dir| {
            commit(dir, "a.txt", "1\n");
            repo(dir).create_branch("topic", None).unwrap();
            let address = "https://user:secret@example.invalid/x.git";
            git(dir, &["config", "branch.topic.remote", address]);
            git(dir, &["config", "branch.topic.merge", "refs/heads/topic"]);
            git(dir, &["branch", "-q", "--unset-upstream", "topic"]);
            git(dir, &["config", "branch.topic.pushRemote", address]);
            repo(dir).delete_branch("topic").unwrap();
            let last = journal(dir).pop().unwrap();
            assert!(last.settings.is_empty() && last.no_undo.is_some());
            let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
            assert!(!text.contains("secret"), "{text}");
        },
    );
}

#[test]
fn a_damaged_journal_keeps_its_readable_entries_and_numbers() {
    isolated(
        module_path!(),
        "a_damaged_journal_keeps_its_readable_entries_and_numbers",
        |dir| {
            commit(dir, "a.txt", "1\n");
            commit(dir, "a.txt", "2\n");
            let file = dir.join(FILE);
            let mut text = std::fs::read(&file).unwrap();
            let half = text[..text.len() / 3].to_vec();
            text.extend_from_slice(b"\xff\x00 not json\n{\"id\":9}\n");
            text.extend_from_slice(&half);
            std::fs::write(&file, text).unwrap();
            commit(dir, "a.txt", "3\n");
            let ids: Vec<u64> = journal(dir).iter().map(|e| e.id).collect();
            assert_eq!(ids, [1, 2, 3]);

            // A lost journal does not write over the snapshots of the old one.
            repo(dir).checkout("topic", true).unwrap();
            let amend = CommitOptions {
                amend: true,
                ..Default::default()
            };
            repo(dir).commit_opts("x", &[], false, &amend).unwrap();
            let kept = rev(dir, "refs/ferris-idea/undo/6");
            std::fs::remove_file(&file).unwrap();
            repo(dir).commit_opts("y", &[], false, &amend).unwrap();
            assert_eq!(journal(dir)[0].id, 7);
            assert_eq!(rev(dir, "refs/ferris-idea/undo/6"), kept);

            // A journal nobody can write does not make a finished commit look failed.
            std::fs::remove_file(&file).unwrap();
            std::fs::create_dir(&file).unwrap();
            commit(dir, "a.txt", "4\n");
            assert_eq!(git(dir, &["show", "HEAD:a.txt"]), "4\n");
        },
    );
}

#[test]
fn a_journal_stays_within_its_limits() {
    isolated(module_path!(), "a_journal_stays_within_its_limits", |dir| {
        commit(dir, "a.txt", "1\n");
        repo(dir).checkout("topic", true).unwrap();
        commit(dir, "a.txt", "2\n");
        repo(dir).switch_branch("main", false).unwrap();
        let file = dir.join(FILE);
        let mut entries = journal(dir);
        assert_eq!(rev(dir, "refs/ferris-idea/undo/5").len(), 40);
        let line = |e: &JournalEntry| serde_json::to_string(e).unwrap() + "\n";
        // More than 16 MiB of something else, then far too many entries.
        let mut text = "x".repeat(17 * 1024 * 1024) + "\n";
        for id in 6..=JOURNAL_ENTRIES as u64 + 5 {
            let mut e = entries[0].clone();
            e.id = id;
            text += &line(&e);
        }
        std::fs::write(&file, entries.iter().map(line).collect::<String>() + &text).unwrap();
        commit(dir, "a.txt", "3\n");
        let now = journal(dir);
        assert_eq!(now.len(), JOURNAL_ENTRIES);
        assert_eq!(now.last().unwrap().id, JOURNAL_ENTRIES as u64 + 6);
        assert!(std::fs::metadata(&file).unwrap().len() < 1024 * 1024);
        assert_eq!(git(dir, &["for-each-ref", "refs/ferris-idea"]), "");

        // Entries older than 30 days go, an interrupted one and the newest stay.
        for e in &mut entries {
            e.time = 1;
        }
        entries[1].state = EntryState::Started;
        std::fs::write(&file, entries.iter().map(line).collect::<String>()).unwrap();
        commit(dir, "a.txt", "4\n");
        let ids: Vec<u64> = journal(dir).iter().map(|e| e.id).collect();
        assert_eq!(ids, [2, 6]);
    });
}

#[test]
fn worktrees_share_one_journal_and_name_themselves() {
    isolated(
        module_path!(),
        "worktrees_share_one_journal_and_name_themselves",
        |dir| {
            write(dir, "a.txt", "1\n");
            commit_all(dir, "first");
            let other = dir.with_file_name("other tree");
            git(
                dir,
                &[
                    "worktree",
                    "add",
                    "-q",
                    "-b",
                    "side",
                    &other.to_string_lossy(),
                ],
            );
            commit(&other, "a.txt", "2\n");
            commit(dir, "a.txt", "3\n");
            let all = journal(&other);
            let where_: Vec<&str> = all.iter().map(|e| e.worktree.as_str()).collect();
            assert_eq!(where_, ["worktrees/other-tree", ""]);
            assert_eq!(all, journal(dir));
        },
    );
}
