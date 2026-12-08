//! What the message files say, read from their syntax: ids, the variables a message uses, syntax
//! errors and the review mark. The checks of behaviour 19 are built on it.

use std::collections::{BTreeMap, BTreeSet};

use fluent_bundle::FluentResource;
use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};

use crate::FILES;

/// The mark a file of a drafted translation carries until a native speaker has read it.
pub const REVIEW_MARK: &str = "### needs native review";

/// Whether the file `src` carries [`REVIEW_MARK`].
pub fn needs_review(src: &str) -> bool {
    src.lines()
        .any(|l| l.trim().eq_ignore_ascii_case(REVIEW_MARK))
}

/// A problem of one message file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// `locales/<tag>/<file>`.
    pub file: String,
    /// What is wrong.
    pub what: String,
}

/// The shipped message files as (tag, file name, contents).
pub fn files() -> &'static [(&'static str, &'static str, &'static str)] {
    FILES
}

/// Every message of `tag`: id → the variables its value and attributes use, by id and by
/// `id.attribute`.
pub fn messages(tag: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::new();
    for (_, _, src) in FILES.iter().filter(|(t, _, _)| *t == tag) {
        let res = FluentResource::try_new((*src).to_owned()).unwrap_or_else(|(r, _)| r);
        for entry in res.entries() {
            if let Entry::Message(m) = entry {
                let mut vars = BTreeSet::new();
                if let Some(v) = &m.value {
                    pattern_vars(v, &mut vars);
                }
                out.insert(m.id.name.to_owned(), vars);
                for a in &m.attributes {
                    let mut vars = BTreeSet::new();
                    pattern_vars(&a.value, &mut vars);
                    out.insert(format!("{}.{}", m.id.name, a.id.name), vars);
                }
            }
        }
    }
    out
}

/// The message ids of `tag` (without attributes).
pub fn message_ids(tag: &str) -> BTreeSet<String> {
    messages(tag)
        .into_keys()
        .filter(|k| !k.contains('.'))
        .collect()
}

fn pattern_vars(p: &Pattern<&str>, out: &mut BTreeSet<String>) {
    for e in &p.elements {
        if let PatternElement::Placeable { expression } = e {
            expression_vars(expression, out);
        }
    }
}

fn expression_vars(e: &Expression<&str>, out: &mut BTreeSet<String>) {
    match e {
        Expression::Inline(i) => inline_vars(i, out),
        Expression::Select { selector, variants } => {
            inline_vars(selector, out);
            for v in variants {
                pattern_vars(&v.value, out);
            }
        }
    }
}

fn inline_vars(i: &InlineExpression<&str>, out: &mut BTreeSet<String>) {
    match i {
        InlineExpression::VariableReference { id } => {
            out.insert(id.name.to_owned());
        }
        InlineExpression::FunctionReference { arguments, .. } => {
            for p in &arguments.positional {
                inline_vars(p, out);
            }
            for n in &arguments.named {
                inline_vars(&n.value, out);
            }
        }
        InlineExpression::TermReference {
            arguments: Some(arguments),
            ..
        } => {
            for p in &arguments.positional {
                inline_vars(p, out);
            }
            for n in &arguments.named {
                inline_vars(&n.value, out);
            }
        }
        InlineExpression::Placeable { expression } => expression_vars(expression, out),
        _ => {}
    }
}

/// The problems of the shipped files (behaviour 19): syntax errors, an id twice in one
/// language, a language without `language-name`, a translated id English does not have
/// (stale), and a translation that uses a variable its English message does not pass (broken
/// placeholder). A message English has and a language lacks is not a problem: it falls back.
pub fn problems() -> Vec<Problem> {
    let mut out = Vec::new();
    let source = messages(crate::SOURCE);
    let tags: BTreeSet<&str> = FILES.iter().map(|(t, _, _)| *t).collect();
    for tag in tags {
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for (_, file, src) in FILES.iter().filter(|(t, _, _)| *t == tag) {
            let name = format!("locales/{tag}/{file}");
            let res = match FluentResource::try_new((*src).to_owned()) {
                Ok(r) => r,
                Err((r, errors)) => {
                    for e in errors {
                        out.push(Problem {
                            file: name.clone(),
                            what: format!("syntax error: {e:?}"),
                        });
                    }
                    r
                }
            };
            for entry in res.entries() {
                let id = match entry {
                    Entry::Message(m) => m.id.name.to_owned(),
                    Entry::Term(t) => format!("-{}", t.id.name),
                    Entry::Junk { content } => {
                        out.push(Problem {
                            file: name.clone(),
                            what: format!("cannot be read: {}", content.trim()),
                        });
                        continue;
                    }
                    _ => continue,
                };
                if let Some(first) = seen.insert(id.clone(), file) {
                    out.push(Problem {
                        file: name.clone(),
                        what: format!("`{id}` is defined twice (also in {first})"),
                    });
                }
            }
        }
        if !seen.contains_key("language-name") {
            out.push(Problem {
                file: format!("locales/{tag}/"),
                what: "no `language-name` message".into(),
            });
        }
        if tag == crate::SOURCE {
            continue;
        }
        for (id, vars) in messages(tag) {
            let Some(english) = source.get(&id) else {
                if id != "language-name" {
                    out.push(Problem {
                        file: format!("locales/{tag}/"),
                        what: format!("`{id}` is not an English message (renamed or removed?)"),
                    });
                }
                continue;
            };
            for v in vars.difference(english) {
                out.push(Problem {
                    file: format!("locales/{tag}/"),
                    what: format!("`{id}` uses `${v}`, which the English message does not have"),
                });
            }
        }
    }
    out
}
