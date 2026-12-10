//! The Tasks extension of MCP revision `2026-07-28` (`io.modelcontextprotocol/tasks`,
//! `SPEC-0221` v5 behaviours 16–20): a `tools/call` without a session that has not finished
//! after [`TASK_AFTER`] is answered with a task handle; the call goes on and the client polls
//! `tasks/get` or stops it with `tasks/cancel`.
//!
//! The store lives on the served project (one HTTP route; one stdio connection), not on the
//! per-request server, keeps tasks in memory only, binds each to the credential that started it
//! and is bounded in number ([`MAX_TASKS`]) and lifetime ([`TASK_LIFETIME`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use rmcp::ErrorData as McpError;
use rmcp::model::{CallToolResponse, DetailedTask, JsonObject, Task, TaskPayload, TaskStatus};
use rmcp::service::{RequestContext, RoleServer};
use sha2::Digest;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

/// How long a call runs before its answer becomes a task (behaviour 16).
pub(crate) const TASK_AFTER: Duration = Duration::from_secs(2);
/// How long a task lives from its creation (behaviour 18).
pub(crate) const TASK_LIFETIME: Duration = Duration::from_secs(60 * 60);
/// How long a task stopped at the end of its lifetime still reports `failed` (behaviour 18).
const EXPIRED_GRACE: Duration = Duration::from_secs(60);
/// Most tasks one project keeps (behaviour 18).
pub(crate) const MAX_TASKS: usize = 32;
/// The polling interval suggested to clients.
const POLL_INTERVAL_MS: u64 = 1000;

/// A running call: what the per-request server answers when it ends.
pub(crate) type RunningCall = JoinHandle<Result<CallToolResponse, McpError>>;

/// Whether a request may be answered with a task: a request without a session whose own `_meta`
/// declares the extension (behaviour 16). Sessions of earlier revisions never get one.
pub(crate) fn wanted(context: &RequestContext<RoleServer>) -> bool {
    context.meta.protocol_version().is_some()
        && context
            .meta
            .client_capabilities()
            .is_some_and(|c| c.supports_tasks())
}

/// The answer of a call that ended before it became a task.
pub(crate) fn joined(
    joined: Result<Result<CallToolResponse, McpError>, tokio::task::JoinError>,
) -> Result<CallToolResponse, McpError> {
    joined.unwrap_or_else(|e| {
        Err(McpError::internal_error(
            format!("the call ended abnormally: {e}"),
            None,
        ))
    })
}

/// Who started a task (behaviour 17): the SHA-256 of the `Authorization` header over HTTP (the
/// token was checked before the request reached MCP); over stdio the connection, whose store
/// holds only its own tasks.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Owner([u8; 32]);

impl Owner {
    pub(crate) fn of(context: &RequestContext<RoleServer>) -> Self {
        let credential = context
            .extensions
            .get::<hyper::http::request::Parts>()
            .and_then(|p| p.headers.get(hyper::header::AUTHORIZATION))
            .map(|v| v.as_bytes().to_vec())
            .unwrap_or_default();
        Self::from_credential(&credential)
    }

    pub(crate) fn from_credential(credential: &[u8]) -> Self {
        let mut hash = [0u8; 32];
        hash.copy_from_slice(&sha2::Sha256::digest(credential));
        Self(hash)
    }
}

struct Entry {
    owner: Owner,
    task: Task,
    terminal: Option<TaskPayload>,
    cancel: CancellationToken,
    cancel_requested: bool,
    expired: bool,
    /// On tokio's clock, the same clock as the lifetime timer of [`TaskStore::adopt`], so the
    /// sweep and the timer agree on a task's age (and tests can drive both on paused time).
    created: Instant,
}

/// The tasks of one served project.
pub(crate) struct TaskStore {
    /// Cancelled when the project is no longer served: every call of the store stops.
    root: CancellationToken,
    max: usize,
    lifetime: Duration,
    grace: Duration,
    entries: Mutex<HashMap<String, Entry>>,
}

impl TaskStore {
    pub(crate) fn new() -> Arc<Self> {
        Self::with_limits(MAX_TASKS, TASK_LIFETIME, EXPIRED_GRACE)
    }

    fn with_limits(max: usize, lifetime: Duration, grace: Duration) -> Arc<Self> {
        Arc::new(Self {
            root: CancellationToken::new(),
            max,
            lifetime,
            grace,
            entries: Mutex::default(),
        })
    }

    /// The token of a call that may become a task; [`Self::shutdown`] cancels it.
    pub(crate) fn call_token(&self) -> CancellationToken {
        self.root.child_token()
    }

    /// Stops every running call of the store (the project is no longer served, behaviour 18).
    pub(crate) fn shutdown(&self) {
        self.root.cancel();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Entry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Forgets tasks past their lifetime; one stopped at its end stays `failed` for the grace.
    fn sweep(&self, entries: &mut HashMap<String, Entry>) {
        let (lifetime, grace) = (self.lifetime, self.grace);
        entries.retain(|_, e| {
            let age = e.created.elapsed();
            e.terminal.is_none() || age < lifetime || (e.expired && age < lifetime + grace)
        });
    }

    /// Makes the running call a task of `owner` (behaviour 16). `Err` hands the call back when the
    /// store holds [`MAX_TASKS`] running tasks or no id could be drawn: it is answered directly.
    pub(crate) fn adopt(
        self: &Arc<Self>,
        owner: Owner,
        cancel: CancellationToken,
        call: RunningCall,
    ) -> Result<Task, RunningCall> {
        let Some(id) = new_id() else {
            return Err(call);
        };
        let mut entries = self.lock();
        self.sweep(&mut entries);
        if entries.len() >= self.max {
            let mut finished: Vec<(Instant, String)> = entries
                .iter()
                .filter(|(_, e)| e.terminal.is_some())
                .map(|(id, e)| (e.created, id.clone()))
                .collect();
            finished.sort();
            let surplus = entries.len() + 1 - self.max;
            for (_, id) in finished.into_iter().take(surplus) {
                entries.remove(&id);
            }
            if entries.len() >= self.max {
                return Err(call);
            }
        }
        let now = rmcp::task_manager::current_timestamp();
        let lifetime_ms = u64::try_from(self.lifetime.as_millis()).unwrap_or(u64::MAX);
        let task = Task::new(id.clone(), TaskStatus::Working, now.clone(), now)
            .with_ttl_ms(lifetime_ms)
            .with_poll_interval_ms(POLL_INTERVAL_MS);
        entries.insert(
            id.clone(),
            Entry {
                owner,
                task: task.clone(),
                terminal: None,
                cancel: cancel.clone(),
                cancel_requested: false,
                expired: false,
                created: Instant::now(),
            },
        );
        drop(entries);
        let store: Weak<Self> = Arc::downgrade(self);
        let lifetime = self.lifetime;
        tokio::spawn(async move {
            let mut call = call;
            let (ended, expired) = tokio::select! {
                ended = &mut call => (ended, false),
                () = tokio::time::sleep(lifetime) => {
                    cancel.cancel();
                    (call.await, true)
                }
            };
            if let Some(store) = store.upgrade() {
                store.finish(&id, ended, expired);
            }
        });
        Ok(task)
    }

    /// Records how the call of task `id` ended (behaviour 19).
    fn finish(
        &self,
        id: &str,
        ended: Result<Result<CallToolResponse, McpError>, tokio::task::JoinError>,
        expired: bool,
    ) {
        let mut entries = self.lock();
        let Some(entry) = entries.get_mut(id) else {
            return;
        };
        let payload = if expired {
            TaskPayload::Failed {
                error: object(&McpError::internal_error(
                    "expired: the task ran longer than its lifetime and was stopped",
                    None,
                )),
            }
        } else {
            match joined(ended) {
                Err(e) if entry.cancel_requested && e.message.starts_with("cancelled:") => {
                    TaskPayload::Cancelled
                }
                Err(e) => TaskPayload::Failed { error: object(&e) },
                Ok(CallToolResponse::Complete(result)) => TaskPayload::Completed {
                    result: object(&result),
                },
                Ok(_) => TaskPayload::Failed {
                    error: object(&McpError::internal_error(
                        "the call asked for input, which a task does not carry",
                        None,
                    )),
                },
            }
        };
        entry.task.status = payload.status();
        entry.task.last_updated_at = rmcp::task_manager::current_timestamp();
        entry.terminal = Some(payload);
        entry.expired = expired;
    }

    /// The task `id` of `owner`; any other, unknown or forgotten id is the same error, so a caller
    /// cannot learn that another caller's task exists (behaviour 17).
    fn entry<'a>(
        &self,
        entries: &'a mut HashMap<String, Entry>,
        owner: &Owner,
        id: &str,
    ) -> Result<&'a mut Entry, McpError> {
        self.sweep(entries);
        entries
            .get_mut(id)
            .filter(|e| e.owner == *owner)
            .ok_or_else(|| {
                McpError::invalid_params("unknown task: no such task, or it has expired", None)
            })
    }

    /// `tasks/get` (behaviour 19).
    pub(crate) fn get(&self, owner: &Owner, id: &str) -> Result<DetailedTask, McpError> {
        let mut entries = self.lock();
        let entry = self.entry(&mut entries, owner, id)?;
        let payload = entry.terminal.clone().unwrap_or(TaskPayload::Working);
        Ok(DetailedTask::new(entry.task.clone(), payload))
    }

    /// `tasks/update`: acknowledged; no tool asks for input inside a task (behaviour 19).
    pub(crate) fn update(&self, owner: &Owner, id: &str) -> Result<(), McpError> {
        let mut entries = self.lock();
        self.entry(&mut entries, owner, id).map(|_| ())
    }

    /// `tasks/cancel`: stops a running call as `notifications/cancelled` does (behaviour 20).
    pub(crate) fn cancel(&self, owner: &Owner, id: &str) -> Result<(), McpError> {
        let mut entries = self.lock();
        let entry = self.entry(&mut entries, owner, id)?;
        if entry.terminal.is_none() {
            entry.cancel_requested = true;
            entry.cancel.cancel();
        }
        Ok(())
    }
}

/// 32 bytes of the operating system's random generator as 64 hex digits (behaviour 17).
fn new_id() -> Option<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn object<T: serde::Serialize>(value: &T) -> JsonObject {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::Object(map)) => map,
        _ => JsonObject::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rmcp::model::{CallToolResult, ContentBlock};

    fn call(after: Duration, text: &'static str, cancel: CancellationToken) -> RunningCall {
        tokio::spawn(async move {
            tokio::select! {
                () = tokio::time::sleep(after) => Ok(CallToolResponse::Complete(
                    CallToolResult::success(vec![ContentBlock::text(text)]),
                )),
                () = cancel.cancelled() => Err(McpError::internal_error("cancelled: stopped", None)),
            }
        })
    }

    fn adopt(store: &Arc<TaskStore>, owner: &Owner, after: Duration) -> Option<Task> {
        let cancel = store.call_token();
        store
            .adopt(owner.clone(), cancel.clone(), call(after, "done", cancel))
            .ok()
    }

    async fn settled(store: &TaskStore, owner: &Owner, id: &str) -> DetailedTask {
        for _ in 0..200 {
            let t = store.get(owner, id).unwrap();
            if t.status().is_terminal() {
                return t;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("task {id} did not end");
    }

    /// SPEC-0221 v5 AK-13: a task belongs to the credential that started it.
    #[tokio::test]
    async fn a_task_is_unknown_to_another_credential() {
        let store = TaskStore::new();
        let (me, other) = (
            Owner::from_credential(b"Bearer a"),
            Owner::from_credential(b"Bearer b"),
        );
        let task = adopt(&store, &me, Duration::from_millis(20)).unwrap();
        assert_eq!(task.task_id.len(), 64);
        assert!(task.task_id.chars().all(|c| c.is_ascii_hexdigit()));
        let second = adopt(&store, &me, Duration::from_millis(20)).unwrap();
        assert_ne!(task.task_id, second.task_id);
        for result in [
            store.get(&other, &task.task_id).map(|_| ()),
            store.cancel(&other, &task.task_id),
            store.update(&other, &task.task_id),
        ] {
            let e = result.unwrap_err();
            assert_eq!(e.code, rmcp::model::ErrorCode::INVALID_PARAMS);
            assert_eq!(
                e.message,
                store.get(&me, "0000").unwrap_err().message,
                "a foreign task looks like an unknown one"
            );
        }
        let done = settled(&store, &me, &task.task_id).await;
        assert_eq!(done.status(), TaskStatus::Completed);
        match done.payload {
            TaskPayload::Completed { result } => {
                assert!(result["content"].to_string().contains("done"))
            }
            other => panic!("{other:?}"),
        }
    }

    /// SPEC-0221 v5 AK-13: a finished task makes room; running ones refuse a new task.
    #[tokio::test]
    async fn the_store_is_bounded() {
        let store = TaskStore::with_limits(2, TASK_LIFETIME, EXPIRED_GRACE);
        let me = Owner::from_credential(b"");
        let quick = adopt(&store, &me, Duration::from_millis(1)).unwrap();
        settled(&store, &me, &quick.task_id).await;
        let slow = adopt(&store, &me, Duration::from_secs(30)).unwrap();
        // Full: the finished task makes room for a new one.
        let slow2 = adopt(&store, &me, Duration::from_secs(30)).unwrap();
        assert!(store.get(&me, &quick.task_id).is_err());
        // Full of running tasks: the call comes back, to be answered directly.
        let cancel = store.call_token();
        assert!(
            store
                .adopt(
                    me.clone(),
                    cancel.clone(),
                    call(Duration::from_millis(1), "x", cancel)
                )
                .is_err()
        );
        // Cancelling stops the calls and settles them as cancelled.
        for id in [&slow.task_id, &slow2.task_id] {
            store.cancel(&me, id).unwrap();
            assert_eq!(
                settled(&store, &me, id).await.status(),
                TaskStatus::Cancelled
            );
        }
    }

    /// SPEC-0221 v5 AK-13: at the end of its lifetime a running task is stopped and `failed`,
    /// then forgotten. On paused time: the lifetime timer, the sweep and the polling share
    /// tokio's clock, so a slow machine cannot let the grace run out between two polls.
    #[tokio::test(start_paused = true)]
    async fn a_task_expires() {
        let store =
            TaskStore::with_limits(4, Duration::from_millis(100), Duration::from_millis(300));
        let me = Owner::from_credential(b"");
        let cancel = store.call_token();
        let task = store
            .adopt(
                me.clone(),
                cancel.clone(),
                call(Duration::from_secs(30), "never", cancel.clone()),
            )
            .ok()
            .unwrap();
        let ended = settled(&store, &me, &task.task_id).await;
        assert_eq!(ended.status(), TaskStatus::Failed);
        assert!(cancel.is_cancelled(), "the call was stopped");
        match ended.payload {
            TaskPayload::Failed { error } => {
                assert!(error["message"].to_string().contains("expired"))
            }
            other => panic!("{other:?}"),
        }
        // Ended at 100–110 ms of the paused clock: still `failed` up to an age of lifetime +
        // grace (400 ms) ...
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert_eq!(
            store.get(&me, &task.task_id).unwrap().status(),
            TaskStatus::Failed,
            "still reported within the grace"
        );
        // ... and gone after it.
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert!(
            store.get(&me, &task.task_id).is_err(),
            "forgotten after the grace"
        );
        // Stopping the store stops its calls.
        let token = store.call_token();
        store.shutdown();
        assert!(token.is_cancelled());
    }
}
