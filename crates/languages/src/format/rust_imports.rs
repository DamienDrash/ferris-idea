//! Rust Optimize Imports (SPEC-0075 v8 behaviour 9). Sort the syntax in the editor.
//! Only rustc's unused_imports diagnostics on the saved file justify dropping a name.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::Range;
use std::path::Path;
use std::time::Duration;

use tree_sitter::Node;

use crate::LanguageId;
use crate::context_actions::byte_at;
use crate::insight::{Opened, parse_range};
use crate::jvm::{children, text_of};
use crate::lsp::LspError;
use crate::python_tools::ImportCleanup;
use crate::syntax::SyntaxDocument;

// A name search would miss traits used through method calls or macros. In particular,
// rust-analyzer's bulk removal action can drop the Write needed by write! or a re-export.
async fn unused_imports(
    root: &Path,
    file: &Path,
    text: &str,
    wait: Duration,
) -> Result<Option<HashSet<Range<usize>>>, String> {
    // No cargo check for a loose file. Waiting for a publication here could stall
    // Optimize Imports until the whole language server timeout.
    let cargo = file
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(root))
        .any(|p| p.join("Cargo.toml").is_file());
    if !cargo || std::fs::read_to_string(file).as_deref().ok() != Some(text) {
        return Ok(None);
    }
    let mut o = match Opened::open_text(root, file, Some(text), wait).await {
        Ok(o) => o,
        Err(LspError::NoServer(_)) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let diagnostics = o
        .published_diagnostics(wait.min(Duration::from_secs(10)))
        .await;
    let unused = diagnostics.map(|list| {
        list.iter()
            .filter(|d| d["source"] == "rustc" && d["code"] == "unused_imports")
            .filter(|d| {
                d["tags"]
                    .as_array()
                    .is_some_and(|tags| tags.iter().any(|t| t == 1))
            })
            .filter_map(|d| {
                let r = parse_range(&d["range"], &o.uri, &mut o.files)?;
                let start = byte_at(text, r.start_line as usize, r.start_character as usize);
                let end = byte_at(text, r.end_line as usize, r.end_character as usize);
                let name = text.get(start..end)?;
                // Reject stale ranges and secondary suggestions covering separators or lines.
                d["message"]
                    .as_str()?
                    .split('`')
                    .skip(1)
                    .step_by(2)
                    .any(|s| s == name)
                    .then_some(start..end)
            })
            .collect()
    });
    o.close().await;
    Ok(unused)
}

// Import statements must occupy whole lines. Their line ranges form runs only when they
// touch, so a comment, blank line, item or scope boundary always separates two runs.
fn statements<'a>(node: Node<'a>, text: &str, out: &mut Vec<(Range<usize>, Node<'a>)>) {
    let mut cursor = node.walk();
    for n in node.named_children(&mut cursor) {
        if n.kind() != "use_declaration" {
            if n.named_child_count() > 0 {
                statements(n, text, out);
            }
            continue;
        }
        let Some(arg) = n.child_by_field_name("argument") else {
            continue;
        };
        let item = text_of(n, text);
        if n.has_error()
            || !item.starts_with("use")
            || item.contains(['/', '*'])
            || item
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|s| s == "_")
            || n.prev_named_sibling().is_some_and(|prev| {
                prev.kind() == "attribute_item" || prev.kind().ends_with("comment")
            })
        {
            continue;
        }
        let start = n.start_byte() - n.start_position().column;
        let rest = &text[n.end_byte()..];
        let end = rest.find('\n').map_or(text.len(), |i| n.end_byte() + i + 1);
        if text[start..n.start_byte()].trim().is_empty()
            && text[n.end_byte()..end].trim().is_empty()
        {
            out.push((start..end, arg));
        }
    }
}

fn binding(arg: Node, text: &str) -> String {
    let name = arg
        .child_by_field_name("alias")
        .or_else(|| arg.child_by_field_name("name"))
        .unwrap_or(arg);
    text_of(name, text).to_owned()
}

// Sort the children of each brace list, reusing its original indentation and separators.
fn rewrite(
    arg: Node,
    text: &str,
    unused: &HashSet<Range<usize>>,
    removed: &mut Vec<String>,
) -> Option<String> {
    let list = arg.child_by_field_name("list").unwrap_or(arg);
    if list.kind() != "use_list" {
        if unused.contains(&arg.byte_range()) {
            removed.push(binding(arg, text));
            return None;
        }
        return Some(text_of(arg, text).to_owned());
    }
    let names: Vec<_> = children(list)
        .into_iter()
        .filter(|c| c.is_named())
        .collect();
    if names.is_empty() {
        return Some(text_of(arg, text).to_owned());
    }
    let mut kept = BTreeSet::new();
    for &name in &names {
        if let Some(s) = rewrite(name, text, unused, removed) {
            // `self` (also `self as alias`) must stay inside braces even as the last name.
            let is_self = name.kind() == "self"
                || name.kind() == "use_as_clause"
                    && name
                        .child_by_field_name("path")
                        .is_some_and(|path| path.kind() == "self");
            if !kept.insert((!is_self, s)) {
                removed.push(binding(name, text));
            }
        }
    }
    if kept.is_empty() {
        return None;
    }
    if kept.len() == 1
        && kept.len() < names.len()
        && let Some((true, name)) = kept.first()
    {
        return Some(format!(
            "{}{name}",
            &text[arg.start_byte()..list.start_byte()]
        ));
    }
    let mut out = text[arg.start_byte()..names[0].start_byte()].to_owned();
    for (i, (_, name)) in kept.into_iter().enumerate() {
        if i > 0 {
            out.push_str(&text[names[i - 1].end_byte()..names[i].start_byte()]);
        }
        out.push_str(&name);
    }
    out.push_str(&text[names.last()?.end_byte()..arg.end_byte()]);
    Some(out)
}

fn organize(
    text: &str,
    imports: &[(Range<usize>, Node)],
    unused: Option<HashSet<Range<usize>>>,
) -> ImportCleanup {
    let by = if unused.is_some() {
        "rust-analyzer"
    } else {
        "Rust syntax"
    };
    let unused = unused.unwrap_or_default();
    let mut removed = Vec::new();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for run in imports.chunk_by(|a, b| a.0.end == b.0.start) {
        let start = run[0].0.start;
        let end = run[run.len() - 1].0.end;
        out.push_str(&text[at..start]);
        let mut lines = BTreeMap::new();
        for (line, arg) in run {
            let Some(name) = rewrite(*arg, text, &unused, &mut removed) else {
                continue;
            };
            let prefix = &text[line.start..arg.start_byte()];
            let suffix = text[arg.end_byte()..line.end].trim_end_matches(['\r', '\n']);
            let item = format!("{prefix}{name}{suffix}");
            if lines.insert(name, item).is_some() {
                removed.push(binding(*arg, text));
            }
        }
        let eol = if text[run[0].0.clone()].ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let any = !lines.is_empty();
        for (i, item) in lines.into_values().enumerate() {
            if i > 0 {
                out.push_str(eol);
            }
            out.push_str(&item);
        }
        if any && text[..end].ends_with('\n') {
            out.push_str(eol);
        }
        at = end;
    }
    out.push_str(&text[at..]);
    ImportCleanup {
        text: out,
        removed,
        left: Vec::new(),
        by,
        sorted: true,
    }
}

pub(super) async fn organize_imports_in(
    root: &Path,
    file: &Path,
    text: &str,
    wait: Duration,
) -> Result<(ImportCleanup, String), String> {
    let doc = SyntaxDocument::new(LanguageId::Rust, false, text).map_err(|e| e.to_string())?;
    let mut imports = Vec::new();
    statements(doc.tree().root_node(), text, &mut imports);
    let unused = if imports.is_empty() {
        Some(HashSet::new())
    } else {
        unused_imports(root, file, text, wait).await?
    };
    let checked = unused.is_some();
    let done = organize(text, &imports, unused);
    let mut summary = match done.removed.len() {
        0 if done.text == text => "Imports already sorted".to_owned(),
        0 => "Imports sorted".to_owned(),
        1 => "Removed 1 import and sorted the imports".to_owned(),
        n => format!("Removed {n} imports and sorted the imports"),
    };
    if !checked {
        summary.push_str(". Unused imports require a saved Cargo source file and rust-analyzer");
    }
    Ok((done, summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(text: &str, unused: &[&str]) -> ImportCleanup {
        let doc = SyntaxDocument::new(LanguageId::Rust, false, text).unwrap();
        let mut imports = Vec::new();
        statements(doc.tree().root_node(), text, &mut imports);
        let ranges = unused
            .iter()
            .map(|s| {
                let start = text.find(s).unwrap();
                start..start + s.len()
            })
            .collect();
        organize(text, &imports, Some(ranges))
    }

    #[test]
    fn sorts_groups_and_scopes_without_formatting_the_body() {
        let src = "use std::time::Duration;\nuse std::io::{Write, self, Read, Read};\nuse std::time::Duration;\n\nmod inner {\n    use b::Y;\n    use a::X;\n}\nfn  f()  {}";
        let want = "use std::io::{self, Read, Write};\nuse std::time::Duration;\n\nmod inner {\n    use a::X;\n    use b::Y;\n}\nfn  f()  {}";
        let done = clean(src, &[]);
        assert_eq!(done.text, want);
        assert_eq!(done.removed, ["Read", "Duration"]);
        assert_eq!(clean(&done.text, &[]).text, want);
    }

    #[test]
    fn nested_groups_aliases_and_line_endings() {
        let src = "use std::{\r\n    time::Duration,\r\n    io::{Write, Read as R},\r\n    fmt::{self as f, Debug},\r\n};\r\nuse a::A;";
        let done = clean(src, &["time::Duration", "Read as R", "Debug"]);
        assert_eq!(
            done.text,
            "use a::A;\r\nuse std::{\r\n    fmt::{self as f},\r\n    io::Write,\r\n};"
        );
        assert_eq!(done.removed, ["Duration", "R", "Debug"]);
    }

    #[test]
    fn leaves_protected_imports_and_non_imports_untouched() {
        let src = r#"pub use z::Z;
pub(crate) use y::Y;
#[cfg(feature = "extra")]
use x::X;
use w::W; // required
use v::{V, /* keep */ U};
use t::T as _;
use s::*;
const TEXT: &str = "use q::Q;";
macro_rules! load { () => { use o::O; } }
"#;
        assert_eq!(
            clean(
                src,
                &[
                    "z::Z",
                    "y::Y",
                    "x::X",
                    "w::W",
                    "V",
                    "t::T as _",
                    "s::*",
                    "q::Q",
                    "o::O"
                ]
            )
            .text,
            src
        );
    }

    #[test]
    fn attributes_across_comments_and_self_aliases() {
        let src = "#[cfg(unix)]\n// platform\n\nuse z::Z;\nuse a::A;\nuse std::io::{self  as io_mod, Read};\n";
        assert_eq!(
            clean(src, &["Read", "z::Z"]).text,
            src.replace(", Read", "")
        );
    }

    #[test]
    fn separate_runs_and_only_exact_diagnostic_ranges() {
        let src = "use z::Z;\n\nuse b::B;\nuse a::A;\n\nuse q::{Q, R};\nfn f() {}\n";
        let done = clean(src, &["z::", "Q", "R"]);
        assert_eq!(
            done.text,
            "use z::Z;\n\nuse a::A;\nuse b::B;\n\nfn f() {}\n"
        );
        assert_eq!(done.removed, ["Q", "R"]);
    }
}
