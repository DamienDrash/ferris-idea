//! Console completion (`SPEC-0311` behaviour 8, `SPEC-0312` behaviour 6).

use std::collections::HashMap;

use crate::redis_cli::{COMMANDS, command_info, tokenize};

/// One completion candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreCandidate {
    /// Text inserted.
    pub label: String,
    /// `collection`, `method`, `operator`, `stage`, `field`, `command`, `key`.
    pub kind: &'static str,
    /// Extra text (argument summary, types).
    pub detail: String,
}

impl StoreCandidate {
    /// The text that goes into the console: a name that cannot stand there as it is gets quotes
    /// (behaviour 14). `None` for a name that no text of the console can stand for.
    pub fn insert(&self) -> Option<String> {
        let l = &self.label;
        let ident = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
        let plain =
            !l.is_empty() && l.chars().all(ident) && !l.starts_with(|c: char| c.is_ascii_digit());
        let json = || serde_json::to_string(l).ok();
        match self.kind {
            "field" if !plain => json(),
            "collection" if !plain => Some(format!("getCollection({})", json()?)),
            // Not UTF-8 when it was read: the text would name another key.
            "key" if l.contains('\u{fffd}') => None,
            "key" => Some(crate::redis_cli::argument(l)),
            _ => Some(l.clone()),
        }
    }
}

/// Collection methods offered after `db.<coll>.`.
pub const MONGO_METHODS: &[&str] = &[
    "aggregate",
    "countDocuments",
    "createIndex",
    "deleteMany",
    "deleteOne",
    "distinct",
    "drop",
    "dropIndex",
    "estimatedDocumentCount",
    "find",
    "findOne",
    "insertMany",
    "insertOne",
    "replaceOne",
    "updateMany",
    "updateOne",
];

const QUERY_OPS: &[&str] = &[
    "$eq",
    "$ne",
    "$gt",
    "$gte",
    "$lt",
    "$lte",
    "$in",
    "$nin",
    "$exists",
    "$type",
    "$regex",
    "$and",
    "$or",
    "$nor",
    "$not",
    "$elemMatch",
    "$size",
    "$all",
];
const UPDATE_OPS: &[&str] = &[
    "$set",
    "$unset",
    "$inc",
    "$push",
    "$pull",
    "$addToSet",
    "$rename",
    "$mul",
    "$min",
    "$max",
    "$currentDate",
];
const STAGES: &[&str] = &[
    "$match",
    "$project",
    "$group",
    "$sort",
    "$limit",
    "$skip",
    "$unwind",
    "$lookup",
    "$count",
    "$addFields",
    "$set",
    "$unset",
    "$facet",
    "$replaceRoot",
    "$sample",
    "$out",
    "$merge",
];

/// What the MongoDB console knows for completion.
#[derive(Debug, Clone, Default)]
pub struct MongoContext {
    /// Collections of the current database.
    pub collections: Vec<String>,
    /// Sampled field paths per collection.
    pub fields: HashMap<String, Vec<String>>,
}

fn filter(
    prefix: &str,
    items: impl IntoIterator<Item = String>,
    kind: &'static str,
) -> Vec<StoreCandidate> {
    let lower = prefix.to_lowercase();
    items
        .into_iter()
        .filter(|i| i.to_lowercase().starts_with(&lower))
        .map(|label| StoreCandidate {
            label,
            kind,
            detail: String::new(),
        })
        .collect()
}

/// Candidates at character offset `caret` of `text`, and the character offset where the typed
/// prefix starts (the text replaced on accept).
pub fn complete_mongo(
    text: &str,
    caret: usize,
    ctx: &MongoContext,
) -> (usize, Vec<StoreCandidate>) {
    let chars: Vec<char> = text.chars().take(caret).collect();
    let mut start = chars.len();
    while start > 0
        && (chars[start - 1].is_alphanumeric() || matches!(chars[start - 1], '_' | '$' | '.'))
    {
        start -= 1;
    }
    let word: String = chars[start..].iter().collect();
    let before: String = chars[..start].iter().collect();

    // `db.` / `db.coll.` / `db.coll.met`
    if !before.contains('(') && word.starts_with("db.") {
        let rest = &word[3..];
        return match rest.rsplit_once('.') {
            None => {
                let mut c = filter(rest, ctx.collections.iter().cloned(), "collection");
                c.extend(filter(rest, ["getCollection".to_owned()], "method"));
                (start + 3, c)
            }
            Some((coll, method)) => {
                let at = start + 3 + coll.chars().count() + 1;
                (
                    at,
                    filter(
                        method,
                        MONGO_METHODS.iter().map(|m| (*m).to_owned()),
                        "method",
                    ),
                )
            }
        };
    }

    // Inside a call: find the method and the argument index.
    let Some((collection, method, arg_index, depth, innermost)) = call_context(&before) else {
        return (start, Vec::new());
    };
    let key_position = innermost == '{'
        && matches!(before.trim_end().chars().last(), Some('{' | ','))
        && depth > 0;
    if !key_position {
        return (start, Vec::new());
    }
    if word.starts_with('$') {
        let ops: &[&str] = if method == "aggregate" && depth == 1 {
            STAGES
        } else if matches!(method.as_str(), "updateOne" | "updateMany")
            && arg_index == 1
            && depth == 1
        {
            UPDATE_OPS
        } else {
            QUERY_OPS
        };
        let kind = if ops == STAGES { "stage" } else { "operator" };
        return (
            start,
            filter(&word, ops.iter().map(|o| (*o).to_owned()), kind),
        );
    }
    let fields = ctx.fields.get(&collection).cloned().unwrap_or_default();
    (start, filter(&word, fields, "field"))
}

/// The names [`complete_mongo`] needs from the server at the end of `before`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MongoNames {
    None,
    Collections,
    /// The fields of this collection.
    Fields(String),
}

pub(crate) fn mongo_names(before: &str) -> MongoNames {
    let word_at = before
        .rfind(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.')))
        .map_or(0, |i| {
            i + before[i..].chars().next().map_or(1, char::len_utf8)
        });
    let (head, word) = before.split_at(word_at);
    if !head.contains('(')
        && let Some(rest) = word.strip_prefix("db.")
    {
        return if rest.contains('.') {
            MongoNames::None
        } else {
            MongoNames::Collections
        };
    }
    match call_context(head) {
        Some((collection, _, _, depth, '{'))
            if depth > 0 && !word.starts_with('$') && head.trim_end().ends_with(['{', ',']) =>
        {
            MongoNames::Fields(collection)
        }
        _ => MongoNames::None,
    }
}

/// The key prefix [`complete_redis`] asks for at the end of `before`.
pub(crate) fn redis_key_prefix(before: &str) -> Option<String> {
    let mut asked = None;
    complete_redis(before, before.chars().count(), &mut |prefix| {
        asked = Some(prefix.to_owned());
        Vec::new()
    });
    asked
}

/// (collection, method, argument index, object depth inside the call, innermost open bracket)
/// for text ending inside `db.<coll>.<method>(`; `None` inside a string.
fn call_context(before: &str) -> Option<(String, String, usize, usize, char)> {
    let chars: Vec<char> = before.chars().collect();
    let mut stack: Vec<(char, usize, usize)> = Vec::new();
    let mut in_string: Option<char> = None;
    let mut escaped = false;
    for (j, &c) in chars.iter().enumerate() {
        if let Some(q) = in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                in_string = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => in_string = Some(c),
            '(' | '{' | '[' => stack.push((c, j, 0)),
            ')' | '}' | ']' => {
                stack.pop();
            }
            ',' => {
                if let Some(top) = stack.last_mut() {
                    top.2 += 1;
                }
            }
            _ => {}
        }
    }
    if in_string.is_some() {
        return None;
    }
    let call = stack.iter().rposition(|(c, _, _)| *c == '(')?;
    let (_, open, args) = stack[call];
    let depth = stack[call + 1..]
        .iter()
        .filter(|(c, _, _)| *c == '{')
        .count();
    let innermost = stack.last().map(|(c, _, _)| *c).unwrap_or('(');
    let head: String = chars[..open].iter().collect();
    let head = head.trim_end();
    let (target, method) = head.rsplit_once('.')?;
    let collection = if let Some(rest) = target.strip_prefix("db.getCollection(") {
        rest.trim_end_matches(')')
            .trim_matches(['"', '\''])
            .to_owned()
    } else {
        let t = target
            .rsplit(|c: char| c.is_whitespace() || c == ';')
            .next()?;
        t.strip_prefix("db.")?.to_owned()
    };
    Some((collection, method.to_owned(), args, depth, innermost))
}

/// A `SCAN MATCH` pattern for keys starting with `prefix`: glob characters escaped (behaviour 6).
pub fn scan_pattern(prefix: &str) -> String {
    let mut s = String::new();
    for c in prefix.chars() {
        if matches!(c, '*' | '?' | '[' | ']' | '\\') {
            s.push('\\');
        }
        s.push(c);
    }
    s.push('*');
    s
}

/// Candidates for a Redis console line at `caret`; `keys(prefix)` returns key names starting with
/// the prefix (bounded by the caller). Returns the start offset of the typed word.
pub fn complete_redis(
    line: &str,
    caret: usize,
    keys: &mut dyn FnMut(&str) -> Vec<String>,
) -> (usize, Vec<StoreCandidate>) {
    let chars: Vec<char> = line.chars().take(caret).collect();
    let mut start = chars.len();
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let word: String = chars[start..].iter().collect();
    let before: String = chars[..start].iter().collect();
    let Ok(args) = tokenize(&before) else {
        return (start, Vec::new());
    };
    if args.is_empty() {
        let upper = word.to_uppercase();
        let c = COMMANDS
            .iter()
            .filter(|c| c.name.starts_with(&upper))
            .map(|c| StoreCandidate {
                label: c.name.to_owned(),
                kind: "command",
                detail: c.args.to_owned(),
            })
            .collect();
        return (start, c);
    }
    let name = String::from_utf8_lossy(&args[0]).into_owned();
    let Some(info) = command_info(&name) else {
        return (start, Vec::new());
    };
    let position = args.len();
    let is_key = info.key_at > 0
        && (position == usize::from(info.key_at)
            || (info.all_keys && position >= usize::from(info.key_at)));
    // Inside quotes the typed characters are not the key's.
    if !is_key || word.starts_with(['"', '\'']) {
        return (start, Vec::new());
    }
    let mut names = keys(&word);
    names.retain(|k| k.starts_with(&word));
    names.sort();
    names.dedup();
    names.truncate(50);
    (
        start,
        names
            .into_iter()
            .map(|label| StoreCandidate {
                label,
                kind: "key",
                detail: String::new(),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> MongoContext {
        MongoContext {
            collections: vec!["items".into(), "orders".into(), "inventory".into()],
            fields: [(
                "items".to_owned(),
                vec!["name".to_owned(), "price".to_owned(), "dim.w".to_owned()],
            )]
            .into_iter()
            .collect(),
        }
    }

    #[test]
    fn names_are_asked_for_only_where_they_are_offered() {
        let fields = |c: &str| MongoNames::Fields(c.into());
        for (text, names) in [
            ("db.", MongoNames::Collections),
            ("db.it", MongoNames::Collections),
            ("db.items.f", MongoNames::None),
            ("db.items.find({", fields("items")),
            ("db.items.find({name: 1, pr", fields("items")),
            ("db.getCollection('a-b').find({", fields("a-b")),
            ("db.items.find({$", MongoNames::None),
            ("db.items.find({name: ", MongoNames::None),
            ("db.items.find({\"na", MongoNames::None),
            ("", MongoNames::None),
        ] {
            assert_eq!(mongo_names(text), names, "{text}");
        }
        assert_eq!(redis_key_prefix("GET user:"), Some("user:".into()));
        assert_eq!(redis_key_prefix("GE"), None);
        assert_eq!(redis_key_prefix("SET k v"), None);
        assert_eq!(redis_key_prefix("GET \"us"), None);
    }

    #[test]
    fn names_with_special_characters_are_quoted() {
        let insert = |kind, label: &str| {
            StoreCandidate {
                label: label.into(),
                kind,
                detail: String::new(),
            }
            .insert()
        };
        for (kind, label, text) in [
            ("field", "name", Some("name")),
            ("field", "dim.w", Some("\"dim.w\"")),
            ("field", "say \"x\"", Some("\"say \\\"x\\\"\"")),
            ("field", "a\nb", Some("\"a\\nb\"")),
            ("collection", "items", Some("items")),
            ("collection", "a-b", Some("getCollection(\"a-b\")")),
            ("key", "user:1", Some("user:1")),
            ("key", "my key", Some("\"my key\"")),
            ("key", "it's", Some("\"it's\"")),
            ("key", "a\u{fffd}", None),
            ("operator", "$eq", Some("$eq")),
        ] {
            assert_eq!(insert(kind, label).as_deref(), text, "{kind} {label}");
        }
        for key in [
            "my key",
            "a\\b",
            "q\"q",
            "#x",
            "tab\tnew\nline",
            "\u{e4} \u{1}",
        ] {
            let line = format!("GET {}", insert("key", key).unwrap());
            assert_eq!(tokenize(&line).unwrap()[1], key.as_bytes(), "{line}");
        }
    }

    fn labels(text: &str) -> Vec<String> {
        complete_mongo(text, text.chars().count(), &ctx())
            .1
            .into_iter()
            .map(|c| c.label)
            .collect()
    }

    #[test]
    fn mongo_contexts() {
        assert_eq!(labels("db.i"), ["items", "inventory"]);
        assert!(labels("db.").contains(&"getCollection".to_owned()));
        assert_eq!(complete_mongo("db.ite", 6, &ctx()).0, 3);
        assert_eq!(labels("db.items.fin"), ["find", "findOne"]);
        assert_eq!(complete_mongo("db.items.fin", 12, &ctx()).0, 9);
        assert_eq!(labels("db.items.find({p"), ["price"]);
        assert_eq!(
            labels("db.items.find({name: 'a', "),
            ["name", "price", "dim.w"]
        );
        assert_eq!(labels("db.items.find({price: {$g"), ["$gt", "$gte"]);
        assert_eq!(labels("db.items.updateOne({a: 1}, {$s"), ["$set"]);
        assert_eq!(labels("db.items.updateOne({$a"), ["$and", "$all"]);
        assert_eq!(labels("db.items.aggregate([{$m"), ["$match", "$merge"]);
        assert_eq!(labels("db.items.aggregate([{$match: {$o"), ["$or"]);
        assert_eq!(labels("db.getCollection('items').find({na"), ["name"]);
        assert!(
            labels("db.items.find({name: 'x").is_empty(),
            "inside a string value"
        );
        assert!(
            labels("db.items.find({name: pr").is_empty(),
            "value position"
        );
        assert!(labels("show c").is_empty());
    }

    #[test]
    fn redis_commands_and_keys() {
        let mut keys = |prefix: &str| -> Vec<String> {
            ["user:1", "user:2", "session"]
                .iter()
                .filter(|k| k.starts_with(prefix))
                .map(|k| (*k).to_owned())
                .collect()
        };
        let (at, c) = complete_redis("hg", 2, &mut keys);
        assert_eq!(at, 0);
        assert_eq!(
            c.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
            ["HGET", "HGETALL"]
        );
        assert_eq!(c[0].detail, "key field");
        let (at, c) = complete_redis("GET us", 6, &mut keys);
        assert_eq!(at, 4);
        assert_eq!(
            c.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
            ["user:1", "user:2"]
        );
        assert!(
            complete_redis("HSET user:1 na", 14, &mut keys).1.is_empty(),
            "field, not a key"
        );
        assert_eq!(
            complete_redis("DEL a s", 7, &mut keys).1.len(),
            1,
            "every DEL argument is a key"
        );
        assert!(complete_redis("NOPE x", 6, &mut keys).1.is_empty());
    }

    #[test]
    fn scan_patterns_escape_glob_characters() {
        assert_eq!(scan_pattern("user:"), "user:*");
        assert_eq!(scan_pattern("a*b?[c]\\"), "a\\*b\\?\\[c\\]\\\\*");
    }
}
