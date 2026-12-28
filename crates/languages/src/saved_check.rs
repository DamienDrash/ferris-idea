//! A compiler check that is proven to be about one saved text (SPEC-0075 v9 behaviour 9).
//!
//! rust-analyzer stamps each list of problems with the document's version of that moment, also
//! while `cargo check` still reads an older file, so neither the version nor the time of a list
//! says what the compiler read. A check that begins after the text was found on disk does.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use crate::lsp::{LspClient, LspError, Notification};
use crate::pool::{Checks, Server};

/// How long after the end of a check no other may begin. A save cancels the check that runs, which
/// ends like a finished one; rust-analyzer begins the next about 0.13 s later.
const QUIET: Duration = Duration::from_millis(600);

/// Why no check could be proven to be about the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unproven {
    /// The server does not check saved files.
    NoCheck,
    /// It did not finish in time.
    Late,
    /// It could not run.
    Failed,
    /// The project does not compile, so what is unused is not known.
    Errors,
    /// The text changed while it ran.
    Changed,
}

impl std::fmt::Display for Unproven {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoCheck => "the language server does not check saved files",
            Self::Late => "cargo check did not finish in time",
            Self::Failed => "cargo check could not run",
            Self::Errors => "the project has compiler errors",
            Self::Changed => "the file changed meanwhile",
        })
    }
}

/// A connection to a server and what it has said so far.
pub(crate) enum Source<'a> {
    Own {
        client: &'a mut LspClient,
        checks: Checks,
        published: HashMap<String, (u64, Vec<Value>)>,
        publications: u64,
    },
    Pooled(Arc<Server>),
}

impl<'a> Source<'a> {
    pub(crate) fn own(client: &'a mut LspClient) -> Self {
        Self::Own {
            client,
            // It was waited for until it was ready.
            checks: Checks::of_ready_server(),
            published: HashMap::new(),
            publications: 0,
        }
    }

    fn client(&self) -> &LspClient {
        match self {
            Self::Own { client, .. } => client,
            Self::Pooled(server) => &server.client,
        }
    }

    /// Returns once everything the server said before now has been taken in: it answers a
    /// question after what it said earlier.
    async fn catch_up(&mut self, uri: &str, deadline: Instant) -> Result<(), Unproven> {
        let left = deadline.saturating_duration_since(Instant::now());
        let place = json!({"textDocument": {"uri": uri}, "position": {"line": 0, "character": 0}});
        let answer = self
            .client()
            .request_bounded("textDocument/hover", place, left, None)
            .await;
        match answer {
            Ok(_) | Err(LspError::Response { .. }) => {}
            Err(LspError::Timeout(..)) => return Err(Unproven::Late),
            Err(_) => return Err(Unproven::Failed),
        }
        match self {
            Self::Own { .. } => self.drain().await,
            Self::Pooled(server) => {
                let received = server.client.received();
                while server.taken.load(Ordering::SeqCst) < received {
                    if Instant::now() >= deadline {
                        return Err(Unproven::Late);
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            }
        }
        Ok(())
    }

    async fn drain(&mut self) {
        if let Self::Own {
            client,
            checks,
            published,
            publications,
        } = self
        {
            while let Some(Notification { method, params }) =
                client.next_notification(Duration::ZERO).await
            {
                checks.hear(&method, &params, *publications);
                if method == "textDocument/publishDiagnostics"
                    && let Some(uri) = params["uri"].as_str()
                {
                    let list = params["diagnostics"].as_array().cloned();
                    *publications += 1;
                    published.insert(uri.to_owned(), (*publications, list.unwrap_or_default()));
                }
            }
        }
    }

    /// How many checks have begun, whether none runs, and whether the last one could not run.
    fn checks(&self) -> (u64, bool, bool) {
        let state = |c: &Checks| (c.begun, c.running.is_empty(), c.failed);
        match self {
            Self::Own { checks, .. } => state(checks),
            Self::Pooled(server) => state(&server.checks()),
        }
    }

    fn begun_after(&self) -> u64 {
        match self {
            Self::Own { checks, .. } => checks.begun_after,
            Self::Pooled(server) => server.checks().begun_after,
        }
    }

    fn first_begun(&self) -> bool {
        let now = std::time::Instant::now();
        match self {
            Self::Own { checks, .. } => checks.first_begun(now),
            Self::Pooled(server) => server.checks().first_begun(now),
        }
    }

    fn published(&self) -> HashMap<String, (u64, Vec<Value>)> {
        match self {
            Self::Own { published, .. } => published.clone(),
            Self::Pooled(server) => server.all_published(),
        }
    }

    /// What the server says about `uri` after a check of its own that began when `unchanged` held
    /// and ended with it still holding. `unchanged`: the file on disk has the text in question.
    pub(crate) async fn check(
        mut self,
        uri: &str,
        unchanged: impl Fn() -> bool,
        wait: Duration,
    ) -> Result<Vec<Value>, Unproven> {
        if let Self::Pooled(server) = &self
            && !server.checks_saved_files()
        {
            return Err(Unproven::NoCheck);
        }
        let deadline = Instant::now() + wait;
        if !unchanged() {
            return Err(Unproven::Changed);
        }
        self.catch_up(uri, deadline).await?;
        // The check it starts by itself would else begin after the save and be cancelled by it.
        while !self.first_begun() {
            if Instant::now() >= deadline {
                return Err(Unproven::Late);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
            self.drain().await;
        }
        let (before, ..) = self.checks();
        let saved = json!({"textDocument": {"uri": uri}});
        let told = self.client().notify("textDocument/didSave", saved).await;
        told.map_err(|_| Unproven::Failed)?;
        loop {
            if self.client().is_closed() {
                return Err(Unproven::Failed);
            }
            if Instant::now() >= deadline {
                return Err(Unproven::Late);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
            self.drain().await;
            let (begun, idle, _) = self.checks();
            if begun == before || !idle {
                continue;
            }
            // The last lists may come after the end of the check, and a cancelled one is followed
            // by another.
            tokio::time::sleep(QUIET).await;
            self.catch_up(uri, deadline).await?;
            if self.checks().0 == begun && self.checks().1 {
                break;
            }
        }
        if self.checks().2 {
            return Err(Unproven::Failed);
        }
        let mut published = self.published();
        let error = |d: &Value| d["source"] == "rustc" && d["severity"] == 1;
        if published.values().flat_map(|(_, list)| list).any(error) {
            return Err(Unproven::Errors);
        }
        if !unchanged() {
            return Err(Unproven::Changed);
        }
        let (number, list) = published.remove(uri).unwrap_or_default();
        // Each check builds its lists from nothing: one published before it began is about an
        // older text, unless it is empty.
        if number <= self.begun_after() && !list.is_empty() {
            return Err(Unproven::Late);
        }
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};

    use super::*;
    use crate::insight::Opened;

    const TEXT: &str = "use std::time::Duration;\n";

    async fn said(out: &mut DuplexStream, message: Value) {
        let body = message.to_string();
        let framed = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        out.write_all(framed.as_bytes()).await.unwrap();
    }

    fn problems(uri: &str, message: &str, severity: u64) -> Value {
        let list = if message.is_empty() {
            json!([])
        } else {
            json!([{"source": "rustc", "message": message, "severity": severity}])
        };
        // Always the current version, as rust-analyzer writes it.
        json!({"method": "textDocument/publishDiagnostics",
            "params": {"uri": uri, "version": 1, "diagnostics": list}})
    }

    fn progress(kind: &str) -> Value {
        json!({"method": "$/progress",
            "params": {"token": "rust-analyzer/flycheck/0", "value": {"kind": kind}}})
    }

    /// The end of the old check and one of its own.
    fn whole() -> Vec<Value> {
        vec![progress("end"), progress("begin"), progress("end")]
    }

    /// Asks a scripted server that had published "stale" and answers the save with `answer`.
    async fn asked(
        name: &str,
        answer: impl Fn(&str) -> Vec<Value>,
        changes: bool,
    ) -> Result<Vec<String>, Unproven> {
        let name = format!("ferris-idea-saved-{name}-{}", std::process::id());
        let file = std::env::temp_dir().join(name).with_extension("rs");
        std::fs::write(&file, TEXT).unwrap();
        let (client_out, mut server_in) = duplex(1 << 16);
        let (mut server_out, client_in) = duplex(1 << 16);
        let client = LspClient::new(client_in, client_out, None::<DuplexStream>);
        let uri = crate::lsp::file_uri(&file);
        let (path, answer) = (file.clone(), answer(&uri));
        tokio::spawn(async move {
            // A check of an older text that is still running, and its list.
            said(&mut server_out, progress("begin")).await;
            said(&mut server_out, problems(&uri, "stale", 2)).await;
            let mut answer = Some(answer);
            loop {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let Ok(byte) = server_in.read_u8().await else {
                        return;
                    };
                    head.push(byte);
                }
                let head = String::from_utf8(head).unwrap();
                let length = head.trim().rsplit(' ').next().unwrap().parse().unwrap();
                let mut body = vec![0; length];
                server_in.read_exact(&mut body).await.unwrap();
                let m: Value = serde_json::from_slice(&body).unwrap();
                if m["method"] == "textDocument/hover" {
                    said(&mut server_out, json!({"id": m["id"], "result": null})).await;
                } else if m["method"] == "textDocument/didSave" {
                    if changes {
                        std::fs::write(&path, "fn other() {}\n").unwrap();
                    }
                    for message in answer.take().unwrap_or_default() {
                        if let Some(ms) = message["pause"].as_u64() {
                            tokio::time::sleep(Duration::from_millis(ms)).await;
                            continue;
                        }
                        said(&mut server_out, message).await;
                    }
                }
            }
        });
        let mut o = Opened::over(client, &file, TEXT);
        let found = o.checked_as_saved(&file, Duration::from_secs(10)).await;
        let _ = std::fs::remove_file(&file);
        found.map(|list| {
            let messages = list.iter().filter_map(|d| d["message"].as_str());
            messages.map(str::to_owned).collect()
        })
    }

    /// SPEC-0075/AK-12: a list from before the save is no answer, whatever version it carries;
    /// the one of the check that began after the save is, also when it comes after its end.
    #[tokio::test]
    async fn only_a_check_begun_after_the_save_counts() {
        let fresh = |uri: &str| {
            let mut all = whole();
            all.push(problems(uri, "fresh", 2));
            all
        };
        let found = asked("fresh", fresh, false).await;
        assert_eq!(found, Ok(vec!["fresh".to_owned()]));
    }

    /// SPEC-0075/AK-12: a check that begins after the save and is cancelled ends like a finished
    /// one; the errors of the one that follows are not missed.
    #[tokio::test]
    async fn a_cancelled_check_is_not_taken_for_a_finished_one() {
        let restarted = |uri: &str| {
            let mut all = whole();
            all.push(json!({"pause": 200}));
            all.push(progress("begin"));
            all.push(problems(uri, "mismatched types", 1));
            all.push(progress("end"));
            all
        };
        let found = asked("restarted", restarted, false).await;
        assert_eq!(found, Err(Unproven::Errors));
    }

    #[tokio::test]
    async fn a_list_from_before_the_check_is_not_taken_for_its_result() {
        let silent = |_: &str| whole();
        let found = asked("silent", silent, false).await;
        assert_eq!(found, Err(Unproven::Late), "the list still says \"stale\"");
    }

    #[tokio::test(start_paused = true)]
    async fn an_old_check_that_ends_is_no_answer() {
        let old = |_: &str| vec![progress("end")];
        assert_eq!(asked("old", old, false).await, Err(Unproven::Late));
        let unfinished = |_: &str| vec![progress("end"), progress("begin")];
        assert_eq!(asked("open", unfinished, false).await, Err(Unproven::Late));
    }

    #[tokio::test]
    async fn a_failed_check_errors_and_a_changed_file_prove_nothing() {
        let with = |last: Value| {
            let mut all = whole();
            all.push(last);
            all
        };
        let status = json!({"method": "experimental/serverStatus", "params":
            {"health": "warning", "quiescent": true, "message": "cargo check failed to start: x"}});
        let failed = |_: &str| with(status.clone());
        assert_eq!(asked("failed", failed, false).await, Err(Unproven::Failed));
        let errors = |_: &str| with(problems("file:///p/src/other.rs", "mismatched types", 1));
        assert_eq!(asked("errors", errors, false).await, Err(Unproven::Errors));
        let changed = |_: &str| whole();
        assert_eq!(
            asked("changed", changed, true).await,
            Err(Unproven::Changed)
        );
    }
}
