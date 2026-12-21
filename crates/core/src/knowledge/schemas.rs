//! A database schema as a batch of the knowledge graph (`SPEC-0372` behaviour 26j, ROADMAP
//! M14.2): the schema, its tables and views, and the tables their foreign keys reference, read by
//! the caller from the database's catalogue.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::import::{Batch, ImportEdge, ImportNode};
use super::model::{EdgeKind, NodeKind};

/// A table or view of a schema, as the catalogue tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaTable {
    /// Its name.
    pub name: String,
    /// `table` or `view`.
    pub kind: String,
    /// How many columns it has.
    pub columns: usize,
    /// Its foreign keys: the referenced table and the referencing columns.
    pub references: Vec<(String, Vec<String>)>,
}

/// The batch of the schema `schema` of the connection `connection` with its `tables`: the schema a
/// `schema` node keyed `<connection>/<schema>`, each table a `table` node keyed
/// `<connection>/<schema>.<table>` that the schema `contains`, and a table `references` each
/// table of the schema its foreign keys name; the source names the connection and the schema,
/// so the import of one schema never ends another's records (behaviour 26j).
pub fn schema_batch(connection: &str, schema: &str, tables: &[SchemaTable]) -> Batch {
    let place = format!("{connection}/{schema}");
    let evidence = vec![format!("catalogue of {place}")];
    let key = |table: &str| format!("{place}.{table}");
    let mut digest = Sha256::new();
    let mut nodes = vec![ImportNode {
        kind: NodeKind::Schema,
        key: place.clone(),
        label: schema.to_owned(),
        text: None,
        properties: BTreeMap::from([("connection".to_owned(), connection.to_owned())]),
        evidence: evidence.clone(),
    }];
    let mut edges = Vec::new();
    let mut tables: Vec<&SchemaTable> = tables.iter().collect();
    tables.sort_by(|a, b| a.name.cmp(&b.name));
    tables.dedup_by(|a, b| a.name == b.name);
    let known: std::collections::BTreeSet<&str> = tables.iter().map(|t| t.name.as_str()).collect();
    for t in tables {
        let mut properties = BTreeMap::from([
            ("kind".to_owned(), t.kind.clone()),
            ("columns".to_owned(), t.columns.to_string()),
        ]);
        // The referenced tables with the columns of every foreign key to them.
        let mut targets: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (target, columns) in &t.references {
            targets
                .entry(target.as_str())
                .or_default()
                .push(columns.join(", "));
        }
        for (target, columns) in targets {
            if target == t.name {
                properties.insert("references_itself".into(), columns.join("; "));
                continue;
            }
            if !known.contains(target) {
                // A table of another schema: named, since the import only joins this schema's.
                let other = properties.entry("references_elsewhere".into()).or_default();
                if !other.is_empty() {
                    other.push_str(", ");
                }
                other.push_str(target);
                continue;
            }
            edges.push(ImportEdge {
                kind: EdgeKind::References,
                from: (NodeKind::Table, key(&t.name)),
                to: (NodeKind::Table, key(target)),
                properties: BTreeMap::from([("columns".to_owned(), columns.join("; "))]),
                evidence: evidence.clone(),
            });
        }
        for (k, v) in &properties {
            digest.update(format!("{}\0{k}\0{v}\0", t.name).as_bytes());
        }
        nodes.push(ImportNode {
            kind: NodeKind::Table,
            key: key(&t.name),
            label: t.name.clone(),
            text: None,
            properties,
            evidence: evidence.clone(),
        });
        edges.push(ImportEdge {
            kind: EdgeKind::Contains,
            from: (NodeKind::Schema, place.clone()),
            to: (NodeKind::Table, key(&t.name)),
            properties: BTreeMap::new(),
            evidence: evidence.clone(),
        });
    }
    for e in &edges {
        digest.update(format!("{}\0{}\0{:?}\0", e.from.1, e.to.1, e.properties).as_bytes());
    }
    Batch {
        source: format!("analysis:schemas:{place}"),
        revision: hex(&digest.finalize()),
        basis: "read from the database's catalogue".into(),
        nodes,
        edges,
        additive: false,
    }
}

pub(super) fn hex(digest: &[u8]) -> String {
    digest.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(name: &str, references: &[(&str, &[&str])]) -> SchemaTable {
        SchemaTable {
            name: name.into(),
            kind: "table".into(),
            columns: 3,
            references: references
                .iter()
                .map(|(t, c)| ((*t).into(), c.iter().map(|c| (*c).into()).collect()))
                .collect(),
        }
    }

    /// AK-15: schema, tables, contains and references; a reference to itself or to another
    /// schema is a property, never a lost edge (behaviour 26j).
    #[test]
    fn a_schema_becomes_a_batch() {
        let b = schema_batch(
            "shop",
            "main",
            &[
                table(
                    "orders",
                    &[("customers", &["customer_id"]), ("audit.log", &["log_id"])],
                ),
                table("customers", &[("customers", &["referred_by"])]),
            ],
        );
        assert_eq!(b.source, "analysis:schemas:shop/main");
        assert!(!b.additive);
        let keys: Vec<(NodeKind, &str)> =
            b.nodes.iter().map(|n| (n.kind, n.key.as_str())).collect();
        assert_eq!(
            keys,
            [
                (NodeKind::Schema, "shop/main"),
                (NodeKind::Table, "shop/main.customers"),
                (NodeKind::Table, "shop/main.orders"),
            ]
        );
        assert_eq!(b.nodes[1].properties["references_itself"], "referred_by");
        assert_eq!(b.nodes[2].properties["references_elsewhere"], "audit.log");
        assert_eq!(b.nodes[2].properties["columns"], "3");
        let edges: Vec<(EdgeKind, &str, &str)> = b
            .edges
            .iter()
            .map(|e| (e.kind, e.from.1.as_str(), e.to.1.as_str()))
            .collect();
        assert_eq!(
            edges,
            [
                (EdgeKind::Contains, "shop/main", "shop/main.customers"),
                (
                    EdgeKind::References,
                    "shop/main.orders",
                    "shop/main.customers"
                ),
                (EdgeKind::Contains, "shop/main", "shop/main.orders"),
            ]
        );
        assert_eq!(b.edges[1].properties["columns"], "customer_id");
        assert_eq!(b.edges[1].evidence, ["catalogue of shop/main"]);
    }
}
