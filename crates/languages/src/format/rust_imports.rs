//! Rust Optimize Imports (SPEC-0075 v9 behaviour 9). Sort the syntax in the editor.
//! Only rustc's unused_imports diagnostics on the saved file justify dropping a name, and only
//! when nothing the compiler did not see can need it ([`rust_reach`](super::rust_reach)).

use std::collections::HashSet;
use std::ops::Range;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use tree_sitter::Node;

use super::rust_reach::{Import, Reach, surely_no_trait};
use super::rust_use_order::Style;
use crate::LanguageId;
use crate::context_actions::byte_at;
use crate::insight::{Opened, parse_range};
use crate::jvm::{children, text_of};
use crate::lsp::LspError;
use crate::python_tools::ImportCleanup;
use crate::syntax::SyntaxDocument;

/// What the compiler's word allows: the imports to remove, the unused ones to leave with the
/// reason, or why the compiler was not heard.
#[derive(Debug, Default)]
struct Verdict {
    remove: HashSet<Range<usize>>,
    left: Vec<String>,
    unchecked: Option<String>,
}

impl Verdict {
    fn unchecked(why: impl Into<String>) -> Self {
        Self {
            unchecked: Some(why.into()),
            ..Self::default()
        }
    }
}

// A name search alone would miss traits used through method calls or macros, and
// rust-analyzer's bulk removal can drop the Write needed by write! or a re-export. The
// compiler alone misses what its one configuration leaves out. An import goes when both agree.
async fn verdict(
    root: &Path,
    file: &Path,
    text: &str,
    imports: &[(Range<usize>, Node<'_>)],
    wait: Duration,
) -> Verdict {
    // No cargo check for a loose file. Waiting for a publication here could stall
    // Optimize Imports until the whole language server timeout.
    let cargo = file
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(root))
        .any(|p| p.join("Cargo.toml").is_file());
    if !cargo || std::fs::read_to_string(file).as_deref().ok() != Some(text) {
        return Verdict::unchecked("this needs a saved Cargo source file");
    }
    // Sorting needs no server, so none of its failures may stop the action.
    let opening = Opened::open_text(root, file, Some(text), wait);
    let mut o = match tokio::time::timeout(wait, opening).await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => return Verdict::unchecked(e.to_string()),
        Err(_) => return Verdict::unchecked("rust-analyzer did not start in time"),
    };
    // The user waits for the sorting too: a check that takes long is not waited for.
    let checked = o.checked_as_saved(file, wait / 3).await;
    let verdict = match checked {
        Ok(list) => {
            let unused = unused_ranges(&list, text, &mut o);
            judge(root, file, text, imports, unused, &mut o).await
        }
        Err(why) => Verdict::unchecked(why.to_string()),
    };
    o.close().await;
    verdict
}

/// The names rustc's `unused_imports` lint marks in `list`.
fn unused_ranges(list: &[Value], text: &str, o: &mut Opened) -> Vec<Range<usize>> {
    let marked = |d: &&Value| {
        let tags = d["tags"].as_array();
        d["source"] == "rustc"
            && d["code"] == "unused_imports"
            && tags.is_some_and(|tags| tags.iter().any(|t| t == 1))
    };
    let mut found: Vec<_> = list
        .iter()
        .filter(marked)
        .filter_map(|d| {
            let r = parse_range(&d["range"], &o.uri, &mut o.files)?;
            let start = byte_at(text, r.start_line as usize, r.start_character as usize);
            let end = byte_at(text, r.end_line as usize, r.end_character as usize);
            let name = text.get(start..end)?;
            // Reject secondary suggestions covering separators or lines.
            d["message"]
                .as_str()?
                .split('`')
                .skip(1)
                .step_by(2)
                .any(|s| s == name)
                .then_some(start..end)
        })
        .collect();
    found.sort_by_key(|r| r.start);
    found.dedup();
    found
}

/// Decides about each unused import: it goes only when nothing outside the checked configuration
/// can need it.
async fn judge(
    root: &Path,
    file: &Path,
    text: &str,
    imports: &[(Range<usize>, Node<'_>)],
    unused: Vec<Range<usize>>,
    o: &mut Opened,
) -> Verdict {
    let mut verdict = Verdict::default();
    if unused.is_empty() {
        return verdict;
    }
    let mut names = Vec::new();
    for (_, arg) in imports {
        leaves(*arg, &mut names);
    }
    let reach = Reach::new(root, file, text);
    for range in unused {
        let Some(leaf) = names.iter().find(|n| n.byte_range() == range) else {
            let name = &text[range];
            verdict
                .left
                .push(format!("{name} (glob, comment or attribute)"));
            continue;
        };
        let import = Import::of(*leaf, text);
        let mut why = match &reach {
            Some(reach) => reach.needed(&import, &range),
            None => Some("the file could not be read"),
        };
        if why.is_none()
            && reach.as_ref().is_some_and(Reach::hides_methods)
            && !surely_no_trait(&hover(*leaf, text, o).await)
        {
            why = Some("may be a trait that tests or another configuration use");
        }
        match why {
            Some(why) => verdict.left.push(format!("{} ({why})", import.name)),
            None => {
                verdict.remove.insert(range);
            }
        }
    }
    verdict
}

/// What rust-analyzer says about the imported name; empty without an answer.
async fn hover(leaf: Node<'_>, text: &str, o: &mut Opened) -> String {
    let path = leaf.child_by_field_name("path");
    let path = path
        .filter(|_| leaf.kind() == "use_as_clause")
        .unwrap_or(leaf);
    let name = path.child_by_field_name("name").unwrap_or(path);
    let line = text[..name.start_byte()].rfind('\n').map_or(0, |i| i + 1);
    let column = text[line..name.start_byte()].chars().count() as u64;
    let place = o.position(name.start_position().row as u64, column);
    let uri = o.uri.clone();
    // Without an answer the import stays; while the server reads the project again it has none.
    for _ in 0..5 {
        let asked = o.ask_bounded(
            "textDocument/hover",
            place.clone(),
            Duration::from_secs(5),
            None,
        );
        match asked.await {
            Ok(answer) => {
                if let Some(h) = crate::insight::parse_hover(&answer, &uri, &mut o.files) {
                    return h.text;
                }
            }
            Err(LspError::Response { .. }) => {}
            Err(_) => break,
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    String::new()
}

/// The names below `arg`, each a node the compiler can call unused.
fn leaves<'a>(arg: Node<'a>, out: &mut Vec<Node<'a>>) {
    let list = arg.child_by_field_name("list").unwrap_or(arg);
    if list.kind() != "use_list" {
        out.push(arg);
        return;
    }
    for name in children(list).into_iter().filter(|c| c.is_named()) {
        leaves(name, out);
    }
}

/// Whether the comments before `node` or an attribute belong to it: a comment that a blank line
/// separates, such as the description of the file, does not, unless an attribute stands above.
fn held_in_place(node: Node, text: &str) -> bool {
    let mut before = node.prev_named_sibling();
    let mut at = node.start_byte();
    let mut touches = true;
    while let Some(n) = before {
        if n.kind() == "attribute_item" {
            return true;
        }
        if !n.kind().ends_with("comment") {
            return false;
        }
        // A doc comment includes its line break.
        let end = n.start_byte() + text_of(n, text).trim_end().len();
        touches &= text[end..at].matches('\n').count() < 2;
        if touches {
            return true;
        }
        at = n.start_byte();
        before = n.prev_named_sibling();
    }
    false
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
            || held_in_place(n, text)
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
    if arg.child_by_field_name("list").is_some() || arg.kind() == "use_list" {
        return text_of(arg, text).to_owned();
    }
    Import::of(arg, text).name
}

// Sort the children of each brace list, reusing its original indentation and separators.
fn rewrite(
    arg: Node,
    text: &str,
    unused: &HashSet<Range<usize>>,
    style: Style,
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
    let mut kept: Vec<(bool, String)> = Vec::new();
    for &name in &names {
        if let Some(s) = rewrite(name, text, unused, style, removed) {
            // `self` (also `self as alias`) must stay inside braces even as the last name.
            let is_self = name.kind() == "self"
                || name.kind() == "use_as_clause"
                    && name
                        .child_by_field_name("path")
                        .is_some_and(|path| path.kind() == "self");
            if kept.iter().any(|(_, k)| *k == s) {
                removed.push(binding(name, text));
            } else {
                kept.push((!is_self, s));
            }
        }
    }
    kept.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| style.compare(&a.1, &b.1)));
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
    verdict: Verdict,
    style: Style,
) -> ImportCleanup {
    let by = if verdict.unchecked.is_none() {
        "rust-analyzer"
    } else {
        "Rust syntax"
    };
    let mut removed = Vec::new();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for run in imports.chunk_by(|a, b| a.0.end == b.0.start) {
        let start = run[0].0.start;
        let end = run[run.len() - 1].0.end;
        out.push_str(&text[at..start]);
        let mut lines: Vec<(String, String)> = Vec::new();
        for (line, arg) in run {
            let Some(name) = rewrite(*arg, text, &verdict.remove, style, &mut removed) else {
                continue;
            };
            let prefix = &text[line.start..arg.start_byte()];
            let suffix = text[arg.end_byte()..line.end].trim_end_matches(['\r', '\n']);
            let item = format!("{prefix}{name}{suffix}");
            if lines.iter().any(|(known, _)| *known == name) {
                removed.push(binding(*arg, text));
            } else {
                lines.push((name, item));
            }
        }
        lines.sort_by(|a, b| style.compare(&a.0, &b.0));
        let eol = if text[run[0].0.clone()].ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let items: Vec<_> = lines.into_iter().map(|(_, item)| item).collect();
        out.push_str(&items.join(eol));
        if !items.is_empty() && text[..end].ends_with('\n') {
            out.push_str(eol);
        }
        at = end;
    }
    out.push_str(&text[at..]);
    ImportCleanup {
        text: out,
        removed,
        left: verdict.left,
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
    let verdict = if imports.is_empty() {
        Verdict::default()
    } else {
        verdict(root, file, text, &imports, wait).await
    };
    let unchecked = verdict.unchecked.clone();
    let done = organize(text, &imports, verdict, Style::of(root, file));
    let mut summary = match done.removed.len() {
        0 if done.text == text => "Imports already sorted".to_owned(),
        0 => "Imports sorted".to_owned(),
        1 => "Removed 1 import and sorted the imports".to_owned(),
        n => format!("Removed {n} imports and sorted the imports"),
    };
    if !done.left.is_empty() {
        summary.push_str(&format!("; left: {}", done.left.join(", ")));
    }
    if let Some(why) = unchecked {
        summary.push_str(&format!("; unused imports not checked: {why}"));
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
        let verdict = Verdict {
            remove: ranges,
            ..Verdict::default()
        };
        organize(text, &imports, verdict, Style::Older)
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

    /// SPEC-0075/AK-9: only exact duplicates go; the last name of a group loses its braces, but
    /// not `self`.
    #[test]
    fn duplicates_go_and_unused_names_stay() {
        let src = "use a::{B, B};\nuse a::{self, self};\nuse a::B as C;\nuse b::r#type;\nuse b::r#type;\n";
        let done = clean(src, &[]);
        assert_eq!(
            done.text,
            "use a::B;\nuse a::B as C;\nuse a::{self};\nuse b::r#type;\n"
        );
        assert_eq!(done.removed, ["B", "a", "type"]);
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

    /// SPEC-0075/AK-13: only a comment that touches the import holds it in place.
    #[test]
    fn a_description_of_the_file_does_not_hold_the_first_import() {
        let after = |head: &str| {
            let src = format!("{head}use b::B;\nuse a::A;\n");
            clean(&src, &[]).text != src
        };
        for head in [
            "//! About.\n\n",
            "// Licence.\n\n",
            "//! About.\n\n// More.\n\n",
        ] {
            assert!(after(head), "{head}");
        }
        for head in [
            "// b first\n",
            "//! About.\n\n// b first\n",
            "#[cfg(unix)]\n// x\n\n",
        ] {
            assert!(!after(head), "{head}");
        }
    }

    #[test]
    fn self_and_raw_names_are_reported_by_the_name_in_scope() {
        let src = "use std::io::{self, Read};\nuse b::r#type;\nuse b::r#type;\n";
        let done = clean(src, &["self"]);
        assert_eq!(done.removed, ["io", "type"]);
        assert_eq!(done.text, "use b::r#type;\nuse std::io::Read;\n");
    }
}
