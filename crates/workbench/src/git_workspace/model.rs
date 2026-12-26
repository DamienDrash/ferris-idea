//! Rows of the Git workspace (`SPEC-0389` behaviours 5–7), free of the UI toolkit.

use std::collections::{BTreeMap, HashSet};

use ferris_idea_vcs::{CommitInfo, WorkspaceRefs, WorktreeState};

use crate::git_branch_tree::BranchName;
use crate::git_graph::{GraphRow, layout};

/// Above this many entries the references have a filter (behaviour 5).
pub const FILTER_ABOVE: usize = 20;

/// A group of the references.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefKind {
    /// The repository.
    Repository,
    /// A local branch.
    Branch,
    /// A remote-tracking branch.
    Remote,
    /// A tag.
    Tag,
    /// A stash.
    Stash,
    /// A worktree.
    Worktree,
}

impl RefKind {
    /// The group's title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Repository => "Repositories",
            Self::Branch => "Branches",
            Self::Remote => "Remotes",
            Self::Tag => "Tags",
            Self::Stash => "Stashes",
            Self::Worktree => "Worktrees",
        }
    }
}

/// One reference of the left area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefRow {
    /// Its group.
    pub kind: RefKind,
    /// The name Git knows it by: branch or tag; `stash@{n}`; the worktree's folder name.
    pub name: String,
    /// Text shown.
    pub text: String,
    /// What stands at the right end: counts, "you", "agent".
    pub note: String,
    /// The commit it names, by full id.
    pub commit: Option<String>,
    /// The branch or worktree of this window.
    pub current: bool,
}

/// The references in their groups, those that hold `filter` (behaviour 5); without `agents`
/// agent worktrees and their branches are left out (behaviour 7).
pub fn ref_rows(
    repository: &str,
    branches: &[BranchName],
    refs: &WorkspaceRefs,
    tracking: impl Fn(&str) -> Option<(usize, usize)>,
    filter: &str,
    agents: bool,
) -> Vec<RefRow> {
    let mut commit_of: BTreeMap<&str, &str> = BTreeMap::new();
    for (id, names) in &refs.labels {
        for name in names {
            commit_of.insert(name, id);
        }
    }
    let of_agents = agent_branches(refs);
    let hidden = |name: &str| !agents && of_agents.contains(name);
    let own = refs.worktrees.iter().find(|w| w.own);
    let mut rows = vec![RefRow {
        kind: RefKind::Repository,
        name: repository.to_owned(),
        text: repository.to_owned(),
        note: count(own.map_or(0, |w| w.changed)),
        commit: own.and_then(|w| w.head.clone()),
        current: true,
    }];
    for (remote, kind) in [(false, RefKind::Branch), (true, RefKind::Remote)] {
        for b in branches.iter().filter(|b| b.remote == remote) {
            if b.name.ends_with("/HEAD") || hidden(&b.name) {
                continue;
            }
            let note = match tracking(&b.name) {
                Some((ahead, behind)) if !remote && ahead + behind > 0 => {
                    format!("↑{ahead} ↓{behind}")
                }
                _ => String::new(),
            };
            rows.push(RefRow {
                kind,
                name: b.name.clone(),
                text: b.name.clone(),
                note,
                commit: commit_of.get(b.name.as_str()).map(|c| (*c).to_owned()),
                current: b.current,
            });
        }
    }
    rows.extend(refs.tags.iter().map(|(name, id)| RefRow {
        kind: RefKind::Tag,
        name: name.clone(),
        text: name.clone(),
        note: String::new(),
        commit: Some(id.clone()),
        current: false,
    }));
    rows.extend(refs.stashes.iter().map(|s| RefRow {
        kind: RefKind::Stash,
        name: format!("stash@{{{}}}", s.index),
        text: s.message.clone(),
        note: String::new(),
        commit: None,
        current: false,
    }));
    for w in &refs.worktrees {
        if !agents && w.agent.is_some() {
            continue;
        }
        rows.push(RefRow {
            kind: RefKind::Worktree,
            name: w.name.clone(),
            text: match (&w.branch, w.own) {
                (Some(b), true) => format!("this window · {b}"),
                (None, true) => "this window".to_owned(),
                _ => w.name.clone(),
            },
            note: worktree_mark(w),
            commit: w.head.clone(),
            current: w.own,
        });
    }
    let wanted = filter.trim().to_lowercase();
    rows.retain(|r| wanted.is_empty() || r.text.to_lowercase().contains(&wanted));
    rows
}

fn count(n: usize) -> String {
    if n == 0 { String::new() } else { n.to_string() }
}

/// Who works in a worktree, in words (behaviour 7).
pub fn worktree_mark(w: &WorktreeState) -> String {
    match &w.agent {
        Some(who) => agent_mark(who.agent.as_deref()),
        None if w.own => "you".to_owned(),
        None => String::new(),
    }
}

/// The mark of an agent's row: the word, not only a colour.
pub fn agent_mark(name: Option<&str>) -> String {
    name.map_or_else(|| "agent".to_owned(), |n| format!("agent · {n}"))
}

fn agent_branches(refs: &WorkspaceRefs) -> HashSet<&str> {
    refs.worktrees
        .iter()
        .filter(|w| w.agent.is_some())
        .filter_map(|w| w.branch.as_deref())
        .collect()
}

/// Whether the repository has anything of an agent the switch could hide.
pub fn has_agents(refs: &WorkspaceRefs) -> bool {
    refs.worktrees.iter().any(|w| w.agent.is_some())
}

/// One row of the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphItem {
    /// The open changes of worktree `n` of [`WorkspaceRefs::worktrees`].
    Changes(usize),
    /// Commit `n` of the history.
    Commit(usize),
}

/// The words of an open changes row (behaviour 6); `changed` is the number of files, for the own
/// worktree that of the Commit tool window.
pub fn changes_text(w: &WorktreeState, changed: usize) -> (String, String) {
    let title = if changed == 0 && w.problem.is_none() {
        "No open changes"
    } else {
        "Open changes"
    };
    let files = match (&w.problem, changed) {
        (Some(_), _) => "cannot be read · ".to_owned(),
        (None, 0) => String::new(),
        (None, 1) => "1 file · ".to_owned(),
        (None, n) => format!("{n} files · "),
    };
    let branch = w.branch.as_deref().unwrap_or("detached HEAD");
    let place = if w.own {
        format!("your working copy on {branch}")
    } else {
        branch.to_owned()
    };
    (title.to_owned(), format!("{files}{place}"))
}

/// The rows of the graph with their lines (behaviours 6 and 7): the commits in `shown` order, the
/// own open changes on top and every other worktree's right above its HEAD commit. With a filter
/// (`gaps`) only commits are listed, each with its dot alone.
pub fn graph_rows(
    commits: &[CommitInfo],
    shown: &[usize],
    refs: &WorkspaceRefs,
    agents: bool,
    gaps: bool,
) -> (Vec<GraphItem>, Vec<GraphRow>) {
    let hidden = if agents {
        HashSet::new()
    } else {
        only_on_agent_branches(commits, refs)
    };
    let listed = shown
        .iter()
        .copied()
        .filter(|&i| !hidden.contains(commits[i].id.as_str()));
    if gaps {
        let items: Vec<GraphItem> = listed.map(GraphItem::Commit).collect();
        let rows = vec![GraphRow::default(); items.len()];
        return (items, rows);
    }
    let mut waiting: Vec<usize> = (0..refs.worktrees.len())
        .filter(|&n| {
            let w = &refs.worktrees[n];
            w.own || ((agents || w.agent.is_none()) && (w.changed > 0 || w.problem.is_some()))
        })
        .collect();
    let mut items: Vec<GraphItem> = Vec::new();
    waiting.retain(|&n| {
        let own = refs.worktrees[n].own;
        if own {
            items.push(GraphItem::Changes(n));
        }
        !own
    });
    for i in listed {
        waiting.retain(|&n| {
            let here = refs.worktrees[n].head.as_deref() == Some(commits[i].id.as_str());
            if here {
                items.push(GraphItem::Changes(n));
            }
            !here
        });
        items.push(GraphItem::Commit(i));
    }
    // The HEAD of these is older than the commits read, or there is none.
    items.extend(waiting.into_iter().map(GraphItem::Changes));
    let keys: Vec<(String, Vec<&str>)> = items
        .iter()
        .map(|item| match *item {
            GraphItem::Changes(n) => (
                format!("changes {n}"),
                refs.worktrees[n].head.as_deref().into_iter().collect(),
            ),
            GraphItem::Commit(i) => (
                commits[i].id.clone(),
                commits[i].parents.iter().map(String::as_str).collect(),
            ),
        })
        .collect();
    let rows = layout(
        keys.iter()
            .map(|(id, parents)| (id.as_str(), parents.iter().copied())),
    );
    (items, rows)
}

/// The commits no branch, tag or worktree reaches but those of agents.
fn only_on_agent_branches<'a>(commits: &'a [CommitInfo], refs: &WorkspaceRefs) -> HashSet<&'a str> {
    let of_agents = agent_branches(refs);
    let mut kept: HashSet<&str> = refs
        .labels
        .iter()
        .filter(|(_, names)| names.iter().any(|n| !of_agents.contains(n.as_str())))
        .map(|(id, _)| id.as_str())
        .collect();
    kept.extend(
        refs.worktrees
            .iter()
            .filter(|w| w.agent.is_none())
            .filter_map(|w| w.head.as_deref()),
    );
    walk(commits, kept, false)
}

/// The ids of `commits` reachable from `tips` (`reached`) or not.
fn walk<'a>(commits: &'a [CommitInfo], tips: HashSet<&str>, reached: bool) -> HashSet<&'a str> {
    let at: BTreeMap<&str, usize> = commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.as_str(), i))
        .collect();
    let mut open: Vec<usize> = tips.iter().filter_map(|t| at.get(t).copied()).collect();
    let mut seen: HashSet<usize> = open.iter().copied().collect();
    while let Some(i) = open.pop() {
        for p in &commits[i].parents {
            if let Some(&j) = at.get(p.as_str())
                && seen.insert(j)
            {
                open.push(j);
            }
        }
    }
    (0..commits.len())
        .filter(|i| seen.contains(i) == reached)
        .map(|i| commits[i].id.as_str())
        .collect()
}

/// The remote-tracking branches that contain commit `id` (behaviour 9).
pub fn remotes_with(
    commits: &[CommitInfo],
    refs: &WorkspaceRefs,
    branches: &[BranchName],
    id: &str,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (tip, names) in &refs.labels {
        let remote: Vec<&String> = names
            .iter()
            .filter(|n| branches.iter().any(|b| b.remote && b.name == **n))
            .collect();
        if !remote.is_empty() && walk(commits, HashSet::from([tip.as_str()]), true).contains(id) {
            out.extend(remote.into_iter().cloned());
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_vcs::{Actor, Stash};

    fn commit(id: &str, parents: &[&str]) -> CommitInfo {
        CommitInfo {
            id: id.into(),
            short_id: id.into(),
            summary: format!("commit {id}"),
            author: "A".into(),
            email: "a@example.org".into(),
            time: 0,
            parents: parents.iter().map(|p| (*p).to_owned()).collect(),
            committer: None,
        }
    }

    fn worktree(name: &str, head: &str, changed: usize, agent: bool) -> WorktreeState {
        WorktreeState {
            name: name.into(),
            branch: Some(name.into()),
            head: Some(head.into()),
            own: name == "dev",
            changed,
            agent: agent.then(Actor::default),
            ..WorktreeState::default()
        }
    }

    /// `x` is on the agent's branch only; `dev` and `origin/dev` are on `b` and `a`.
    fn sample() -> (Vec<CommitInfo>, WorkspaceRefs, Vec<BranchName>) {
        let commits = vec![commit("x", &["b"]), commit("b", &["a"]), commit("a", &[])];
        let label = |id: &str, name: &str| (id.to_owned(), vec![name.to_owned()]);
        let refs = WorkspaceRefs {
            labels: BTreeMap::from([
                label("x", "agent/fix"),
                label("b", "dev"),
                label("a", "origin/dev"),
            ]),
            tags: vec![("v1".into(), "a".into())],
            stashes: vec![Stash {
                index: 0,
                message: "On dev: later".into(),
            }],
            worktrees: vec![
                worktree("dev", "b", 0, false),
                worktree("agent/fix", "x", 2, true),
                worktree("clean", "a", 0, false),
            ],
            ..WorkspaceRefs::default()
        };
        let branch = |name: &str, remote| BranchName {
            name: name.into(),
            remote,
            current: name == "dev",
            favorite: false,
        };
        let branches = vec![
            branch("dev", false),
            branch("agent/fix", false),
            branch("origin/dev", true),
        ];
        (commits, refs, branches)
    }

    /// Behaviour 6: the own row on top, others above their HEAD, none for a clean worktree.
    #[test]
    fn open_changes_stand_above_the_head_of_their_worktree() {
        let (commits, refs, _) = sample();
        let (items, rows) = graph_rows(&commits, &[0, 1, 2], &refs, true, false);
        assert_eq!(
            items,
            [
                GraphItem::Changes(0),
                GraphItem::Changes(1),
                GraphItem::Commit(0),
                GraphItem::Commit(1),
                GraphItem::Commit(2),
            ]
        );
        // The line of the agent's row leads straight to its commit, the own one passes by.
        assert_eq!(rows[1].lane, rows[2].lane);
        assert_ne!(rows[0].lane, rows[1].lane);
        assert_eq!(rows[3].lane, rows[0].lane);
        assert_eq!(
            changes_text(&refs.worktrees[0], 0),
            ("No open changes".into(), "your working copy on dev".into())
        );
        assert_eq!(
            changes_text(&refs.worktrees[1], 2),
            ("Open changes".into(), "2 files · agent/fix".into())
        );
    }

    /// Behaviour 7: the switch hides agents' rows, branches and commits, nothing else.
    #[test]
    fn without_agents_only_their_rows_branches_and_commits_go() {
        let (commits, refs, branches) = sample();
        let (items, _) = graph_rows(&commits, &[0, 1, 2], &refs, false, false);
        assert_eq!(
            items,
            [
                GraphItem::Changes(0),
                GraphItem::Commit(1),
                GraphItem::Commit(2)
            ]
        );
        let names = |agents| -> Vec<String> {
            ref_rows("app", &branches, &refs, |_| None, "", agents)
                .into_iter()
                .map(|r| r.name)
                .collect()
        };
        assert_eq!(
            names(false),
            [
                "app",
                "dev",
                "origin/dev",
                "v1",
                "stash@{0}",
                "dev",
                "clean"
            ]
        );
        assert_eq!(names(true).len(), 9);
    }

    /// Behaviour 7: an agent is marked in words.
    #[test]
    fn marks_are_words() {
        let (_, mut refs, _) = sample();
        assert_eq!(worktree_mark(&refs.worktrees[0]), "you");
        assert_eq!(worktree_mark(&refs.worktrees[1]), "agent");
        refs.worktrees[1].agent = Some(Actor {
            agent: Some("Builder".into()),
            ..Actor::default()
        });
        assert_eq!(worktree_mark(&refs.worktrees[1]), "agent · Builder");
    }

    /// Behaviour 5: the filter, the counts and the commit a reference names.
    #[test]
    fn references_name_their_commit_and_can_be_filtered() {
        let (_, refs, branches) = sample();
        let tracking = |b: &str| (b == "dev").then_some((2, 1));
        let rows = ref_rows("app", &branches, &refs, tracking, "ORIGIN", true);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].commit.as_deref(), Some("a"));
        let rows = ref_rows("app", &branches, &refs, tracking, "", true);
        assert_eq!((rows[1].note.as_str(), rows[1].current), ("↑2 ↓1", true));
    }

    /// Behaviour 9: a commit is on a remote when a remote-tracking branch reaches it.
    #[test]
    fn a_commit_names_the_remote_branches_that_hold_it() {
        let (commits, refs, branches) = sample();
        assert_eq!(
            remotes_with(&commits, &refs, &branches, "a"),
            ["origin/dev"]
        );
        assert!(remotes_with(&commits, &refs, &branches, "b").is_empty());
    }

    /// A filter lists commits only.
    #[test]
    fn a_filter_lists_commits_without_open_changes() {
        let (commits, refs, _) = sample();
        let (items, rows) = graph_rows(&commits, &[2], &refs, true, true);
        assert_eq!(items, [GraphItem::Commit(2)]);
        assert_eq!(rows.len(), 1);
    }
}
