//! The Git history as a batch of the knowledge graph (`SPEC-0372` behaviours 26g and 26h, ROADMAP
//! M14.2): commits and the files they change, read by the caller from the repository. The batch is
//! additive, since a commit that leaves the window of commits read still happened.

use std::collections::BTreeMap;

use super::import::{Batch, ImportEdge, ImportNode};
use super::model::{EdgeKind, NodeKind};

/// Files of one commit at most (behaviour 26h).
pub const MAX_FILES: usize = 300;
/// Longest label.
const MAX_LABEL: usize = 200;

/// One commit as the repository tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryCommit {
    /// Full id.
    pub id: String,
    /// Short id.
    pub short_id: String,
    /// First line of the message.
    pub summary: String,
    /// Author name; never the e-mail address.
    pub author: String,
    /// Commit time, Unix seconds.
    pub time: i64,
    /// Repository-relative paths it changes against its first parent, with the change.
    pub files: Vec<(String, String)>,
}

fn plain(text: &str) -> String {
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_LABEL)
        .collect();
    let line = line.trim();
    if line.is_empty() {
        "(no message)".into()
    } else {
        line.to_owned()
    }
}

/// The batch of `commits`, newest first, of the repository whose HEAD is `head`; `prefix` is the
/// workspace's folder in the repository (empty for its root), and files outside it are left out,
/// with the commits that change none inside it (behaviour 26h).
pub fn git_history_batch(head: &str, prefix: &str, commits: &[HistoryCommit]) -> Batch {
    let prefix = prefix.trim_matches('/');
    let inside = |path: &str| -> Option<String> {
        if prefix.is_empty() {
            return Some(path.to_owned());
        }
        path.strip_prefix(prefix)?
            .strip_prefix('/')
            .map(str::to_owned)
    };
    let mut nodes: BTreeMap<(NodeKind, String), ImportNode> = BTreeMap::new();
    let mut edges = Vec::new();
    for c in commits {
        let files: Vec<(String, &String)> = c
            .files
            .iter()
            .filter_map(|(p, change)| inside(p).map(|p| (p, change)))
            .collect();
        if files.is_empty() {
            continue;
        }
        let evidence = vec![format!("commit {}", c.short_id)];
        let mut properties = BTreeMap::from([
            ("short_id".to_owned(), c.short_id.clone()),
            ("author".to_owned(), plain(&c.author)),
            ("time".to_owned(), c.time.to_string()),
            ("files".to_owned(), files.len().to_string()),
        ]);
        if files.len() > MAX_FILES {
            properties.insert(
                "files_left_out".into(),
                (files.len() - MAX_FILES).to_string(),
            );
        }
        nodes.insert(
            (NodeKind::Commit, c.id.clone()),
            ImportNode {
                kind: NodeKind::Commit,
                key: c.id.clone(),
                label: plain(&c.summary),
                text: None,
                properties,
                evidence: evidence.clone(),
            },
        );
        for (path, change) in files.into_iter().take(MAX_FILES) {
            let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
            nodes
                .entry((NodeKind::File, path.clone()))
                .or_insert_with(|| ImportNode {
                    kind: NodeKind::File,
                    key: path.clone(),
                    label: plain(&name),
                    text: None,
                    properties: BTreeMap::new(),
                    evidence: evidence.clone(),
                });
            edges.push(ImportEdge {
                kind: EdgeKind::ChangedIn,
                from: (NodeKind::File, path),
                to: (NodeKind::Commit, c.id.clone()),
                properties: BTreeMap::from([("change".to_owned(), change.clone())]),
                evidence: evidence.clone(),
            });
        }
    }
    edges.sort_by(|a, b| (&a.from, &a.to).cmp(&(&b.from, &b.to)));
    Batch {
        source: "analysis:git_history".into(),
        revision: head.to_owned(),
        basis: "read from the repository's commit history".into(),
        nodes: nodes.into_values().collect(),
        edges,
        additive: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(id: &str, files: &[(&str, &str)]) -> HistoryCommit {
        HistoryCommit {
            id: id.repeat(40),
            short_id: id.repeat(7),
            summary: format!("Change {id}\tnow"),
            author: "Ada".into(),
            time: 1_700_000_000,
            files: files
                .iter()
                .map(|(p, c)| ((*p).into(), (*c).into()))
                .collect(),
        }
    }

    #[test]
    fn the_git_history_becomes_a_batch() {
        let many: Vec<(String, String)> = (0..305)
            .map(|i| (format!("ws/gen/{i:03}.rs"), "added".into()))
            .collect();
        let mut big = commit("c", &[]);
        big.files = many;
        let commits = [
            commit(
                "a",
                &[("ws/src/lib.rs", "modified"), ("other/x.rs", "added")],
            ),
            commit("b", &[("other/y.rs", "deleted")]),
            big,
        ];
        let b = git_history_batch("h", "ws/", &commits);
        assert!(b.additive);
        assert_eq!(
            (b.source.as_str(), b.revision.as_str()),
            ("analysis:git_history", "h")
        );
        let a = b.nodes.iter().find(|n| n.kind == NodeKind::Commit).unwrap();
        assert_eq!(
            (a.kind, a.key.as_str()),
            (NodeKind::Commit, "a".repeat(40).as_str())
        );
        assert_eq!(a.label, "Change a now");
        assert_eq!(a.properties["author"], "Ada");
        assert_eq!(a.properties["files"], "1");
        assert!(
            !a.properties.values().any(|v| v.contains('@')),
            "no e-mail address"
        );
        assert_eq!(a.evidence, ["commit aaaaaaa"]);
        assert!(
            !b.nodes.iter().any(|n| n.key == "b".repeat(40)),
            "no file in the workspace"
        );
        let c = b.nodes.iter().find(|n| n.key == "c".repeat(40)).unwrap();
        assert_eq!(
            (
                c.properties["files"].as_str(),
                c.properties["files_left_out"].as_str()
            ),
            ("305", "5")
        );
        let lib = b.nodes.iter().find(|n| n.key == "src/lib.rs").unwrap();
        assert_eq!((lib.kind, lib.label.as_str()), (NodeKind::File, "lib.rs"));
        assert!(!b.nodes.iter().any(|n| n.key.contains("x.rs")));
        assert_eq!(b.edges.len(), 1 + MAX_FILES);
        let e = b.edges.iter().find(|e| e.from.1 == "src/lib.rs").unwrap();
        assert_eq!(
            (e.kind, e.properties["change"].as_str()),
            (EdgeKind::ChangedIn, "modified")
        );
        assert_eq!(git_history_batch("h", "ws", &commits), b, "deterministic");
        assert_eq!(
            git_history_batch("h", "", &commits).nodes.len(),
            3 + 3 + MAX_FILES
        );
    }
}
