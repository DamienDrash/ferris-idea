//! SPEC-0389 behaviours 5–7 and 9: what the Git workspace reads beside the commits, checked
//! against `git` itself.

use ferris_idea_vcs::{CommitOptions, Repo};

use crate::scratch::{commit_all, git, isolated, write};
use crate::undo::agent;

fn id(dir: &std::path::Path, rev: &str) -> String {
    git(dir, &["rev-parse", rev]).trim().to_owned()
}

#[test]
fn names_stashes_and_worktrees_are_those_of_git() {
    isolated(
        module_path!(),
        "names_stashes_and_worktrees_are_those_of_git",
        |dir| {
            git(dir, &["init", "-q", "-b", "main"]);
            write(dir, "a.txt", "one\n");
            commit_all(dir, "first");
            git(dir, &["tag", "-a", "v1", "-m", "first version"]);
            write(dir, "a.txt", "two\n");
            git(dir, &["stash", "push", "-q", "-m", "older"]);
            write(dir, "a.txt", "three\n");
            git(dir, &["stash", "push", "-q", "-m", "newer"]);
            let tree = ".ferris-idea/worktrees/fix-tax";
            git(dir, &["worktree", "add", "-q", "-b", "agent/fix-tax", tree]);
            write(&dir.join(tree), "b.txt", "new\n");
            write(&dir.join(tree), "a.txt", "agent\n");

            let refs = Repo::discover(dir).unwrap().workspace_refs().unwrap();
            // An annotated tag names its commit, not the tag object.
            assert_eq!(refs.tags, [("v1".to_owned(), id(dir, "v1^{commit}"))]);
            let names = &refs.labels[&id(dir, "HEAD")];
            for name in ["main", "agent/fix-tax", "v1"] {
                assert!(names.iter().any(|n| n == name), "{names:?}");
            }
            assert_eq!(
                refs.stashes,
                Repo::discover(dir).unwrap().stashes().unwrap()
            );
            assert_eq!(refs.stashes[0].message, "On main: newer");
            assert_eq!(refs.fetched, None);

            let [own, linked] = &refs.worktrees[..] else {
                panic!("{:?}", refs.worktrees)
            };
            assert!(own.own && own.agent.is_none());
            assert_eq!(own.branch.as_deref(), Some("main"));
            assert!(!linked.own && linked.agent.is_some());
            assert_eq!(linked.name, "fix-tax");
            assert_eq!(linked.inside.as_deref(), Some(tree));
            assert_eq!(linked.branch.as_deref(), Some("agent/fix-tax"));
            assert_eq!(linked.head.as_deref(), Some(id(dir, "HEAD").as_str()));
            let files: Vec<&str> = linked.files.iter().map(|f| f.path.as_str()).collect();
            assert_eq!((linked.changed, files), (2, vec!["a.txt", "b.txt"]));

            // From the linked worktree that one is the own one, and both are still listed.
            let there = Repo::discover(&dir.join(tree)).unwrap();
            let seen = there.workspace_refs().unwrap().worktrees;
            assert_eq!(seen.len(), 2, "{seen:?}");
            assert!(seen[0].own && seen[0].name == "fix-tax");
            assert_eq!(seen[1].branch.as_deref(), Some("main"));
            assert_eq!(seen[1].inside, None);

            // Nothing of it needs trust.
            let reading = Repo::discover_reading(dir).unwrap();
            let read = reading.workspace_refs().unwrap();
            assert_eq!(read.worktrees, refs.worktrees);
            assert_eq!(read.stashes, refs.stashes);
        },
    );
}

#[test]
fn a_missing_worktree_folder_is_named_with_its_problem() {
    isolated(
        module_path!(),
        "a_missing_worktree_folder_is_named_with_its_problem",
        |dir| {
            git(dir, &["init", "-q", "-b", "main"]);
            write(dir, "a.txt", "one\n");
            commit_all(dir, "first");
            git(dir, &["worktree", "add", "-q", "-b", "side", "side"]);
            std::fs::remove_dir_all(dir.join("side")).unwrap();
            let refs = Repo::discover(dir).unwrap().workspace_refs().unwrap();
            let side = refs.worktrees.iter().find(|w| w.name == "side").unwrap();
            assert!(side.problem.is_some(), "{side:?}");
            assert_eq!((side.changed, side.head.clone()), (0, None));
        },
    );
}

#[test]
fn a_commit_an_agent_made_names_the_agent() {
    isolated(
        module_path!(),
        "a_commit_an_agent_made_names_the_agent",
        |dir| {
            git(dir, &["init", "-q", "-b", "main"]);
            write(dir, "a.txt", "one\n");
            commit_all(dir, "first");
            write(dir, "a.txt", "two\n");
            agent(dir, "Builder", Some("s1"))
                .commit_opts(
                    "by the agent",
                    &["a.txt".to_owned()],
                    false,
                    &CommitOptions::default(),
                )
                .unwrap();
            let refs = Repo::discover(dir).unwrap().workspace_refs().unwrap();
            let who = &refs.agents[&id(dir, "HEAD")];
            assert_eq!(who.agent.as_deref(), Some("Builder"));
            assert!(!refs.agents.contains_key(&id(dir, "HEAD~1")));
        },
    );
}
