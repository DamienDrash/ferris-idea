//! `lsp.*` (`SPEC-0318` behaviours 7–12): the host's language servers (the pool of `SPEC-0090`)
//! on the backend's documents. The backend keeps every server's copy of a document in step with
//! the registry, so the window never sends text to a server; answers come as Ferris IDEA's parsed
//! results with relative paths.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_languages::insight::{self, LocationKind, Range};
use ferris_idea_languages::lsp::LspError;
use ferris_idea_languages::{LanguageId, actions, occurrences, pool, rename, semantic};
use ferris_idea_session::backend::{Proposed, SessionHandle};
use ferris_idea_session::{Backend, Call, ErrorCode, Op, Right, RpcError};
use serde_json::{Value, json};

use crate::paths::{DocCtx, char_offset, doc_ctx, relative};
use crate::{HostOptions, add, backend_of, block_on, internal, invalid, number, text};

/// How long a question waits for its server (the first start included).
const WAIT: Duration = Duration::from_secs(30);

/// How soon a document change reaches its server.
const FOLLOW: Duration = Duration::from_millis(150);

fn lsp_error(e: LspError) -> RpcError {
    let text = e.to_string();
    if matches!(e, LspError::NoServer(_)) {
        RpcError::new(ErrorCode::Unavailable, text)
            .hint("no language server for this file is installed on the host")
    } else {
        RpcError::new(ErrorCode::Internal, text)
    }
}

/// The answer to `question` about the document `c`. A session without a right that runs programs is
/// answered by a server that already runs and starts none (behaviour 48).
fn ask<T>(
    call: &Call,
    c: &DocCtx,
    question: impl Future<Output = Result<T, LspError>>,
) -> Result<T, RpcError> {
    if crate::may_start_programs(call) {
        return block_on(question)?.map_err(lsp_error);
    }
    block_on(pool::only_running(&c.root, &c.file, question))?.map_err(|e| match e {
        LspError::Refused(why) => RpcError::new(ErrorCode::Unavailable, why)
            .hint("it answers once someone who may run programs has opened such a file"),
        e => lsp_error(e),
    })
}

fn range_of(v: &Value) -> Result<Range, RpcError> {
    let n = |k: &str| {
        v[k].as_u64()
            .ok_or_else(|| invalid(format!("`range.{k}` is missing")))
    };
    Ok(Range {
        start_line: n("start_line")?,
        start_character: n("start_character")?,
        end_line: n("end_line")?,
        end_character: n("end_character")?,
    })
}

fn position(call: &Call) -> Result<(u64, u64), RpcError> {
    Ok((
        number(&call.params, "line")?,
        number(&call.params, "character")?,
    ))
}

fn ctx(call: &Call) -> Result<(Backend, DocCtx), RpcError> {
    let b = backend_of(call)?;
    let c = doc_ctx(&b, &call.params, true)?;
    Ok((b, c))
}

/// Binds `lsp.*` and, with language servers on, starts following the documents.
pub fn bind(backend: &Backend, options: &HostOptions) {
    if options.language_servers {
        pool::enable();
        follow(backend, options);
        // Files changed on the host's disk reach its language servers (SPEC-0042 v11
        // behaviour 20), from the backend's own watcher.
        backend.on_disk_changes(Box::new(pool::disk_changes));
    }
    add(backend, "lsp", "lsp.status", Right::View, false, |call| {
        let root = backend_of(call)?.root().unwrap_or_default();
        // Languages and the program each would use; no host paths (behaviour 3).
        let servers: Vec<Value> = ferris_idea_languages::servers::overview_for(&root)
            .into_iter()
            .map(|l| json!({ "language": l.language, "program": l.selected }))
            .collect();
        Ok(json!({
            "servers": servers,
            "running": pool::running(),
            "safe_mode": !ferris_idea_core::trust::allows_project_code(&root),
        }))
    });
    add(
        backend,
        "lsp",
        "lsp.diagnostics",
        Right::View,
        false,
        |call| {
            let b = backend_of(call)?;
            let c = doc_ctx(&b, &call.params, false)?;
            // The server gets the backend's text first; the newest publication is the answer, later
            // ones arrive as notifications.
            let text = match &c.text {
                Some(t) => t.clone(),
                None => std::fs::read_to_string(&c.file).map_err(internal)?,
            };
            ask(call, &c, pool::sync_text(&c.root, &c.file, &text))?;
            let items = pool::diagnostics_since(0)
                .1
                .into_iter()
                .find(|(p, _)| p == &c.file)
                .map(|(_, d)| d)
                .unwrap_or_default();
            Ok(json!({ "doc": c.doc, "revision": c.revision, "items": items }))
        },
    );
    add(backend, "lsp", "lsp.inspect", Right::View, false, |call| {
        let b = backend_of(call)?;
        let c = doc_ctx(&b, &call.params, true)?;
        let text = c.text.clone().unwrap_or_default();
        let findings = ferris_idea_languages::inspections::inspect_text(&c.file, &text);
        let items: Vec<Value> = findings
            .iter()
            .map(|f| {
                let (sl, sc) = line_col(&text, f.start);
                let (el, ec) = line_col(&text, f.end);
                json!({
                    "id": f.id, "level": format!("{:?}", f.level).to_lowercase(),
                    "message": f.message, "start_line": sl, "start_character": sc,
                    "end_line": el, "end_character": ec,
                })
            })
            .collect();
        Ok(json!({ "doc": c.doc, "revision": c.revision, "items": items }))
    });
    add(backend, "lsp", "lsp.complete", Right::View, false, |call| {
        let (_, c) = ctx(call)?;
        let (line, ch) = position(call)?;
        let limit = call.params["limit"].as_u64().unwrap_or(200) as usize;
        let items = ask(
            call,
            &c,
            insight::complete_in(&c.root, &c.file, c.text.as_deref(), line, ch, limit, WAIT),
        )?;
        Ok(json!({ "revision": c.revision, "items": items }))
    });
    // The usages of the symbol at a position in the document (SPEC-0295 behaviours 2, 3, 11).
    add(
        backend,
        "lsp",
        "lsp.highlights",
        Right::View,
        false,
        |call| {
            let (_, c) = ctx(call)?;
            let (line, ch) = position(call)?;
            let h = ask(
                call,
                &c,
                occurrences::document_highlights_in(
                    &c.root,
                    &c.file,
                    c.text.as_deref(),
                    line,
                    ch,
                    WAIT,
                    None,
                    true,
                ),
            )?;
            let (state, program, items) = match h {
                occurrences::Highlights::Found(items) => ("found", None, items),
                occurrences::Highlights::NotOffered(p) => ("not_offered", Some(p), Vec::new()),
                occurrences::Highlights::NotReady(p) => ("not_ready", Some(p), Vec::new()),
                occurrences::Highlights::TooLarge => ("too_large", None, Vec::new()),
            };
            Ok(
                json!({ "revision": c.revision, "state": state, "program": program, "items": items }),
            )
        },
    );
    add(backend, "lsp", "lsp.hover", Right::View, false, |call| {
        let (_, c) = ctx(call)?;
        let (line, ch) = position(call)?;
        let h = ask(
            call,
            &c,
            insight::hover_in(&c.root, &c.file, c.text.as_deref(), line, ch, WAIT),
        )?;
        Ok(json!({ "revision": c.revision, "hover": h }))
    });
    add(
        backend,
        "lsp",
        "lsp.signature",
        Right::View,
        false,
        |call| {
            let (_, c) = ctx(call)?;
            let (line, ch) = position(call)?;
            let s = ask(
                call,
                &c,
                insight::signature_help_in(&c.root, &c.file, c.text.as_deref(), line, ch, WAIT),
            )?;
            Ok(json!({ "revision": c.revision, "signature": s }))
        },
    );
    add(
        backend,
        "lsp",
        "lsp.locations",
        Right::View,
        false,
        |call| {
            let (_, c) = ctx(call)?;
            let (line, ch) = position(call)?;
            let kind = match call.params["kind"].as_str().unwrap_or("definition") {
                "definition" => LocationKind::Definition,
                "references" => LocationKind::References,
                "type_definition" => LocationKind::TypeDefinition,
                "implementation" => LocationKind::Implementation,
                other => return Err(invalid(format!("unknown kind {other:?}"))),
            };
            let found = ask(
                call,
                &c,
                insight::found_in(&c.root, &c.file, c.text.as_deref(), line, ch, kind, WAIT),
            )?;
            Ok(locations_json(&c.root, c.revision, &found))
        },
    );
    add(backend, "lsp", "lsp.symbols", Right::View, false, |call| {
        let b = backend_of(call)?;
        let c = doc_ctx(&b, &call.params, false)?;
        let symbols = ask(
            call,
            &c,
            insight::symbols_in(&c.root, &c.file, c.text.as_deref(), WAIT),
        )?;
        // An inherited member's file is a host path; it goes out as a relative path or not at all.
        let list: Vec<Value> = symbols
            .iter()
            .map(|s| {
                let mut v = serde_json::to_value(s).unwrap_or(Value::Null);
                if let Some(p) = &s.path {
                    v["path"] = relative(&c.root, p).map_or(Value::Null, Value::String);
                }
                v
            })
            .collect();
        Ok(json!({ "revision": c.revision, "symbols": list }))
    });
    add(backend, "lsp", "lsp.semantic", Right::View, false, |call| {
        let (_, c) = ctx(call)?;
        let tokens = ask(
            call,
            &c,
            semantic::semantic_tokens_in(&c.root, &c.file, c.text.as_deref(), WAIT),
        )?;
        Ok(json!({ "revision": c.revision, "tokens": tokens }))
    });
    add(
        backend,
        "lsp",
        "lsp.code_actions",
        Right::View,
        false,
        |call| {
            let (_, c) = ctx(call)?;
            let range = range_of(&call.params["range"])?;
            let list = ask(
                call,
                &c,
                actions::code_actions_in(&c.root, &c.file, c.text.as_deref(), &range, WAIT),
            )?;
            Ok(json!({ "revision": c.revision, "actions": list }))
        },
    );
    add(
        backend,
        "lsp",
        "lsp.apply_action",
        Right::View,
        true,
        |call| {
            let (b, c) = ctx(call)?;
            let range = range_of(&call.params["range"])?;
            let title = text(&call.params, "title")?;
            let files = ask(
                call,
                &c,
                actions::plan_code_action_in(
                    &c.root,
                    &c.file,
                    c.text.as_deref(),
                    &range,
                    title,
                    WAIT,
                ),
            )?;
            let apply = call.params["apply"].as_bool() == Some(true);
            if apply && !session_may_edit(call) {
                return Err(not_granted_edit());
            }
            let planned = plan_json(&c.root, &files)?;
            if !apply {
                return Ok(json!({ "files": planned, "applied": false }));
            }
            let mut out = json!({ "files": planned, "applied": true });
            apply_files(&b, &call.session, &c.root, &files)?.tell(&mut out);
            Ok(out)
        },
    );
    add(backend, "lsp", "lsp.rename", Right::View, true, |call| {
        let (b, c) = ctx(call)?;
        let (line, ch) = position(call)?;
        let new_name = text(&call.params, "new_name")?;
        let plan = ask(
            call,
            &c,
            rename::plan_rename_in(
                &c.root,
                &c.file,
                c.text.as_deref(),
                line,
                ch,
                new_name,
                WAIT,
            ),
        )?;
        let apply = call.params["apply"].as_bool() == Some(true);
        if apply && !session_may_edit(call) {
            return Err(not_granted_edit());
        }
        let planned = plan_json(&c.root, &plan.files)?;
        let mut out = json!({
            "old_name": plan.old_name, "new_name": plan.new_name, "files": planned,
            "applied": false,
        });
        if apply {
            apply_files(&b, &call.session, &c.root, &plan.files)?.tell(&mut out);
            out["applied"] = json!(true);
        }
        Ok(out)
    });
}

/// Whether the calling session may change documents (`apply: true` needs `edit`).
fn session_may_edit(call: &Call) -> bool {
    call.rights.contains(&Right::Edit)
}

fn not_granted_edit() -> RpcError {
    RpcError::new(
        ErrorCode::NotGranted,
        "not granted: applying edits needs the right `edit`",
    )
    .hint("this session was opened without that right")
}

/// 0-based line and character (Unicode scalars) of byte offset `at`.
pub(crate) fn line_col(text: &str, at: usize) -> (usize, usize) {
    let at = at.min(text.len());
    let before = &text[..at];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[start..].chars().count())
}

fn locations_json(root: &Path, revision: Option<u64>, found: &insight::Found) -> Value {
    let mut locations = Vec::new();
    let mut outside: Vec<String> = found.outside.clone();
    for l in &found.locations {
        match relative(root, &l.path) {
            Some(doc) => locations.push(json!({ "doc": doc, "range": l.range })),
            None => outside.push(crate::paths::outside_name(&l.path)),
        }
    }
    json!({ "revision": revision, "locations": locations, "outside": outside })
}

/// Files of a plan as relative paths with their edit counts; a file outside the project refuses
/// the whole plan (behaviour 12, SEC-14).
fn plan_json(root: &Path, files: &[rename::FileEdits]) -> Result<Vec<Value>, RpcError> {
    files
        .iter()
        .map(|f| {
            let doc = relative(root, &f.path).ok_or_else(|| {
                invalid(format!(
                    "the change touches {}; nothing was changed",
                    crate::paths::outside_name(&f.path)
                ))
            })?;
            Ok(json!({ "doc": doc, "edits": f.edits.len() }))
        })
        .collect()
}

/// The edits of one file as document operations on `text` (sorted, checked against the old
/// text).
fn ops_of(text: &str, edits: &[rename::Edit]) -> Result<Vec<Op>, RpcError> {
    let mut ops = Vec::new();
    for e in edits {
        let a = char_offset(text, e.range.start_line, e.range.start_character);
        let z = char_offset(text, e.range.end_line, e.range.end_character);
        let (Some(a), Some(z)) = (a, z) else {
            return Err(RpcError::new(
                ErrorCode::Conflict,
                "an edit lies outside the document",
            ));
        };
        let old: String = text.chars().skip(a).take(z.saturating_sub(a)).collect();
        if old != e.old_text {
            return Err(RpcError::new(
                ErrorCode::Conflict,
                "the document changed since the plan; nothing was changed",
            )
            .hint("ask again"));
        }
        ops.push(Op {
            at: a,
            delete: z - a,
            insert: e.new_text.clone(),
        });
    }
    ops.sort_by_key(|o| o.at);
    if ops.windows(2).any(|w| w[0].at + w[0].delete > w[1].at) {
        return Err(RpcError::new(ErrorCode::Conflict, "overlapping edits"));
    }
    Ok(ops)
}

/// What [`apply_files`] did.
#[derive(Debug)]
pub(crate) struct Applied {
    /// The files it changed.
    changed: Vec<String>,
    /// The group of the change in a project room, by which its person takes back exactly this one
    /// (`SPEC-0323` v29 behaviour 115).
    group: Option<u64>,
}

impl Applied {
    /// Adds it to the answer of a call.
    fn tell(self, out: &mut Value) {
        out["changed"] = json!(self.changed);
        if let Some(group) = self.group {
            out["group"] = json!(group);
        }
    }
}

/// Carries out `files` for `session`; everything is checked first. In a project room they are one
/// change of its person (`SPEC-0323` v26 behaviour 4). In a workspace the open documents are the
/// server's: it changes them, in its room as one change of that person, or nothing changes
/// (`SPEC-0386` behaviour 65). Otherwise open documents take an edit of the server's. Files nobody has
/// open are then written through a temporary file (mode kept, local history).
pub(crate) fn apply_files(
    backend: &Backend,
    session: &SessionHandle,
    root: &Path,
    files: &[rename::FileEdits],
) -> Result<Applied, RpcError> {
    plan_json(root, files)?;
    let docs: Vec<String> = files
        .iter()
        .map(|f| relative(root, &f.path).unwrap_or_default())
        .collect();
    let ops = |i: usize, text: &str| ops_of(text, &files[i].edits);
    // The backend in a workspace has no room of its own: there the server's room is asked below.
    let done = backend.apply_for_person(session.client(), &docs, ops)?;
    if done.is_some() {
        return Ok(Applied {
            changed: docs,
            group: done,
        });
    }
    let mut asked = Vec::new();
    enum Step {
        Doc(String, Vec<Op>),
        File(PathBuf, String, String),
    }
    let mut steps = Vec::new();
    for f in files {
        let doc = relative(root, &f.path).unwrap_or_default();
        match backend.document(&doc) {
            Some(d) if backend.is_mirrored(&doc) => asked.push(Proposed {
                ops: ops_of(&d.text, &f.edits)?,
                base: d.revision,
                doc,
                save: false,
            }),
            Some(d) => steps.push(Step::Doc(doc, ops_of(&d.text, &f.edits)?)),
            None => {
                let path = crate::resolve(root, &doc)?;
                let old = std::fs::read_to_string(&path).map_err(internal)?;
                let new = rename::apply_edits(&old, &f.edits)
                    .map_err(|e| RpcError::new(ErrorCode::Conflict, e))?;
                steps.push(Step::File(path, doc, new));
            }
        }
    }
    if !asked.is_empty() {
        backend.propose(session, &asked)?;
    }
    let mut changed: Vec<String> = asked.into_iter().map(|p| p.doc).collect();
    for s in steps {
        match s {
            Step::Doc(doc, ops) => {
                backend.host_edit(&doc, "lsp", &ops)?;
                changed.push(doc);
            }
            Step::File(path, doc, text) => {
                write_keeping_mode(&path, &text).map_err(internal)?;
                if let Ok(mut h) = ferris_idea_core::LocalHistory::open(root) {
                    let _ = h.record(&doc);
                }
                changed.push(doc);
            }
        }
    }
    Ok(Applied {
        changed,
        group: None,
    })
}

fn write_keeping_mode(path: &Path, text: &str) -> std::io::Result<()> {
    let mode = std::fs::metadata(path).map(|m| m.permissions()).ok();
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".ferris-idea-{}", std::process::id()));
    let tmp = path.with_file_name(name);
    let r = std::fs::write(&tmp, text)
        .and_then(|()| match &mode {
            Some(m) => std::fs::set_permissions(&tmp, m.clone()),
            None => Ok(()),
        })
        .and_then(|()| std::fs::rename(&tmp, path));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Keeps the servers' copies of the open documents in step with the registry and sends every
/// publication of diagnostics to the clients that have the document open (behaviours 7, 8).
fn follow(backend: &Backend, options: &HostOptions) {
    let weak = backend.downgrade();
    // While nothing is open only the first document is waited for.
    let quiet = if options.rest > 0 {
        options.poll.max(FOLLOW)
    } else {
        FOLLOW
    };
    std::thread::Builder::new()
        .name("host-lsp-follow".into())
        .spawn(move || {
            // The revision each server has, and whether it was sent for someone who may start one.
            // A document that was closed and opened again begins at revision 1 with another text, so
            // the opening counts too.
            let mut synced: HashMap<String, ((u64, u64), bool)> = HashMap::new();
            let mut since = 0;
            // The document to send, and whether it may start a server; without one the file is closed.
            type Open = (String, bool);
            let (tx, rx) = std::sync::mpsc::channel::<(PathBuf, PathBuf, Option<Open>)>();
            let alive = weak.clone();
            // Server starts can take seconds; they happen on a thread of their own.
            std::thread::spawn(move || {
                while let Ok((root, file, open)) = rx.recv() {
                    // What the ended backend left in the queue starts nothing.
                    if alive.upgrade().is_none() {
                        break;
                    }
                    let _ = block_on(async {
                        let Some((doc, starts)) = open else {
                            return pool::close_text(&file).await;
                        };
                        // Its text when it goes out: this waits for the diagnostics of the one before.
                        let now = alive.clone();
                        let text = move || Some(now.upgrade()?.document(&doc)?.text);
                        let sync = pool::sync_newest(&root, &file, text);
                        let _ = if starts {
                            sync.await
                        } else {
                            pool::only_running(&root, &file, sync).await
                        };
                    });
                }
            });
            // While the backend lives its project is open: its servers stay, and end with it
            // (`SPEC-0090` v4 behaviour 8).
            let mut in_use: Option<(PathBuf, pool::ProjectUse)> = None;
            loop {
                std::thread::sleep(if synced.is_empty() { quiet } else { FOLLOW });
                let Some(b) = weak.upgrade() else { break };
                let Some(root) = b.root() else { continue };
                if in_use.as_ref().is_none_or(|(r, _)| *r != root) {
                    in_use = Some((root.clone(), pool::use_project(&root)));
                }
                let states = b.open_states();
                let open: HashSet<String> = states.iter().map(|s| s.doc.clone()).collect();
                for (doc, rev) in states.into_iter().map(|s| (s.doc, (s.opened, s.revision))) {
                    // A document open only for sessions that may not start programs starts no
                    // server; it follows one that runs (behaviour 48).
                    let starts = b.open_with(&doc, &crate::PROGRAM_RIGHTS);
                    if synced
                        .get(&doc)
                        .is_some_and(|(r, started)| *r == rev && (*started || !starts))
                    {
                        continue;
                    }
                    let file = root.join(&doc);
                    if LanguageId::detect(&file).is_none() {
                        synced.insert(doc, (rev, true));
                        continue;
                    }
                    if !starts && !pool::serves(&root, &file) {
                        continue;
                    }
                    let _ = tx.send((root.clone(), file, Some((doc.clone(), starts))));
                    synced.insert(doc, (rev, starts));
                }
                let gone: Vec<String> = synced
                    .keys()
                    .filter(|d| !open.contains(*d))
                    .cloned()
                    .collect();
                for doc in gone {
                    synced.remove(&doc);
                    let _ = tx.send((root.clone(), root.join(&doc), None));
                }
                let (now, changed) = pool::diagnostics_since(since);
                since = now;
                for (path, items) in changed {
                    let Some(doc) = relative(&root, &path) else {
                        continue;
                    };
                    if !open.contains(&doc) {
                        continue;
                    }
                    let revision = b.document(&doc).map(|d| d.revision);
                    b.notify_doc(
                        &doc,
                        "lsp.diagnostics",
                        json!({ "doc": doc, "revision": revision, "items": items }),
                    );
                }
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_session::room::{self, RoomConfig};
    use ferris_idea_session::{BackendConfig, ClientSession, Peer, in_process};

    /// SPEC-0323 v26 AK-76: a rename over an open and a closed file is one change of the person who
    /// asked for it, keeps what somebody typed since, and that person's undo takes back all of it.
    #[test]
    fn a_rename_in_a_room_is_one_change_of_its_person() {
        let dir = std::env::temp_dir().join(format!("idc-lsp-room-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("p")).unwrap();
        let dir = dir.canonicalize().unwrap();
        let root = dir.join("p");
        for (name, text) in [("a.rs", "old();\n"), ("b.rs", "use old;\n")] {
            std::fs::write(root.join(name), text).unwrap();
        }
        let b = Backend::new(BackendConfig {
            folder: Some(root.clone()),
            state_dir: Some(dir.join("state")),
            peer: "ssh:owner@10.0.0.9".into(),
            ..BackendConfig::default()
        });
        room::bind(&b, RoomConfig::default());
        let (tx, asking) = std::sync::mpsc::channel();
        let me = move |call: &ferris_idea_session::Call| {
            tx.send(call.session.clone()).unwrap();
            Ok(Value::Null)
        };
        b.register("lsp", "lsp.me", Right::View, std::sync::Arc::new(me));
        let open = |peer: Option<Peer>| {
            let (window, server) = in_process();
            let bb = b.clone();
            std::thread::spawn(move || match peer {
                Some(p) => bb.serve_as(server, p),
                None => bb.serve(server),
            });
            ClientSession::open(window, &root.display().to_string(), "t", "h", None).unwrap()
        };
        let own = open(None);
        own.call("room.create", json!({"name": "demo"})).unwrap();
        let link = own.call("room.share", json!({"role": "editor"})).unwrap()["link"].clone();
        let rita = open(Some(Peer {
            name: "device:rita:rita".into(),
            rights: Right::ALL.to_vec(),
        }));
        rita.call("room.join", json!({"link": link})).unwrap();
        rita.call("lsp.me", json!({})).unwrap();
        let by = asking.recv().unwrap();
        rita.call("doc.open", json!({"path": "a.rs"})).unwrap();
        let edit = |file: &str, at: u64, old: &str| rename::FileEdits {
            path: root.join(file),
            edits: vec![rename::Edit {
                range: insight::Range {
                    start_line: 0,
                    start_character: at,
                    end_line: 0,
                    end_character: at + 3,
                },
                old_text: old.into(),
                new_text: "new_name".into(),
            }],
        };
        let texts = || ["a.rs", "b.rs"].map(|f| b.open_for_room(f).unwrap().text);

        // One file changed since the plan: nothing changes anywhere.
        let stale = [edit("a.rs", 0, "old"), edit("b.rs", 4, "odd")];
        let e = apply_files(&b, &by, &root, &stale).unwrap_err();
        assert_eq!(e.code, ErrorCode::Conflict, "{e}");
        assert_eq!(texts(), ["old();\n", "use old;\n"]);

        let plan = [edit("a.rs", 0, "old"), edit("b.rs", 4, "old")];
        let done = apply_files(&b, &by, &root, &plan).unwrap();
        assert_eq!(done.changed, ["a.rs", "b.rs"]);
        assert_eq!(texts(), ["new_name();\n", "use new_name;\n"]);
        let all = own.call("room.since", json!({"seq": 0})).unwrap();
        let made: Vec<&Value> = all["entries"].as_array().unwrap().iter().collect();
        assert_eq!(made.len(), 2, "{all}");
        assert!(made.iter().all(|e| e["actor"] == "device:rita"), "{all}");
        assert_eq!(made[0]["group"], made[1]["group"], "one step");
        // The answer of the call names it (`SPEC-0323/AK-91`).
        let mut answer = json!({ "applied": true });
        let group = done.group;
        done.tell(&mut answer);
        assert_eq!(answer["group"], made[0]["group"], "{answer}");

        let typed = json!({"changes": [{"kind": "edit", "path": "a.rs",
            "ops": [{"at": 0, "insert": "// owner\n"}]}]});
        own.call("room.apply", typed).unwrap();
        rita.call("room.undo", json!({ "group": group })).unwrap();
        assert_eq!(texts(), ["// owner\nold();\n", "use old;\n"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
