//! The workspace's tests as a batch of the knowledge graph (`SPEC-0372` behaviour 26k, ROADMAP
//! M14.2): each test the run markers find, the file that defines it, and the files a test file
//! tests by the naming rules of related files, read by the caller.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::import::{Batch, ImportEdge, ImportNode};
use super::model::{EdgeKind, NodeKind};
use super::schemas::hex;

/// One test of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestCase {
    /// The class, suite or module path it belongs to; empty for none.
    pub group: String,
    /// Its name.
    pub name: String,
    /// The runner: `junit`, `js`, `pytest`, `go` or `rust`.
    pub runner: String,
}

/// A file of the workspace with its tests and the files it tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestSourceFile {
    /// Workspace-relative path with `/`.
    pub path: String,
    /// Its tests, in document order.
    pub cases: Vec<TestCase>,
    /// Workspace-relative paths of the files it tests.
    pub subjects: Vec<String>,
}

fn file_node(path: &str, evidence: &[String]) -> ImportNode {
    ImportNode {
        kind: NodeKind::File,
        key: path.to_owned(),
        label: path.rsplit('/').next().unwrap_or(path).to_owned(),
        text: None,
        properties: BTreeMap::new(),
        evidence: evidence.to_vec(),
    }
}

/// The batch of `files`: a file with a test is a `file` node that `defines` each test, a `test`
/// node keyed `<path>#<group>::<name>` (`<path>#<name>` without a group), `~2`, `~3` … for a
/// name repeated; the file `tests` each of its subjects, a `file` node too (behaviour 26k).
pub fn tests_batch(files: &[TestSourceFile]) -> Batch {
    let mut nodes: BTreeMap<(NodeKind, String), ImportNode> = BTreeMap::new();
    let mut edges = Vec::new();
    let mut digest = Sha256::new();
    let mut files: Vec<&TestSourceFile> = files.iter().filter(|f| !f.cases.is_empty()).collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    for f in files {
        let evidence = vec![format!("run markers of {}", f.path)];
        nodes.insert(
            (NodeKind::File, f.path.clone()),
            file_node(&f.path, &evidence),
        );
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for c in &f.cases {
            let base = if c.group.is_empty() {
                format!("{}#{}", f.path, c.name)
            } else {
                format!("{}#{}::{}", f.path, c.group, c.name)
            };
            let count = seen.entry(base.clone()).or_default();
            *count += 1;
            let key = if *count == 1 {
                base
            } else {
                format!("{base}~{count}")
            };
            digest.update(format!("{key}\0{}\0", c.runner).as_bytes());
            let mut properties = BTreeMap::from([("runner".to_owned(), c.runner.clone())]);
            if !c.group.is_empty() {
                properties.insert("group".into(), c.group.clone());
            }
            nodes.insert(
                (NodeKind::Test, key.clone()),
                ImportNode {
                    kind: NodeKind::Test,
                    key: key.clone(),
                    label: c.name.chars().take(200).collect(),
                    text: None,
                    properties,
                    evidence: evidence.clone(),
                },
            );
            edges.push(ImportEdge {
                kind: EdgeKind::Defines,
                from: (NodeKind::File, f.path.clone()),
                to: (NodeKind::Test, key),
                properties: BTreeMap::new(),
                evidence: evidence.clone(),
            });
        }
        let mut subjects: Vec<&String> = f.subjects.iter().filter(|s| **s != f.path).collect();
        subjects.sort();
        subjects.dedup();
        for s in subjects {
            digest.update(format!("{}\0tests\0{s}\0", f.path).as_bytes());
            nodes
                .entry((NodeKind::File, s.clone()))
                .or_insert_with(|| file_node(s, &evidence));
            edges.push(ImportEdge {
                kind: EdgeKind::Tests,
                from: (NodeKind::File, f.path.clone()),
                to: (NodeKind::File, s.clone()),
                properties: BTreeMap::new(),
                evidence: evidence.clone(),
            });
        }
    }
    Batch {
        source: "analysis:tests".into(),
        revision: hex(&digest.finalize()),
        basis: "read from the run markers and naming rules of the workspace's files".into(),
        nodes: nodes.into_values().collect(),
        edges,
        additive: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(group: &str, name: &str) -> TestCase {
        TestCase {
            group: group.into(),
            name: name.into(),
            runner: "pytest".into(),
        }
    }

    /// AK-15: tests, the files defining them, repeated names and the files tested (behaviour
    /// 26k).
    #[test]
    fn the_tests_become_a_batch() {
        let b = tests_batch(&[
            TestSourceFile {
                path: "tests/test_cart.py".into(),
                cases: vec![
                    case("TestCart", "test_add"),
                    case("", "test_total"),
                    case("", "test_total"),
                ],
                subjects: vec!["cart.py".into(), "cart.py".into()],
            },
            TestSourceFile {
                path: "cart.py".into(),
                cases: Vec::new(),
                subjects: Vec::new(),
            },
        ]);
        assert_eq!(b.source, "analysis:tests");
        let keys: Vec<(NodeKind, &str)> =
            b.nodes.iter().map(|n| (n.kind, n.key.as_str())).collect();
        assert_eq!(
            keys,
            [
                (NodeKind::File, "cart.py"),
                (NodeKind::File, "tests/test_cart.py"),
                (NodeKind::Test, "tests/test_cart.py#TestCart::test_add"),
                (NodeKind::Test, "tests/test_cart.py#test_total"),
                (NodeKind::Test, "tests/test_cart.py#test_total~2"),
            ]
        );
        assert_eq!(b.nodes[2].label, "test_add");
        assert_eq!(b.nodes[2].properties["group"], "TestCart");
        assert_eq!(b.nodes[3].properties["runner"], "pytest");
        let edges: Vec<(EdgeKind, &str)> =
            b.edges.iter().map(|e| (e.kind, e.to.1.as_str())).collect();
        assert_eq!(
            edges,
            [
                (EdgeKind::Defines, "tests/test_cart.py#TestCart::test_add"),
                (EdgeKind::Defines, "tests/test_cart.py#test_total"),
                (EdgeKind::Defines, "tests/test_cart.py#test_total~2"),
                (EdgeKind::Tests, "cart.py"),
            ]
        );
    }
}
