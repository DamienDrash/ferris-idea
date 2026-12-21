//! The host's notices and a file's problems on the phone (`SPEC-0326` v10 behaviours 62 and 63):
//! what the host announced (a run ended, a push failed, a device was revoked), and the findings of
//! the host's inspections and language server for the file open in the editor.

use ferris_idea_session::{ErrorCode, RpcError};
use serde_json::{Value, json};

use crate::editor::RemoteEditor;
use crate::{MobileError, RemoteProject};

/// Notices one call returns at most; the host keeps fewer.
pub const NOTICES_MAX: usize = 200;
/// Problems one call returns at most.
pub const PROBLEMS_MAX: usize = 500;
/// Characters of a notice's or problem's text the phone keeps.
const TEXT_MAX: usize = 2000;

/// Something the host announced (`notice.list`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HostNotice {
    /// Its number on the host; a later notice has a larger one.
    pub seq: u64,
    /// When the host posted it, milliseconds since 1970.
    pub time_ms: u64,
    /// What it is about: `run`, `git`, `device` and the like.
    pub kind: String,
    /// One line.
    pub title: String,
    /// More, if the host gave it.
    pub detail: Option<String>,
}

/// How bad a problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProblemSeverity {
    /// An error.
    Error,
    /// Probably a bug.
    Warning,
    /// A weak warning, a hint or an information.
    Weak,
}

/// One problem of a file.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Problem {
    /// How bad it is.
    pub severity: ProblemSeverity,
    /// What is wrong.
    pub message: String,
    /// Line, from 1.
    pub line: u32,
    /// Column, from 1.
    pub column: u32,
    /// `Ferris IDEA` for the host's own inspections, else the language server's tool.
    pub source: String,
}

/// The problems of a file, worst first, then by place.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Problems {
    /// The problems, at most 500.
    pub items: Vec<Problem>,
    /// Why no language server answered, when none did; the inspections still count.
    pub server: Option<String>,
}

fn short(text: &str) -> String {
    text.chars().take(TEXT_MAX).collect()
}

fn number(v: &Value, key: &str) -> u32 {
    v[key].as_u64().map_or(1, |n| {
        u32::try_from(n).unwrap_or(u32::MAX - 1).saturating_add(1)
    })
}

fn severity(name: &str) -> Option<ProblemSeverity> {
    match name {
        "error" => Some(ProblemSeverity::Error),
        "warning" => Some(ProblemSeverity::Warning),
        // `info` of the inspections is a fix without a mark, never shown (SPEC-0315 v2).
        "info" => None,
        _ => Some(ProblemSeverity::Weak),
    }
}

fn problems_of(answer: &Value, source: impl Fn(&Value) -> String) -> Vec<Problem> {
    answer["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let level = item["level"].as_str().or(item["severity"].as_str())?;
            Some(Problem {
                severity: severity(level)?,
                message: short(item["message"].as_str().unwrap_or_default()),
                line: number(item, "start_line"),
                column: number(item, "start_character"),
                source: source(item),
            })
        })
        .collect()
}

/// A host or a language server that has nothing to say about this file is no failure of the
/// call: its reason is shown beside the inspections.
fn soft(e: &RpcError) -> bool {
    matches!(
        e.code,
        ErrorCode::Unavailable | ErrorCode::NotFound | ErrorCode::Internal
    )
}

fn reason(e: &RpcError) -> String {
    match &e.hint {
        Some(hint) => format!("{}; {hint}", e.message),
        None => e.message.clone(),
    }
}

#[uniffi::export]
impl RemoteProject {
    /// The notices the host posted after `since` (0 for all it keeps), oldest first
    /// (behaviour 62). Needs `view`.
    pub fn notices(&self, since: u64) -> Result<Vec<HostNotice>, MobileError> {
        let v = self
            .session()
            .call("notice.list", json!({ "since": since }))?;
        let mut out: Vec<HostNotice> = v["notices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| {
                Some(HostNotice {
                    seq: n["seq"].as_u64()?,
                    time_ms: n["time"].as_u64().unwrap_or(0),
                    kind: short(n["kind"].as_str().unwrap_or_default()),
                    title: short(n["title"].as_str()?),
                    detail: n["detail"].as_str().map(short),
                })
            })
            .filter(|n| n.seq > since)
            .collect();
        out.sort_by_key(|n| n.seq);
        if out.len() > NOTICES_MAX {
            out.drain(..out.len() - NOTICES_MAX);
        }
        Ok(out)
    }
}

#[uniffi::export]
impl RemoteEditor {
    /// The problems of this file as the host sees the open document: its inspections and, when
    /// the host runs one for the language, its language server (behaviour 63). Needs `view`.
    pub fn problems(&self) -> Result<Problems, MobileError> {
        let doc = json!({ "doc": self.doc_id() });
        let mut server = None;
        let mut items = match self.project().session().call("lsp.inspect", doc.clone()) {
            Ok(v) => problems_of(&v, |_| "Ferris IDEA".to_owned()),
            // A host without the language functions (`-32601`, unknown method).
            Err(e) if e.number == -32601 => {
                server = Some(reason(&e));
                Vec::new()
            }
            Err(e) => return Err(e.into()),
        };
        match self.project().session().call("lsp.diagnostics", doc) {
            Ok(v) => items.extend(problems_of(&v, |item| {
                item["source"]
                    .as_str()
                    .map_or("language server".to_owned(), short)
            })),
            Err(e) if soft(&e) => server = Some(reason(&e)),
            Err(e) => return Err(e.into()),
        }
        items.sort_by(|a, b| {
            let rank = |p: &Problem| p.severity as u8;
            (rank(a), a.line, a.column).cmp(&(rank(b), b.line, b.column))
        });
        items.truncate(PROBLEMS_MAX);
        Ok(Problems { items, server })
    }
}
