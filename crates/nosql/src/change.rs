//! Changes that are shown before they are written (`SPEC-0310` behaviour 16): what the person did in
//! a cell becomes an edit with words for it. Nothing here talks to a server.

use mongodb::bson::oid::ObjectId;
use mongodb::bson::{Bson, DateTime, Decimal128, Document};

use crate::edit::{FieldChange, MongoEdit, RedisEdit, plan_update};
use crate::exact::same;
use crate::redis_cli::{quoted, tokenize};
use crate::view::{bson_type, cell_text, compact};
use crate::{KeyValue, StoreError, ValueData, parse_value};

/// A change that is planned and not written: `StoreSession::write` writes it.
#[derive(Debug, Clone)]
pub struct StoreChange {
    pub(crate) database: String,
    pub(crate) what: Planned,
    words: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum Planned {
    Document(MongoEdit),
    /// The edit and the key as it was read.
    Key(RedisEdit, KeyValue),
}

impl StoreChange {
    /// What happens, one sentence on each line.
    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// The exact command, or the commands of one transaction.
    pub fn command(&self) -> String {
        match &self.what {
            Planned::Document(edit) => edit.preview(),
            Planned::Key(edit, _) => edit.preview(),
        }
    }

    fn key(database: &str, edit: RedisEdit, seen: &KeyValue, first: String) -> Self {
        let mut words = vec![first];
        if matches!(
            edit,
            RedisEdit::HashRemove { .. }
                | RedisEdit::ListRemove { .. }
                | RedisEdit::SetRemove { .. }
                | RedisEdit::ZsetRemove { .. }
        ) && seen.total == 1
        {
            words.push("It is the only one, so the key goes too.".into());
        }
        let whole = matches!(
            edit,
            RedisEdit::ListSet { .. }
                | RedisEdit::ListRemove { .. }
                | RedisEdit::Rename { .. }
                | RedisEdit::Delete { .. }
                | RedisEdit::Ttl { .. }
        );
        if whole && seen.shown() < seen.total {
            words.push(format!(
                "Only the first {} of {} were read: a change behind them is noticed only by their \
                 number.",
                seen.shown(),
                seen.total
            ));
        }
        Self {
            database: database.to_owned(),
            what: Planned::Key(edit, seen.clone()),
            words,
        }
    }
}

fn refuse<T>(why: impl Into<String>) -> Result<T, StoreError> {
    Err(StoreError::Edit(why.into()))
}

/// What `text`, typed over `old`, means: the type of `old` is kept where it is a plain one.
fn typed(old: Option<&Bson>, text: &str) -> Result<Bson, StoreError> {
    let word = text.trim();
    let no = |what: &str| StoreError::Edit(format!("`{word}` is not {what}"));
    match old {
        Some(Bson::String(_)) => return Ok(Bson::String(text.to_owned())),
        Some(Bson::ObjectId(_)) => {
            let id = ObjectId::parse_str(word).map_err(|_| no("an object id"))?;
            return Ok(Bson::ObjectId(id));
        }
        Some(Bson::DateTime(_)) => {
            let at = DateTime::parse_rfc3339_str(word)
                .map_err(|_| no("a date like 2026-12-24T08:00:00Z"))?;
            return Ok(Bson::DateTime(at));
        }
        Some(Bson::Decimal128(_)) => {
            let n = word.parse::<Decimal128>().map_err(|_| no("a decimal"))?;
            return Ok(Bson::Decimal128(n));
        }
        // What the cell shows must stand for the same value, or an unseen type would be lost.
        Some(old @ (Bson::Document(_) | Bson::Array(_)))
            if !parse_value(&cell_text(old)).is_ok_and(|v| same(&v, old)) =>
        {
            return refuse(
                "the text of this value does not show all its types; change it in a console",
            );
        }
        _ => {}
    }
    let new = parse_value(word).map_err(|e| {
        let quoted = compact(&Bson::String(text.to_owned()));
        StoreError::Edit(format!("{e}; text stands in quotes: {quoted}"))
    })?;
    Ok(match (old, new) {
        (Some(Bson::Int64(_)), Bson::Int32(n)) => Bson::Int64(n.into()),
        (Some(Bson::Double(_)), Bson::Int32(n)) => Bson::Double(n.into()),
        (_, new) => new,
    })
}

/// The field `column` of `document` gets the value `text`.
pub fn change_field(
    database: &str,
    collection: &str,
    document: &Document,
    column: &str,
    text: &str,
) -> Result<StoreChange, StoreError> {
    if column == "_id" {
        return refuse("`_id` cannot be changed");
    }
    if column.is_empty() || column.contains('.') || column.starts_with('$') {
        return refuse(format!(
            "the field name `{column}` cannot be part of a path; change it in a console"
        ));
    }
    let old = document.get(column);
    let new = typed(old, text)?;
    if old.is_some_and(|old| same(old, &new)) {
        return refuse("nothing changed");
    }
    let shown = |v: &Bson| format!("{} ({})", compact(v), bson_type(v));
    let id = document.get("_id").map(compact).unwrap_or_default();
    let place = format!("In the document {id} of `{collection}` in `{database}`");
    let words = match old {
        Some(old) => format!(
            "{place}, `{column}` changes from {} to {}.",
            shown(old),
            shown(&new)
        ),
        None => format!("{place}, the field `{column}` is added: {}.", shown(&new)),
    };
    let change = FieldChange::Set {
        path: column.to_owned(),
        old: old.cloned(),
        new,
    };
    Ok(StoreChange {
        database: database.to_owned(),
        what: Planned::Document(plan_update(collection, document, &[change])?),
        words: vec![words],
    })
}

/// The cell `column` of row `row` of the value view gets the value `text`.
pub fn change_row(
    database: &str,
    seen: &KeyValue,
    row: usize,
    column: usize,
    text: &str,
) -> Result<StoreChange, StoreError> {
    let gone = || StoreError::Edit(format!("row {row} was not read"));
    let key = seen.key.clone();
    let value = text.as_bytes().to_vec();
    let name = quoted(&key);
    let from_to = |old: &[u8]| -> Result<String, StoreError> {
        if std::str::from_utf8(old).is_err() {
            return refuse("this value is not text and cannot be typed");
        }
        if old == value {
            return refuse("nothing changed");
        }
        Ok(format!(
            "changes from {} to {}",
            quoted(old),
            quoted(&value)
        ))
    };
    let (edit, words) = match (&seen.data, column) {
        (ValueData::String(old), 0) if row == 0 => {
            if seen.shown() < seen.total {
                return refuse("the value was read only in part, so it cannot be set as a whole");
            }
            let words = format!("The string {name} {}.", from_to(old)?);
            (RedisEdit::SetString { key, value }, words)
        }
        (ValueData::Pairs(pairs), 1) => {
            let (field, old) = pairs.get(row).ok_or_else(gone)?;
            let words = format!("The field {} of {name} {}.", quoted(field), from_to(old)?);
            let field = field.clone();
            (RedisEdit::HashSet { key, field, value }, words)
        }
        (ValueData::Items(items), 1) if seen.kind == "list" => {
            let old = items.get(row).ok_or_else(gone)?;
            let words = format!("Element {row} of the list {name} {}.", from_to(old)?);
            let index = row as i64;
            (RedisEdit::ListSet { key, index, value }, words)
        }
        (ValueData::Scored(scored), 1) => {
            let (member, old) = scored.get(row).ok_or_else(gone)?;
            let score = score(text)?;
            if score == *old {
                return refuse("nothing changed");
            }
            let words = format!(
                "The score of {} in {name} changes from {old} to {score}.",
                quoted(member)
            );
            let member = member.clone();
            (RedisEdit::ZsetAdd { key, member, score }, words)
        }
        (ValueData::Items(_), 0) if seen.kind == "list" => {
            return refuse("the index of an element cannot be changed");
        }
        (ValueData::Pairs(_) | ValueData::Items(_) | ValueData::Scored(_), 0) => {
            return refuse("a name is not changed in place: add the new one and remove this one");
        }
        (ValueData::Stream(_), _) => return refuse("entries of a stream cannot be changed"),
        _ => return Err(gone()),
    };
    Ok(StoreChange::key(database, edit, seen, words))
}

fn score(text: &str) -> Result<f64, StoreError> {
    match text.trim().parse::<f64>() {
        Ok(n) if !n.is_nan() => Ok(n),
        _ => refuse(format!("`{}` is not a score", text.trim())),
    }
}

/// Row `row` of the value view goes.
pub fn remove_row(database: &str, seen: &KeyValue, row: usize) -> Result<StoreChange, StoreError> {
    let gone = || StoreError::Edit(format!("row {row} was not read"));
    let key = seen.key.clone();
    let name = quoted(&key);
    let (edit, words) = match &seen.data {
        ValueData::Pairs(pairs) => {
            let (field, old) = pairs.get(row).ok_or_else(gone)?;
            let words = format!(
                "The field {} of {name} is removed; its value was {}.",
                quoted(field),
                quoted(old)
            );
            let field = field.clone();
            (RedisEdit::HashRemove { key, field }, words)
        }
        ValueData::Items(items) if seen.kind == "list" => {
            let old = items.get(row).ok_or_else(gone)?;
            let words = format!(
                "Element {row} of the list {name} is removed; it was {}.",
                quoted(old)
            );
            (RedisEdit::list_remove(seen, row)?, words)
        }
        ValueData::Items(items) => {
            let member = items.get(row).ok_or_else(gone)?.clone();
            let words = format!("The member {} of {name} is removed.", quoted(&member));
            (RedisEdit::SetRemove { key, member }, words)
        }
        ValueData::Scored(scored) => {
            let (member, score) = scored.get(row).ok_or_else(gone)?;
            let words = format!(
                "The member {} of {name} is removed; its score was {score}.",
                quoted(member)
            );
            let member = member.clone();
            (RedisEdit::ZsetRemove { key, member }, words)
        }
        ValueData::Stream(_) => return refuse("entries of a stream cannot be removed here"),
        ValueData::String(_) | ValueData::None => {
            return refuse("a string has no rows; delete the key instead");
        }
    };
    Ok(StoreChange::key(database, edit, seen, words))
}

/// A row is added: `line` holds the element of a list or the member of a set as it is, `field value`
/// for a hash and `score member` for a sorted set, with quotes as in the console.
pub fn add_element(database: &str, seen: &KeyValue, line: &str) -> Result<StoreChange, StoreError> {
    let key = seen.key.clone();
    let name = quoted(&key);
    let whole = line.as_bytes().to_vec();
    let two = |form: &str| -> Result<(Vec<u8>, Vec<u8>), StoreError> {
        let mut args = tokenize(line)?.into_iter();
        match (args.next(), args.next(), args.next()) {
            (Some(a), Some(b), None) => Ok((a, b)),
            _ => refuse(format!(
                "type `{form}`; what holds a blank stands in quotes"
            )),
        }
    };
    let (edit, words) = match (seen.kind.as_str(), &seen.data) {
        ("hash", ValueData::Pairs(pairs)) => {
            let (field, value) = two("field value")?;
            if pairs.iter().any(|(f, _)| *f == field) {
                return refuse("the field exists; change its value instead");
            }
            let words = format!(
                "The field {} is added to {name}: {}.",
                quoted(&field),
                quoted(&value)
            );
            (RedisEdit::HashSet { key, field, value }, words)
        }
        ("list", _) => {
            let words = format!("{} is added at the end of the list {name}.", quoted(&whole));
            (RedisEdit::ListAppend { key, value: whole }, words)
        }
        ("set", ValueData::Items(items)) => {
            if items.contains(&whole) {
                return refuse("the set has this member already");
            }
            let words = format!("The member {} is added to {name}.", quoted(&whole));
            (RedisEdit::SetAdd { key, member: whole }, words)
        }
        ("zset", ValueData::Scored(scored)) => {
            let (s, member) = two("score member")?;
            let score = score(&String::from_utf8_lossy(&s))?;
            if scored.iter().any(|(m, _)| *m == member) {
                return refuse("the member exists; change its score instead");
            }
            let words = format!(
                "The member {} is added to {name} with the score {score}.",
                quoted(&member)
            );
            (RedisEdit::ZsetAdd { key, member, score }, words)
        }
        _ => return refuse("nothing can be added to this key"),
    };
    Ok(StoreChange::key(database, edit, seen, words))
}

/// The key expires in `text` seconds, or never when it is empty.
pub fn set_expiry(database: &str, seen: &KeyValue, text: &str) -> Result<StoreChange, StoreError> {
    let word = text.trim();
    let seconds = match (word.is_empty(), word.parse::<u64>()) {
        (true, _) => None,
        (_, Ok(0)) => return refuse("an expiry of 0 would delete the key"),
        // Redis keeps the moment as milliseconds in 64 bits.
        (_, Ok(n)) if n <= 1_000_000_000_000 => Some(n),
        _ => return refuse(format!("`{word}` is not a number of seconds")),
    };
    let then =
        |s: Option<String>| s.map_or("never expires".into(), |s| format!("expires in {s} s"));
    if seconds.is_none() && seen.ttl.is_none() {
        return refuse("the key does not expire");
    }
    let words = format!(
        "The key {} {}; until now it {}.",
        quoted(&seen.key),
        then(seconds.map(|s| s.to_string())),
        then(seen.ttl.map(|s| s.to_string()))
    );
    let edit = RedisEdit::Ttl {
        key: seen.key.clone(),
        seconds,
    };
    Ok(StoreChange::key(database, edit, seen, words))
}

/// The key gets the name `to`, unless a key has it.
pub fn rename_key(database: &str, seen: &KeyValue, to: &str) -> Result<StoreChange, StoreError> {
    let to = to.as_bytes().to_vec();
    if to.is_empty() || to == seen.key {
        return refuse("type another name for the key");
    }
    let words = format!(
        "The key {} is renamed to {}, unless a key has that name.",
        quoted(&seen.key),
        quoted(&to)
    );
    let key = seen.key.clone();
    let edit = RedisEdit::Rename { key, to };
    Ok(StoreChange::key(database, edit, seen, words))
}

/// The key goes with all it holds.
pub fn delete_key(database: &str, seen: &KeyValue) -> StoreChange {
    let words = format!(
        "The key {} is deleted with all it holds: {}.",
        quoted(&seen.key),
        crate::value_label(seen)
    );
    let key = seen.key.clone();
    StoreChange::key(database, RedisEdit::Delete { key }, seen, words)
}

#[cfg(test)]
mod tests {
    use mongodb::bson::doc;

    use super::*;

    fn value(kind: &str, total: u64, data: ValueData) -> KeyValue {
        KeyValue {
            kind: kind.into(),
            total,
            data,
            ..KeyValue::absent(b"k")
        }
    }

    fn b(s: &str) -> Vec<u8> {
        s.as_bytes().to_vec()
    }

    fn told(change: Result<StoreChange, StoreError>) -> (String, String) {
        let change = change.unwrap();
        (change.words().join(" "), change.command())
    }

    fn refused<T: std::fmt::Debug>(change: Result<T, StoreError>, why: &str) {
        let e = change.unwrap_err().to_string();
        assert!(e.contains(why), "{e} / {why}");
    }

    #[test]
    fn a_field_keeps_its_type() {
        let date = DateTime::parse_rfc3339_str("2026-12-24T08:00:00Z").unwrap();
        let decimal = |s: &str| Bson::Decimal128(s.parse().unwrap());
        for (old, text, new) in [
            (Bson::String("pen".into()), "5", Bson::String("5".into())),
            (
                Bson::String("pen".into()),
                " a ",
                Bson::String(" a ".into()),
            ),
            (Bson::Int32(1), "5", Bson::Int32(5)),
            (Bson::Int64(1), "5", Bson::Int64(5)),
            (Bson::Double(1.5), "5", Bson::Double(5.0)),
            (decimal("1.0"), "1.00", decimal("1.00")),
            (
                Bson::DateTime(DateTime::from_millis(0)),
                "2026-12-24T08:00:00Z",
                Bson::DateTime(date),
            ),
            (Bson::Null, "\"x\"", Bson::String("x".into())),
            (Bson::Boolean(true), "false", Bson::Boolean(false)),
            (
                Bson::Array(vec![Bson::Int32(1)]),
                "[1, 'a']",
                Bson::Array(vec![Bson::Int32(1), Bson::String("a".into())]),
            ),
        ] {
            let got = typed(Some(&old), text).unwrap();
            assert!(same(&got, &new), "{old:?} {text}: {got:?}");
        }
        refused(
            typed(Some(&Bson::Int32(1)), "pen"),
            "text stands in quotes: \"pen\"",
        );
        refused(typed(None, "pen"), "text stands in quotes");
        refused(typed(Some(&decimal("1")), "x"), "not a decimal");
        let hidden = Bson::Array(vec![Bson::Int64(1)]);
        refused(typed(Some(&hidden), "[2]"), "does not show all its types");
    }

    #[test]
    fn a_changed_field_is_told_with_both_values_and_types() {
        let d = doc! {"_id": 1, "price": 2, "a.b": 1};
        let (words, command) = told(change_field("shop", "items", &d, "price", "3"));
        assert_eq!(
            words,
            format!(
                "In the document 1 of `items` in `shop`, `price` changes from 2 ({t}) to 3 ({t}).",
                t = bson_type(&Bson::Int32(2))
            )
        );
        assert!(command.starts_with("db.items.updateOne("), "{command}");
        assert!(command.contains(r#"{"$set":{"price":3}}"#), "{command}");
        let (words, _) = told(change_field("shop", "items", &d, "name", "'ink'"));
        assert!(
            words.contains("the field `name` is added: \"ink\""),
            "{words}"
        );
        refused(
            change_field("shop", "items", &d, "price", "2"),
            "nothing changed",
        );
        refused(
            change_field("shop", "items", &d, "_id", "2"),
            "cannot be changed",
        );
        refused(
            change_field("shop", "items", &d, "a.b", "2"),
            "part of a path",
        );
        refused(
            change_field("shop", "items", &doc! {"price": 2}, "price", "3"),
            "without `_id`",
        );
    }

    #[test]
    fn a_row_is_changed_added_and_removed() {
        let hash = value("hash", 2, ValueData::Pairs(vec![(b("f"), b("old"))]));
        let list = value("list", 1, ValueData::Items(vec![b("a")]));
        let set = value("set", 1, ValueData::Items(vec![b("m")]));
        let zset = value("zset", 1, ValueData::Scored(vec![(b("m"), 1.5)]));
        let string = value("string", 3, ValueData::String(b("old")));
        let only = " It is the only one, so the key goes too.";
        for (change, words, command) in [
            (
                change_row("0", &string, 0, 0, "a b"),
                "The string \"k\" changes from \"old\" to \"a b\".".to_owned(),
                "SET k \"a b\" KEEPTTL",
            ),
            (
                change_row("0", &hash, 0, 1, "new"),
                "The field \"f\" of \"k\" changes from \"old\" to \"new\".".into(),
                "HSET k f new",
            ),
            (
                change_row("0", &list, 0, 1, "b"),
                "Element 0 of the list \"k\" changes from \"a\" to \"b\".".into(),
                "LSET k 0 b",
            ),
            (
                change_row("0", &zset, 0, 1, "2"),
                "The score of \"m\" in \"k\" changes from 1.5 to 2.".into(),
                "ZADD k 2 m",
            ),
            (
                add_element("0", &hash, "g 'x y'"),
                "The field \"g\" is added to \"k\": \"x y\".".into(),
                "HSET k g \"x y\"",
            ),
            (
                add_element("0", &list, "two words"),
                "\"two words\" is added at the end of the list \"k\".".into(),
                "RPUSH k \"two words\"",
            ),
            (
                add_element("0", &zset, "3 n"),
                "The member \"n\" is added to \"k\" with the score 3.".into(),
                "ZADD k 3 n",
            ),
            (
                remove_row("0", &hash, 0),
                "The field \"f\" of \"k\" is removed; its value was \"old\".".into(),
                "HDEL k f",
            ),
            (
                remove_row("0", &set, 0),
                format!("The member \"m\" of \"k\" is removed.{only}"),
                "SREM k m",
            ),
            (
                remove_row("0", &list, 0),
                format!("Element 0 of the list \"k\" is removed; it was \"a\".{only}"),
                "LSET k 0 ferris-idea:removed\nLREM k 1 ferris-idea:removed",
            ),
            (
                rename_key("0", &string, "n"),
                "The key \"k\" is renamed to \"n\", unless a key has that name.".into(),
                "RENAMENX k n",
            ),
            (
                set_expiry("0", &string, "60"),
                "The key \"k\" expires in 60 s; until now it never expires.".into(),
                "EXPIRE k 60",
            ),
        ] {
            assert_eq!(told(change), (words, command.to_owned()));
        }
    }

    #[test]
    fn what_would_lose_data_is_refused_or_told() {
        let hash = value("hash", 1, ValueData::Pairs(vec![(b("f"), b("v"))]));
        let set = value("set", 1, ValueData::Items(vec![b("m")]));
        let zset = value("zset", 1, ValueData::Scored(vec![(b("m"), 1.0)]));
        refused(add_element("0", &hash, "f new"), "the field exists");
        refused(add_element("0", &hash, "f"), "field value");
        refused(add_element("0", &set, "m"), "already");
        refused(add_element("0", &zset, "2 m"), "the member exists");
        refused(add_element("0", &zset, "nan n"), "not a score");
        refused(
            add_element("0", &KeyValue::absent(b"k"), "x"),
            "nothing can be added",
        );
        refused(change_row("0", &hash, 0, 0, "g"), "not changed in place");
        refused(change_row("0", &hash, 0, 1, "v"), "nothing changed");
        refused(change_row("0", &hash, 7, 1, "v"), "was not read");
        let bytes = value("string", 1, ValueData::String(vec![0xff]));
        refused(change_row("0", &bytes, 0, 0, "x"), "not text");
        let part = value("string", 9, ValueData::String(b("old")));
        refused(change_row("0", &part, 0, 0, "x"), "only in part");
        refused(set_expiry("0", &hash, "0"), "would delete the key");
        refused(set_expiry("0", &hash, ""), "does not expire");
        refused(set_expiry("0", &hash, "-5"), "not a number of seconds");
        refused(rename_key("0", &hash, "k"), "another name");
        let stream = value(
            "stream",
            1,
            ValueData::Stream(vec![("1-1".into(), Vec::new())]),
        );
        refused(change_row("0", &stream, 0, 1, "x"), "stream");
        refused(remove_row("0", &stream, 0), "stream");

        let long = value("list", 9, ValueData::Items(vec![b("a"), b("b")]));
        let (words, command) = told(Ok(delete_key("0", &long)));
        assert_eq!(command, "UNLINK k");
        assert!(words.contains("the first 2 of 9 elements"), "{words}");
        assert!(words.contains("Only the first 2 of 9 were read"), "{words}");
    }
}
