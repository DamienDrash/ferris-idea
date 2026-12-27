//! The project in memory and what the page may ask of it.

use std::collections::BTreeMap;
use std::path::Path;

use ferris_idea_editor::{Carets, EditorState, perform, type_text};
use serde_json::{Value, json};

use crate::LanguageId;
use crate::fuzzy::hump_words_match;
use crate::keys::capture_key;
use crate::syntax::{Definition, SyntaxDocument};

/// Editor commands the page has a key or a button for; every other id is refused.
const COMMANDS: &[&str] = &[
    "EditorBackSpace",
    "EditorDelete",
    "EditorLineStart",
    "EditorLineStartWithSelection",
    "EditorLineEnd",
    "EditorLineEndWithSelection",
    "EditorTab",
    "EditorUnindentSelection",
    "EditorDuplicate",
    "EditorDeleteLine",
    "MoveLineUp",
    "MoveLineDown",
    "CommentByLineComment",
    "EditorSelectWord",
    "EditorUnSelectWord",
    "$Undo",
    "$Redo",
];
/// At most this many places per group in the answer to a search.
const HITS: usize = 50;

/// The languages the engine has a grammar for. SQL is coloured by its dialect (`sql.rs`); the rest is plain text.
const GRAMMARS: &[LanguageId] = &[
    LanguageId::Java,
    LanguageId::Python,
    LanguageId::Json,
    LanguageId::Xml,
    LanguageId::Yaml,
    LanguageId::Markdown,
    LanguageId::JavaScript,
];

/// An open document.
struct Doc {
    state: EditorState,
    syntax: Option<SyntaxDocument>,
}

/// The files as last saved and the open documents.
#[derive(Default)]
pub struct Project {
    files: BTreeMap<String, String>,
    docs: BTreeMap<String, Doc>,
}

fn text<'a>(params: &'a Value, name: &str) -> Result<&'a str, String> {
    params[name]
        .as_str()
        .ok_or_else(|| format!("`{name}` is missing"))
}

fn number(params: &Value, name: &str) -> Result<usize, String> {
    params[name]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| format!("`{name}` is missing"))
}

fn parsed(language: Option<LanguageId>, text: &str) -> Option<SyntaxDocument> {
    let language = language.filter(|l| GRAMMARS.contains(l))?;
    SyntaxDocument::new(language, false, text).ok()
}

/// The symbols of a text whose language has a grammar here.
fn symbols(path: &str, text: &str) -> Vec<Definition> {
    parsed(LanguageId::detect_by_name(Path::new(path)), text)
        .map(|syntax| syntax.definitions())
        .unwrap_or_default()
}

impl Doc {
    fn new(path: &str, text: &str) -> Self {
        let language = LanguageId::detect_by_name(Path::new(path));
        let mut state = EditorState::new(text);
        state.language = language.map(|l| l.lsp_id().to_owned());
        state.comment = language.and_then(LanguageId::line_comment).map(Into::into);
        state.block_comment = language
            .and_then(LanguageId::block_comment)
            .map(|(open, close)| (open.to_owned(), close.to_owned()));
        state.buffer.track_changes();
        let syntax = parsed(language, text);
        Self { state, syntax }
    }

    /// Puts the caret where the page has it. The same place again keeps the state of the caret, which
    /// a row of typed characters needs to be one undo step.
    fn select(&mut self, params: &Value) -> Result<(), String> {
        let buffer = &self.state.buffer;
        let anchor = buffer.utf16_to_char(number(params, "anchor")?);
        let head = buffer.utf16_to_char(number(params, "head")?);
        let now = self.state.carets.primary();
        if (now.anchor, now.head) != (anchor, head) {
            self.state.carets = Carets::new(head);
            if anchor != head {
                self.state.carets =
                    Carets::from_carets(vec![ferris_idea_editor::Caret::select(anchor, head)]);
            }
        }
        Ok(())
    }

    /// Carries the edits since the last call into the syntax tree.
    fn follow(&mut self) {
        for edit in self.state.buffer.take_changes() {
            if let Some(syntax) = &mut self.syntax {
                let end = edit.offset + edit.deleted.chars().count();
                if syntax.edit(edit.offset..end, &edit.inserted).is_err() {
                    self.syntax = None;
                }
            }
        }
    }

    /// What the page shows of the document.
    fn view(&mut self) -> Value {
        self.follow();
        let buffer = &self.state.buffer;
        let caret = self.state.carets.primary();
        let runs: Vec<(usize, usize, String)> = match &self.syntax {
            Some(syntax) => syntax
                .highlight()
                .into_iter()
                .map(|s| (s.start, s.end, s.kind))
                .collect(),
            None if self.state.language.as_deref() == Some("sql") => {
                crate::sql::colours(&buffer.text())
            }
            None => Vec::new(),
        };
        let spans: Vec<Value> = runs
            .into_iter()
            .filter_map(|(start, end, kind)| {
                let key = capture_key(&kind);
                (key != "TEXT")
                    .then(|| json!([buffer.char_to_utf16(start), buffer.char_to_utf16(end), key]))
            })
            .collect();
        json!({
            "text": buffer.text(),
            "anchor": buffer.char_to_utf16(caret.anchor),
            "head": buffer.char_to_utf16(caret.head),
            "modified": buffer.is_modified(),
            "undo": buffer.top_step().is_some(),
            "redo": buffer.redo_step().is_some(),
            "language": self.state.language.as_deref().and_then(LanguageId::from_lsp_id).map(LanguageId::title),
            "spans": spans,
        })
    }
}

impl Project {
    fn doc(&mut self, params: &Value) -> Result<&mut Doc, String> {
        let path = text(params, "path")?;
        self.docs
            .get_mut(path)
            .ok_or_else(|| format!("{path} is not open"))
    }

    /// The text of a file as the visitor sees it: the open document, else the saved file.
    fn shown(&self, path: &str) -> String {
        match self.docs.get(path) {
            Some(doc) => doc.state.buffer.text(),
            None => self.files.get(path).cloned().unwrap_or_default(),
        }
    }

    /// One call of the page.
    pub fn call(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        match method {
            "project.load" => {
                self.files =
                    serde_json::from_value(params["files"].clone()).map_err(|e| e.to_string())?;
                self.docs.clear();
                Ok(json!({ "files": self.files.len() }))
            }
            "fs.list" => Ok(self.list(text(params, "path")?)),
            "doc.open" => {
                let path = text(params, "path")?;
                let saved = self
                    .files
                    .get(path)
                    .ok_or_else(|| format!("{path} is not in the project"))?;
                let doc = self
                    .docs
                    .entry(path.to_owned())
                    .or_insert_with(|| Doc::new(path, saved));
                Ok(doc.view())
            }
            "doc.type" => {
                let doc = self.doc(params)?;
                doc.select(params)?;
                type_text(&mut doc.state, text(params, "text")?);
                Ok(doc.view())
            }
            "doc.replace" => {
                let doc = self.doc(params)?;
                let buffer = &mut doc.state.buffer;
                let start = buffer.utf16_to_char(number(params, "start")?);
                let end = buffer.utf16_to_char(number(params, "end")?);
                let new = text(params, "text")?;
                let before = doc.state.carets.clone();
                buffer.replace(start..end, new).map_err(|e| e.to_string())?;
                doc.state.carets = Carets::new(start + new.chars().count());
                buffer.note_carets(&before, &doc.state.carets);
                doc.select(params)?;
                Ok(doc.view())
            }
            "doc.command" => {
                let action = text(params, "action")?;
                if !COMMANDS.contains(&action) {
                    return Err(format!("{action} is not a command of this page"));
                }
                let doc = self.doc(params)?;
                doc.select(params)?;
                if action == "EditorSelectWord"
                    && let Some(syntax) = &doc.syntax
                {
                    doc.state.structure =
                        syntax.selection_ranges(doc.state.carets.primary().range());
                }
                perform(&mut doc.state, action);
                Ok(doc.view())
            }
            "doc.save" => {
                let path = text(params, "path")?.to_owned();
                let doc = self.doc(params)?;
                doc.state.buffer.mark_saved();
                let view = doc.view();
                self.files.insert(path.clone(), self.shown(&path));
                Ok(view)
            }
            "doc.close" => {
                self.docs.remove(text(params, "path")?);
                Ok(Value::Null)
            }
            "search.everywhere" => Ok(self.search(text(params, "query")?)),
            "sql.statements" => self.statements(params),
            _ => Err(format!("no method {method}")),
        }
    }

    /// The statements to run in an open SQL file: the selected ones, else the one at the caret (SPEC-0093 behaviour 1).
    fn statements(&mut self, params: &Value) -> Result<Value, String> {
        let doc = self.doc(params)?;
        doc.select(params)?;
        let buffer = &doc.state.buffer;
        let script = buffer.text();
        let caret = doc.state.carets.primary();
        let byte = |char: usize| {
            script
                .char_indices()
                .nth(char)
                .map_or(script.len(), |(at, _)| at)
        };
        let place = |byte: usize| script[..byte].encode_utf16().count();
        let picked = caret.range();
        let found: Vec<Value> = crate::sql::statements_to_run(
            &script,
            byte(picked.start)..byte(picked.end),
            byte(caret.head),
            crate::Dialect::Sqlite,
        )
        .into_iter()
        .map(
            |s| json!({ "start": place(s.range.start), "end": place(s.range.end), "text": s.text }),
        )
        .collect();
        Ok(json!({ "statements": found }))
    }

    /// The entries of a folder, folders first, as `fs.list` of a session answers.
    fn list(&self, folder: &str) -> Value {
        let prefix = if folder == "." {
            String::new()
        } else {
            format!("{folder}/")
        };
        let mut entries: BTreeMap<(bool, &str), Value> = BTreeMap::new();
        for path in self
            .files
            .keys()
            .filter_map(|p| p.strip_prefix(prefix.as_str()))
        {
            let (name, dir) = path
                .split_once('/')
                .map_or((path, false), |(name, _)| (name, true));
            entries.entry((!dir, name)).or_insert_with(|| {
                json!({ "name": name, "path": format!("{prefix}{name}"), "kind": if dir { "dir" } else { "file" } })
            });
        }
        json!({ "path": folder, "entries": entries.into_values().collect::<Vec<_>>() })
    }

    /// Files and symbols by the desktop's name matching, best first, and lines that contain the text.
    fn search(&self, query: &str) -> Value {
        let query = query.trim();
        if query.is_empty() {
            return json!({ "files": [], "symbols": [], "text": [], "more": false });
        }
        let mut files = Vec::new();
        let mut names = Vec::new();
        let mut lines = Vec::new();
        let needle = query.to_lowercase();
        for path in self.files.keys() {
            let name = path.rsplit('/').next().unwrap_or(path);
            if let Some(found) = hump_words_match(query, name) {
                files.push((found.score, json!({ "path": path, "name": name })));
            }
            let shown = self.shown(path);
            let defined = match self.docs.get(path) {
                Some(Doc {
                    syntax: Some(syntax),
                    ..
                }) => syntax.definitions(),
                _ => symbols(path, &shown),
            };
            for symbol in defined {
                if let Some(found) = hump_words_match(query, &symbol.name) {
                    names.push((
                        found.score,
                        json!({
                            "path": path, "name": symbol.name, "kind": symbol.kind,
                            "line": symbol.line, "column": symbol.character,
                        }),
                    ));
                }
            }
            if needle.chars().count() >= 2 {
                for (number, line) in shown.lines().enumerate() {
                    let lower = line.to_lowercase();
                    if let Some(at) = lower.find(&needle) {
                        let column = lower[..at].chars().count();
                        lines.push((0, json!({ "path": path, "line": number, "column": column, "text": line.trim() })));
                    }
                }
            }
        }
        let more = [&files, &names, &lines]
            .iter()
            .any(|found| found.len() > HITS);
        let best = |mut found: Vec<(i64, Value)>| {
            found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            found
                .into_iter()
                .take(HITS)
                .map(|(_, hit)| hit)
                .collect::<Vec<_>>()
        };
        json!({ "files": best(files), "symbols": best(names), "text": best(lines), "more": more })
    }
}
