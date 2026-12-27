//! Changes asked for by names instead of cells (`SPEC-0310` behaviour 17): an agent names the
//! document or key, what to do and where; what was read gets bytes to tell it from later states.

use mongodb::bson::spec::BinarySubtype;
use mongodb::bson::{Binary, Bson, Document, doc, to_vec};

use crate::{
    KeyValue, StoreChange, StoreError, StoreSession, ValueData, add_element, change_field,
    change_row, delete_key, remove_row, rename_key, set_expiry,
};

/// What is changed.
#[derive(Debug, Clone)]
pub enum StoreTarget {
    /// The document with this `_id` in this collection.
    Document(String, Bson),
    /// The key with this name.
    Key(String),
}

/// What happens to it. `at` names the field, the member or the index of an element.
#[derive(Debug, Clone)]
pub enum NamedChange {
    /// A field, an element, a score or a string gets the value `text`.
    Set {
        /// The part; `None` for a string.
        at: Option<String>,
        /// The value as typed into a cell.
        text: String,
    },
    /// A field, an element or a member is added, typed as in the window.
    Add(String),
    /// A field, an element or a member goes.
    Remove {
        /// The part.
        at: String,
    },
    /// The key expires in so many seconds, or never when the text is empty.
    Expire(String),
    /// The key gets another name.
    Rename(String),
    /// The key goes.
    Delete,
}

/// A document or a key as it was read.
#[derive(Debug, Clone)]
pub enum SeenValue {
    /// A document of this collection.
    Document(String, Document),
    /// A key.
    Key(KeyValue),
}

fn refuse<T>(why: impl Into<String>) -> Result<T, StoreError> {
    Err(StoreError::Edit(why.into()))
}

fn raw(bytes: &[u8]) -> Bson {
    Bson::Binary(Binary {
        subtype: BinarySubtype::Generic,
        bytes: bytes.to_vec(),
    })
}

/// The row of `seen` that `at` names.
fn row(seen: &KeyValue, at: &str) -> Result<usize, StoreError> {
    let name = at.as_bytes();
    let found = match &seen.data {
        ValueData::Pairs(pairs) => pairs.iter().position(|(field, _)| field == name),
        ValueData::Scored(scored) => scored.iter().position(|(member, _)| member == name),
        ValueData::Items(items) if seen.kind == "list" => {
            at.parse().ok().filter(|index| *index < items.len())
        }
        ValueData::Items(items) => items.iter().position(|member| member == name),
        ValueData::String(_) => return refuse("a string has no parts: leave out `at`"),
        ValueData::Stream(_) => return refuse("entries of a stream cannot be changed"),
        ValueData::None => None,
    };
    let part = if seen.shown() < seen.total {
        format!(
            " among the {} of {} that were read",
            seen.shown(),
            seen.total
        )
    } else {
        String::new()
    };
    found.ok_or_else(|| StoreError::Edit(format!("the {} has no `{at}`{part}", seen.kind)))
}

impl SeenValue {
    /// Bytes that are the same only while the whole value read is the same: types, order, number of
    /// elements and the moment it expires, but not the seconds that are left.
    pub fn bytes(&self, database: &str) -> Result<Vec<u8>, StoreError> {
        let whole = match self {
            SeenValue::Document(collection, document) => {
                doc! {"db": database, "in": collection, "document": document.clone()}
            }
            SeenValue::Key(v) => {
                let data: Vec<Bson> = match &v.data {
                    ValueData::None => Vec::new(),
                    ValueData::String(s) => vec![raw(s)],
                    ValueData::Items(items) => items.iter().map(|i| raw(i)).collect(),
                    ValueData::Pairs(p) => p.iter().flat_map(|(f, v)| [raw(f), raw(v)]).collect(),
                    ValueData::Scored(s) => s
                        .iter()
                        .flat_map(|(m, n)| [raw(m), Bson::Double(*n)])
                        .collect(),
                    ValueData::Stream(entries) => entries
                        .iter()
                        .map(|(id, fields)| {
                            let fields = fields.iter().flat_map(|(f, v)| [raw(f), raw(v)]);
                            Bson::Array([Bson::from(id)].into_iter().chain(fields).collect())
                        })
                        .collect(),
                };
                doc! {
                    "db": database, "key": raw(&v.key), "kind": &v.kind, "total": v.total as i64,
                    "expires": v.ttl.is_some(), "at": v.expires_at, "data": data,
                }
            }
        };
        to_vec(&whole).map_err(|e| StoreError::Edit(e.to_string()))
    }

    /// Plans `change`; the same rules as in the window (behaviour 16).
    pub fn plan(&self, database: &str, change: &NamedChange) -> Result<StoreChange, StoreError> {
        let seen = match self {
            SeenValue::Document(collection, document) => {
                return match change {
                    NamedChange::Set { at: Some(at), text } => {
                        change_field(database, collection, document, at, text)
                    }
                    NamedChange::Set { at: None, .. } => refuse("name the field in `at`"),
                    _ => refuse("of a document only a field is set; the rest is a console command"),
                };
            }
            SeenValue::Key(seen) => seen,
        };
        if !seen.exists() {
            return refuse("the key does not exist");
        }
        match change {
            NamedChange::Set { at, text } => {
                let (row, column) = match (at, &seen.data) {
                    (None, ValueData::String(_)) => (0, 0),
                    (None, _) => return refuse("name the field, member or index in `at`"),
                    (Some(_), ValueData::Items(_)) if seen.kind == "set" => {
                        return refuse(
                            "a member has no value: add the new one and remove this one",
                        );
                    }
                    (Some(at), _) => (row(seen, at)?, 1),
                };
                change_row(database, seen, row, column, text)
            }
            NamedChange::Add(line) => add_element(database, seen, line),
            NamedChange::Remove { at } => remove_row(database, seen, row(seen, at)?),
            NamedChange::Expire(text) => set_expiry(database, seen, text),
            NamedChange::Rename(to) => rename_key(database, seen, to),
            NamedChange::Delete => Ok(delete_key(database, seen)),
        }
    }
}

impl StoreSession {
    /// Reads `target` in `database`.
    pub async fn seen(
        &mut self,
        database: &str,
        target: &StoreTarget,
    ) -> Result<SeenValue, StoreError> {
        match (target, self) {
            (StoreTarget::Key(key), session) => Ok(SeenValue::Key(
                session.value(database, key.as_bytes()).await?,
            )),
            (StoreTarget::Document(collection, id), StoreSession::Mongodb(s)) => {
                let document = s.document(database, collection, id).await?;
                Ok(SeenValue::Document(collection.clone(), document))
            }
            _ => refuse("a Redis store has keys, no documents"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(s: &str) -> Vec<u8> {
        s.as_bytes().to_vec()
    }

    fn key(kind: &str, total: u64, data: ValueData) -> KeyValue {
        KeyValue {
            kind: kind.into(),
            total,
            data,
            ..KeyValue::absent(b"k")
        }
    }

    fn set(at: Option<&str>, text: &str) -> NamedChange {
        NamedChange::Set {
            at: at.map(str::to_owned),
            text: text.into(),
        }
    }

    fn remove(at: &str) -> NamedChange {
        NamedChange::Remove { at: at.into() }
    }

    #[test]
    fn names_find_their_row() {
        let hash = ValueData::Pairs(vec![(b("a"), b("1")), (b("b"), b("2"))]);
        let list = ValueData::Items(vec![b("x"), b("y")]);
        let scored = ValueData::Scored(vec![(b("m"), 1.0), (b("n"), 2.0)]);
        for (value, change, command) in [
            (
                key("hash", 2, hash.clone()),
                set(Some("b"), "3"),
                "HSET k b 3",
            ),
            (key("hash", 2, hash.clone()), remove("a"), "HDEL k a"),
            (
                key("list", 2, list.clone()),
                set(Some("1"), "z"),
                "LSET k 1 z",
            ),
            (key("set", 2, list.clone()), remove("y"), "SREM k y"),
            (key("zset", 2, scored), set(Some("n"), "7"), "ZADD k 7 n"),
            (
                key("string", 1, ValueData::String(b("o"))),
                set(None, "p"),
                "SET k p",
            ),
            (
                key("hash", 2, hash.clone()),
                NamedChange::Delete,
                "UNLINK k",
            ),
        ] {
            let plan = SeenValue::Key(value).plan("0", &change).unwrap();
            assert!(plan.command().starts_with(command), "{}", plan.command());
        }
        for (value, change, why) in [
            (
                key("hash", 9, hash),
                set(Some("c"), "3"),
                "among the 2 of 9",
            ),
            (
                key("list", 2, list.clone()),
                set(Some("2"), "z"),
                "has no `2`",
            ),
            (
                key("list", 2, list.clone()),
                set(Some("-1"), "z"),
                "has no `-1`",
            ),
            (key("list", 2, list.clone()), set(None, "z"), "in `at`"),
            (key("set", 2, list), set(Some("x"), "z"), "no value"),
            (
                key("string", 1, ValueData::String(b("o"))),
                set(Some("0"), "p"),
                "no parts",
            ),
            (
                KeyValue::absent(b"k"),
                NamedChange::Delete,
                "does not exist",
            ),
        ] {
            let e = SeenValue::Key(value).plan("0", &change).unwrap_err();
            assert!(e.to_string().contains(why), "{e} / {why}");
        }
        let document = SeenValue::Document("c".into(), doc! {"_id": 1, "n": 1});
        let plan = document.plan("d", &set(Some("n"), "2")).unwrap();
        assert!(
            plan.words()[0].contains("from 1 (int32) to 2 (int32)"),
            "{plan:?}"
        );
        for change in [set(None, "2"), NamedChange::Delete, remove("n")] {
            document.plan("d", &change).unwrap_err();
        }
    }

    #[test]
    fn the_bytes_change_with_everything_but_the_seconds_left() {
        let seen = KeyValue {
            ttl: Some(50),
            expires_at: Some(1_000),
            ..key("list", 2, ValueData::Items(vec![b("ab"), b("c")]))
        };
        let bytes = |v: &KeyValue| SeenValue::Key(v.clone()).bytes("0").unwrap();
        let first = bytes(&seen);
        assert_eq!(
            first,
            bytes(&KeyValue {
                ttl: Some(49),
                ..seen.clone()
            })
        );
        assert_ne!(first, SeenValue::Key(seen.clone()).bytes("1").unwrap());
        for other in [
            KeyValue {
                expires_at: Some(2_000),
                ..seen.clone()
            },
            KeyValue {
                ttl: None,
                expires_at: None,
                ..seen.clone()
            },
            KeyValue {
                total: 3,
                ..seen.clone()
            },
            KeyValue {
                kind: "set".into(),
                ..seen.clone()
            },
            KeyValue {
                data: ValueData::Items(vec![b("a"), b("bc")]),
                ..seen.clone()
            },
        ] {
            assert_ne!(first, bytes(&other), "{other:?}");
        }
        let bytes = |d| SeenValue::Document("c".into(), d).bytes("d").unwrap();
        assert_ne!(bytes(doc! {"n": 1}), bytes(doc! {"n": 1_i64}));
        assert_ne!(bytes(doc! {"n": 1, "m": 1}), bytes(doc! {"m": 1, "n": 1}));
    }
}
