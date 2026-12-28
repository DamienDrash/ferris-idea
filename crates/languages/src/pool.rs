//! Long-lived language servers shared by the editor and MCP (`SPEC-0090`).
//!
//! Without the pool every question starts a server, opens the file, asks and shuts the server down
//! again. With [`enable`] one server per workspace and server command keeps running: documents stay
//! open and follow the editor through `didChange`, and the diagnostics the server publishes while the
//! user types are collected for [`diagnostics_since`].

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::{Mutex, Notify};

use crate::LanguageId;
use crate::doc_problems::DocProblems;
use crate::lsp::{Diagnostic, LspClient, LspError, Notification, diagnostic, file_uri};
use crate::servers::Resolved;

/// One running server of the pool.
pub(crate) struct Server {
    pub(crate) client: LspClient,
    pub(crate) capabilities: Value,
    diagnoses_first: bool,
    /// The build's diagnostics come first, refined ones after (`SPEC-0076` v6 behaviour 10).
    refines_diagnostics: bool,
    /// It publishes an opened file's diagnostics twice; the second list is the answer
    /// (`SPEC-0042` v20 behaviour 36). How many lists came for each open file.
    publishes_twice: bool,
    /// It publishes an opened file's diagnostics in steps; the last list is the answer
    /// (`SPEC-0042` v23 behaviour 41).
    publishes_in_steps: bool,
    publication_counts: StdMutex<HashMap<String, u32>>,
    /// Documents opened after the server's reported indexing had ended: it checks them against the
    /// finished index at once and publishes their diagnostics once, so the first list is the
    /// answer (`SPEC-0042` v25 behaviour 43).
    opened_indexed: StdMutex<std::collections::HashSet<String>>,
    loading_text: Option<&'static str>,
    resend_on_open: bool,
    /// The server lists the project's files before its first diagnostics (`SPEC-0042` v14
    /// behaviour 22), and whether that first wait is over.
    lists_files_first: bool,
    listed: AtomicBool,
    /// The server reads the saved files after starting, over the texts sent before, which are then
    /// sent again (`SPEC-0042` v29 behaviour 34); whether that read has ended (or was waited for in
    /// vain), and the documents whose text was sent before and not yet again.
    rereads_saved_files: bool,
    background_read: AtomicBool,
    sent_before_read: StdMutex<std::collections::HashSet<String>>,
    /// The candidate's program name (`jdtls`), also when it is started through another program.
    program: &'static str,
    /// Open documents: version and text as the server has them, and the publication number when
    /// that text was sent (publications after it belong to this text).
    docs: Mutex<HashMap<String, (i64, String, u64)>>,
    /// Raw diagnostics last published per document URI, with the publication number.
    published: StdMutex<HashMap<String, (u64, Vec<Value>)>>,
    publications: AtomicU64,
    /// How many notifications of the server have been taken in (`SPEC-0075` v9 behaviour 9).
    pub(crate) taken: AtomicU64,
    ready: AtomicBool,
    /// Whether the server says when it has loaded the workspace (`ready`).
    reports_status: bool,
    /// The `$/progress` tokens of work that loads the project and has not ended (`SPEC-0095` v10
    /// behaviour 12).
    loading_work: StdMutex<std::collections::HashSet<String>>,
    /// The indexing a server reports as work-done progress (`SPEC-0042` v16 behaviour 25).
    indexing: StdMutex<crate::lsp::Indexing>,
    /// The server indexes only when its stored index is out of date (intelephense), whether it
    /// has begun an indexing, and when it last said anything (`SPEC-0042` v19 behaviour 25).
    skips_indexing_when_cached: bool,
    indexing_begun: AtomicBool,
    /// Between `indexingStarted` and `indexingEnded`: what it publishes then is about a project it
    /// has not read and is no answer (`SPEC-0042` v20 behaviour 36).
    indexing_now: AtomicBool,
    last_heard: StdMutex<std::time::Instant>,
    /// Whether the server checks the project in the background after loading it and publishes
    /// what the compiler says only then (rust-analyzer outside safe mode, `SPEC-0042` v16
    /// behaviour 27), with the state of those checks.
    checks_in_background: bool,
    checks: StdMutex<Checks>,
    /// What it said about each file, as the editor shows it (`SPEC-0042` v32 behaviour 51).
    problems: StdMutex<HashMap<PathBuf, DocProblems>>,
    /// Told when the problems it hands out on request may be others ([`ask_for_problems`]).
    ask: tokio::sync::watch::Sender<()>,
    /// Started for a project in safe mode.
    safe: bool,
    /// Known to hand out problems only on request (`SPEC-0141` v4 behaviour 9).
    pulls_diagnostics: bool,
    changed: Notify,
    /// When the server was started (`SPEC-0072` v8: TypeScript answers empty while loading).
    pub(crate) started: std::time::Instant,
}

impl Server {
    /// A server that has just been initialised.
    fn new(
        client: LspClient,
        capabilities: Value,
        candidate: &crate::servers::Candidate,
        safe: bool,
    ) -> Self {
        Self {
            client,
            capabilities,
            diagnoses_first: candidate.diagnoses_first,
            refines_diagnostics: candidate.refines_diagnostics,
            publishes_twice: candidate.publishes_twice,
            publishes_in_steps: candidate.publishes_in_steps,
            publication_counts: StdMutex::default(),
            opened_indexed: StdMutex::default(),
            loading_text: candidate.loading_text,
            resend_on_open: candidate.resend_on_open,
            lists_files_first: candidate.lists_files_first,
            rereads_saved_files: candidate.rereads_saved_files,
            background_read: AtomicBool::new(false),
            sent_before_read: StdMutex::default(),
            listed: AtomicBool::new(false),
            program: candidate.program,
            docs: Mutex::default(),
            published: StdMutex::default(),
            publications: AtomicU64::new(0),
            taken: AtomicU64::new(0),
            ready: AtomicBool::new(false),
            reports_status: candidate.reports_status,
            loading_work: StdMutex::default(),
            indexing: StdMutex::default(),
            skips_indexing_when_cached: candidate.skips_indexing_when_cached,
            indexing_begun: AtomicBool::new(false),
            indexing_now: AtomicBool::new(false),
            last_heard: StdMutex::new(std::time::Instant::now()),
            checks_in_background: candidate.program == "rust-analyzer" && !safe,
            checks: StdMutex::default(),
            problems: StdMutex::default(),
            ask: tokio::sync::watch::Sender::new(()),
            safe,
            pulls_diagnostics: candidate.pulls_diagnostics,
            changed: Notify::new(),
            started: std::time::Instant::now(),
        }
    }

    /// Notes what the server said about the file `uri` and shows it when `change` says that it is
    /// news (`SPEC-0042` v32 behaviour 51).
    fn note_problems(&self, uri: &str, change: impl FnOnce(&mut DocProblems) -> bool) {
        let Some(path) = crate::insight::uri_to_path(uri) else {
            return;
        };
        let mut problems = lock(&self.problems);
        let of_file = problems.entry(path.clone()).or_default();
        if change(of_file) {
            record(path, of_file.shown().iter().map(diagnostic).collect());
        }
    }

    /// The text `version` of `uri` is about to be sent.
    fn sending(&self, uri: &str, version: i64) {
        self.note_problems(uri, |p| {
            p.sent(version);
            false
        });
        self.ask.send_replace(());
    }

    /// Whether the server hands out problems on request.
    fn hands_out_problems(&self) -> bool {
        let provider = &self.capabilities["diagnosticProvider"];
        self.pulls_diagnostics || provider.is_object() || provider == true
    }

    /// Asks for the problems of the open files, those not asked about yet first; ends as soon as
    /// `due` says that there is a newer text (`SPEC-0042` v32 behaviour 51).
    async fn ask_problems(&self, due: &tokio::sync::watch::Receiver<()>) {
        let mut open: Vec<(bool, String, i64)> = Vec::new();
        for (uri, (version, ..)) in self.docs.lock().await.iter() {
            let answered = crate::insight::uri_to_path(uri).is_some_and(|p| {
                lock(&self.problems)
                    .get(&p)
                    .is_some_and(DocProblems::answered)
            });
            open.push((answered, uri.clone(), *version));
        }
        open.sort();
        for (_, uri, version) in open {
            if due.has_changed().unwrap_or(true) {
                return;
            }
            let params = json!({"textDocument": {"uri": uri}});
            let wait = Duration::from_secs(60);
            let report = self
                .client
                .request_bounded("textDocument/diagnostic", params, wait, None)
                .await;
            if let Ok(report) = report
                && let Some(items) = report["items"].as_array()
            {
                self.note_problems(&uri, |p| p.answer(version, items.clone()));
            }
        }
    }

    /// Tells the server that the open file `uri` was saved, when it asked for that; never in safe
    /// mode, because servers start checks on it (`SPEC-0042` v32 behaviour 50).
    async fn saved(&self, uri: &str) {
        let save = &self.capabilities["textDocumentSync"]["save"];
        if self.safe || !(save.is_object() || save == true) {
            return;
        }
        let docs = self.docs.lock().await;
        let Some((_, text, _)) = docs.get(uri) else {
            return;
        };
        let mut params = json!({"textDocument": {"uri": uri}});
        if save["includeText"] == true {
            params["text"] = json!(text);
        }
        let _ = self.client.notify("textDocument/didSave", params).await;
    }

    /// Number of the last publication for `uri` (0: none yet).
    pub(crate) fn publication(&self, uri: &str) -> u64 {
        lock(&self.published).get(uri).map_or(0, |(n, _)| *n)
    }

    /// Brings `uri` to `text` on the server: `didOpen` the first time, `didChange` (whole text) when
    /// the text differs. `text` is asked for when nobody else can send one any more; `None` sends
    /// nothing. Returns whether anything was sent.
    async fn sync(
        &self,
        uri: &str,
        language: LanguageId,
        text: impl FnOnce() -> Option<String>,
        wait: Duration,
    ) -> Result<bool, LspError> {
        let mut docs = self.docs.lock().await;
        let Some(text) = text() else {
            return Ok(false);
        };
        let text = text.as_str();
        let mut before = self.publication(uri);
        // Checked before sending: a read that ends meanwhile may still have replaced the text.
        let reading = self.rereads_saved_files && !self.background_read.load(Ordering::SeqCst);
        let first = match docs.get_mut(uri) {
            Some((_, known, _)) if known == text => {
                drop(docs);
                self.again_after_background_read(uri, wait).await?;
                return Ok(false);
            }
            Some((version, known, sent_at)) => {
                *version += 1;
                *known = text.to_owned();
                *sent_at = before;
                let version = *version;
                self.sending(uri, version);
                self.client
                    .notify(
                        "textDocument/didChange",
                        json!({"textDocument": {"uri": uri, "version": version}, "contentChanges": [{"text": text}]}),
                    )
                    .await?;
                false
            }
            None => {
                self.sending(uri, if self.resend_on_open { 2 } else { 1 });
                self.client
                    .notify(
                        "textDocument/didOpen",
                        json!({"textDocument": {"uri": uri, "languageId": language.lsp_id_for(uri), "version": 1, "text": text}}),
                    )
                    .await?;
                let mut version = 1;
                if self.resend_on_open {
                    version = 2;
                    self.client
                        .notify(
                            "textDocument/didChange",
                            json!({"textDocument": {"uri": uri, "version": 2}, "contentChanges": [{"text": text}]}),
                        )
                        .await?;
                }
                docs.insert(uri.to_owned(), (version, text.to_owned(), before));
                if self.publishes_twice && self.indexed() {
                    lock(&self.opened_indexed).insert(uri.to_owned());
                }
                true
            }
        };
        if reading {
            lock(&self.sent_before_read).insert(uri.to_owned());
        }
        drop(docs);
        if first && let Some(loading) = self.loading_text {
            let deadline = tokio::time::Instant::now() + wait;
            while tokio::time::Instant::now() < deadline {
                let probe = self
                    .client
                    .request(
                        "textDocument/hover",
                        json!({"textDocument": {"uri": uri}, "position": {"line": 0, "character": 0}}),
                    )
                    .await?;
                if !probe.to_string().contains(loading) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
        // The diagnostics to wait for are those of the text sent again.
        if let Some(again) = self.again_after_background_read(uri, wait).await? {
            before = again;
        }
        // The first file opened in a server that lists the project's files first: its
        // diagnostics come after the listing (SPEC-0042 v14 behaviour 22).
        let listing = first && self.lists_files_first && !self.listed.load(Ordering::SeqCst);
        if self.diagnoses_first || listing {
            let list = self.published_after(uri, before, wait).await;
            // jdtls: on opening, a list from its build may come first and the one with exact
            // ranges after it; later questions read the newest list anyway (SPEC-0076 v8
            // behaviour 10).
            if first
                && self.refines_diagnostics
                && list.is_some_and(|l| crate::insight::from_the_build(&l))
            {
                let first_list = self.publication(uri);
                let refine = crate::insight::REFINE_WAIT.min(wait);
                self.published_after(uri, first_list, refine).await;
            }
            self.listed.store(true, Ordering::SeqCst);
        }
        Ok(true)
    }

    /// bash-language-server's background read of the saved files replaces the texts sent before it
    /// ended, and it may have analysed only the last of the texts it got before its settings; its
    /// diagnostics do not tell when that read has ended, its log does. When the text of `uri` was
    /// sent before that end, waits for it (at most `wait`) and sends the text again; returns the
    /// publication number from which on diagnostics belong to it (`SPEC-0042` v29 behaviour 34).
    /// `None` when nothing was sent: another server, a text sent after the read, or sent again
    /// already.
    async fn again_after_background_read(
        &self,
        uri: &str,
        wait: Duration,
    ) -> Result<Option<u64>, LspError> {
        if !self.rereads_saved_files || !lock(&self.sent_before_read).contains(uri) {
            return Ok(None);
        }
        self.until_background_read(wait).await;
        let mut docs = self.docs.lock().await;
        if !lock(&self.sent_before_read).remove(uri) {
            return Ok(None);
        }
        let after = self.publication(uri);
        let Some((version, known, sent_at)) = docs.get_mut(uri) else {
            return Ok(None);
        };
        *version += 1;
        *sent_at = after;
        let version = *version;
        self.sending(uri, version);
        self.client
            .notify(
                "textDocument/didChange",
                json!({"textDocument": {"uri": uri, "version": version}, "contentChanges": [{"text": known}]}),
            )
            .await?;
        Ok(Some(after))
    }

    /// Waits at most `wait` until the server's background read of the saved files has ended
    /// (`SPEC-0042` v29 behaviour 34); after a wait in vain it counts as ended, so no later text
    /// waits again.
    async fn until_background_read(&self, wait: Duration) {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let changed = self.changed.notified();
            if self.background_read.load(Ordering::SeqCst) {
                return;
            }
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() || tokio::time::timeout(left, changed).await.is_err() {
                self.background_read.store(true, Ordering::SeqCst);
                return;
            }
        }
    }

    /// The diagnostics published for `uri` after publication `after`, waiting at most `wait`; `None`
    /// when none came in time.
    pub(crate) async fn published_after(
        &self,
        uri: &str,
        after: u64,
        wait: Duration,
    ) -> Option<Vec<Value>> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let changed = self.changed.notified();
            if let Some((n, list)) = lock(&self.published).get(uri)
                && *n > after
            {
                return Some(list.clone());
            }
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() || tokio::time::timeout(left, changed).await.is_err() {
                return None;
            }
        }
    }

    /// The diagnostics of `uri` published after publication `after`, as [`Self::published_after`];
    /// for a server that checks the project in the background the last ones published once that
    /// check has ended (`SPEC-0042` v16 behaviour 27), waiting at most `wait` in all.
    pub(crate) async fn diagnostics_after(
        &self,
        uri: &str,
        after: u64,
        wait: Duration,
    ) -> Option<Vec<Value>> {
        let deadline = tokio::time::Instant::now() + wait;
        // A list published before this question is the one the editor already shows; one that
        // comes while it waits may be the first of several steps (`SPEC-0042` v23 behaviour 41).
        let waited = !lock(&self.published)
            .get(uri)
            .is_some_and(|(n, _)| *n > after);
        let first = self.published_after(uri, after, wait).await;
        if self.publishes_in_steps && waited && first.is_some() {
            let mut last = first;
            while lock(&self.publication_counts)
                .get(uri)
                .copied()
                .unwrap_or(0)
                < crate::servers::STEPS
            {
                let left = deadline.saturating_duration_since(tokio::time::Instant::now());
                let number = self.publication(uri);
                match self
                    .published_after(uri, number, crate::insight::STEP_QUIET.min(left))
                    .await
                {
                    Some(next) => last = Some(next),
                    None => break,
                }
            }
            return last;
        }
        if self.publishes_twice
            && first.is_some()
            && !lock(&self.opened_indexed).contains(uri)
            && lock(&self.publication_counts)
                .get(uri)
                .copied()
                .unwrap_or(0)
                < 2
        {
            let number = self.publication(uri);
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            let refine = crate::insight::REFINE_WAIT.min(left);
            return self.published_after(uri, number, refine).await.or(first);
        }
        if !self.checks_in_background {
            return first;
        }
        while !lock(&self.checks).settled(std::time::Instant::now())
            && tokio::time::Instant::now() < deadline
            && !self.client.is_closed()
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        lock(&self.published)
            .get(uri)
            .filter(|(n, _)| *n > after)
            .map(|(_, list)| list.clone())
            .or(first)
    }

    /// The publication number when the server got the current text of `uri`: diagnostics published
    /// after it are about that text.
    pub(crate) async fn sent_at(&self, uri: &str) -> u64 {
        self.docs.lock().await.get(uri).map_or(0, |(_, _, n)| *n)
    }

    /// The editor brought the text the server has: what the server said about it is news again. A
    /// text changed and put back before the server heard of it lost its problems in the editor, and
    /// the server does not repeat them (`SPEC-0090` v5 behaviour 4a).
    async fn show_again(&self, uri: &str) {
        let docs = self.docs.lock().await;
        let Some((_, _, sent_at)) = docs.get(uri) else {
            return;
        };
        let published = self.publication(uri) > *sent_at;
        self.note_problems(uri, |p| published || p.answered());
    }

    async fn close_document(&self, uri: &str) {
        if self.docs.lock().await.remove(uri).is_some() {
            // Opened again, it publishes twice again.
            lock(&self.publication_counts).remove(uri);
            lock(&self.opened_indexed).remove(uri);
            lock(&self.sent_before_read).remove(uri);
            if let Some(path) = crate::insight::uri_to_path(uri) {
                lock(&self.problems).remove(&path);
            }
            let _ = self
                .client
                .notify(
                    "textDocument/didClose",
                    json!({"textDocument": {"uri": uri}}),
                )
                .await;
        }
    }

    /// Whether it runs the compiler over the project when a file is saved.
    pub(crate) fn checks_saved_files(&self) -> bool {
        self.checks_in_background
    }

    pub(crate) fn checks(&self) -> std::sync::MutexGuard<'_, Checks> {
        lock(&self.checks)
    }

    /// The last list of every file it has spoken about, with the publication number.
    pub(crate) fn all_published(&self) -> HashMap<String, (u64, Vec<Value>)> {
        lock(&self.published).clone()
    }

    fn take(&self, n: Notification) {
        self.take_in(n);
        self.taken.fetch_add(1, Ordering::SeqCst);
    }

    fn take_in(&self, n: Notification) {
        *lock(&self.last_heard) = std::time::Instant::now();
        let publications = self.publications.load(Ordering::SeqCst);
        lock(&self.checks).hear(&n.method, &n.params, publications);
        match n.method.as_str() {
            "textDocument/publishDiagnostics" => {
                let Some(uri) = n.params["uri"].as_str() else {
                    return;
                };
                if self.indexing_now.load(Ordering::SeqCst) {
                    return;
                }
                *lock(&self.publication_counts)
                    .entry(uri.to_owned())
                    .or_default() += 1;
                let list = n.params["diagnostics"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let number = self.publications.fetch_add(1, Ordering::SeqCst) + 1;
                self.note_problems(uri, |p| {
                    p.publish(n.params["version"].as_i64(), &list);
                    true
                });
                lock(&self.published).insert(uri.to_owned(), (number, list));
            }
            "experimental/serverStatus" if n.params["quiescent"] == true => {
                self.ready.store(true, Ordering::SeqCst);
                lock(&self.checks)
                    .ready_at
                    .get_or_insert_with(std::time::Instant::now);
                // What it handed out while loading was about half a project.
                self.ask.send_replace(());
            }
            "language/status" if n.params["type"] == "ServiceReady" => {
                self.ready.store(true, Ordering::SeqCst);
            }
            "window/logMessage"
                if self.rereads_saved_files && crate::lsp::background_read_ended(&n) =>
            {
                self.background_read.store(true, Ordering::SeqCst);
            }
            // intelephense up to 1.12 says so instead of a progress (SPEC-0042 v19 behaviour 25).
            crate::lsp::INDEXING_STARTED => {
                self.indexing_begun.store(true, Ordering::SeqCst);
                self.indexing_now.store(true, Ordering::SeqCst);
                return;
            }
            crate::lsp::INDEXING_ENDED => {
                self.indexing_now.store(false, Ordering::SeqCst);
                self.ready.store(true, Ordering::SeqCst);
            }
            "$/progress" => {
                track_loading(&mut lock(&self.loading_work), &n.params);
                // Only the end of the indexing is news for those who wait.
                let ended = {
                    let mut indexing = lock(&self.indexing);
                    let ended = indexing.ended(&n.params);
                    if indexing.running() {
                        self.indexing_begun.store(true, Ordering::SeqCst);
                    }
                    ended
                };
                if !ended {
                    return;
                }
                self.ready.store(true, Ordering::SeqCst);
            }
            _ => return,
        }
        self.changed.notify_waiters();
    }

    /// Whether the server has run an indexing it reported and that indexing has ended
    /// (`SPEC-0042` v25 behaviour 43).
    fn indexed(&self) -> bool {
        self.indexing_begun.load(Ordering::SeqCst)
            && !self.indexing_now.load(Ordering::SeqCst)
            && !lock(&self.indexing).running()
            && self.ready.load(Ordering::SeqCst)
    }

    /// Whether the server is still loading the project (`SPEC-0095` v10 behaviour 12): one that
    /// says when it is ready has not said so yet; another has announced loading work with
    /// `$/progress` and not ended it.
    fn loading(&self) -> bool {
        if self.reports_status {
            !self.ready.load(Ordering::SeqCst)
        } else {
            !lock(&self.loading_work).is_empty()
        }
    }

    async fn until_ready(&self, wait: Duration) {
        let deadline = tokio::time::Instant::now() + wait;
        while !self.ready.load(Ordering::SeqCst) {
            let changed = self.changed.notified();
            if self.ready.load(Ordering::SeqCst) {
                break;
            }
            let now = tokio::time::Instant::now();
            let mut until = deadline;
            // A server with its stored index begins no indexing and falls silent (SPEC-0042 v17
            // behaviour 25a).
            if self.skips_indexing_when_cached && !self.indexing_begun.load(Ordering::SeqCst) {
                let quiet_for = lock(&self.last_heard).elapsed();
                if quiet_for >= crate::lsp::INDEXING_SETTLE {
                    self.ready.store(true, Ordering::SeqCst);
                    break;
                }
                until = until.min(now + (crate::lsp::INDEXING_SETTLE - quiet_for));
            }
            if now >= deadline {
                break;
            }
            let _ = tokio::time::timeout(until - now, changed).await;
        }
    }
}

/// How long no text was sent before a server is asked for the problems (`SPEC-0042` v32
/// behaviour 51).
const ASK_QUIET: Duration = Duration::from_millis(300);

/// Asks a server that hands out problems on request for those of the open files whenever they may
/// have changed, for as long as the server lives (`SPEC-0042` v32 behaviour 51).
fn ask_for_problems(server: &Arc<Server>) {
    if !server.hands_out_problems() {
        return;
    }
    let mut due = server.ask.subscribe();
    let server = Arc::downgrade(server);
    tokio::spawn(async move {
        while due.changed().await.is_ok() {
            while let Ok(Ok(())) = tokio::time::timeout(ASK_QUIET, due.changed()).await {}
            let Some(server) = server.upgrade() else {
                break;
            };
            server.ask_problems(&due).await;
        }
    });
}

/// Follows a `$/progress` with `params` in `work`, the tokens of unfinished work that loads the
/// project: a `begin` whose title says so ([`crate::lsp::loads_project`]) adds its token, the
/// `end` removes it (`SPEC-0095` v10 behaviour 12).
/// How long after a server said it is ready its background check may begin; when none has begun
/// by then, none is waited for (`SPEC-0042` v16 behaviour 27).
const CHECK_START: Duration = Duration::from_secs(3);

/// The background checks of a server (`SPEC-0042` v16 behaviour 27).
#[derive(Debug, Default)]
pub(crate) struct Checks {
    /// The `$/progress` tokens of the checks that run.
    pub(crate) running: std::collections::HashSet<String>,
    /// How many checks have begun, and whether the last one could not run (`SPEC-0075` v9
    /// behaviour 9).
    pub(crate) begun: u64,
    /// The number of the last publication before the last check began: a later one is of it.
    pub(crate) begun_after: u64,
    pub(crate) failed: bool,
    /// Whether a check has ended.
    done: bool,
    /// When the server said it had loaded the workspace.
    ready_at: Option<std::time::Instant>,
}

impl Checks {
    /// The checks of a server that has just said it is ready.
    pub(crate) fn of_ready_server() -> Self {
        Self {
            ready_at: Some(std::time::Instant::now()),
            ..Self::default()
        }
    }

    /// Takes a notification of the server, which came after `publications` lists.
    pub(crate) fn hear(&mut self, method: &str, params: &Value, publications: u64) {
        match method {
            "$/progress" => {
                let begun = self.begun;
                self.take(params);
                if self.begun > begun {
                    self.begun_after = publications;
                }
            }
            "experimental/serverStatus" => {
                let said = params["message"].as_str().unwrap_or_default();
                self.failed = params["health"] == "error" || said.contains("failed to start");
            }
            _ => {}
        }
    }

    /// Takes the parameters of a `$/progress`: rust-analyzer reports each run of `cargo check`
    /// under a token that starts with `rust-analyzer/flycheck`.
    fn take(&mut self, params: &Value) {
        let Some(token) = params["token"]
            .as_str()
            .filter(|t| t.starts_with("rust-analyzer/flycheck"))
        else {
            return;
        };
        match params["value"]["kind"].as_str() {
            Some("begin") => {
                self.running.insert(token.to_owned());
                self.begun += 1;
            }
            Some("end") => {
                self.running.remove(token);
                self.done = true;
            }
            _ => {}
        }
    }

    /// Whether the check a server starts by itself after loading has begun by `now`, or none came
    /// in time.
    pub(crate) fn first_begun(&self, now: std::time::Instant) -> bool {
        let late = |at| now.duration_since(at) >= CHECK_START;
        self.begun > 0 || self.ready_at.is_some_and(late)
    }

    /// Whether the diagnostics are complete at `now`: no check runs, and one has ended or none
    /// began within [`CHECK_START`] after the server was ready.
    fn settled(&self, now: std::time::Instant) -> bool {
        self.running.is_empty()
            && (self.done
                || self
                    .ready_at
                    .is_some_and(|at| now.duration_since(at) >= CHECK_START))
    }
}

fn track_loading(work: &mut std::collections::HashSet<String>, params: &Value) {
    let token = params["token"].to_string();
    let value = &params["value"];
    match value["kind"].as_str() {
        Some("begin") if crate::lsp::loads_project(value["title"].as_str().unwrap_or_default()) => {
            work.insert(token);
        }
        Some("end") => {
            work.remove(&token);
        }
        _ => {}
    }
}

/// The place of one server of the pool: a workspace and a command.
struct Place {
    /// Locked while the server starts and while it is stopped, so the next one starts only when
    /// the old one is gone (jdtls locks its data folder).
    server: Mutex<Option<Arc<Server>>>,
    /// Changes when the project's last user goes: a start on its way is given up.
    ends: tokio::sync::watch::Sender<()>,
    /// When the server was last asked for.
    asked: StdMutex<std::time::Instant>,
    /// Whether [`end_when_idle`] watches the server.
    watched: AtomicBool,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            server: Mutex::default(),
            ends: tokio::sync::watch::Sender::new(()),
            asked: StdMutex::new(std::time::Instant::now()),
            watched: AtomicBool::new(false),
        }
    }
}

type Slot = Arc<Place>;

/// The pool: its own runtime thread and the running servers by workspace and command.
pub(crate) struct Pool {
    handle: tokio::runtime::Handle,
    servers: StdMutex<HashMap<(PathBuf, PathBuf), Slot>>,
    /// The servers being started (until initialised and, if they report it, ready), with their
    /// program names.
    starting: StdMutex<HashMap<(PathBuf, PathBuf), &'static str>>,
    /// The servers that were started, to ask their state without waiting for their slot.
    started: StdMutex<HashMap<(PathBuf, PathBuf), std::sync::Weak<Server>>>,
}

/// Marks a server as starting until dropped.
struct Starting(&'static Pool, (PathBuf, PathBuf));

impl Drop for Starting {
    fn drop(&mut self) {
        lock(&self.0.starting).remove(&self.1);
    }
}

tokio::task_local! {
    /// Set while a question runs that may not start a server ([`only_running`]).
    static ONLY_RUNNING: ();
}

static POOL: OnceLock<Pool> = OnceLock::new();

/// The newest update number and, per file, the update that set its diagnostics and the diagnostics.
type Published = (u64, HashMap<PathBuf, (u64, Vec<Diagnostic>)>);

static DIAGNOSTICS: OnceLock<StdMutex<Published>> = OnceLock::new();

fn lock<T>(m: &StdMutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn record(path: PathBuf, found: Vec<Diagnostic>) {
    let mut d = lock(DIAGNOSTICS.get_or_init(Default::default));
    d.0 += 1;
    let n = d.0;
    d.1.insert(path, (n, found));
}

/// Turns the pool on for this process: later language questions reuse running servers. Idempotent.
pub fn enable() {
    POOL.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("ferris-idea-lsp-pool".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("the language server pool needs a runtime");
                let _ = tx.send(rt.handle().clone());
                rt.block_on(std::future::pending::<()>());
            })
            .expect("the language server pool needs a thread");
        Pool {
            handle: rx.recv().expect("the pool thread sends its runtime"),
            servers: StdMutex::default(),
            starting: StdMutex::default(),
            started: StdMutex::default(),
        }
    });
}

/// Whether [`enable`] was called.
pub fn enabled() -> bool {
    POOL.get().is_some()
}

pub(crate) fn pool() -> Option<&'static Pool> {
    POOL.get()
}

/// Asks `question` about `file` of the project `root` without starting anything: it is refused when
/// no server of the file's language runs for the project, and also when the running one ends before
/// the question reaches it (`SPEC-0318` v12 behaviour 48).
pub async fn only_running<T>(
    root: &Path,
    file: &Path,
    question: impl Future<Output = Result<T, LspError>>,
) -> Result<T, LspError> {
    if !serves(root, file) {
        return Err(not_running());
    }
    ONLY_RUNNING.scope((), question).await
}

/// Refuses a start inside [`only_running`].
pub(crate) fn may_start() -> Result<(), LspError> {
    ONLY_RUNNING
        .try_with(|()| ())
        .map_or(Ok(()), |()| Err(not_running()))
}

fn not_running() -> LspError {
    LspError::Refused(
        "the language server of this file is not running, and this session may not start programs"
            .into(),
    )
}

/// Whether a language server of `file`'s language runs for the project `root`.
pub fn serves(root: &Path, file: &Path) -> bool {
    let (Some(pool), Some(language)) = (pool(), LanguageId::detect(file)) else {
        return false;
    };
    let candidates = crate::servers::candidates(language);
    lock(&pool.started)
        .iter()
        .filter(|((r, _), _)| r == root)
        .filter_map(|(_, s)| s.upgrade())
        .any(|s| candidates.iter().any(|c| c.program == s.program) && !s.client.is_closed())
}

impl Pool {
    /// Runs `future` on the pool's runtime, where its servers' connections live.
    pub(crate) async fn run<F>(&self, future: F) -> Result<F::Output, LspError>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.handle
            .spawn(future)
            .await
            .map_err(|e| LspError::Closed(e.to_string()))
    }

    /// The running server for `root` and `server`, started (and initialised, and ready if it reports
    /// readiness) when there is none or the old one stopped.
    pub(crate) async fn server(
        &'static self,
        root: &Path,
        server: Resolved,
        wait: Duration,
    ) -> Result<Arc<Server>, LspError> {
        let (slot, mut ends) = {
            let mut servers = lock(&self.servers);
            let slot = servers
                .entry((root.to_path_buf(), server.command.clone()))
                .or_default();
            *lock(&slot.asked) = std::time::Instant::now();
            // From here on: a project that closed before does not end this start.
            (Arc::clone(slot), slot.ends.subscribe())
        };
        let root = root.to_path_buf();
        let key = (root.clone(), server.command.clone());
        let place_key = key.clone();
        // Asked here: the pool's own thread knows nothing of the question.
        let may_start = may_start();
        let place = Arc::clone(&slot);
        let start = async move {
            let mut slot = slot.server.lock().await;
            if let Some(s) = slot.as_ref()
                && !s.client.is_closed()
            {
                return Ok(Arc::clone(s));
            }
            may_start?;
            lock(&self.starting).insert(key.clone(), server.candidate.program);
            let _starting = Starting(self, key.clone());
            let mut client = server.spawn(&root)?;
            client.timeout = wait;
            client.init_options = server.initialization_options(&root);
            client.set_settings(server.settings(&root));
            let capabilities = match client.initialize(&root).await {
                Ok(c) => c,
                Err(e) => {
                    client.shutdown().await;
                    return Err(e);
                }
            };
            let (held, mut notifications) = client.take_notifications();
            let s = Arc::new(Server::new(
                client,
                capabilities,
                &server.candidate,
                server.safe,
            ));
            for n in held {
                s.take(n);
            }
            lock(&self.started).insert(key, Arc::downgrade(&s));
            ask_for_problems(&s);
            let pump = Arc::downgrade(&s);
            tokio::spawn(async move {
                while let Some(n) = notifications.recv().await {
                    match pump.upgrade() {
                        Some(s) => s.take(n),
                        None => break,
                    }
                }
            });
            if server.candidate.reports_status {
                s.until_ready(wait).await;
            }
            *slot = Some(Arc::clone(&s));
            Ok(s)
        };
        self.run(async move {
            let found = tokio::select! {
                biased;
                // Dropping the start kills the process it began.
                _ = ends.changed() => Err(project_closed()),
                found = start => found,
            };
            if found.is_ok()
                && lock(&USERS).left(&place_key.0)
                && !place.watched.swap(true, Ordering::SeqCst)
            {
                tokio::spawn(end_when_idle(self, place_key, Arc::clone(&place)));
            }
            found
        })
        .await?
    }

    /// Brings `file` to `text` on its running server (see [`Server::sync`]).
    pub(crate) async fn sync(
        &'static self,
        server: &Arc<Server>,
        file: &Path,
        language: LanguageId,
        text: &str,
        wait: Duration,
    ) -> Result<bool, LspError> {
        let text = text.to_owned();
        self.sync_newest(server, file, language, || Some(text), wait)
            .await
    }

    /// As [`Pool::sync`] with the text that `text` gives when it is this file's turn.
    async fn sync_newest(
        &'static self,
        server: &Arc<Server>,
        file: &Path,
        language: LanguageId,
        text: impl FnOnce() -> Option<String> + Send + 'static,
        wait: Duration,
    ) -> Result<bool, LspError> {
        let (s, uri) = (Arc::clone(server), file_uri(file));
        self.run(async move { s.sync(&uri, language, text, wait).await })
            .await?
    }
}

/// The program name of the language server of `file` in the project `root` when the pool is
/// starting it or it is still loading the project (`SPEC-0095` v10 behaviour 12): its answers are
/// not final yet. `None` for a server that is ready, that is not running, or with the pool off.
pub fn loading(root: &Path, file: &Path) -> Option<String> {
    let pool = pool()?;
    let language = LanguageId::detect(file)?;
    let of_language = |program: &str| {
        crate::servers::candidates(language)
            .iter()
            .any(|c| c.program == program)
    };
    if let Some(program) = lock(&pool.starting)
        .iter()
        .find(|((r, _), program)| r == root && of_language(program))
        .map(|(_, program)| *program)
    {
        return Some(program.to_owned());
    }
    let running: Vec<(PathBuf, PathBuf)> = lock(&pool.servers).keys().cloned().collect();
    lock(&pool.started)
        .iter()
        .filter(|(key, _)| key.0 == root && running.contains(key))
        .filter_map(|(_, s)| s.upgrade())
        .find(|s| of_language(s.program) && !s.client.is_closed() && s.loading())
        .map(|s| s.program.to_owned())
}

/// Waits at most `wait` until the server of `file` in `root` is neither starting nor loading
/// ([`loading`]); returns whether it is so.
pub async fn loaded_within(root: &Path, file: &Path, wait: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + wait;
    while loading(root, file).is_some() {
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    true
}

/// Sends the editor's text of `file` to its server so diagnostics follow typing; starts the server
/// when needed. Does nothing for files without a language server or with the pool off.
pub async fn sync_text(root: &Path, file: &Path, text: &str) -> Result<(), LspError> {
    let text = text.to_owned();
    sync_newest(root, file, || Some(text)).await
}

/// As [`sync_text`] for who sends each change in turn: `text` gives the file's newest text at the moment
/// it goes out, `None` when the file is closed. A question brings its own text along and may have
/// overtaken this one, so a text taken any earlier could put an older one back in the server
/// (`SPEC-0318` behaviour 7).
pub async fn sync_newest(
    root: &Path,
    file: &Path,
    text: impl FnOnce() -> Option<String> + Send + 'static,
) -> Result<(), LspError> {
    let Some(pool) = pool() else {
        return Ok(());
    };
    let language =
        LanguageId::detect(file).ok_or_else(|| LspError::NoServer(file.display().to_string()))?;
    let resolved = crate::servers::resolve_for(language, root)?;
    let wait = Duration::from_secs(60);
    let server = pool.server(root, resolved, wait).await?;
    if !pool
        .sync_newest(&server, file, language, text, wait)
        .await?
    {
        server.show_again(&file_uri(file)).await;
    }
    Ok(())
}

/// Closes `file` on the servers that have it open (the editor tab was closed).
pub async fn close_text(file: &Path) {
    let Some(pool) = pool() else {
        return;
    };
    let slots: Vec<Slot> = lock(&pool.servers).values().cloned().collect();
    let uri = file_uri(file);
    let _ = pool
        .run(async move {
            for slot in slots {
                if let Some(s) = slot.server.lock().await.clone() {
                    s.close_document(&uri).await;
                }
            }
        })
        .await;
    let mut d = lock(DIAGNOSTICS.get_or_init(Default::default));
    d.1.remove(file);
}

/// What the servers hear when `from` was moved to `to` (renamed files and folders): the
/// `workspace/didRenameFiles` the client announces, and the same as deleted and created through
/// `workspace/didChangeWatchedFiles`, so a server that indexes the disk (jdtls) knows the new
/// place (hand test 201: the moved class stayed unknown to jdtls and its import stayed an error).
pub fn moved_notifications(from: &Path, to: &Path) -> [(&'static str, Value); 2] {
    let (old, new) = (file_uri(from), file_uri(to));
    [
        (
            "workspace/didRenameFiles",
            json!({"files": [{"oldUri": old, "newUri": new}]}),
        ),
        (
            "workspace/didChangeWatchedFiles",
            json!({"changes": [{"uri": old, "type": 3}, {"uri": new, "type": 1}]}),
        ),
    ]
}

/// Tells the running servers of `root` that `from` was moved to `to` ([`moved_notifications`])
/// and closes the old document on them; the editor opens the new one. Waits at most 5 s.
pub fn files_moved(root: &Path, from: &Path, to: &Path) {
    let Some(pool) = pool() else {
        return;
    };
    let slots: Vec<Slot> = lock(&pool.servers)
        .iter()
        .filter(|((r, _), _)| from.starts_with(r) || r.starts_with(root))
        .map(|(_, s)| s.clone())
        .collect();
    if slots.is_empty() {
        return;
    }
    let notifications = moved_notifications(from, to);
    let old = file_uri(from);
    let (tx, rx) = std::sync::mpsc::channel();
    pool.handle.spawn(async move {
        for slot in slots {
            let server = slot.server.lock().await.clone();
            if let Some(s) = server.filter(|s| !s.client.is_closed()) {
                s.close_document(&old).await;
                for (method, params) in &notifications {
                    let _ = s.client.notify(method, params.clone()).await;
                }
            }
        }
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(Duration::from_secs(5));
    lock(DIAGNOSTICS.get_or_init(Default::default))
        .1
        .remove(from);
}

/// The changes collected for one project until their flush, and the order of flushes.
#[derive(Default)]
struct DiskQueue {
    pending: crate::watched_files::Pending,
    /// Whether a flush is waiting for its time.
    scheduled: bool,
    /// Held while a flush sends, so two flushes never overtake each other.
    sending: Arc<Mutex<()>>,
}

static DISK: OnceLock<StdMutex<HashMap<PathBuf, DiskQueue>>> = OnceLock::new();
static FORWARDED: AtomicU64 = AtomicU64::new(0);

/// Whether the workspace folder of a server and the project `root` lie in one another, however
/// the two are spelled (`/tmp` and `/private/tmp`).
fn concerns(folder: &Path, root: &Path) -> bool {
    if folder.starts_with(root) || root.starts_with(folder) {
        return true;
    }
    let (folder, root) = (canonical(folder), canonical(root));
    folder.starts_with(&root) || root.starts_with(&folder)
}

fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Whether a language server of the project `root` runs or is starting, so that looking at the
/// disk for changes is worth it (`SPEC-0042` v11 behaviour 20).
pub fn watches(root: &Path) -> bool {
    pool().is_some_and(|p| {
        lock(&p.servers).iter().any(|((folder, _), slot)| {
            concerns(folder, root)
                && slot
                    .server
                    .try_lock()
                    .map(|s| s.as_ref().is_some_and(|s| !s.client.is_closed()))
                    .unwrap_or(true)
        })
    })
}

/// How many file changes were told to servers with `workspace/didChangeWatchedFiles` through
/// [`disk_changed`] since the start (one per server and file).
pub fn forwarded_events() -> u64 {
    FORWARDED.load(Ordering::SeqCst)
}

/// Files below `root` were created, changed or deleted on disk by something other than an editor
/// buffer (`SPEC-0042` v11 behaviour 20). The paths may be relative to `root`. Paths outside the
/// project, behind links or in excluded folders are dropped; the rest is collected, per path only
/// the net effect, and told to the running servers that care once nothing new came for
/// [`crate::watched_files::QUIET`]. Returns at once.
pub fn disk_changed(root: &Path, changes: Vec<(PathBuf, crate::watched_files::Kind)>) {
    use crate::watched_files::{inside, told};
    let Some(pool) = pool() else {
        return;
    };
    let now = std::time::Instant::now();
    let kept: Vec<_> = changes
        .into_iter()
        .filter_map(|(path, kind)| {
            let relative = inside(root, &path)?;
            told(root, &relative).then_some((relative, kind))
        })
        .collect();
    {
        let mut queues = lock(DISK.get_or_init(Default::default));
        let queue = queues.entry(root.to_path_buf()).or_default();
        for (path, kind) in kept {
            queue.pending.add(path, kind, now);
        }
        if queue.pending.is_empty() || queue.scheduled {
            return;
        }
        queue.scheduled = true;
    }
    let root = root.to_path_buf();
    pool.handle.spawn(async move {
        let queues = DISK.get_or_init(Default::default);
        loop {
            let due = lock(queues).get(&root).and_then(|q| q.pending.due());
            match due {
                Some(due) if due > std::time::Instant::now() => {
                    tokio::time::sleep_until(due.into()).await;
                }
                _ => break,
            }
        }
        let sending = lock(queues).get(&root).map(|q| Arc::clone(&q.sending));
        let _turn = match &sending {
            Some(s) => Some(s.lock().await),
            None => None,
        };
        // Taken only now: what came while an earlier flush was sending goes along.
        let changes = lock(queues)
            .get_mut(&root)
            .map(|q| {
                q.scheduled = false;
                q.pending.take()
            })
            .unwrap_or_default();
        tell_disk_changes(pool, &root, &changes).await;
    });
}

/// Files Ferris IDEA itself wrote on disk outside an editor buffer — a refactoring, its undo or
/// redo over MCP — are told to the running servers of `root` at once, as changed, before the
/// call returns (`SPEC-0042` v24 behaviour 42): the next question then sees the new text, also
/// when it comes sooner than the window's look at the disk, or in a server without a window
/// (`ferris-idea mcp`, `ferris-idea call`). Paths are filtered like [`disk_changed`]'s. Waits at most
/// 5 s; a server that does not answer is not waited for again.
pub fn files_written(root: &Path, paths: &[&Path]) {
    use crate::watched_files::{Kind, inside, told};
    let Some(pool) = pool() else {
        return;
    };
    let root = canonical(root);
    let changes: Vec<(PathBuf, Kind)> = paths
        .iter()
        .filter_map(|path| {
            let relative = inside(&root, &canonical(path))?;
            told(&root, &relative).then_some((relative, Kind::Changed))
        })
        .collect();
    if changes.is_empty() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    pool.handle.spawn(async move {
        tell_disk_changes(pool, &root, &changes).await;
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(Duration::from_secs(5));
}

/// [`disk_changed`] for the changes of a snapshot comparison (`SPEC-0026`).
pub fn disk_changes(root: &Path, changes: &[ferris_idea_core::FileChange]) {
    disk_changed(root, crate::watched_files::kinds(changes));
}

/// Sends `changes` (relative to `root`) to every running server of the project that cares.
async fn tell_disk_changes(
    pool: &'static Pool,
    root: &Path,
    changes: &[(PathBuf, crate::watched_files::Kind)],
) {
    use crate::watched_files::{PAUSE, RESTART_ABOVE, interested, notifications};
    if changes.is_empty() {
        return;
    }
    let slots: Vec<((PathBuf, PathBuf), Slot)> = lock(&pool.servers)
        .iter()
        .filter(|((folder, _), _)| concerns(folder, root))
        .map(|(key, slot)| (key.clone(), slot.clone()))
        .collect();
    for (key, slot) in slots {
        // A server that is starting is waited for: it may have read the disk before the change.
        let server = slot.server.lock().await.clone();
        let Some(server) = server.filter(|s| !s.client.is_closed()) else {
            continue;
        };
        // Relative to the server's workspace folder, so the URIs are spelled as the server
        // knows its folder.
        let (folder, project) = (canonical(&key.0), canonical(root));
        let mine: Vec<_> = changes
            .iter()
            .filter(|(path, _)| interested(server.program, path))
            .filter_map(|(path, kind)| {
                let within = project.join(path).strip_prefix(&folder).ok()?.to_path_buf();
                Some((within, *kind))
            })
            .collect();
        if mine.is_empty() {
            continue;
        }
        if mine.len() > RESTART_ABOVE {
            // Too much to tell: the server reads the disk afresh when the next question starts it.
            let dropped = lock(&pool.servers).remove(&key);
            stop_slots(pool, dropped.into_iter().collect(), false);
            continue;
        }
        let mut told = 0;
        for (i, params) in notifications(&key.0, &mine).into_iter().enumerate() {
            if i > 0 {
                tokio::time::sleep(PAUSE).await;
            }
            let n = params["changes"].as_array().map_or(0, Vec::len);
            if server
                .client
                .notify("workspace/didChangeWatchedFiles", params)
                .await
                .is_err()
            {
                break;
            }
            told += n as u64;
        }
        for (path, kind) in &mine {
            if *kind != crate::watched_files::Kind::Deleted {
                server.saved(&file_uri(&key.0.join(path))).await;
            }
        }
        // A new or removed file can change the problems of others.
        server.ask.send_replace(());
        FORWARDED.fetch_add(told, Ordering::SeqCst);
    }
}

/// The diagnostics published since update `since`: the newest update number and, per file, its
/// current diagnostics. Start with 0.
pub fn diagnostics_since(since: u64) -> (u64, Vec<(PathBuf, Vec<Diagnostic>)>) {
    let d = lock(DIAGNOSTICS.get_or_init(Default::default));
    let changed =
        d.1.iter()
            .filter(|(_, (n, _))| *n > since)
            .map(|(p, (_, list))| (p.clone(), list.clone()))
            .collect();
    (d.0, changed)
}

/// Number of running servers (for tests and the MCP status).
pub fn running() -> usize {
    pool().map_or(0, |p| {
        lock(&p.servers)
            .values()
            .filter(|slot| {
                slot.server
                    .try_lock()
                    .map(|s| s.as_ref().is_some_and(|s| !s.client.is_closed()))
                    .unwrap_or(true)
            })
            .count()
    })
}

/// Gives the running servers of `root` whose program is named `program` new `settings` with
/// `workspace/didChangeConfiguration` (`SPEC-0170` behaviour 4); returns how many got them.
/// Waits at most 5 s.
pub fn change_settings(root: &Path, program: &str, settings: Value) -> usize {
    let Some(pool) = pool() else {
        return 0;
    };
    let slots: Vec<Slot> = lock(&pool.servers)
        .iter()
        .filter(|((r, command), _)| r == root && command.file_name().is_some_and(|n| n == program))
        .map(|(_, s)| s.clone())
        .collect();
    if slots.is_empty() {
        return 0;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    pool.handle.spawn(async move {
        let mut changed = 0;
        for slot in slots {
            let server = slot.server.lock().await.clone();
            if let Some(s) = server.filter(|s| !s.client.is_closed())
                && s.client.change_settings(settings.clone()).await.is_ok()
            {
                changed += 1;
            }
        }
        let _ = tx.send(changed);
    });
    rx.recv_timeout(Duration::from_secs(5)).unwrap_or(0)
}

/// Shuts all servers down (`shutdown`, `exit`, kill after 2 s); call when the IDE quits.
pub fn shutdown() {
    let Some(pool) = pool() else {
        return;
    };
    let slots: Vec<Slot> = lock(&pool.servers).drain().map(|(_, s)| s).collect();
    for slot in &slots {
        slot.ends.send_replace(());
    }
    stop_slots(pool, slots, true);
}

/// Shuts down the servers of workspaces at or below `root`, so the next question starts them
/// again — with full options after the project was trusted, in safe mode after trust was taken
/// away (`SPEC-0278` behaviour 7). Returns how many slots were dropped.
pub fn restart_root(root: &Path) -> usize {
    let Some(pool) = pool() else {
        return 0;
    };
    let slots: Vec<Slot> = {
        let mut servers = lock(&pool.servers);
        let keys: Vec<_> = servers
            .keys()
            .filter(|(r, _)| r.starts_with(root))
            .cloned()
            .collect();
        keys.iter().filter_map(|k| servers.remove(k)).collect()
    };
    let n = slots.len();
    stop_slots(pool, slots, false);
    n
}

/// Shuts down the servers of `language` for the workspace `root` (every candidate program), so
/// the next question starts them again and they read the environment afresh — after packages
/// were installed into the project's Python environment (`SPEC-0117` v3 behaviour 7, D25).
/// Returns how many slots were dropped.
pub fn restart_language(root: &Path, language: LanguageId) -> usize {
    let Some(pool) = pool() else {
        return 0;
    };
    let programs: Vec<String> = crate::servers::candidates(language)
        .iter()
        .map(|c| c.program.to_owned())
        .collect();
    let slots: Vec<Slot> = {
        let mut servers = lock(&pool.servers);
        let keys: Vec<_> = servers
            .keys()
            .filter(|(r, command)| {
                r == root
                    && command
                        .file_name()
                        .is_some_and(|n| programs.iter().any(|p| n.to_string_lossy() == *p))
            })
            .cloned()
            .collect();
        keys.iter().filter_map(|k| servers.remove(k)).collect()
    };
    let n = slots.len();
    stop_slots(pool, slots, false);
    n
}

/// Stops the servers in `slots`; with `wait` until they ended (at most 3 s), else in the background.
fn stop_slots(pool: &'static Pool, slots: Vec<Slot>, wait: bool) {
    if slots.is_empty() {
        return;
    }
    // Whoever waits gets the kill within its 3 s (behaviour 6: at most 2 s).
    let (answer, exit) = if wait {
        (Duration::from_millis(1200), Duration::from_millis(800))
    } else {
        (crate::lsp::SHUTDOWN_ANSWER, crate::lsp::EXIT_WAIT)
    };
    let (tx, rx) = std::sync::mpsc::channel();
    pool.handle.spawn(async move {
        let mut stops = Vec::new();
        for slot in slots {
            stops.push(tokio::spawn(async move {
                if let Some(s) = slot.server.lock().await.take() {
                    s.client.stop(answer, exit).await;
                }
            }));
        }
        for stop in stops {
            let _ = stop.await;
        }
        let _ = tx.send(());
    });
    if wait {
        let _ = rx.recv_timeout(Duration::from_secs(3));
    }
}

/// How long the server of a project nobody has open any more stays after the last question.
const IDLE: Duration = Duration::from_secs(30);

/// Who has which project open in this process: windows and host sessions.
#[derive(Default)]
struct Users {
    open: std::collections::BTreeMap<PathBuf, usize>,
    /// Projects that were open and are not any more.
    closed: std::collections::BTreeSet<PathBuf>,
}

static USERS: StdMutex<Users> = StdMutex::new(Users {
    open: std::collections::BTreeMap::new(),
    closed: std::collections::BTreeSet::new(),
});

impl Users {
    /// Whether someone has the workspace `root`, or a folder around it, open.
    fn has(&self, root: &Path) -> bool {
        let real = canonical(root);
        self.open
            .keys()
            .any(|open| root.starts_with(open) || real.starts_with(open))
    }

    /// Whether `root` was open and nobody has it open now. A project that never was (the MCP
    /// server without a window) keeps its servers.
    fn left(&self, root: &Path) -> bool {
        if self.closed.is_empty() {
            return false;
        }
        let real = canonical(root);
        self.closed
            .iter()
            .any(|closed| root.starts_with(closed) || real.starts_with(closed))
            && !self.has(root)
    }
}

/// A project someone has open: while one of these exists for a root, its language servers stay;
/// when the last one is dropped they are stopped in the background (`SPEC-0090` v4 behaviour 8).
#[derive(Debug)]
pub struct ProjectUse {
    /// The folder as named and as it is on disk (one entry when they are the same).
    roots: Vec<PathBuf>,
}

/// Notes that the project `root` is open until the answer is dropped. Works without the pool too:
/// it may be switched on later.
#[must_use = "the project counts as closed when this is dropped"]
pub fn use_project(root: &Path) -> ProjectUse {
    let mut roots = vec![root.to_path_buf(), canonical(root)];
    roots.dedup();
    let mut users = lock(&USERS);
    for r in &roots {
        *users.open.entry(r.clone()).or_default() += 1;
        users.closed.remove(r);
    }
    ProjectUse { roots }
}

impl Drop for ProjectUse {
    fn drop(&mut self) {
        {
            let mut users = lock(&USERS);
            for r in &self.roots {
                let Some(n) = users.open.get_mut(r) else {
                    continue;
                };
                *n -= 1;
                if *n == 0 {
                    users.open.remove(r);
                    users.closed.insert(r.clone());
                }
            }
        }
        // All waiting happens on the pool's thread, never on the window's.
        if let Some(pool) = pool() {
            end_closed(pool);
        }
    }
}

/// Stops the servers of every project that was open and is not any more. What it ends is settled
/// here, so a question asked after the close is not taken for one from before it.
fn end_closed(pool: &'static Pool) {
    let places: Vec<_> = lock(&pool.servers)
        .iter()
        .map(|(key, slot)| (key.clone(), Arc::clone(slot)))
        .collect();
    for (key, slot) in places {
        let users = lock(&USERS);
        if users.left(&key.0) {
            // Under the lock: a window that opens the project from here on starts afresh.
            slot.ends.send_replace(());
            pool.handle.spawn(end_place(pool, key, slot));
        }
    }
}

/// Stops the server in `slot` unless the project was opened again meanwhile, and forgets the
/// place when nobody waits for it.
async fn end_place(pool: &'static Pool, key: (PathBuf, PathBuf), slot: Slot) {
    let mut server = slot.server.lock().await;
    if !lock(&USERS).left(&key.0) {
        return;
    }
    if let Some(s) = server.take() {
        s.client
            .stop(crate::lsp::SHUTDOWN_ANSWER, crate::lsp::EXIT_WAIT)
            .await;
    }
    drop(server);
    let mut servers = lock(&pool.servers);
    // Two: the map's and ours. New ones are only made under this lock.
    if servers
        .get(&key)
        .is_some_and(|s| Arc::ptr_eq(s, &slot) && Arc::strong_count(s) == 2)
    {
        servers.remove(&key);
    }
}

/// Follows a server that was started for a project nobody has open (a question a window left
/// behind, or an agent's) and stops it once nothing has asked it for [`IDLE`].
async fn end_when_idle(pool: &'static Pool, key: (PathBuf, PathBuf), slot: Slot) {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if !lock(&USERS).left(&key.0) {
            break;
        }
        // Locked: it starts or ends right now.
        let Ok(server) = slot.server.try_lock() else {
            continue;
        };
        let Some(s) = server.as_ref() else { break };
        // A question under way holds the server; the time counts from its end.
        if Arc::strong_count(s) > 1 {
            *lock(&slot.asked) = std::time::Instant::now();
        } else if lock(&slot.asked).elapsed() >= IDLE {
            drop(server);
            end_place(pool, key, Arc::clone(&slot)).await;
            break;
        }
    }
    slot.watched.store(false, Ordering::SeqCst);
}

fn project_closed() -> LspError {
    LspError::Closed("the project was closed".into())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

    use super::{Notification, Server, diagnostics_since};
    use crate::LanguageId;

    /// A pooled server whose other end is a script: it notes every message, and answers a
    /// question for problems five seconds later with one named after the text it had then.
    fn scripted(capabilities: Value, safe: bool) -> (Arc<Server>, Arc<Mutex<Vec<Value>>>) {
        let (client_out, mut server_in) = duplex(1 << 16);
        let (server_out, client_in) = duplex(1 << 16);
        let client =
            crate::lsp::LspClient::new(client_in, client_out, None::<tokio::io::DuplexStream>);
        let rust = &crate::servers::candidates(LanguageId::Rust)[0];
        let server = Arc::new(Server::new(client, capabilities, rust, safe));
        super::ask_for_problems(&server);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let notes = Arc::clone(&heard);
        let out = Arc::new(tokio::sync::Mutex::new(server_out));
        tokio::spawn(async move {
            let mut text = Value::Null;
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
                match m["method"].as_str() {
                    Some("textDocument/didOpen") => {
                        text = m["params"]["textDocument"]["text"].clone();
                    }
                    Some("textDocument/didChange") => {
                        text = m["params"]["contentChanges"][0]["text"].clone();
                    }
                    Some("textDocument/diagnostic") => {
                        let answer = json!({"jsonrpc": "2.0", "id": m["id"], "result":
                            {"kind": "full", "items": [{"message": text}]}})
                        .to_string();
                        let out = Arc::clone(&out);
                        tokio::spawn(async move {
                            tokio::time::sleep(Duration::from_secs(5)).await;
                            let framed =
                                format!("Content-Length: {}\r\n\r\n{answer}", answer.len());
                            let _ = out.lock().await.write_all(framed.as_bytes()).await;
                        });
                    }
                    _ => {}
                }
                notes.lock().unwrap().push(m);
            }
        });
        (server, heard)
    }

    async fn send(server: &Server, uri: &str, text: &str) {
        let (text, wait) = (text.to_owned(), Duration::from_secs(1));
        server
            .sync(uri, LanguageId::Rust, || Some(text), wait)
            .await
            .unwrap();
    }

    fn publish(server: &Server, uri: &str, version: Option<i64>, messages: &[&str]) {
        let list: Vec<Value> = messages.iter().map(|m| json!({"message": m})).collect();
        let mut params = json!({"uri": uri, "diagnostics": list});
        if let Some(version) = version {
            params["version"] = json!(version);
        }
        server.take(Notification {
            method: "textDocument/publishDiagnostics".into(),
            params,
        });
    }

    /// What the editor of `file` is given.
    fn shown(file: &Path) -> Option<Vec<String>> {
        let (_, all) = diagnostics_since(0);
        let (_, found) = all.into_iter().find(|(p, _)| p == file)?;
        Some(found.into_iter().map(|d| d.message).collect())
    }

    fn document(name: &str) -> (PathBuf, String) {
        let file = std::env::temp_dir().join(name);
        let uri = crate::lsp::file_uri(&file);
        (crate::insight::uri_to_path(&uri).unwrap(), uri)
    }

    fn heard(messages: &Mutex<Vec<Value>>, method: &str) -> usize {
        let messages = messages.lock().unwrap();
        messages.iter().filter(|m| m["method"] == method).count()
    }

    /// SPEC-0042 AK-57 (v32, behaviour 51): errors published a minute after an empty list for the
    /// same text reach the editor; a list for an older text adds nothing and only removes.
    #[tokio::test(start_paused = true)]
    async fn a_late_list_for_the_current_text_reaches_the_editor() {
        let (server, _) = scripted(json!({}), false);
        let (file, uri) = document("ferris-idea-late-list.rs");
        send(&server, &uri, "one").await;
        publish(&server, &uri, Some(1), &[]);
        assert_eq!(shown(&file).unwrap(), [""; 0]);
        tokio::time::sleep(Duration::from_secs(60)).await;
        publish(&server, &uri, Some(1), &["type", "module"]);
        assert_eq!(shown(&file).unwrap(), ["type", "module"]);

        send(&server, &uri, "two").await;
        publish(&server, &uri, Some(1), &["old", "module"]);
        assert_eq!(shown(&file).unwrap(), ["module"], "nothing old is added");
        publish(&server, &uri, Some(1), &[]);
        assert_eq!(shown(&file).unwrap(), [""; 0], "what is gone is gone");
        publish(&server, &uri, None, &["unversioned"]);
        assert_eq!(shown(&file).unwrap(), ["unversioned"]);
    }

    /// SPEC-0090 AK-10 (v5, behaviour 4a): the text the server has, brought again by the editor,
    /// gives its problems as an update of their own; nothing before the server has spoken about it.
    #[tokio::test(start_paused = true)]
    async fn a_text_put_back_has_its_problems_again() {
        let (server, messages) = scripted(json!({}), false);
        let (file, uri) = document("ferris-idea-put-back.rs");
        // Other tests publish too: only this file's updates count.
        let updated = |since: &mut u64| {
            let (now, changed) = diagnostics_since(*since);
            *since = now;
            let (_, found) = changed.into_iter().find(|(p, _)| *p == file)?;
            Some(found.into_iter().map(|d| d.message).collect::<Vec<_>>())
        };
        let mut seen = 0;
        send(&server, &uri, "Main").await;
        publish(&server, &uri, None, &["wrong name"]);
        assert_eq!(updated(&mut seen).unwrap(), ["wrong name"]);
        send(&server, &uri, "Main").await;
        assert_eq!(updated(&mut seen), None, "a question is no update");
        server.show_again(&uri).await;
        assert_eq!(updated(&mut seen).unwrap(), ["wrong name"]);

        send(&server, &uri, "test").await;
        server.show_again(&uri).await;
        assert_eq!(updated(&mut seen), None, "the list is about `Main`");
        publish(&server, &uri, None, &[]);
        server.show_again(&uri).await;
        assert_eq!(updated(&mut seen).unwrap(), [""; 0]);
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(heard(&messages, "textDocument/didChange"), 1);
    }

    /// SPEC-0042 AK-58 (v32, behaviour 51): a server that publishes only empty lists is asked for
    /// the problems; the answer about a text changed meanwhile is never shown.
    #[tokio::test(start_paused = true)]
    async fn problems_handed_out_on_request_reach_the_editor() {
        let (server, messages) = scripted(json!({"diagnosticProvider": {}}), false);
        let (file, uri) = document("ferris-idea-on-request.rs");
        for text in ["a", "ab", "abc"] {
            send(&server, &uri, text).await;
            publish(&server, &uri, None, &[]);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(heard(&messages, "textDocument/diagnostic"), 1, "typed on");
        send(&server, &uri, "newest").await;
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let now = shown(&file).unwrap();
            assert!(now.is_empty() || now == ["newest"], "{now:?}");
        }
        tokio::time::sleep(Duration::from_secs(20)).await;
        assert_eq!(shown(&file).unwrap(), ["newest"]);
        assert_eq!(heard(&messages, "textDocument/diagnostic"), 2, "then rest");
    }

    /// SPEC-0042 AK-58 (v32, behaviour 50): a saved open file is told to a server that asked for
    /// it, with the text when it wants it; not in safe mode, not for a file that is not open.
    #[tokio::test(start_paused = true)]
    async fn a_saved_file_is_told_as_saved() {
        let with_text = json!({"textDocumentSync": {"save": {"includeText": true}}});
        for (capabilities, safe, told) in [
            (json!({"textDocumentSync": {"save": true}}), false, 1),
            (with_text.clone(), false, 1),
            (with_text, true, 0),
            (json!({"textDocumentSync": 1}), false, 0),
        ] {
            let includes = capabilities["textDocumentSync"]["save"].is_object();
            let (server, messages) = scripted(capabilities, safe);
            let (_, uri) = document("ferris-idea-saved.rs");
            server.saved(&uri).await;
            send(&server, &uri, "text").await;
            server.saved(&uri).await;
            tokio::time::sleep(Duration::from_secs(1)).await;
            assert_eq!(heard(&messages, "textDocument/didSave"), told);
            if told == 1 {
                let last = messages.lock().unwrap().last().unwrap().clone();
                let text = if includes { json!("text") } else { Value::Null };
                assert_eq!(last["params"]["text"], text);
            }
        }
    }

    /// SPEC-0042/AK-28: the diagnostics of a server that checks in the background are complete
    /// when its check has ended, or when none began in time.
    #[test]
    fn background_checks_settle() {
        use super::{CHECK_START, Checks};
        use serde_json::json;
        let now = std::time::Instant::now();
        let mut checks = Checks::default();
        assert!(!checks.settled(now), "not ready yet");
        checks.ready_at = Some(now);
        assert!(!checks.settled(now), "a check may still begin");
        assert!(checks.settled(now + CHECK_START), "none began in time");
        let token = "rust-analyzer/flycheck/0";
        checks.take(&json!({"token": token, "value": {"kind": "begin", "title": "cargo check"}}));
        assert!(!checks.settled(now + CHECK_START), "a check runs");
        // Other work of the server does not count.
        checks.take(&json!({"token": "rustAnalyzer/Indexing", "value": {"kind": "end"}}));
        assert!(!checks.settled(now + CHECK_START));
        checks.take(&json!({"token": token, "value": {"kind": "end"}}));
        assert!(checks.settled(now), "the check has ended");
    }

    /// SPEC-0095 v10 AK-17: loading work announced with `$/progress` counts until its end; a
    /// check on a loaded project does not; without the pool no server is loading.
    #[test]
    fn progress_that_loads_the_project_is_followed_to_its_end() {
        use serde_json::json;
        let mut work = std::collections::HashSet::new();
        let progress =
            |token: &str, value: serde_json::Value| json!({"token": token, "value": value});
        super::track_loading(
            &mut work,
            &progress("a", json!({"kind": "begin", "title": "Loading packages"})),
        );
        super::track_loading(
            &mut work,
            &progress("b", json!({"kind": "begin", "title": "cargo check"})),
        );
        super::track_loading(
            &mut work,
            &progress("a", json!({"kind": "report", "message": "3/7"})),
        );
        assert_eq!(work.len(), 1);
        super::track_loading(&mut work, &progress("b", json!({"kind": "end"})));
        assert_eq!(work.len(), 1);
        super::track_loading(&mut work, &progress("a", json!({"kind": "end"})));
        assert!(work.is_empty());
        for title in [
            "Indexing",
            "Importing Maven project(s)",
            "Initializing JS/TS language features",
            "Setting up workspace",
        ] {
            assert!(crate::lsp::loads_project(title), "{title}");
        }
        for title in ["cargo check", "Building", "Formatting"] {
            assert!(!crate::lsp::loads_project(title), "{title}");
        }
    }

    // Hand test 201: a move is announced as a rename and as a delete plus a create.
    #[test]
    fn a_move_is_a_rename_and_a_watched_delete_and_create() {
        let [(rename, r), (watched, w)] = super::moved_notifications(
            std::path::Path::new("/p/src/com/acme/A.java"),
            std::path::Path::new("/p/src/com/acme/util/A.java"),
        );
        assert_eq!(rename, "workspace/didRenameFiles");
        assert_eq!(r["files"][0]["oldUri"], "file:///p/src/com/acme/A.java");
        assert_eq!(
            r["files"][0]["newUri"],
            "file:///p/src/com/acme/util/A.java"
        );
        assert_eq!(watched, "workspace/didChangeWatchedFiles");
        assert_eq!(w["changes"][0]["type"], 3);
        assert_eq!(w["changes"][1]["uri"], "file:///p/src/com/acme/util/A.java");
        assert_eq!(w["changes"][1]["type"], 1);
    }
}
