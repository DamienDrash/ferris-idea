//! What runs in the project, for the state cell and its sheet (`SPEC-0382` behaviour 20): runs with their
//! tests, debug sessions and programs in terminals. The host says what this device may see (its own and
//! what the project's room shares, nothing of another paired device) and what it may end. Agents at
//! work come from the agents' desk.

use ferris_idea_session::ErrorCode;
use serde_json::{Value, json};

use crate::{MobileError, RemoteProject};

/// What kind of thing runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RunningKind {
    /// A run or a test run.
    Run,
    /// A debug session.
    Debug,
    /// A program in a terminal; a shell that waits for a command is none.
    Terminal,
}

/// One thing that runs.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RunningWork {
    /// What it is.
    pub kind: RunningKind,
    /// The host's name for it, unique within `kind`.
    pub id: String,
    /// The configuration, the debug adapter, or the folder the terminal was opened in.
    pub name: String,
    /// Started by this device's session.
    pub own: bool,
    /// Who of the room started it; `None` for one's own.
    pub by: Option<String>,
    /// For how long it runs, where the host knows it (not for a program in a terminal).
    pub seconds: Option<u64>,
    /// Whether the host lets this device end it. The host checks it again when it is asked to.
    pub can_stop: bool,
}

/// Where the host lists `kind`, and how it ends one.
fn methods(kind: RunningKind) -> (&'static str, &'static str, &'static str, &'static str) {
    match kind {
        RunningKind::Run => ("run.list", "runs", "run", "run.stop"),
        RunningKind::Debug => ("dap.list", "sessions", "session", "dap.stop"),
        RunningKind::Terminal => ("term.list", "terminals", "term", "term.close"),
    }
}

/// The entries of the host's `answer` that run.
fn listed(kind: RunningKind, answer: &Value) -> Vec<RunningWork> {
    let (_, list, id, _) = methods(kind);
    let entries = answer[list].as_array().map(Vec::as_slice);
    entries
        .unwrap_or_default()
        .iter()
        .filter(|v| match kind {
            RunningKind::Run => v["state"] == "running",
            // A further connection to the same adapter is no session of its own.
            RunningKind::Debug => v["child"] != true,
            RunningKind::Terminal => v["program"] == true,
        })
        .filter_map(|v| {
            let text = |key: &str| v[key].as_str().map(str::to_owned);
            Some(RunningWork {
                kind,
                id: text(id)?,
                name: text(match kind {
                    RunningKind::Run => "name",
                    RunningKind::Debug => "adapter",
                    RunningKind::Terminal => "cwd",
                })
                .unwrap_or_default(),
                own: v["own"] == true,
                by: text("by"),
                seconds: v["seconds"].as_u64(),
                // An older host does not say it: then nothing is offered.
                can_stop: v["stop"] == true,
            })
        })
        .collect()
}

#[uniffi::export]
impl RemoteProject {
    /// What runs now, of this device and of the project's room.
    pub fn running(&self) -> Result<Vec<RunningWork>, MobileError> {
        let mut all = Vec::new();
        for kind in [RunningKind::Run, RunningKind::Debug, RunningKind::Terminal] {
            match self.session().call(methods(kind).0, json!({})) {
                Ok(answer) => all.extend(listed(kind, &answer)),
                // A host without this family has nothing of it.
                Err(e) if e.code == ErrorCode::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(all)
    }

    /// Ends what [`RemoteProject::running`] listed; a terminal ends with its shell. The host refuses
    /// what this device may not end.
    pub fn stop_running(&self, kind: RunningKind, id: String) -> Result<(), MobileError> {
        let (_, _, key, stop) = methods(kind);
        self.session().call(stop, json!({ key: id }))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_runs_is_listed_and_only_the_hosts_word_offers_stop() {
        let names = |kind, answer: Value| -> Vec<(String, bool)> {
            let list = listed(kind, &answer);
            list.into_iter().map(|r| (r.id, r.can_stop)).collect()
        };
        let runs = json!({ "runs": [
            { "run": "r1", "name": "a", "own": true, "state": "running", "stop": true, "seconds": 5 },
            { "run": "r2", "name": "a", "own": true, "state": "finished", "exit_code": 0 },
            { "run": "r3", "name": "b", "own": false, "by": "vera", "state": "running", "stop": false },
            // A host that does not say it.
            { "run": "r4", "name": "c", "own": true, "state": "running" },
        ] });
        let all = listed(RunningKind::Run, &runs);
        assert_eq!(
            (all[0].seconds, all[1].by.as_deref()),
            (Some(5), Some("vera"))
        );
        assert_eq!(
            names(RunningKind::Run, runs),
            [
                ("r1".into(), true),
                ("r3".into(), false),
                ("r4".into(), false)
            ]
        );
        let sessions = json!({ "sessions": [
            { "session": "d1", "adapter": "js-debug", "own": true, "stop": true, "child": false },
            { "session": "d2", "adapter": "js-debug", "own": true, "stop": true, "child": true },
        ] });
        assert_eq!(names(RunningKind::Debug, sessions), [("d1".into(), true)]);
        let terminals = json!({ "terminals": [
            { "term": "t1", "cwd": "/p", "running": true, "program": false, "stop": true },
            { "term": "t2", "cwd": "/p", "running": true, "program": true, "stop": true },
        ] });
        assert_eq!(
            names(RunningKind::Terminal, terminals),
            [("t2".into(), true)]
        );
    }
}
