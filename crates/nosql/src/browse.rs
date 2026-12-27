//! One level of the browser tree (`SPEC-0310` behaviour 5), shared by the Database tool window and
//! MCP `browse_store`.
//!
//! Paths: MongoDB `[]` databases, `[db]` collections, `[db, coll]` the groups "indexes" and
//! "fields", `[db, coll, "indexes"|"fields"]` their entries. Redis `[]` databases, `[db]` keys
//! and groups of the first page, `[db, prefix]` (prefix ending in `:`) the keys under it.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    MongoSession, RedisSession, StoreError, StoreProfile, System, completion::scan_pattern,
    key_tree,
};

/// Keys read per tree level at most (behaviour 5).
pub const KEY_PAGE: usize = 500;

/// One child in the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BrowseItem {
    /// Name shown.
    pub label: String,
    /// Grey text (size, count, type, TTL).
    pub detail: String,
    /// Path of this item (to browse its children).
    pub path: Vec<String>,
    /// Whether it has children.
    pub expandable: bool,
    /// `database`, `collection`, `view`, `group`, `index`, `field`, `key`, `more`.
    pub kind: &'static str,
}

/// A level of the tree and the cursor of the next key page (Redis; 0 = complete).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BrowseLevel {
    /// Children.
    pub items: Vec<BrowseItem>,
    /// `SCAN` cursor to continue with; 0 when everything was listed.
    pub cursor: u64,
    /// The keys read for this level by full name, with type and remaining TTL (Redis): what a
    /// further page is joined with.
    #[serde(skip)]
    pub keys: BTreeMap<String, (String, Option<i64>)>,
}

impl BrowseLevel {
    fn complete(items: Vec<BrowseItem>) -> Self {
        Self {
            items,
            cursor: 0,
            keys: BTreeMap::new(),
        }
    }

    /// This level of `path` with the page read from its cursor (`SPEC-0310` v5 behaviour 9):
    /// groups of both pages become one row, and a key `SCAN` returned twice counts once.
    pub fn followed_by(mut self, path: &[String], next: BrowseLevel) -> BrowseLevel {
        self.keys.extend(next.keys);
        BrowseLevel {
            items: key_items(path, &self.keys, next.cursor),
            cursor: next.cursor,
            keys: self.keys,
        }
    }
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

fn ttl_text(ttl: Option<i64>) -> String {
    match ttl {
        None => String::new(),
        Some(s) => format!(" · TTL {s} s"),
    }
}

/// Children of `path` in the store of `profile` (connects with `password`).
pub async fn browse(
    profile: &StoreProfile,
    password: Option<ferris_idea_database::Secret>,
    path: &[String],
    cursor: u64,
) -> Result<BrowseLevel, StoreError> {
    match profile.system {
        System::Mongodb => {
            let s = MongoSession::connect(profile, password).await?;
            browse_mongo(&s, path).await.map(BrowseLevel::complete)
        }
        System::Redis => {
            let mut s = RedisSession::connect(profile, password).await?;
            browse_redis(&mut s, path, cursor).await
        }
    }
}

/// [`browse`] on an open MongoDB session.
pub async fn browse_mongo(
    s: &MongoSession,
    path: &[String],
) -> Result<Vec<BrowseItem>, StoreError> {
    let child = |extra: &str| {
        let mut p = path.to_vec();
        p.push(extra.to_owned());
        p
    };
    Ok(match path {
        [] => s
            .databases()
            .await?
            .into_iter()
            .map(|d| BrowseItem {
                path: child(&d.name),
                detail: size(d.size),
                label: d.name,
                expandable: true,
                kind: "database",
            })
            .collect(),
        [db] => s
            .collections(db)
            .await?
            .into_iter()
            .map(|c| BrowseItem {
                path: child(&c.name),
                detail: match c.count {
                    Some(n) => format!("{n} documents"),
                    None => c.kind.to_owned(),
                },
                label: c.name,
                expandable: c.kind != "view",
                kind: if c.kind == "view" {
                    "view"
                } else {
                    "collection"
                },
            })
            .collect(),
        [_, _] => ["indexes", "fields"]
            .iter()
            .map(|g| BrowseItem {
                label: (*g).to_owned(),
                detail: String::new(),
                path: child(g),
                expandable: true,
                kind: "group",
            })
            .collect(),
        [db, coll, g] if g == "indexes" => s
            .indexes(db, coll)
            .await?
            .into_iter()
            .map(|i| {
                let mut detail = i.keys.clone();
                if i.unique {
                    detail.push_str(" · unique");
                }
                if let Some(t) = i.ttl {
                    detail.push_str(&format!(" · TTL {t} s"));
                }
                BrowseItem {
                    path: child(&i.name),
                    label: i.name,
                    detail,
                    expandable: false,
                    kind: "index",
                }
            })
            .collect(),
        [db, coll, g] if g == "fields" => {
            let fields = s.sample_fields(db, coll).await?;
            fields
                .into_iter()
                .map(|f| BrowseItem {
                    path: child(&f.path),
                    detail: format!("{} · in {} sampled", f.types.join(" | "), f.count),
                    label: f.path,
                    expandable: false,
                    kind: "field",
                })
                .collect()
        }
        _ => {
            return Err(StoreError::Edit(format!(
                "no such tree path: {}",
                path.join(" / ")
            )));
        }
    })
}

/// [`browse`] on an open Redis session: `SCAN` until a page of [`KEY_PAGE`] keys or the end.
pub async fn browse_redis(
    s: &mut RedisSession,
    path: &[String],
    cursor: u64,
) -> Result<BrowseLevel, StoreError> {
    let (db, prefix) = match path {
        [] => {
            let items = s
                .databases()
                .await?
                .into_iter()
                .map(|(n, keys)| BrowseItem {
                    label: format!("db{n}"),
                    detail: format!("{keys} keys"),
                    path: vec![n.to_string()],
                    expandable: true,
                    kind: "database",
                })
                .collect();
            return Ok(BrowseLevel::complete(items));
        }
        [db] => (db, String::new()),
        [db, prefix] => (db, prefix.clone()),
        _ => {
            return Err(StoreError::Edit(format!(
                "no such tree path: {}",
                path.join(" / ")
            )));
        }
    };
    let db: u8 = db
        .parse()
        .map_err(|_| StoreError::Edit(format!("`{db}` is not a database number")))?;
    if db != s.db() {
        s.run(&format!("SELECT {db}"), None, false).await?;
    }
    let pattern = scan_pattern(&prefix);
    let mut keys = Vec::new();
    let mut next = cursor;
    for _ in 0..50 {
        let (c, page) = s.scan(&pattern, next, KEY_PAGE).await?;
        keys.extend(page);
        next = c;
        if next == 0 || keys.len() >= KEY_PAGE {
            break;
        }
    }
    let keys = keys
        .into_iter()
        .map(|k| {
            let name = String::from_utf8_lossy(&k.name).into_owned();
            (name, (k.kind, k.ttl))
        })
        .collect();
    Ok(BrowseLevel {
        items: key_items(path, &keys, next),
        cursor: next,
        keys,
    })
}

/// The rows of a level of keys: groups before keys, both sorted, then "more…" while `cursor` says
/// that keys are left.
fn key_items(
    path: &[String],
    keys: &BTreeMap<String, (String, Option<i64>)>,
    cursor: u64,
) -> Vec<BrowseItem> {
    let db = path.first().cloned().unwrap_or_default();
    let prefix = path.get(1).cloned().unwrap_or_default();
    let names: Vec<String> = keys
        .keys()
        .filter_map(|k| k.strip_prefix(&prefix).map(str::to_owned))
        .collect();
    let mut items = Vec::new();
    for node in key_tree(&names, ':') {
        if !node.children.is_empty() {
            let group = format!("{prefix}{}:", node.label);
            items.push(BrowseItem {
                label: format!("{}:", node.label),
                detail: format!("{} keys", node.keys - usize::from(node.key.is_some())),
                path: vec![db.clone(), group],
                expandable: true,
                kind: "group",
            });
        }
        if let Some(rest) = &node.key {
            let full = format!("{prefix}{rest}");
            let (kind, ttl) = keys.get(&full).cloned().unwrap_or_default();
            items.push(BrowseItem {
                label: node.label.clone(),
                detail: format!("{kind}{}", ttl_text(ttl)),
                path: vec![db.clone(), full],
                expandable: false,
                kind: "key",
            });
        }
    }
    if cursor != 0 {
        items.push(BrowseItem {
            label: "more…".into(),
            detail: format!("cursor {cursor}"),
            path: path.to_vec(),
            expandable: false,
            kind: "more",
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_ttls() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(73_728), "72.0 KB");
        assert_eq!(ttl_text(Some(5)), " · TTL 5 s");
        assert_eq!(ttl_text(None), "");
    }

    /// SPEC-0310 v5 AK-11.
    #[test]
    fn a_next_page_joins_groups_and_counts_each_key_once() {
        let path = ["0".to_owned()];
        let page = |names: &[&str], cursor: u64| {
            let keys: BTreeMap<_, _> = names
                .iter()
                .map(|n| ((*n).to_owned(), ("string".to_owned(), None)))
                .collect();
            BrowseLevel {
                items: key_items(&path, &keys, cursor),
                cursor,
                keys,
            }
        };
        let shown = |l: &BrowseLevel| -> Vec<String> {
            l.items
                .iter()
                .map(|i| format!("{} {}", i.label, i.detail))
                .collect()
        };
        let first = page(&["user:1", "user:2", "zeta"], 7);
        assert_eq!(
            shown(&first),
            ["user: 2 keys", "zeta string", "more… cursor 7"]
        );
        let two = first.followed_by(&path, page(&["user:2", "user:3", "cart:1", "alpha"], 9));
        assert_eq!(
            shown(&two),
            [
                "cart: 1 keys",
                "user: 3 keys",
                "alpha string",
                "zeta string",
                "more… cursor 9"
            ]
        );
        // A page without a new key still moves the cursor; the last page takes "more…" away.
        let all = two.followed_by(&path, page(&["user:1"], 0));
        assert_eq!(all.cursor, 0);
        assert_eq!(
            shown(&all),
            [
                "cart: 1 keys",
                "user: 3 keys",
                "alpha string",
                "zeta string"
            ]
        );
    }
}
