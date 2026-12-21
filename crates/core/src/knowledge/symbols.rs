//! Every symbol of the workspace as a batch of the knowledge graph (`SPEC-0372` behaviour 26i,
//! ROADMAP M14.2): the files that declare one, their classes, interfaces, functions and methods,
//! and how they nest, read by the caller with the syntax trees of the languages it knows.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::import::{Batch, ImportEdge, ImportNode};
use super::model::{EdgeKind, NodeKind};

/// One declaration of a file, as the syntax tree tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// Name of the declared symbol.
    pub name: String,
    /// `class`, `interface`, `method` or `function`.
    pub kind: String,
    /// 0-based first line of its node.
    pub start_line: usize,
    /// 0-based last line of its node.
    pub end_line: usize,
}

/// A file of the workspace with its declarations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolFile {
    /// Workspace-relative path with `/`.
    pub path: String,
    /// Its declarations, in any order.
    pub declarations: Vec<Declaration>,
}

/// The batch of `files`: each file that declares a symbol is a `file` node and `defines` its
/// outermost symbols; each symbol is a `symbol` node keyed `<path>#<Outer>.<name>`, with `~2`,
/// `~3` … for the second and later of the same name in the same place (overloads), so a key
/// stays when lines move; a symbol `contains` the ones declared inside it (behaviour 26i).
pub fn symbols_batch(files: &[SymbolFile]) -> Batch {
    let mut nodes: Vec<ImportNode> = Vec::new();
    let mut edges = Vec::new();
    let mut digest = Sha256::new();
    let mut files: Vec<&SymbolFile> = files
        .iter()
        .filter(|f| !f.declarations.is_empty())
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    for f in files {
        let evidence = vec![format!("declared in {}", f.path)];
        let name = f.path.rsplit('/').next().unwrap_or(&f.path).to_owned();
        nodes.push(ImportNode {
            kind: NodeKind::File,
            key: f.path.clone(),
            label: name,
            text: None,
            properties: BTreeMap::new(),
            evidence: evidence.clone(),
        });
        let mut spans: Vec<&Declaration> = f.declarations.iter().collect();
        spans.sort_by(|a, b| {
            (a.start_line, std::cmp::Reverse(a.end_line), &a.name).cmp(&(
                b.start_line,
                std::cmp::Reverse(b.end_line),
                &b.name,
            ))
        });
        // The enclosing symbols of the current one: (end line, key, qualified name).
        let mut stack: Vec<(usize, String, String)> = Vec::new();
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for d in spans {
            while stack
                .last()
                .is_some_and(|(end, ..)| *end < d.end_line || *end < d.start_line)
            {
                stack.pop();
            }
            let qualified = match stack.last() {
                Some((_, _, outer)) => format!("{outer}.{}", d.name),
                None => d.name.clone(),
            };
            let count = seen.entry(qualified.clone()).or_default();
            *count += 1;
            let qualified = if *count == 1 {
                qualified
            } else {
                format!("{qualified}~{count}")
            };
            let key = format!("{}#{qualified}", f.path);
            digest.update(key.as_bytes());
            digest.update([0]);
            digest.update(d.kind.as_bytes());
            digest.update([0]);
            nodes.push(ImportNode {
                kind: NodeKind::Symbol,
                key: key.clone(),
                label: d.name.clone(),
                text: None,
                properties: BTreeMap::from([("kind".to_owned(), d.kind.clone())]),
                evidence: evidence.clone(),
            });
            let (kind, from) = match stack.last() {
                Some((_, outer, _)) => (EdgeKind::Contains, (NodeKind::Symbol, outer.clone())),
                None => (EdgeKind::Defines, (NodeKind::File, f.path.clone())),
            };
            edges.push(ImportEdge {
                kind,
                from,
                to: (NodeKind::Symbol, key.clone()),
                properties: BTreeMap::new(),
                evidence: evidence.clone(),
            });
            stack.push((d.end_line, key, qualified));
        }
    }
    let revision = digest
        .finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    Batch {
        source: "analysis:symbols".into(),
        revision,
        basis: "read from the syntax trees of the workspace's files".into(),
        nodes,
        edges,
        additive: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl(name: &str, kind: &str, start_line: usize, end_line: usize) -> Declaration {
        Declaration {
            name: name.into(),
            kind: kind.into(),
            start_line,
            end_line,
        }
    }

    /// AK-14: files, symbols, nesting, overloads and stable keys (behaviour 26i).
    #[test]
    fn the_symbols_become_a_batch() {
        let files = [
            SymbolFile {
                path: "src/shop.java".into(),
                declarations: vec![
                    decl("add", "method", 3, 5),
                    decl("Cart", "class", 1, 12),
                    decl("add", "method", 7, 9),
                    decl("main", "function", 14, 16),
                ],
            },
            SymbolFile {
                path: "README.md".into(),
                declarations: Vec::new(),
            },
        ];
        let b = symbols_batch(&files);
        assert_eq!(b.source, "analysis:symbols");
        assert!(!b.additive, "a symbol that is gone is ended");
        let keys: Vec<&str> = b.nodes.iter().map(|n| n.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "src/shop.java",
                "src/shop.java#Cart",
                "src/shop.java#Cart.add",
                "src/shop.java#Cart.add~2",
                "src/shop.java#main",
            ],
            "a file without a symbol is left out"
        );
        assert_eq!(b.nodes[0].kind, NodeKind::File);
        assert_eq!(b.nodes[0].label, "shop.java");
        assert_eq!(b.nodes[2].label, "add");
        assert_eq!(b.nodes[2].properties["kind"], "method");
        assert_eq!(b.nodes[2].evidence, ["declared in src/shop.java"]);
        let edges: Vec<(EdgeKind, &str, &str)> = b
            .edges
            .iter()
            .map(|e| (e.kind, e.from.1.as_str(), e.to.1.as_str()))
            .collect();
        assert_eq!(
            edges,
            [
                (EdgeKind::Defines, "src/shop.java", "src/shop.java#Cart"),
                (
                    EdgeKind::Contains,
                    "src/shop.java#Cart",
                    "src/shop.java#Cart.add"
                ),
                (
                    EdgeKind::Contains,
                    "src/shop.java#Cart",
                    "src/shop.java#Cart.add~2"
                ),
                (EdgeKind::Defines, "src/shop.java", "src/shop.java#main"),
            ]
        );
        // Lines that move keep keys and revision.
        let moved: Vec<SymbolFile> = files
            .iter()
            .map(|f| SymbolFile {
                path: f.path.clone(),
                declarations: f
                    .declarations
                    .iter()
                    .map(|d| decl(&d.name, &d.kind, d.start_line + 4, d.end_line + 4))
                    .collect(),
            })
            .collect();
        let again = symbols_batch(&moved);
        assert_eq!(again.revision, b.revision);
        assert_eq!(again.nodes, b.nodes);
    }
}
