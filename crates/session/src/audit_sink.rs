//! Where the backend's audit lines go when the server keeps a sealed audit log (`SPEC-0385`
//! behaviour 52): the server hands the backend a sink, and the lines go there instead of the
//! plain `remote/audit.jsonl`. This crate does not depend on the identity crate; the server
//! joins the two.

/// One audit line: who, what, on what and how it ended; never content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLine<'a> {
    /// The peer: `person:<id>:<name>`, `device:<fingerprint>:<name>`, `ssh:<user>@<host>`, …
    pub peer: &'a str,
    /// The method or event.
    pub method: &'a str,
    /// The path or other target.
    pub path: Option<&'a str>,
    /// `ok` or a refusal code.
    pub outcome: &'a str,
    /// The workspace's id within a set.
    pub workspace: Option<&'a str>,
    /// The capability the caller named.
    pub capability: Option<&'a str>,
}

/// Takes the backend's audit lines.
pub trait AuditSink: Send + Sync {
    /// Records `line` and answers whether it is written; the reason of a failure is the sink's to report.
    fn record(&self, line: &AuditLine<'_>) -> bool;
}
