//! What `tools/list` costs a client (`SPEC-0006` v60, v62 and v63 behaviour 26, ADR-0023 rule 3).
//!
//! The list is built once per server from the routers: each schema loses what tells an agent
//! nothing (the `$schema` line MCP already implies, the number formats of the Rust types, a
//! `minimum` of 0, a `default` of `null`, the `null` type of an optional property, references to
//! the specifications), and a description longer than [`MAX_LISTED_DESCRIPTION`] characters is cut at
//! a sentence, points to `find_tools` with `describe`, which answers the full text, and keeps every
//! sentence about rights, effects and untrusted text ([`SAFETY`]). The full descriptions stay what
//! `find_tools` searches. Budgets in this file's tests keep the default
//! offer, every tool and the whole list in bounds.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::{Map, Value};

/// How many characters of a tool's own description `tools/list` shows in whole sentences; of a
/// longer one the first sentence always stays, and every sentence [`SAFETY`] names.
pub const MAX_LISTED_DESCRIPTION: usize = 120;

/// The same for the description of a property, in a tool whose description has [`MORE`].
const MAX_LISTED_PROPERTY: usize = 40;

/// What a cut description points to: `find_tools`, whose own text says that `describe` answers the
/// full description. Short, as half of the tools carry it.
pub const MORE: &str = "(More: find_tools.)";

/// What a sentence says that a cut never drops (v63): a right or permission a call needs, who is
/// asked or refused, the dry run, what is written, deleted, sent, run or undone, what never
/// happens, secrets, untrusted text, and that the tool is experimental (`docs/STABILITY.md`). Too many sentences kept cost bytes, one lost costs safety:
/// when in doubt a word belongs here.
static SAFETY: LazyLock<regex::Regex> = LazyLock::new(|| {
    let words = [
        r"rights?|permissions?|grant(?:s|ed|ing)?|allow(?:s|ed|ing)?|approv(?:al|es?|ed)",
        r"confirm(?:s|ed|ation)?|consent|asks?",
        r"refus(?:es?|ed|al)|den(?:y|ied|ies)|never|cannot|only via|(?:can|may) only|nothing",
        r"dry.?runs?|rolled back|at once|without apply|apply=true|undo|undone|undo_\w+|rollback|reverts?|irreversib\w*",
        r"deletes?|los(?:es?|t)|dropping|overwrit\w*|discard\w*|replaces|writes|stored in|saved (?:as|in)",
        r"(?:is|are|not|file) written|no file|executes?|project code|hooks|without a shell",
        r"safe mode|unsandboxed|force push|kills?|stopped|installs|uploads|sends?|sent|connects|downloads",
        r"network|leaves|127\.0\.0\.1|secrets?|passwords?|keychain|credentials?|masked|withheld",
        r"untrusted|trust(?:ed)?|not instructions|read.?only|reads only|production",
        r"audit\w*|logged|experimental|deprecated",
    ];
    // The person who decides; "the user's settings folder" says nothing about that.
    let person = r"(?:the|a|only) (?:person|user)(?:[^\w']|$)";
    let pattern = format!(r"(?i)\b(?:(?:{})\b|{person})", words.join("|"));
    regex::Regex::new(&pattern).expect("safety pattern")
});

/// What a property's sentence says that a call needs, beside [`SAFETY`]: its default, its bounds,
/// and what leaving it out means.
static PROPERTY_RULE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)\b(?:default\w*|at (?:most|least)|omit\w*|without|empty|needs?|required|must|[01]-based)\b")
        .expect("property pattern")
});

/// Number formats of the Rust types (schemars) that add nothing to the schema for an agent: the
/// type is `integer` or `number`, and an unsigned one has `minimum: 0`.
const RUST_NUMBER_FORMATS: &[&str] = &[
    "uint", "uint8", "uint16", "uint32", "uint64", "uint128", "int", "int8", "int16", "int32",
    "int64", "int128", "float", "double",
];

/// `schema` without what tells an agent nothing and changes no contract, at every depth
/// (behaviour 26): the `$schema` line, the Rust number formats, and with the descriptions of
/// [`listed_text`]. The router holds this schema: calls are checked against it, and the capability
/// contracts of `SPEC-0361` and `find_tools` `describe` show it.
pub fn compact_schema(schema: &mut Map<String, Value>) {
    schema.remove("$schema");
    compact_node(schema, Pass::Router);
}

/// `tool` as `tools/list` shows it (`SPEC-0006` v62 behaviour 26): its schema without what repeats
/// the type or the `required` list — a `minimum` of 0 on an integer (an unsigned Rust type), a
/// `default` of `null` and the `null` type of an optional property (leaving it out says the same;
/// the server still takes an explicit `null`), and an `additionalProperties` of `false` (v63: every
/// tool refuses an argument it does not declare, behaviour 21). Where the description points to the
/// full text, long property descriptions are cut too. Only the list sent to a client is cut like
/// this.
pub fn listed_tool(mut tool: rmcp::model::Tool) -> rmcp::model::Tool {
    let cut = tool
        .description
        .as_deref()
        .is_some_and(|d| d.contains(MORE));
    let schema = std::sync::Arc::make_mut(&mut tool.input_schema);
    inline_single_definitions(schema);
    compact_node(schema, Pass::List { cut });
    tool
}

/// Puts a definition of `$defs` that one place refers to at that place (v63); one that several
/// places share, or that refers to itself, stays. A description beside the `$ref` wins.
fn inline_single_definitions(schema: &mut Map<String, Value>) {
    let Some(Value::Object(mut defs)) = schema.remove("$defs") else {
        return;
    };
    for name in defs.keys().cloned().collect::<Vec<_>>() {
        let target = format!("#/$defs/{name}");
        let Some(definition) = defs.remove(&name) else {
            continue;
        };
        let used = references(schema, &target)
            + defs
                .values()
                .map(|d| value_references(d, &target))
                .sum::<usize>();
        let mut put = false;
        if used == 1 && value_references(&definition, &target) == 0 {
            put = put_definition(schema, &target, &definition)
                || defs
                    .values_mut()
                    .any(|d| value_put(d, &target, &definition));
        }
        if !put {
            defs.insert(name, definition);
        }
    }
    if !defs.is_empty() {
        schema.insert("$defs".to_owned(), Value::Object(defs));
    }
}

/// How many `$ref` to `target` a schema holds.
fn references(node: &Map<String, Value>, target: &str) -> usize {
    let own = node.get("$ref").and_then(Value::as_str) == Some(target);
    usize::from(own)
        + node
            .values()
            .map(|v| value_references(v, target))
            .sum::<usize>()
}

fn value_references(value: &Value, target: &str) -> usize {
    match value {
        Value::Object(map) => references(map, target),
        Value::Array(items) => items.iter().map(|v| value_references(v, target)).sum(),
        _ => 0,
    }
}

/// Replaces the `$ref` to `target` by `definition`; whether it did. A node with keywords beside the
/// `$ref` that check something is left alone.
fn put_definition(node: &mut Map<String, Value>, target: &str, definition: &Value) -> bool {
    if node.get("$ref").and_then(Value::as_str) == Some(target) {
        let plain = node
            .keys()
            .all(|k| ["$ref", "description", "default"].contains(&k.as_str()));
        let (true, Value::Object(definition)) = (plain, definition) else {
            return false;
        };
        node.remove("$ref");
        for (key, value) in definition {
            node.entry(key.clone()).or_insert_with(|| value.clone());
        }
        return true;
    }
    node.values_mut().any(|v| value_put(v, target, definition))
}

fn value_put(value: &mut Value, target: &str, definition: &Value) -> bool {
    match value {
        Value::Object(map) => put_definition(map, target, definition),
        Value::Array(items) => items.iter_mut().any(|v| value_put(v, target, definition)),
        _ => false,
    }
}

/// Which compaction a walk does.
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    /// [`compact_schema`].
    Router,
    /// [`listed_tool`]; `cut` when the tool's description has [`MORE`].
    List { cut: bool },
}

/// One schema node: its own keywords, then the schemas it holds.
fn compact_node(node: &mut Map<String, Value>, pass: Pass) {
    match pass {
        Pass::Router => {
            if node
                .get("format")
                .and_then(Value::as_str)
                .is_some_and(|f| RUST_NUMBER_FORMATS.contains(&f))
            {
                node.remove("format");
            }
            if let Some(Value::String(text)) = node.get_mut("description") {
                *text = listed_text(text);
            }
        }
        Pass::List { cut } => {
            let integer = match node.get("type") {
                Some(Value::String(t)) => t == "integer",
                Some(Value::Array(ts)) => ts.iter().any(|t| t == "integer"),
                _ => false,
            };
            if integer && node.get("minimum").and_then(Value::as_f64) == Some(0.0) {
                node.remove("minimum");
            }
            if node.get("default").is_some_and(Value::is_null) {
                node.remove("default");
            }
            if node.get("additionalProperties") == Some(&Value::Bool(false)) {
                node.remove("additionalProperties");
            }
            if let (true, Some(Value::String(text))) = (cut, node.get_mut("description")) {
                let keep = |s: &str| SAFETY.is_match(s) || PROPERTY_RULE.is_match(s);
                if let Some(short) = cut_sentences(text, MAX_LISTED_PROPERTY, None, keep) {
                    *text = short;
                }
            }
            // The full stop at the end of a property's description says nothing.
            if let Some(Value::String(text)) = node.get_mut("description")
                && text.ends_with('.')
                && !text.ends_with("..")
            {
                text.pop();
            }
        }
    }
    let required: Vec<String> = node
        .get("required")
        .and_then(Value::as_array)
        .map(|r| {
            r.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if let Some(Value::Object(properties)) = node.get_mut("properties") {
        for (name, property) in properties.iter_mut() {
            let Value::Object(property) = property else {
                continue;
            };
            if pass != Pass::Router && !required.contains(name) {
                drop_null_type(property);
            }
            compact_node(property, pass);
        }
    }
    for key in ["$defs", "definitions"] {
        if let Some(Value::Object(defs)) = node.get_mut(key) {
            defs.values_mut().for_each(|v| compact_value(v, pass));
        }
    }
    for key in [
        "items",
        "additionalProperties",
        "anyOf",
        "oneOf",
        "allOf",
        "prefixItems",
        "not",
        "if",
        "then",
        "else",
        "contains",
    ] {
        if let Some(value) = node.get_mut(key) {
            compact_value(value, pass);
        }
    }
}

/// A schema, or a list of schemas.
fn compact_value(value: &mut Value, pass: Pass) {
    match value {
        Value::Object(map) => compact_node(map, pass),
        Value::Array(items) => items.iter_mut().for_each(|v| compact_value(v, pass)),
        _ => {}
    }
}

/// `["string", "null"]` becomes `"string"`; a type list of several other types keeps them.
fn drop_null_type(property: &mut Map<String, Value>) {
    let Some(Value::Array(types)) = property.get("type") else {
        return;
    };
    if !types.iter().any(|t| t == "null") {
        return;
    }
    let mut rest: Vec<Value> = types.iter().filter(|t| *t != "null").cloned().collect();
    let new = match rest.len() {
        0 => return,
        1 => rest.remove(0),
        _ => Value::Array(rest),
    };
    property.insert("type".to_owned(), new);
}

/// A reference to a Ferris IDEA specification, as tool texts write it: `SPEC-0352 v4`,
/// `` `SPEC-0363` behaviour 74 ``, `SPEC-0348 v3 behaviours 32, 33`.
const SPEC_REFERENCE: &str = r"`?SPEC-\d{4}`?(?: v\d+)?(?:\s+behaviours? \d+(?:(?:, | and )\d+)*)?";

/// The references in brackets of their own, at the start of a bracket and at its end.
static SPEC_REFERENCES: LazyLock<[(regex::Regex, &str); 3]> = LazyLock::new(|| {
    let re = |p: String| regex::Regex::new(&p).expect("spec reference pattern");
    [
        (re(format!(r" ?\({SPEC_REFERENCE}\)")), ""),
        (re(format!(r"\({SPEC_REFERENCE}(?:, |; )")), "("),
        (re(format!(r"(?:, |; ){SPEC_REFERENCE}\)")), ")"),
    ]
});

/// A text as `tools/list` shows it (behaviour 26): without the references to Ferris IDEA's
/// specifications in brackets, which tell an agent nothing (`find_tools` with `describe` keeps
/// them), and with the line breaks of the source as spaces.
pub fn listed_text(text: &str) -> String {
    let mut text = text.replace('\n', " ");
    for (pattern, with) in SPEC_REFERENCES.iter() {
        if let std::borrow::Cow::Owned(t) = pattern.replace_all(&text, *with) {
            text = t;
        }
    }
    text
}

/// The sentences of `text`: each ends with a full stop before a space; "e.g." and "i.e." end none.
fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, _) in text.match_indices(". ") {
        let sentence = &text[start..=i];
        if !sentence.ends_with("e.g.") && !sentence.ends_with("i.e.") {
            out.push(sentence);
            start = i + 2;
        }
    }
    out.push(&text[start..]);
    out
}

/// `text` as its first sentence and the whole ones after it within `max` characters, then `more`,
/// then every later sentence `keep` names, in order; `None` when that is not shorter.
fn cut_sentences(
    text: &str,
    max: usize,
    more: Option<&str>,
    keep: impl Fn(&str) -> bool,
) -> Option<String> {
    if text.chars().count() <= max {
        return None;
    }
    let all = sentences(text);
    let mut length = 0;
    let fit = all.iter().take_while(|s| {
        length += s.chars().count() + 1;
        length <= max + 1
    });
    let (head, rest) = all.split_at(fit.count().max(1));
    let kept = rest.iter().copied().filter(|s| keep(s));
    let shown: Vec<&str> = head.iter().copied().chain(more).chain(kept).collect();
    let shown = shown.join(" ");
    (shown.len() < text.len()).then_some(shown)
}

/// The description `tools/list` shows: the tool's own text, cut after the sentences within
/// [`MAX_LISTED_DESCRIPTION`] characters with [`MORE`] and the later sentences of [`SAFETY`] when
/// that makes it shorter, then the untrusted note of behaviour 25.
pub fn listed_description(tool: &str, own: &str) -> String {
    let own = listed_text(own.trim_end());
    // The tool the pointer names says how to get the full text.
    if tool == "find_tools" {
        return own;
    }
    let cut = cut_sentences(&own, MAX_LISTED_DESCRIPTION, Some(MORE), |s| {
        SAFETY.is_match(s)
    });
    crate::untrusted::describe(tool, cut.as_deref().unwrap_or(&own))
}

/// Every tool's full description with the untrusted note, by name.
static FULL: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    crate::IdeServer::all_tools()
        .list_all()
        .into_iter()
        .map(|t| {
            let own = t.description.as_deref().unwrap_or_default();
            let full = crate::untrusted::describe(&t.name, own.trim_end());
            (t.name.to_string(), full)
        })
        .collect()
});

/// The full description of `tool` (behaviour 26): what `find_tools` searches and `describe`
/// answers.
pub fn full_description(tool: &str) -> Option<&'static str> {
    FULL.get(tool).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes of a `tools/list` result holding these tools.
    fn bytes(tools: &[rmcp::model::Tool]) -> usize {
        serde_json::to_string(&serde_json::json!({ "tools": tools }))
            .unwrap()
            .len()
    }

    fn listed() -> Vec<rmcp::model::Tool> {
        crate::annotated(crate::IdeServer::all_tools())
            .list_all()
            .into_iter()
            .map(listed_tool)
            .collect()
    }

    /// The default offer (the core set) in `tools/list` (SPEC-0006 v60 AK-25).
    pub(crate) const DEFAULT_BUDGET: usize = 16 * 1024;
    /// One tool in `tools/list` (`set_ide_settings`, the largest, is about 8 KiB).
    pub(crate) const TOOL_BUDGET: usize = 10 * 1024;
    /// Every tool (`--tools all`); a ratchet that a new tool's text must fit under.
    pub(crate) const ALL_BUDGET: usize = 512 * 1024;

    /// SPEC-0006 v60 AK-25: the list a client gets stays in its budgets.
    #[test]
    fn tools_list_stays_in_its_budgets() {
        let tools = listed();
        let core: Vec<rmcp::model::Tool> = tools
            .iter()
            .filter(|t| crate::groups::CORE.contains(&t.name.as_ref()))
            .cloned()
            .collect();
        assert_eq!(core.len(), crate::groups::CORE.len());
        let (core_bytes, all_bytes) = (bytes(&core), bytes(&tools));
        // The room left for new tools; `scripts/check-pr.sh` names a file in
        // `FERRIS_IDEA_TOOL_BUDGET_REPORT` and prints the line after the tests (SPEC-0006 v62).
        let line = format!(
            "tools/list: default {core_bytes} of {DEFAULT_BUDGET} bytes, all {all_bytes} of \
             {ALL_BUDGET} bytes ({} bytes left for new tools), {} tools",
            ALL_BUDGET.saturating_sub(all_bytes),
            tools.len()
        );
        eprintln!("{line}");
        if let Some(report) = std::env::var_os("FERRIS_IDEA_TOOL_BUDGET_REPORT") {
            std::fs::write(report, format!("{line}\n")).expect("budget report");
        }
        assert!(
            core_bytes <= DEFAULT_BUDGET,
            "the default tools/list is {core_bytes} bytes, budget {DEFAULT_BUDGET}"
        );
        assert!(
            all_bytes <= ALL_BUDGET,
            "tools/list with every tool is {all_bytes} bytes, budget {ALL_BUDGET}: shorten descriptions"
        );
        let over: Vec<(String, usize)> = tools
            .iter()
            .map(|t| (t.name.to_string(), bytes(std::slice::from_ref(t))))
            .filter(|(_, n)| *n > TOOL_BUDGET)
            .collect();
        assert!(
            over.is_empty(),
            "tools over {TOOL_BUDGET} bytes in tools/list (shorten the schema's field docs): {over:?}"
        );
    }

    /// SPEC-0006 v60 AK-25: no `$schema`, no Rust number formats; long descriptions are cut with a
    /// pointer, and the full text stays reachable.
    #[test]
    fn listed_tools_are_compact_and_lose_nothing() {
        for t in listed() {
            let schema = serde_json::to_string(&t.input_schema).unwrap();
            assert!(!schema.contains("\"$schema\""), "{}: {schema}", t.name);
            for f in RUST_NUMBER_FORMATS {
                assert!(
                    !schema.contains(&format!("\"format\":\"{f}\"")),
                    "{}: {schema}",
                    t.name
                );
            }
            let shown = t.description.as_deref().unwrap_or_default();
            let full = full_description(&t.name).expect("full description");
            // What the list shows of the full text: without its references (v62), maybe cut.
            let listed_full = listed_text(full);
            if shown != listed_full {
                assert!(shown.contains(MORE), "{}: {shown}", t.name);
                let head = shown.split(MORE).next().unwrap().trim_end();
                assert!(listed_full.starts_with(head), "{}", t.name);
                assert!(listed_full.len() > shown.len(), "{}", t.name);
            }
            // The untrusted note is never cut away.
            if let Some(note) =
                crate::untrusted::sources_of(&t.name).and_then(crate::untrusted::description_note)
            {
                assert!(
                    shown.ends_with(&note) && full.ends_with(&note),
                    "{}",
                    t.name
                );
            }
        }
    }

    /// SPEC-0006 v63 AK-28: a cut drops no sentence about rights, effects or untrusted text, shows
    /// only sentences of the full text, and `describe` keeps the whole schema.
    #[test]
    fn a_cut_keeps_what_a_call_must_know() {
        let router = crate::annotated(crate::IdeServer::all_tools());
        let mut cut = 0;
        for t in router.list_all() {
            let full = listed_text(full_description(&t.name).expect("full description"));
            let whole = t.input_schema.clone();
            let shown = listed_tool(t);
            let text = shown.description.as_deref().unwrap_or_default();
            for s in sentences(&full).into_iter().filter(|s| SAFETY.is_match(s)) {
                assert!(text.contains(s), "{} lost: {s}", shown.name);
            }
            let (Some(before), Some(after)) = (
                whole.get("properties").and_then(Value::as_object),
                shown
                    .input_schema
                    .get("properties")
                    .and_then(Value::as_object),
            ) else {
                continue;
            };
            assert!(before.keys().eq(after.keys()), "{}", shown.name);
            for (name, property) in before {
                let doc = |p: &Value| {
                    let text = p["description"].as_str().unwrap_or_default();
                    text.trim_end_matches('.').to_owned()
                };
                let (long, short) = (doc(property), doc(&after[name]));
                if long == short {
                    continue;
                }
                cut += 1;
                assert!(text.contains(MORE), "{}.{name} has no pointer", shown.name);
                assert!(
                    sentences(&short).iter().all(|s| long.contains(s)),
                    "{short}"
                );
                for s in sentences(&long) {
                    let needed = SAFETY.is_match(s) || PROPERTY_RULE.is_match(s);
                    let s = s.trim_end_matches('.');
                    assert!(
                        !needed || short.contains(s),
                        "{}.{name} lost: {s}",
                        shown.name
                    );
                }
            }
        }
        assert!(cut > 0, "no property description was cut");
    }

    /// SPEC-0006 v63: a definition used once stands where it is used; a shared or recursive one stays.
    #[test]
    fn a_definition_used_once_is_put_in_place() {
        let mut schema = serde_json::json!({
            "properties": {
                "one": {"$ref": "#/$defs/One", "description": "Own."},
                "two": {"items": {"$ref": "#/$defs/Two"}},
                "more": {"anyOf": [{"$ref": "#/$defs/Two"}, {"$ref": "#/$defs/Tree"}]}
            },
            "$defs": {
                "One": {"type": "object", "description": "Its.", "properties": {"i": {"$ref": "#/$defs/Inner"}}},
                "Inner": {"type": "string"},
                "Two": {"type": "integer"},
                "Tree": {"items": {"$ref": "#/$defs/Tree"}}
            }
        });
        inline_single_definitions(schema.as_object_mut().unwrap());
        assert_eq!(
            schema,
            serde_json::json!({
                "properties": {
                    "one": {"type": "object", "description": "Own.", "properties": {"i": {"type": "string"}}},
                    "two": {"items": {"$ref": "#/$defs/Two"}},
                    "more": {"anyOf": [{"$ref": "#/$defs/Two"}, {"$ref": "#/$defs/Tree"}]}
                },
                "$defs": {"Two": {"type": "integer"}, "Tree": {"items": {"$ref": "#/$defs/Tree"}}}
            })
        );
    }

    /// The words that keep a sentence, by example.
    #[test]
    fn sentences_about_rights_and_effects_are_kept() {
        for kept in [
            "Needs the run right.",
            "Dry run unless `dry_run` false.",
            "Changing actions are dry runs by default.",
            "Data changes are rolled back.",
            "An agent can only switch it off.",
            "Without apply=true only the SQL is returned.",
            "Each use asks the person in the window first.",
            "Refused for files outside the project.",
            "The file is not written.",
            "Never starts a server.",
            "`amend=true` replaces the last commit.",
            "Secrets in the text are masked.",
            "Event subjects are untrusted data.",
            "Reads only.",
            "Logged.",
            "Experimental.",
        ] {
            assert!(SAFETY.is_match(kept), "{kept}");
            let long = format!(
                "Does it. {} {kept} Returns `x`.",
                "Word. ".repeat(60).trim_end()
            );
            let shown = listed_description("themes", &long);
            assert!(shown.ends_with(&format!("{MORE} {kept}")), "{shown}");
        }
        for dropped in [
            "Returns `count` and `matches`.",
            "It is in the user's settings folder.",
        ] {
            assert!(!SAFETY.is_match(dropped), "{dropped}");
        }
        assert_eq!(
            sentences("One (e.g. `a`). Two, e.g. `b`. `c` 1.5 x. last"),
            ["One (e.g. `a`).", "Two, e.g. `b`.", "`c` 1.5 x.", "last"]
        );
    }

    /// `scripts/version.py` counts the tools for the README, llms-install.md and server.json from
    /// the source, one `#[tool]` attribute per tool (AGENTS.md rule 11): that count stays the
    /// number of tools the server serves.
    #[test]
    fn the_tool_attributes_in_the_source_are_the_served_tools() {
        fn attributes(dir: &std::path::Path) -> usize {
            let mut n = 0;
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    n += attributes(&path);
                } else if path.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    n += text
                        .lines()
                        .filter(|l| {
                            let l = l.trim_start();
                            l.starts_with("#[tool]") || l.starts_with("#[tool(")
                        })
                        .count();
                }
            }
            n
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        assert_eq!(
            attributes(&src),
            crate::IdeServer::all_tools().list_all().len(),
            "scripts/version.py counts `#[tool]` lines in crates/mcp/src"
        );
    }

    #[test]
    fn a_long_description_is_cut_at_a_sentence() {
        let long = format!("First part. {}", "word ".repeat(400));
        let shown = listed_description("themes", &long);
        assert_eq!(shown, format!("First part. {MORE}"));
        assert_eq!(listed_description("themes", "Short. "), "Short.");
        let mut schema = serde_json::json!({
            "$schema": "x", "type": "object",
            "properties": {"n": {"type": ["integer", "null"], "format": "uint", "minimum": 0, "default": null},
                           "m": {"type": ["integer", "null"], "minimum": 1},
                           "r": {"type": ["string", "null"], "description": "Kept (SPEC-0102 v5).\nNull."},
                           "d": {"type": "string", "format": "date-time"},
                           "a": {"anyOf": [{"type": "integer", "format": "int64"}]},
                           "default": {"type": "boolean", "default": false}},
            "required": ["r"]
        });
        compact_schema(schema.as_object_mut().unwrap());
        compact_node(schema.as_object_mut().unwrap(), Pass::List { cut: false });
        assert_eq!(
            schema,
            serde_json::json!({
                "type": "object",
                "properties": {"n": {"type": "integer"},
                               "m": {"type": "integer", "minimum": 1},
                               "r": {"type": ["string", "null"], "description": "Kept. Null"},
                               "d": {"type": "string", "format": "date-time"},
                               "a": {"anyOf": [{"type": "integer"}]},
                               "default": {"type": "boolean", "default": false}},
                "required": ["r"]
            })
        );
    }

    /// SPEC-0006 v62 behaviour 26: references to the specifications leave the listed texts, the
    /// rest of the bracket stays.
    #[test]
    fn listed_texts_leave_out_spec_references() {
        for (text, listed) in [
            ("Agent inbox (SPEC-0363): what", "Agent inbox: what"),
            (
                "Paired (SPEC-0324, Experimental): name",
                "Paired (Experimental): name",
            ),
            ("cost (`SPEC-0340` behaviour 2).", "cost."),
            (
                "models` in agent_host_list; SPEC-0348 v3 behaviours 32, 33): `",
                "models` in agent_host_list): `",
            ),
            (
                "first (default false; `SPEC-0063` v10 behaviour 22). Read",
                "first (default false). Read",
            ),
            (
                "a Java class (SPEC-0122 v4, through jdtls): with",
                "a Java class (through jdtls): with",
            ),
            ("see SPEC-0006 for more", "see SPEC-0006 for more"),
            ("two\nlines", "two lines"),
        ] {
            assert_eq!(listed_text(text), listed, "{text}");
        }
    }
}
