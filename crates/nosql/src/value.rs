//! What the value view of a Redis key shows (`SPEC-0310` behaviour 15, `SPEC-0312` behaviour 3).

use crate::redis_cli::bytes_display;
use crate::{KeyValue, ValueData};

/// How much of a text the view shows, in bytes.
const TEXT_LIMIT: usize = 64 * 1024;

/// Column names and rows, as the grid takes them.
pub type Grid = (Vec<String>, Vec<Vec<Option<String>>>);

/// The value as columns and rows.
pub fn value_grid(v: &KeyValue) -> Grid {
    let text = |b: &[u8]| Some(bytes_display(b));
    let (columns, rows): (&[&str], _) = match &v.data {
        ValueData::None => (&[], Vec::new()),
        ValueData::String(b) => (&["value"], vec![vec![text(b)]]),
        ValueData::Pairs(p) => (
            &["field", "value"],
            p.iter().map(|(f, v)| vec![text(f), text(v)]).collect(),
        ),
        ValueData::Items(items) if v.kind == "list" => (
            &["index", "value"],
            items
                .iter()
                .enumerate()
                .map(|(i, e)| vec![Some(i.to_string()), text(e)])
                .collect(),
        ),
        ValueData::Items(items) => (&["member"], items.iter().map(|m| vec![text(m)]).collect()),
        ValueData::Scored(s) => (
            &["member", "score"],
            s.iter()
                .map(|(m, s)| vec![text(m), Some(s.to_string())])
                .collect(),
        ),
        ValueData::Stream(entries) => (
            &["id", "fields"],
            entries
                .iter()
                .map(|(id, fields)| vec![Some(id.clone()), Some(pairs(fields))])
                .collect(),
        ),
    };
    (columns.iter().map(|c| (*c).to_owned()).collect(), rows)
}

fn pairs(fields: &[(Vec<u8>, Vec<u8>)]) -> String {
    let all: Vec<String> = fields
        .iter()
        .map(|(f, v)| format!("{}: {}", bytes_display(f), bytes_display(v)))
        .collect();
    all.join(", ")
}

/// The value as text: a string indented when it is JSON, else one line for each element.
pub fn value_text(v: &KeyValue) -> String {
    let text = match &v.data {
        ValueData::String(b) => json(b).unwrap_or_else(|| bytes_display(b)),
        _ => {
            let (_, rows) = value_grid(v);
            let line = |r: Vec<Option<String>>| {
                let cells: Vec<String> = r.into_iter().flatten().collect();
                cells.join(": ")
            };
            rows.into_iter().map(line).collect::<Vec<_>>().join("\n")
        }
    };
    if text.len() <= TEXT_LIMIT {
        return text;
    }
    let mut end = TEXT_LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let all = text.len();
    format!(
        "{}\n… cut here: {end} of {all} bytes are shown",
        &text[..end]
    )
}

/// An object or a list indented; a plain number or word stays the text it is. Only blanks change,
/// so names that come twice and long numbers stay as they are.
fn json(b: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(b).ok()?.trim();
    if !text.starts_with(['{', '[']) {
        return None;
    }
    serde_json::from_str::<serde::de::IgnoredAny>(text).ok()?;
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0_usize;
    let (mut quoted, mut escaped) = (false, false);
    let line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth));
    };
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            out.push(c);
            quoted = escaped || c != '"';
            escaped = c == '\\' && !escaped;
            continue;
        }
        match c {
            c if c.is_ascii_whitespace() => {}
            '{' | '[' => {
                out.push(c);
                while chars.next_if(char::is_ascii_whitespace).is_some() {}
                if let Some(end) = chars.next_if(|c| matches!(c, '}' | ']')) {
                    out.push(end);
                } else {
                    depth += 1;
                    line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                line(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c => {
                quoted = c == '"';
                out.push(c);
            }
        }
    }
    Some(out)
}

/// Type, number of elements, how many of them were read, and the lifetime.
pub fn value_label(v: &KeyValue) -> String {
    let (one, many) = match v.kind.as_str() {
        "none" => return "The key does not exist (any more)".into(),
        "string" => ("byte", "bytes"),
        "hash" => ("field", "fields"),
        "list" => ("element", "elements"),
        "set" | "zset" => ("member", "members"),
        "stream" => ("entry", "entries"),
        // A type of a module.
        kind => return format!("{kind} · this type cannot be shown"),
    };
    let unit = if v.total == 1 { one } else { many };
    let read = if v.shown() < v.total {
        format!("the first {} of {} {unit}", v.shown(), v.total)
    } else {
        format!("{} {unit}", v.total)
    };
    let ttl = match v.ttl {
        Some(s) => format!("expires in {s} s"),
        None => "does not expire".into(),
    };
    let kind = if v.kind == "zset" {
        "sorted set"
    } else {
        &v.kind
    };
    format!("{kind} · {read} · {ttl}")
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn every_type_has_its_columns_and_text() {
        let list = || ValueData::Items(vec![b("x"), vec![0xff]]);
        for (kind, data, columns, text) in [
            ("string", ValueData::String(b("plain")), "value", "plain"),
            (
                "hash",
                ValueData::Pairs(vec![(b("f"), b("v"))]),
                "field value",
                "f: v",
            ),
            ("list", list(), "index value", "0: x\n1: 0xff (1 bytes)"),
            ("set", list(), "member", "x\n0xff (1 bytes)"),
            (
                "zset",
                ValueData::Scored(vec![(b("m"), 1.5)]),
                "member score",
                "m: 1.5",
            ),
            (
                "stream",
                ValueData::Stream(vec![(
                    "1-0".into(),
                    vec![(b("a"), b("1")), (b("b"), b("2"))],
                )]),
                "id fields",
                "1-0: a: 1, b: 2",
            ),
            ("none", ValueData::None, "", ""),
        ] {
            let v = value(kind, 1, data);
            let (names, rows) = value_grid(&v);
            assert_eq!(names.join(" "), columns, "{kind}");
            assert!(rows.iter().all(|r| r.len() == names.len()), "{kind}");
            assert_eq!(value_text(&v), text, "{kind}");
        }
    }

    #[test]
    fn json_is_indented_and_otherwise_unchanged() {
        let text = |s: &str| value_text(&value("string", 1, ValueData::String(b(s))));
        assert_eq!(
            text(r#"{"b":[1, "x, {\"}\\"],"a":{}, "a":12345678901234567890123.50}"#),
            r#"{
  "b": [
    1,
    "x, {\"}\\"
  ],
  "a": {},
  "a": 12345678901234567890123.50
}"#
        );
        for plain in ["12", "{not json", "[1,", " two  words "] {
            assert_eq!(text(plain), plain);
        }
    }

    #[test]
    fn long_text_is_cut_and_says_so() {
        let long = "ä".repeat(TEXT_LIMIT);
        let shown = value_text(&value("string", 1, ValueData::String(long.into_bytes())));
        assert!(shown.ends_with("… cut here: 65536 of 131072 bytes are shown"));
    }

    #[test]
    fn the_label_says_type_size_and_lifetime() {
        let mut v = value("list", 1, ValueData::Items(vec![b("x")]));
        assert_eq!(value_label(&v), "list · 1 element · does not expire");
        (v.total, v.ttl) = (7, Some(5));
        assert_eq!(
            value_label(&v),
            "list · the first 1 of 7 elements · expires in 5 s"
        );
        assert_eq!(
            value_label(&KeyValue::absent(b"k")),
            "The key does not exist (any more)"
        );
        v.kind = "ReJSON-RL".into();
        assert!(value_label(&v).contains("cannot be shown"));
    }
}
