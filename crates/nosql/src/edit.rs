//! Edits with a preview (`SPEC-0311` behaviour 7, `SPEC-0312` behaviour 4).
//!
//! A MongoDB edit only touches the changed paths and carries the condition that they still hold
//! exactly the values read, type included, so a document changed since it was read is never
//! overwritten (IMP-0291). A Redis edit is an argument list, never a command line with interpolated
//! values; what must still hold when it runs is `RedisSession::apply`'s part.

use mongodb::bson::{Bson, Document, doc};

use crate::exact::{at_path, has_type, is_exactly, same};
use crate::view::compact;
use crate::{KeyValue, StoreError, ValueData};

/// One change to a document field.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldChange {
    /// Set `path` (dotted) to `new`; `old` is the value read (`None`: field was missing).
    Set {
        /// Dotted path.
        path: String,
        /// Value read.
        old: Option<Bson>,
        /// New value.
        new: Bson,
    },
    /// Remove `path`, which held `old`.
    Unset {
        /// Dotted path.
        path: String,
        /// Value read.
        old: Bson,
    },
}

/// A planned MongoDB write on one document.
#[derive(Debug, Clone, PartialEq)]
pub struct MongoEdit {
    /// Collection.
    pub collection: String,
    /// Filter: `_id` plus the condition that the changed paths still hold exactly what was read.
    pub filter: Document,
    /// `$set`/`$unset` update, or the replacement document.
    pub update: Document,
    /// Whether `update` replaces the document.
    pub replace: bool,
}

impl MongoEdit {
    /// The command that is sent, in the shell's notation. Text is compared by its characters, not by
    /// the collection's collation, for which `pen` and `PEN` may be the same.
    pub fn preview(&self) -> String {
        let method = if self.replace {
            "replaceOne"
        } else {
            "updateOne"
        };
        format!(
            r#"db.{}.{method}({}, {}, {{"collation":{{"locale":"simple"}}}})"#,
            self.collection,
            compact(&Bson::Document(self.filter.clone())),
            compact(&Bson::Document(self.update.clone()))
        )
    }
}

fn id_of(original: &Document) -> Result<Bson, StoreError> {
    original
        .get("_id")
        .cloned()
        .ok_or_else(|| StoreError::Edit("documents without `_id` cannot be edited".into()))
}

/// The filter for the document `id` while all `conditions` hold. `$eq` keeps an `_id` that is a
/// regular expression a value.
fn guarded(id: Bson, conditions: Vec<Bson>) -> Document {
    doc! {"_id": {"$eq": id}, "$expr": {"$and": conditions}}
}

/// Refuses a path that names another field than the person meant: one that leads through a list or
/// a value, or whose stored value is not `old`.
fn check_path(original: &Document, path: &str, old: Option<&Bson>) -> Result<(), StoreError> {
    if path == "_id" || path.starts_with("_id.") {
        return Err(StoreError::Edit("`_id` cannot be changed".into()));
    }
    let found = at_path(original, path).map_err(|at| {
        StoreError::Edit(format!(
            "`{path}` cannot be changed by itself, `{at}` is not a document; change `{at}` as a whole"
        ))
    })?;
    let unchanged = match (found, old) {
        (Some(a), Some(b)) => same(a, b),
        (None, None) => true,
        _ => false,
    };
    if unchanged {
        Ok(())
    } else {
        Err(StoreError::Edit(format!(
            "the old value of `{path}` is not the one that was read"
        )))
    }
}

/// Plans `updateOne` for `changes` to `original` (behaviour 7).
pub fn plan_update(
    collection: &str,
    original: &Document,
    changes: &[FieldChange],
) -> Result<MongoEdit, StoreError> {
    let id = id_of(original)?;
    if changes.is_empty() {
        return Err(StoreError::Edit("nothing changed".into()));
    }
    let mut parents: Vec<&str> = Vec::new();
    let mut conditions = Vec::new();
    let mut set = Document::new();
    let mut unset = Document::new();
    for change in changes {
        let (path, old) = match change {
            FieldChange::Set { path, old, .. } => (path, old.as_ref()),
            FieldChange::Unset { path, old } => (path, Some(old)),
        };
        check_path(original, path, old)?;
        // The documents around the field are still documents: a list of documents would give the
        // field's values as a list, and `$set` would write into a removed document again.
        for (at, _) in path.match_indices('.') {
            let parent = &path[..at];
            if !parents.contains(&parent) {
                parents.push(parent);
                conditions.push(has_type(format!("${parent}"), "object"));
            }
        }
        conditions.push(match old {
            Some(v) => is_exactly(format!("${path}"), v),
            None => has_type(format!("${path}"), "missing"),
        });
        match change {
            FieldChange::Set { path, new, .. } => set.insert(path.clone(), new.clone()),
            FieldChange::Unset { path, .. } => unset.insert(path.clone(), ""),
        };
    }
    let mut update = Document::new();
    if !set.is_empty() {
        update.insert("$set", set);
    }
    if !unset.is_empty() {
        update.insert("$unset", unset);
    }
    Ok(MongoEdit {
        collection: collection.to_owned(),
        filter: guarded(id, conditions),
        update,
        replace: false,
    })
}

/// Plans `replaceOne` of `original` by `replacement`, written only while the whole document is
/// exactly the original: a field added by someone else is a change too.
pub fn plan_replace(
    collection: &str,
    original: &Document,
    replacement: &Document,
) -> Result<MongoEdit, StoreError> {
    let id = id_of(original)?;
    if replacement.get("_id").is_some_and(|r| !same(r, &id)) {
        return Err(StoreError::Edit("`_id` cannot be changed".into()));
    }
    let mut update = replacement.clone();
    update.remove("_id");
    Ok(MongoEdit {
        collection: collection.to_owned(),
        filter: guarded(
            id,
            vec![is_exactly("$$ROOT", &Bson::Document(original.clone()))],
        ),
        update,
        replace: true,
    })
}

/// The changes that turn `original` into `edited`, nested documents path by path. A changed field
/// whose name a path cannot spell (empty, with a dot, or starting with `$`) is refused.
pub fn diff_documents(
    original: &Document,
    edited: &Document,
) -> Result<Vec<FieldChange>, StoreError> {
    let mut out = Vec::new();
    diff_into("", original, edited, &mut out)?;
    Ok(out)
}

fn diff_into(
    prefix: &str,
    a: &Document,
    b: &Document,
    out: &mut Vec<FieldChange>,
) -> Result<(), StoreError> {
    let path = |k: &str| {
        if k.is_empty() || k.contains('.') || k.starts_with('$') {
            Err(StoreError::Edit(format!(
                "the field name `{k}` cannot be part of a path; edit the whole document as JSON"
            )))
        } else if prefix.is_empty() {
            Ok(k.to_owned())
        } else {
            Ok(format!("{prefix}.{k}"))
        }
    };
    for (k, new) in b {
        match a.get(k) {
            Some(old) if same(old, new) => {}
            Some(Bson::Document(old_d)) if matches!(new, Bson::Document(_)) => {
                if let Bson::Document(new_d) = new {
                    diff_into(&path(k)?, old_d, new_d, out)?;
                }
            }
            old => out.push(FieldChange::Set {
                path: path(k)?,
                old: old.cloned(),
                new: new.clone(),
            }),
        }
    }
    for (k, old) in a {
        if !b.contains_key(k) {
            out.push(FieldChange::Unset {
                path: path(k)?,
                old: old.clone(),
            });
        }
    }
    Ok(())
}

/// A Redis edit (behaviour 4).
#[derive(Debug, Clone, PartialEq)]
pub enum RedisEdit {
    /// `SET key value KEEPTTL`
    SetString {
        /// Key.
        key: Vec<u8>,
        /// Value.
        value: Vec<u8>,
    },
    /// `EXPIRE key seconds` or `PERSIST key` (`None`).
    Ttl {
        /// Key.
        key: Vec<u8>,
        /// Seconds; `None` removes the TTL.
        seconds: Option<u64>,
    },
    /// `RENAMENX key new` — refused when `new` exists.
    Rename {
        /// Key.
        key: Vec<u8>,
        /// New name.
        to: Vec<u8>,
    },
    /// `UNLINK key`
    Delete {
        /// Key.
        key: Vec<u8>,
    },
    /// `HSET key field value`
    HashSet {
        /// Key.
        key: Vec<u8>,
        /// Field.
        field: Vec<u8>,
        /// Value.
        value: Vec<u8>,
    },
    /// `HDEL key field`
    HashRemove {
        /// Key.
        key: Vec<u8>,
        /// Field.
        field: Vec<u8>,
    },
    /// `LSET key index value`
    ListSet {
        /// Key.
        key: Vec<u8>,
        /// Index.
        index: i64,
        /// Value.
        value: Vec<u8>,
    },
    /// `RPUSH key value`
    ListAppend {
        /// Key.
        key: Vec<u8>,
        /// Value.
        value: Vec<u8>,
    },
    /// `LSET key index mark` and `LREM key 1 mark`: `LREM` alone removes the first element with
    /// an equal value, which may be another one. Made by [`RedisEdit::list_remove`].
    ListRemove {
        /// Key.
        key: Vec<u8>,
        /// Index.
        index: usize,
        /// The element that was read there.
        value: Vec<u8>,
        /// A value that none of the elements before it has.
        mark: Vec<u8>,
    },
    /// `SADD key member`
    SetAdd {
        /// Key.
        key: Vec<u8>,
        /// Member.
        member: Vec<u8>,
    },
    /// `SREM key member`
    SetRemove {
        /// Key.
        key: Vec<u8>,
        /// Member.
        member: Vec<u8>,
    },
    /// `ZADD key score member`
    ZsetAdd {
        /// Key.
        key: Vec<u8>,
        /// Member.
        member: Vec<u8>,
        /// Score.
        score: f64,
    },
    /// `ZREM key member`
    ZsetRemove {
        /// Key.
        key: Vec<u8>,
        /// Member.
        member: Vec<u8>,
    },
}

impl RedisEdit {
    /// Removes the element at `index` of the list as it was `seen`, and no other of equal value.
    pub fn list_remove(seen: &KeyValue, index: usize) -> Result<Self, StoreError> {
        let items = match &seen.data {
            ValueData::Items(items) if seen.kind == "list" => items,
            _ => return Err(StoreError::Edit("the key is not a list".into())),
        };
        let Some(value) = items.get(index) else {
            return Err(StoreError::Edit(format!(
                "element {index} was not read, so it cannot be removed"
            )));
        };
        // `LREM` begins at the head: elements behind the marked one do not matter.
        let mut mark = b"ferris-idea:removed".to_vec();
        while items[..index].contains(&mark) {
            mark.push(b'~');
        }
        Ok(RedisEdit::ListRemove {
            key: seen.key.clone(),
            index,
            value: value.clone(),
            mark,
        })
    }

    /// The key it changes.
    pub fn key(&self) -> &[u8] {
        match self {
            RedisEdit::SetString { key, .. }
            | RedisEdit::Ttl { key, .. }
            | RedisEdit::Rename { key, .. }
            | RedisEdit::Delete { key }
            | RedisEdit::HashSet { key, .. }
            | RedisEdit::HashRemove { key, .. }
            | RedisEdit::ListSet { key, .. }
            | RedisEdit::ListAppend { key, .. }
            | RedisEdit::ListRemove { key, .. }
            | RedisEdit::SetAdd { key, .. }
            | RedisEdit::SetRemove { key, .. }
            | RedisEdit::ZsetAdd { key, .. }
            | RedisEdit::ZsetRemove { key, .. } => key,
        }
    }

    /// Whether it can write a key that does not exist yet.
    pub fn creates(&self) -> bool {
        matches!(
            self,
            RedisEdit::SetString { .. }
                | RedisEdit::HashSet { .. }
                | RedisEdit::ListAppend { .. }
                | RedisEdit::SetAdd { .. }
                | RedisEdit::ZsetAdd { .. }
        )
    }

    /// The commands as argument lists; more than one run as one transaction.
    pub fn commands(&self) -> Vec<Vec<Vec<u8>>> {
        let b = |s: &str| s.as_bytes().to_vec();
        vec![match self {
            RedisEdit::SetString { key, value } => {
                vec![b("SET"), key.clone(), value.clone(), b("KEEPTTL")]
            }
            RedisEdit::Ttl {
                key,
                seconds: Some(s),
            } => vec![b("EXPIRE"), key.clone(), b(&s.to_string())],
            RedisEdit::Ttl { key, seconds: None } => vec![b("PERSIST"), key.clone()],
            RedisEdit::Rename { key, to } => vec![b("RENAMENX"), key.clone(), to.clone()],
            RedisEdit::Delete { key } => vec![b("UNLINK"), key.clone()],
            RedisEdit::HashSet { key, field, value } => {
                vec![b("HSET"), key.clone(), field.clone(), value.clone()]
            }
            RedisEdit::HashRemove { key, field } => vec![b("HDEL"), key.clone(), field.clone()],
            RedisEdit::ListSet { key, index, value } => {
                vec![b("LSET"), key.clone(), b(&index.to_string()), value.clone()]
            }
            RedisEdit::ListAppend { key, value } => vec![b("RPUSH"), key.clone(), value.clone()],
            RedisEdit::ListRemove {
                key, index, mark, ..
            } => {
                return vec![
                    vec![b("LSET"), key.clone(), b(&index.to_string()), mark.clone()],
                    vec![b("LREM"), key.clone(), b("1"), mark.clone()],
                ];
            }
            RedisEdit::SetAdd { key, member } => vec![b("SADD"), key.clone(), member.clone()],
            RedisEdit::SetRemove { key, member } => vec![b("SREM"), key.clone(), member.clone()],
            RedisEdit::ZsetAdd { key, member, score } => vec![
                b("ZADD"),
                key.clone(),
                b(&score.to_string()),
                member.clone(),
            ],
            RedisEdit::ZsetRemove { key, member } => vec![b("ZREM"), key.clone(), member.clone()],
        }]
    }

    /// The commands as `redis-cli` would take them (quoted where needed), one on each line.
    pub fn preview(&self) -> String {
        let commands = self.commands();
        let lines: Vec<String> = commands.iter().map(|c| command_line(c)).collect();
        lines.join("\n")
    }
}

fn command_line(args: &[Vec<u8>]) -> String {
    args.iter()
        .map(|a| {
            let s = String::from_utf8_lossy(a);
            if !a.is_empty()
                && a.iter()
                    .all(|c| c.is_ascii_graphic() && *c != b'"' && *c != b'\'')
            {
                s.into_owned()
            } else {
                let mut q = String::from("\"");
                for &c in a {
                    match c {
                        b'"' => q.push_str("\\\""),
                        b'\\' => q.push_str("\\\\"),
                        b'\n' => q.push_str("\\n"),
                        0x20..=0x7e => q.push(c as char),
                        _ => q.push_str(&format!("\\x{c:02x}")),
                    }
                }
                q.push('"');
                q
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_sets_only_changed_paths_and_filters_on_old_values() {
        let original = doc! {"_id": 7, "name": "pen", "dim": {"w": 1, "h": 2}, "old": true};
        let edited = doc! {"_id": 7, "name": "pencil", "dim": {"w": 1, "h": 3}, "colour": "red"};
        let changes = diff_documents(&original, &edited).unwrap();
        let edit = plan_update("items", &original, &changes).unwrap();
        assert_eq!(
            edit.filter,
            doc! {"_id": {"$eq": 7}, "$expr": {"$and": [
                is_exactly("$name", &"pen".into()),
                has_type("$dim", "object"),
                is_exactly("$dim.h", &2.into()),
                has_type("$colour", "missing"),
                is_exactly("$old", &true.into()),
            ]}}
        );
        assert_eq!(
            edit.update,
            doc! {"$set": {"name": "pencil", "dim.h": 3, "colour": "red"}, "$unset": {"old": ""}}
        );
        let preview = edit.preview();
        assert!(
            preview.starts_with(r#"db.items.updateOne({"_id":{"$eq":7},"$expr":{"$and":[{"$and":[{"$eq":["$name",{"$literal":"pen"}]},{"$eq":[{"$type":["$name"]},"string"]}]},"#),
            "{preview}"
        );
        assert!(
            preview.ends_with(r#", {"$set":{"name":"pencil","dim.h":3,"colour":"red"},"$unset":{"old":""}}, {"collation":{"locale":"simple"}})"#),
            "{preview}"
        );
    }

    #[test]
    fn replace_compares_the_whole_original_and_ids_are_kept() {
        let original = doc! {"_id": 1, "a": 1};
        let edit = plan_replace("c", &original, &doc! {"_id": 1, "b": 2}).unwrap();
        assert_eq!(
            edit.filter,
            doc! {"_id": {"$eq": 1}, "$expr": {"$and": [
                is_exactly("$$ROOT", &original.clone().into())
            ]}}
        );
        assert_eq!(edit.update, doc! {"b": 2});
        assert!(edit.replace);
        assert!(plan_replace("c", &original, &doc! {"_id": 2}).is_err());
        assert!(plan_replace("c", &original, &doc! {"_id": 1.0}).is_err());
    }

    #[test]
    fn a_change_that_a_path_cannot_name_is_refused() {
        // `a.b` as a name is another field than `b` inside `a`.
        for name in ["a.b", "$a", ""] {
            let mut edited = doc! {"_id": 1, "a": {"b": 1}};
            edited.insert(name, 2);
            let err = diff_documents(&doc! {"_id": 1, "a": {"b": 1}}, &edited)
                .unwrap_err()
                .to_string();
            assert!(err.contains("edit the whole document"), "{err}");
        }
        let set = |path: &str, old: Option<Bson>| {
            let change = FieldChange::Set {
                path: path.into(),
                old,
                new: 9.into(),
            };
            plan_update("c", &doc! {"_id": 1, "l": [1], "n": 1}, &[change])
        };
        let err = set("l.0", Some(1.into())).unwrap_err().to_string();
        assert!(err.contains("change `l` as a whole"), "{err}");
        assert!(set("n", Some(1.0.into())).is_err(), "not the value read");
        assert!(set("n", None).is_err(), "the field was there");
        assert!(set("n", Some(1.into())).is_ok());
    }

    #[test]
    fn documents_without_id_and_id_changes_are_refused() {
        let err = plan_update("c", &doc! {"a": 1}, &[])
            .unwrap_err()
            .to_string();
        assert!(err.contains("without `_id`"), "{err}");
        let change = FieldChange::Set {
            path: "_id".into(),
            old: Some(Bson::Int32(1)),
            new: Bson::Int32(2),
        };
        assert!(plan_update("c", &doc! {"_id": 1}, &[change]).is_err());
        assert!(plan_update("c", &doc! {"_id": 1}, &[]).is_err());
    }

    #[test]
    fn redis_edits_are_argument_lists() {
        let k = b"user:1".to_vec();
        assert_eq!(
            RedisEdit::SetString {
                key: k.clone(),
                value: b"a b".to_vec()
            }
            .preview(),
            "SET user:1 \"a b\" KEEPTTL"
        );
        assert_eq!(
            RedisEdit::Ttl {
                key: k.clone(),
                seconds: Some(60)
            }
            .preview(),
            "EXPIRE user:1 60"
        );
        assert_eq!(
            RedisEdit::Ttl {
                key: k.clone(),
                seconds: None
            }
            .preview(),
            "PERSIST user:1"
        );
        assert_eq!(
            RedisEdit::Rename {
                key: k.clone(),
                to: b"user:2".to_vec()
            }
            .commands()[0][0],
            b"RENAMENX".to_vec()
        );
        assert_eq!(
            RedisEdit::SetRemove {
                key: k.clone(),
                member: vec![0xff]
            }
            .preview(),
            "SREM user:1 \"\\xff\""
        );
        assert_eq!(
            RedisEdit::ZsetAdd {
                key: k,
                member: b"m".to_vec(),
                score: 2.5
            }
            .preview(),
            "ZADD user:1 2.5 m"
        );
    }

    #[test]
    fn a_list_element_is_marked_before_it_is_removed() {
        let list = |items: &[&str]| KeyValue {
            kind: "list".into(),
            total: items.len() as u64,
            data: ValueData::Items(items.iter().map(|i| i.as_bytes().to_vec()).collect()),
            ..KeyValue::absent(b"l")
        };
        let preview =
            |items: &[&str], i| RedisEdit::list_remove(&list(items), i).unwrap().preview();
        assert_eq!(
            preview(&["a", "b", "a"], 2),
            "LSET l 2 ferris-idea:removed\nLREM l 1 ferris-idea:removed"
        );
        // An element before it that looks like the mark is not taken for it.
        assert_eq!(
            preview(&["ferris-idea:removed", "a"], 1),
            "LSET l 1 ferris-idea:removed~\nLREM l 1 ferris-idea:removed~"
        );
        assert!(RedisEdit::list_remove(&list(&["a"]), 1).is_err());
        assert!(RedisEdit::list_remove(&KeyValue::absent(b"l"), 0).is_err());
    }
}
