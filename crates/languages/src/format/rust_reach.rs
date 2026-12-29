//! Where a Rust import may be needed although one compiler run calls it unused (SPEC-0075 v9
//! behaviour 9). The compiler sees one configuration: code behind `cfg`, tests in the library
//! build and arguments a macro drops are not part of it. Nothing here proves a use; it finds what
//! speaks against a removal.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use tree_sitter::Node;

use crate::LanguageId;
use crate::jvm::{children, text_of};
use crate::syntax::SyntaxDocument;

/// Modules read below one file; a larger tree is not decided.
const MOST_MODULES: usize = 500;

/// Attributes that neither remove code nor add any.
const PLAIN_ATTRIBUTES: &[&str] = &[
    "allow",
    "warn",
    "deny",
    "expect",
    "forbid",
    "deprecated",
    "derive",
    "default",
    "doc",
    "inline",
    "cold",
    "must_use",
    "repr",
    "non_exhaustive",
    "track_caller",
    "no_mangle",
    "export_name",
    "link",
    "link_name",
    "recursion_limit",
    "no_std",
    "path",
    "macro_use",
    "macro_export",
    "rustfmt::skip",
    "crate_name",
    "crate_type",
];

/// Macros of the standard library that hand every argument to the compiler.
const PLAIN_MACROS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "cfg",
    "column",
    "concat",
    "dbg",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "env",
    "eprint",
    "eprintln",
    "file",
    "format",
    "format_args",
    "include_bytes",
    "include_str",
    "line",
    "matches",
    "module_path",
    "option_env",
    "panic",
    "print",
    "println",
    "stringify",
    "thread_local",
    "todo",
    "unimplemented",
    "unreachable",
    "vec",
    "write",
    "writeln",
];

/// A name an import brings into scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Import {
    /// The name in scope, the alias if it has one.
    pub name: String,
    /// The full path it is imported from.
    pub path: Vec<String>,
}

impl Import {
    /// The import of `leaf`, a name in a `use` declaration.
    pub(super) fn of(leaf: Node, text: &str) -> Self {
        let source = leaf.child_by_field_name("path");
        let source = source.filter(|_| leaf.kind() == "use_as_clause");
        let mut path = prefix(leaf, text);
        path.extend(segments(text_of(source.unwrap_or(leaf), text)));
        if path.len() > 1 && path.last().is_some_and(|s| s == "self") {
            path.pop();
        }
        let alias = leaf.child_by_field_name("alias");
        let name = match alias {
            Some(alias) => plain(text_of(alias, text)),
            None => path.last().cloned().unwrap_or_default(),
        };
        Self { name, path }
    }
}

fn plain(name: &str) -> String {
    name.trim().trim_start_matches("r#").to_owned()
}

fn segments(path: &str) -> Vec<String> {
    path.split("::")
        .map(plain)
        .filter(|s| !s.is_empty())
        .collect()
}

fn own(segment: &str) -> bool {
    matches!(segment, "crate" | "self" | "super")
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| w == word)
}

/// The path written before `node`: `a::b` for the `C` of `a::b::C`, `a::{b::C}` or, inside a
/// macro call, the tokens `a :: b :: C`.
fn prefix(node: Node, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut tokens = node;
    while let Some(colons) = tokens.prev_sibling().filter(|n| n.kind() == "::")
        && node.parent().is_some_and(|p| p.kind() == "token_tree")
    {
        let Some(before) = colons.prev_sibling() else {
            break;
        };
        found.insert(0, plain(text_of(before, text)));
        tokens = before;
    }
    let mut inner = node;
    while let Some(outer) = inner.parent() {
        match outer.kind() {
            "scoped_identifier" | "scoped_type_identifier" | "scoped_use_list" => {
                if let Some(path) = outer.child_by_field_name("path").filter(|p| *p != inner) {
                    found.splice(0..0, segments(text_of(path, text)));
                }
            }
            "use_list" | "use_as_clause" => {}
            _ => break,
        }
        inner = outer;
    }
    found
}

/// A name in the code: where, and the path before it.
#[derive(Debug)]
struct Word {
    at: usize,
    name: String,
    before: Vec<String>,
}

/// What one file says.
#[derive(Debug, Default)]
struct Facts {
    words: Vec<Word>,
    /// Text of format strings, whose `{name}` is a use.
    strings: Vec<String>,
    docs: Vec<String>,
    /// Some of its code may not have been compiled.
    partly_seen: bool,
    /// It calls a macro of this project, whose text may name anything.
    foreign_text: bool,
    /// It imports everything of a module of this crate, private imports included.
    takes_all: bool,
    /// The modules in files of their own; `None` for one whose file is not known.
    modules: Vec<Option<Vec<String>>>,
}

impl Facts {
    fn read(text: &str) -> Option<Self> {
        let doc = SyntaxDocument::new(LanguageId::Rust, false, text).ok()?;
        let root = doc.tree().root_node();
        let mut facts = Self {
            partly_seen: root.has_error(),
            ..Self::default()
        };
        let mut macros = Vec::new();
        let mut defined = HashSet::new();
        facts.visit(root, text, &mut Vec::new(), &mut macros, &mut defined);
        // A macro of another crate names its own things; one of this file is read here.
        let outside: HashSet<&str> = facts
            .words
            .iter()
            .filter(|w| w.before.first().is_some_and(|root| !own(root)))
            .map(|w| w.name.as_str())
            .collect();
        facts.foreign_text = macros.iter().any(|path: &Vec<String>| {
            let (name, before) = path.split_last().expect("a macro has a name");
            let known = match before.first() {
                Some(root) => !own(root),
                None => outside.contains(name.as_str()) || defined.contains(name),
            };
            name == "include" || !known
        });
        Some(facts)
    }

    fn visit(
        &mut self,
        node: Node,
        text: &str,
        inside: &mut Vec<String>,
        macros: &mut Vec<Vec<String>>,
        defined: &mut HashSet<String>,
    ) {
        let mut module = false;
        match node.kind() {
            "attribute_item" | "inner_attribute_item" => {
                let body = text_of(node, text);
                let path = body
                    .trim_start_matches(['#', '!', '[', ' '])
                    .split(['(', '=', ']', '['])
                    .next()
                    .unwrap_or_default();
                self.partly_seen |= !PLAIN_ATTRIBUTES.contains(&path.trim());
            }
            "macro_definition" => {
                self.partly_seen = true;
                if let Some(name) = node.child_by_field_name("name") {
                    defined.insert(plain(text_of(name, text)));
                }
            }
            "macro_invocation" => {
                if let Some(name) = node.child_by_field_name("macro") {
                    self.call(segments(text_of(name, text)), macros);
                }
            }
            // A call inside the arguments of another one.
            "!" if node.parent().is_some_and(|p| p.kind() == "token_tree") => {
                if let Some(name) = node.prev_sibling().filter(|n| n.kind() == "identifier")
                    && node
                        .next_sibling()
                        .is_some_and(|n| n.kind() == "token_tree")
                {
                    let mut path = prefix(name, text);
                    path.push(plain(text_of(name, text)));
                    self.call(path, macros);
                }
            }
            "use_wildcard" => {
                let whole = node.child(0).filter(|n| n.kind() != "*");
                let mut path = prefix(node, text);
                path.extend(whole.map_or(Vec::new(), |n| segments(text_of(n, text))));
                self.takes_all |= path.first().is_none_or(|root| own(root));
            }
            // `use super as up;`, after which `up::Name` is a name of the parent.
            "use_as_clause" => {
                let source = node.child_by_field_name("path");
                let source = source.map_or(Vec::new(), |n| segments(text_of(n, text)));
                self.takes_all |= source.last().is_some_and(|s| own(s));
            }
            "mod_item" => {
                let name = node.child_by_field_name("name");
                let name = name.map_or(String::new(), |n| plain(text_of(n, text)));
                if node.child_by_field_name("body").is_some() {
                    module = true;
                    inside.push(name);
                } else {
                    let mut before = node.prev_named_sibling();
                    let mut elsewhere = false;
                    while let Some(a) = before.filter(|n| n.kind() == "attribute_item") {
                        elsewhere |= has_word(text_of(a, text), "path");
                        before = a.prev_named_sibling();
                    }
                    let place = inside.iter().cloned().chain([name]).collect();
                    self.modules.push((!elsewhere).then_some(place));
                }
            }
            "identifier" | "type_identifier" | "shorthand_field_identifier" => {
                self.words.push(Word {
                    at: node.start_byte(),
                    name: plain(text_of(node, text)),
                    before: prefix(node, text),
                });
            }
            "string_literal" | "raw_string_literal" => {
                self.strings.push(text_of(node, text).to_owned());
            }
            "line_comment" | "block_comment" => {
                let comment = text_of(node, text);
                if ["///", "//!", "/**", "/*!"]
                    .iter()
                    .any(|d| comment.starts_with(d))
                {
                    self.docs.push(comment.to_owned());
                }
            }
            _ => {}
        }
        for child in children(node) {
            self.visit(child, text, inside, macros, defined);
        }
        if module {
            inside.pop();
        }
    }

    fn call(&mut self, path: Vec<String>, macros: &mut Vec<Vec<String>>) {
        let Some((name, before)) = path.split_last() else {
            return;
        };
        let std = before.is_empty() || matches!(before[0].as_str(), "std" | "core" | "alloc");
        if !(std && PLAIN_MACROS.contains(&name.as_str())) {
            self.partly_seen = true;
            macros.push(path);
        }
    }

    /// Whether `import` is named outside the bytes `except`, through this scope (`bare`) or by a
    /// path that may lead to it.
    fn names(&self, import: &Import, except: &std::ops::Range<usize>, bare: bool) -> bool {
        let through = |w: &Word| match w.before.first() {
            None => bare,
            // The same thing by its own path.
            Some(root) if !own(root) && import.path.first() == Some(root) => false,
            Some(_) => {
                let (last, before) = import.path.split_last().expect("an import has a path");
                !(w.name == *last && w.before == before)
            }
        };
        self.words
            .iter()
            .any(|w| w.name == import.name && !except.contains(&w.at) && through(w))
            || bare && self.strings.iter().any(|s| has_word(s, &import.name))
    }
}

/// The file with the import and the modules below it, which see its private names.
#[derive(Debug)]
pub(super) struct Reach {
    file: Facts,
    /// The modules whose code the compiler may not have seen whole.
    below: Vec<Facts>,
    /// A module below was not found or not read.
    unread: bool,
}

impl Reach {
    pub(super) fn new(root: &Path, file: &Path, text: &str) -> Option<Self> {
        let facts = Facts::read(text)?;
        let mut reach = Self {
            below: Vec::new(),
            unread: false,
            file: Facts::default(),
        };
        let mut seen = HashSet::from([file.to_path_buf()]);
        reach.modules(root, file, &facts, &mut seen);
        reach.file = facts;
        Some(reach)
    }

    fn modules(&mut self, root: &Path, file: &Path, of: &Facts, seen: &mut HashSet<PathBuf>) {
        let folder = file.parent().unwrap_or(root);
        let stem = file.file_stem().unwrap_or_default();
        for module in &of.modules {
            let Some(place) = module else {
                self.unread = true;
                continue;
            };
            let relative: PathBuf = place.iter().collect();
            // `mod.rs` and the roots of a crate have their modules beside them, others below.
            let found = [folder.join(stem), folder.to_path_buf()]
                .iter()
                .flat_map(|base| {
                    let base = base.join(&relative);
                    [base.with_extension("rs"), base.join("mod.rs")]
                })
                .find(|p| p.is_file());
            let shown = found.as_ref().and_then(|p| crate::shown::read(p).ok());
            let (Some(path), Some(text)) = (found, shown) else {
                self.unread = true;
                continue;
            };
            if !seen.insert(path.clone()) {
                continue;
            }
            let Some(mut facts) = Facts::read(&text).filter(|_| seen.len() <= MOST_MODULES) else {
                self.unread = true;
                continue;
            };
            // Declared in a file with conditional code it may be conditional itself, and the
            // compiler read the saved text, not one still being edited.
            facts.partly_seen |= of.partly_seen
                || std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str());
            self.modules(root, &path, &facts, seen);
            if facts.partly_seen {
                self.below.push(facts);
            }
        }
    }

    /// Why `import`, written at `at`, may be needed by code the compiler did not see.
    pub(super) fn needed(
        &self,
        import: &Import,
        at: &std::ops::Range<usize>,
    ) -> Option<&'static str> {
        if self.unread {
            return Some("a module of this file could not be read");
        }
        if self.file.docs.iter().any(|d| has_word(d, &import.name)) {
            return Some("named in a doc comment");
        }
        if self.file.partly_seen && self.file.names(import, at, true)
            || self
                .below
                .iter()
                .any(|m| m.names(import, &(0..0), m.takes_all))
        {
            return Some("named in code that may belong to tests or another configuration");
        }
        let project_macro =
            self.file.foreign_text || self.below.iter().any(|m| m.takes_all && m.foreign_text);
        project_macro.then_some("a macro of the project may use it")
    }

    /// Whether code the compiler did not see could use a trait without naming it.
    pub(super) fn hides_methods(&self) -> bool {
        self.file.partly_seen || self.below.iter().any(|m| m.takes_all)
    }
}

/// Whether `hover`, what rust-analyzer says about an import, is surely no trait: a trait is used
/// by its methods, without its name.
pub(super) fn surely_no_trait(hover: &str) -> bool {
    let mut code = false;
    let mut sure = false;
    // Below the line the documentation begins, which may show code of its own.
    for line in hover.lines().take_while(|line| line.trim() != "---") {
        if line.starts_with("```") {
            code = !code;
            continue;
        }
        let mut words = line
            .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '!')
            .filter(|w| !w.is_empty())
            .skip_while(|w| {
                matches!(
                    *w,
                    "pub"
                        | "crate"
                        | "in"
                        | "super"
                        | "self"
                        | "unsafe"
                        | "async"
                        | "auto"
                        | "extern"
                        | "C"
                )
            });
        if !code {
            continue;
        }
        match (words.next(), words.next()) {
            (Some("trait"), _) | (Some("const"), Some("trait")) => return false,
            (
                Some("struct" | "enum" | "union" | "fn" | "mod" | "static" | "const" | "type"),
                Some(_),
            ) => {
                sure = true;
            }
            _ => {}
        }
    }
    sure
}

#[cfg(test)]
mod tests {
    use super::*;

    fn import(path: &str) -> Import {
        let path = segments(path);
        Import {
            name: path.last().unwrap().clone(),
            path,
        }
    }

    fn reach(text: &str) -> Reach {
        Reach::new(Path::new("/none"), Path::new("/none/src/lib.rs"), text).unwrap()
    }

    /// Whether `Duration` of the first line may still be needed by the rest.
    fn needed(rest: &str) -> bool {
        let first = "use std::time::Duration;\n";
        reach(&format!("{first}{rest}"))
            .needed(&import("std::time::Duration"), &(0..first.len()))
            .is_some()
    }

    #[test]
    fn code_the_compiler_may_not_see_keeps_a_name() {
        for rest in [
            "#[cfg(test)]\nmod tests { use super::*; fn t() { Duration::ZERO; } }",
            "#[cfg(feature = \"slow\")]\nfn f(_: Duration) {}",
            "#[cfg_attr(windows, derive(Debug))]\nstruct S(Duration);",
            "#[test]\nfn t() { let _ = Duration::ZERO; }",
            "#[tokio::test]\nasync fn t() { let _ = Duration::ZERO; }",
            "macro_rules! m { () => { Duration::ZERO } }",
            "fn f() { log::trace!(\"{:?}\", Duration::ZERO); }",
            "fn f() { log::trace!(\"{Duration}\"); }",
            "#[cfg(test)]\nmod t { use super::Duration as D; }",
            "/// Waits a [`Duration`].\nfn f() {}",
            "fn f() { crate_macro!(); }",
            "fn f() { println!(\"{}\", crate::mine!()); }",
            "include!(\"more.rs\");",
            "#[path = \"x.rs\"]\nmod other;",
            "mod missing;",
        ] {
            assert!(needed(rest), "{rest}");
        }
    }

    #[test]
    fn what_the_compiler_saw_whole_is_its_to_judge() {
        for rest in [
            "",
            "#[derive(Debug)]\npub struct S;\n",
            "fn f(_: std::time::Duration) { println!(\"x\"); }",
            "#[cfg(test)]\nmod tests { use super::*; fn t() { assert!(true); } }",
            "#[cfg(test)]\nfn f(_: std::time::Duration) {}",
            "use serde_json::json;\nfn f() { json!({}); }",
            "// Duration is no longer needed\nfn f() {}",
        ] {
            assert!(!needed(rest), "{rest}");
        }
    }

    #[test]
    fn a_module_in_its_own_file_can_need_the_import() {
        let root = std::env::temp_dir().join(format!("ferris-idea-reach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src/deep")).unwrap();
        let file = root.join("src/lib.rs");
        let first = "use std::time::Duration;\n";
        let text = format!("{first}#[cfg(test)]\nmod tests;\nmod deep;\n");
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
        let ask = || {
            let r = Reach::new(&root, &file, &text).unwrap();
            let why = r.needed(&import("std::time::Duration"), &(0..first.len()));
            (why.is_some(), r.hides_methods())
        };
        write("src/deep/mod.rs", "mod down;\n");
        write("src/deep/down.rs", "");
        write(
            "src/tests.rs",
            "use std::time::Duration;\nfn t(_: Duration) {}\n",
        );
        assert_eq!(ask(), (false, true), "it has an import of its own");
        write("src/tests.rs", "use super::*;\nfn t(_: Duration) {}\n");
        assert_eq!(ask(), (true, true));
        write("src/tests.rs", "fn t(_: super::Duration) {}\n");
        assert!(ask().0);
        write("src/tests.rs", "");
        write(
            "src/deep/down.rs",
            "#[cfg(unix)]\nfn t(_: super::super::Duration) {}\n",
        );
        assert!(ask().0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_hover_tells_a_trait_from_the_rest() {
        let hover = |item: &str| {
            format!(
                "```rust\nstd::x\n```\n\n```rust\n{item}\n```\n\n---\n\n```rust\ntrait Shown {{}}\nstruct S;\n```"
            )
        };
        for item in [
            "pub struct Duration { }",
            "pub mod io",
            "pub const fn f()",
            "pub(crate) enum E",
            "type T = u8",
        ] {
            assert!(surely_no_trait(&hover(item)), "{item}");
        }
        for item in [
            "pub trait Write",
            "pub unsafe auto trait Send",
            "pub const trait Default",
            "macro_rules! m",
            "",
        ] {
            assert!(!surely_no_trait(&hover(item)), "{item}");
        }
    }
}
