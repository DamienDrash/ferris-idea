//! Conditions that hold only while a stored value is exactly the one that was read
//! (`SPEC-0311` behaviour 7).
//!
//! A query filter compares loosely: `null` also matches a missing field, a scalar also matches a
//! list that contains it, `1` also matches `1.0`, a regular expression matches text. An aggregation
//! `$eq` compares whole values, so only the types it takes as equal are left to check here:
//! numbers of different types, `1.0` and `1.00` as decimals, `0.0` and `-0.0`.

use mongodb::bson::{Bson, Document, doc};

/// The name the server's `$type` expression gives to the type of `value`.
fn type_name(value: &Bson) -> &'static str {
    match value {
        Bson::Double(_) => "double",
        Bson::String(_) => "string",
        Bson::Document(_) => "object",
        Bson::Array(_) => "array",
        Bson::Binary(_) => "binData",
        Bson::Undefined => "undefined",
        Bson::ObjectId(_) => "objectId",
        Bson::Boolean(_) => "bool",
        Bson::DateTime(_) => "date",
        Bson::Null => "null",
        Bson::RegularExpression(_) => "regex",
        Bson::DbPointer(_) => "dbPointer",
        Bson::JavaScriptCode(_) => "javascript",
        Bson::Symbol(_) => "symbol",
        Bson::JavaScriptCodeWithScope(_) => "javascriptWithScope",
        Bson::Int32(_) => "int",
        Bson::Timestamp(_) => "timestamp",
        Bson::Int64(_) => "long",
        Bson::Decimal128(_) => "decimal",
        Bson::MinKey => "minKey",
        Bson::MaxKey => "maxKey",
    }
}

fn equal(a: impl Into<Bson>, b: impl Into<Bson>) -> Bson {
    Bson::Document(doc! {"$eq": [a.into(), b.into()]})
}

/// Whether the type of `expr` is `name` (`missing` for a field that is not there).
pub(crate) fn has_type(expr: impl Into<Bson>, name: &str) -> Bson {
    equal(doc! {"$type": [expr.into()]}, name)
}

/// The expression that is true only when `expr` is exactly `value`: same value, same type, and the
/// same for everything inside it, in the same order.
pub(crate) fn is_exactly(expr: impl Into<Bson>, value: &Bson) -> Bson {
    let expr = expr.into();
    let whole = doc! {"$and": [
        equal(expr.clone(), doc! {"$literal": value.clone()}),
        has_type(expr.clone(), type_name(value)),
    ]};
    match inside(expr, value) {
        // `$cond` evaluates the second part only when the first holds, so that part may rely on
        // the shape of the value.
        Some(inner) => Bson::Document(doc! {"$cond": [whole, inner, false]}),
        None => Bson::Document(whole),
    }
}

/// What `$eq` and the type of the value itself leave open; `None` when that is nothing.
fn inside(expr: Bson, value: &Bson) -> Option<Bson> {
    let (parts, children): (Bson, Vec<&Bson>) = match value {
        Bson::Decimal128(_) => return Some(same_text(expr, value)),
        Bson::Double(d) if *d == 0.0 => return Some(same_text(expr, value)),
        Bson::Array(items) if !items.is_empty() => (expr, items.iter().collect()),
        Bson::Document(d) if !d.is_empty() => (
            Bson::Document(doc! {"$map": {
                "input": {"$objectToArray": expr}, "as": "f", "in": "$$f.v"
            }}),
            d.iter().map(|(_, v)| v).collect(),
        ),
        _ => return None,
    };
    let types: Vec<Bson> = children.iter().map(|c| type_name(c).into()).collect();
    let mut all = vec![equal(
        doc! {"$map": {"input": "$$v", "as": "e", "in": {"$type": ["$$e"]}}},
        types,
    )];
    all.extend(children.iter().enumerate().filter_map(|(i, child)| {
        let index = i64::try_from(i).unwrap_or(i64::MAX);
        inside(doc! {"$arrayElemAt": ["$$v", index]}.into(), child)
    }));
    Some(Bson::Document(
        doc! {"$let": {"vars": {"v": parts}, "in": {"$and": all}}},
    ))
}

fn same_text(expr: Bson, value: &Bson) -> Bson {
    equal(
        doc! {"$toString": [expr]},
        doc! {"$toString": [{"$literal": value.clone()}]},
    )
}

/// Whether two values are the same byte by byte (`==` takes `0.0` and `-0.0` as equal and `NaN` as
/// different from itself).
pub(crate) fn same(a: &Bson, b: &Bson) -> bool {
    let bytes = |v: &Bson| mongodb::bson::to_vec(&doc! {"v": v.clone()}).ok();
    match (bytes(a), bytes(b)) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}

/// The value at the dotted `path`, reached through documents only; `Err` names the part of the
/// path that is not a document.
pub(crate) fn at_path<'a>(doc: &'a Document, path: &str) -> Result<Option<&'a Bson>, String> {
    let mut at = doc;
    let mut done = 0;
    for part in path.split('.') {
        done += part.len();
        let last = done == path.len();
        match at.get(part) {
            found if last => return Ok(found),
            Some(Bson::Document(d)) => at = d,
            _ => return Err(path[..done].to_owned()),
        }
        done += 1;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_value_is_compared_with_its_type() {
        assert_eq!(
            is_exactly("$a", &Bson::Null),
            Bson::Document(doc! {"$and": [
                {"$eq": ["$a", {"$literal": null}]},
                {"$eq": [{"$type": ["$a"]}, "null"]},
            ]})
        );
    }

    #[test]
    fn types_inside_lists_and_documents_are_compared_too() {
        let value: Bson = doc! {"n": 1_i32, "l": [2.5, 3_i64]}.into();
        let text = is_exactly("$a", &value).to_string();
        assert!(text.contains(r#""int", "array""#), "{text}");
        assert!(text.contains(r#""double", "long""#), "{text}");
    }

    #[test]
    fn same_is_byte_by_byte() {
        assert!(same(&f64::NAN.into(), &f64::NAN.into()));
        assert!(!same(&0.0.into(), &(-0.0).into()));
        assert!(!same(&1_i32.into(), &1_i64.into()));
    }

    #[test]
    fn a_path_goes_through_documents_only() {
        let d = doc! {"a": {"b": 1, "l": [1]}};
        assert_eq!(at_path(&d, "a.b"), Ok(Some(&Bson::Int32(1))));
        assert_eq!(at_path(&d, "a.c"), Ok(None));
        assert_eq!(at_path(&d, "a.l.0"), Err("a.l".into()));
        assert_eq!(at_path(&d, "x.y"), Err("x".into()));
    }
}
