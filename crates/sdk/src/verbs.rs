//! Typed calls for the main capabilities (`SPEC-0366` v2 behaviour 17).
//!
//! Each type holds the arguments of one capability and names the type of its answer;
//! [`Client::run`](crate::Client::run) makes the same call [`Client::call`](crate::Client::call)
//! makes, with the same rights. Fields left `None` are not sent, so the capability's own default
//! holds. Every other capability stays reachable through `call` and `call_as`.
//!
//! ```no_run
//! use ferris_idea_sdk::Client;
//! use ferris_idea_sdk::verbs::{GitStatus, ReadFile};
//!
//! let ide = Client::connect("path/to/project")?;
//! let text = ide.run(&ReadFile::new("Cargo.toml"))?;
//! let status = ide.run(&GitStatus {})?;
//! println!("{text}\n{status}");
//! # Ok::<(), ferris_idea_sdk::Error>(())
//! ```

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, answer};

/// One capability's arguments, the id that names it and the answer it returns.
pub trait Verb: Serialize {
    /// The capability id, as `ferris-idea capabilities` lists it.
    const CAPABILITY: &'static str;
    /// What a successful call answers.
    type Answer;
    /// The answer of a `tools/call` response.
    fn decode(response: &Value) -> Result<Self::Answer, Error>;
}

/// The answer as `call` gives it, deserialised into `A`.
fn json<A: DeserializeOwned>(response: &Value) -> Result<A, Error> {
    serde_json::from_value(answer(response)?).map_err(Error::Decode)
}

/// The texts of a response's content, in order, after its error was checked.
fn texts(response: &Value) -> Result<Vec<String>, Error> {
    answer(response)?;
    Ok(response["result"]["content"]
        .as_array()
        .map(|c| {
            c.iter()
                .filter_map(|b| b["text"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default())
}

/// `workspace.workspace_info`: name, root and file counts of the project.
#[derive(Debug, Clone, Default, Serialize)]
pub struct WorkspaceInfo {}

/// The answer of [`WorkspaceInfo`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[non_exhaustive]
pub struct WorkspaceSummary {
    /// The project's name.
    pub name: String,
    /// Its folder.
    pub root: String,
    /// How many files it has.
    pub files: usize,
    /// Files per language.
    #[serde(default)]
    pub languages: BTreeMap<String, usize>,
}

impl Verb for WorkspaceInfo {
    const CAPABILITY: &'static str = "workspace.workspace_info";
    type Answer = WorkspaceSummary;
    fn decode(response: &Value) -> Result<WorkspaceSummary, Error> {
        json(response)
    }
}

/// `workspace.list_files`: the project's files, sorted, a page at a time.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ListFiles {
    /// Only files of this language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Only paths matching this glob.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glob: Option<String>,
    /// At most this many paths (the capability's default is 1000).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    /// From this position on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
}

/// The answer of [`ListFiles`].
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct FileList {
    /// Workspace-relative paths.
    pub paths: Vec<String>,
    /// When the listing stopped early: the offset to go on from.
    pub next_offset: Option<usize>,
    /// When the listing stopped early: how many paths match in all.
    pub total: Option<usize>,
}

impl Verb for ListFiles {
    const CAPABILITY: &'static str = "workspace.list_files";
    type Answer = FileList;
    fn decode(response: &Value) -> Result<FileList, Error> {
        let texts = texts(response)?;
        let mut blocks = texts.iter().map(|t| serde_json::from_str::<Value>(t));
        let paths = match blocks.next() {
            Some(first) => serde_json::from_value(first.map_err(Error::Decode)?),
            None => Ok(Vec::new()),
        }
        .map_err(Error::Decode)?;
        let more = blocks.next().and_then(Result::ok).unwrap_or(Value::Null);
        let number = |key: &str| more[key].as_u64().and_then(|n| usize::try_from(n).ok());
        Ok(FileList {
            paths,
            next_offset: number("next_offset"),
            total: number("total"),
        })
    }
}

/// `workspace.read_file`: a text file, whole or a 1-based inclusive line range.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ReadFile {
    /// Workspace-relative path.
    pub path: String,
    /// First line, from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_line: Option<usize>,
    /// Last line, included.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_line: Option<usize>,
}

impl ReadFile {
    /// The whole file at `path`.
    pub fn new(path: impl Into<String>) -> ReadFile {
        ReadFile {
            path: path.into(),
            ..ReadFile::default()
        }
    }
}

impl Verb for ReadFile {
    const CAPABILITY: &'static str = "workspace.read_file";
    /// The text as it is, also when it is JSON.
    type Answer = String;
    fn decode(response: &Value) -> Result<String, Error> {
        Ok(texts(response)?.join("\n"))
    }
}

/// `code.search_in_files`: text or a regular expression across the project.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SearchInFiles {
    /// What to find.
    pub pattern: String,
    /// `pattern` is a regular expression.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regex: Option<bool>,
    /// Case matters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_case: Option<bool>,
    /// Whole words only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole_words: Option<bool>,
    /// Only files whose names match this mask, like `*.rs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_mask: Option<String>,
    /// Only below this folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    /// At most this many matches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_matches: Option<usize>,
}

impl Verb for SearchInFiles {
    const CAPABILITY: &'static str = "code.search_in_files";
    type Answer = Value;
    fn decode(response: &Value) -> Result<Value, Error> {
        answer(response)
    }
}

/// `workspace.replace_text_in_file`: replaces a text in one file. **Only a preview unless
/// `dry_run` is `Some(false)`**, the capability's default.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ReplaceTextInFile {
    /// Workspace-relative path.
    pub path: String,
    /// The text to replace.
    pub old_text: String,
    /// Its replacement.
    pub new_text: String,
    /// Every occurrence, not only one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replace_all: Option<bool>,
    /// Case matters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub case_sensitive: Option<bool>,
    /// `Some(false)` changes the file; otherwise the answer only shows the change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<bool>,
}

impl Verb for ReplaceTextInFile {
    const CAPABILITY: &'static str = "workspace.replace_text_in_file";
    type Answer = Value;
    fn decode(response: &Value) -> Result<Value, Error> {
        answer(response)
    }
}

/// `code.file_diagnostics`: errors and warnings of files.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FileDiagnostics {
    /// One file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Several files.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<String>>,
    /// Only this severity and worse.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_severity: Option<String>,
    /// How long the language servers may take.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_seconds: Option<u64>,
}

impl Verb for FileDiagnostics {
    const CAPABILITY: &'static str = "code.file_diagnostics";
    type Answer = Value;
    fn decode(response: &Value) -> Result<Value, Error> {
        answer(response)
    }
}

/// `git.git_status`: the staged and unstaged change of every path.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GitStatus {}

impl Verb for GitStatus {
    const CAPABILITY: &'static str = "git.git_status";
    type Answer = Value;
    fn decode(response: &Value) -> Result<Value, Error> {
        answer(response)
    }
}

/// `git.git_log`: commits, newest first.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GitLog {
    /// At most this many commits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    /// Of this branch instead of `HEAD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// By this author.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Touching these paths.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<String>>,
    /// With this text in the message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Verb for GitLog {
    const CAPABILITY: &'static str = "git.git_log";
    type Answer = Value;
    fn decode(response: &Value) -> Result<Value, Error> {
        answer(response)
    }
}

/// `git.git_diff`: the change of one file.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GitDiff {
    /// Workspace-relative path.
    pub path: String,
    /// Against this revision instead of the index.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// As a unified diff.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unified: Option<bool>,
}

impl Verb for GitDiff {
    const CAPABILITY: &'static str = "git.git_diff";
    type Answer = Value;
    fn decode(response: &Value) -> Result<Value, Error> {
        answer(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(t: &str) -> Value {
        json!({"type": "text", "text": t})
    }

    #[test]
    fn read_file_answers_json_text_unchanged() {
        let response = json!({"result": {"content": [text("{\"a\": 1}")]}});
        assert_eq!(ReadFile::decode(&response).unwrap(), "{\"a\": 1}");
        let refused =
            json!({"error": {"code": -32602, "message": "nope", "data": {"code": "not_found"}}});
        assert!(ReadFile::decode(&refused).is_err());
    }

    #[test]
    fn list_files_answers_the_next_offset_when_it_stopped_early() {
        let whole = json!({"result": {"content": [text("[\"a\",\"b\"]")]}});
        let list = ListFiles::decode(&whole).unwrap();
        assert_eq!(list.paths, ["a", "b"]);
        assert_eq!((list.next_offset, list.total), (None, None));
        let page = json!({"result": {"content": [text("[\"a\"]"),
            text("{\"truncated\":true,\"total\":2,\"offset\":0,\"returned\":1,\"next_offset\":1}")]}});
        let list = ListFiles::decode(&page).unwrap();
        assert_eq!(
            (list.paths.len(), list.next_offset, list.total),
            (1, Some(1), Some(2))
        );
    }

    #[test]
    fn options_left_out_are_not_sent() {
        let read = serde_json::to_value(ReadFile::new("a.txt")).unwrap();
        assert_eq!(read, json!({"path": "a.txt"}));
        assert_eq!(serde_json::to_value(GitStatus {}).unwrap(), json!({}));
    }
}
