//! Search, runs, tests and Git on the paired host (`SPEC-0326` v4 behaviours 19 to 21, v5
//! behaviour 31). Each is an existing session method; the host checks the device's right on every
//! request.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::{MobileError, RemoteProject, TestReport, lock};

/// Matches one search returns at most.
const MAX_MATCHES: u64 = 500;

/// One match of a search; line and column count from 1.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SearchMatch {
    /// Line, from 1.
    pub line: u32,
    /// Column in characters, from 1.
    pub column: u32,
    /// Length in characters.
    pub length: u32,
    /// The text of the line.
    pub text: String,
}

/// The matches in one file.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SearchFile {
    /// Path in the project.
    pub path: String,
    /// Its matches.
    pub matches: Vec<SearchMatch>,
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SearchResult {
    /// Files with matches.
    pub files: Vec<SearchFile>,
    /// Matches in all.
    pub total: u32,
    /// The search stopped at the limit.
    pub truncated: bool,
    /// What was left out, as the host says it (folders or files not searched).
    pub not_searched: Option<String>,
}

/// The host's run configurations.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RunConfigurations {
    /// Their names, in file order.
    pub names: Vec<String>,
    /// The names of the test configurations among them (v5 behaviour 31).
    pub tests: Vec<String>,
    /// Whether the host trusts the project, so that it may run its code.
    pub trusted: bool,
    /// Problems the host found in the configurations.
    pub problems: Vec<String>,
}

/// What a run printed since the last call.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RunOutput {
    /// Standard output.
    pub stdout: String,
    /// Standard error.
    pub stderr: String,
    /// The run ended and all its output arrived.
    pub finished: bool,
    /// Its exit code, once it ended (`None` when it was stopped by a signal).
    pub exit_code: Option<i32>,
}

/// One changed file.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GitFile {
    /// Path in the project.
    pub path: String,
    /// The change in the index (`added`, `modified`, …), if any.
    pub staged: Option<String>,
    /// The change in the working tree, if any.
    pub unstaged: Option<String>,
}

/// The repository at a glance.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GitStatus {
    /// The branch, `None` while HEAD is detached.
    pub branch: Option<String>,
    /// Changed files.
    pub files: Vec<GitFile>,
}

fn string(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn number(v: &Value) -> u32 {
    v.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

#[uniffi::export]
impl RemoteProject {
    /// Searches the project's files on the host, unsaved text of open documents included.
    pub fn search(
        &self,
        query: String,
        regex: bool,
        case_sensitive: bool,
    ) -> Result<SearchResult, MobileError> {
        let v = self.session().call(
            "search.text",
            json!({
                "query": query, "regex": regex, "case_sensitive": case_sensitive,
                "max": MAX_MATCHES,
            }),
        )?;
        let files = v["files"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|f| SearchFile {
                path: string(&f["doc"]),
                matches: f["matches"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .map(|m| SearchMatch {
                        line: number(&m["line"]) + 1,
                        column: number(&m["column"]) + 1,
                        length: number(&m["length"]),
                        text: string(&m["text"]),
                    })
                    .collect(),
            })
            .collect();
        Ok(SearchResult {
            files,
            total: number(&v["matches"]),
            truncated: v["truncated"].as_bool() == Some(true),
            not_searched: v["not_searched"].as_str().map(str::to_owned),
        })
    }

    /// The host's run configurations.
    pub fn run_configurations(&self) -> Result<RunConfigurations, MobileError> {
        let v = self.session().call("run.configs", json!({}))?;
        let strings = |v: &Value, key: Option<&str>| -> Vec<String> {
            v.as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .map(|x| string(key.map_or(x, |k| &x[k])))
                .collect()
        };
        let tests = v["configs"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter(|c| c["kind"] == "test")
            .map(|c| string(&c["name"]))
            .collect();
        Ok(RunConfigurations {
            names: strings(&v["configs"], Some("name")),
            tests,
            trusted: v["trusted"].as_bool() == Some(true),
            problems: strings(&v["problems"], None),
        })
    }

    /// Starts the configuration `name`; the host refuses it for a project it does not trust.
    pub fn start_run(self: Arc<Self>, name: String) -> Result<Arc<RemoteRun>, MobileError> {
        self.start(json!({ "name": name }))
    }

    /// Runs the test or run marker at `line` (from 1) of `path`, as the desktop's gutter does
    /// (v5 behaviour 31).
    pub fn start_run_at(
        self: Arc<Self>,
        path: String,
        line: u32,
    ) -> Result<Arc<RemoteRun>, MobileError> {
        self.start(json!({ "context": { "doc": path, "line": line.saturating_sub(1) } }))
    }

    /// The branch and the changed files.
    pub fn git_status(&self) -> Result<GitStatus, MobileError> {
        let v = self.session().call("git.status", json!({}))?;
        let kind = |v: &Value| v.as_str().map(str::to_owned);
        Ok(GitStatus {
            branch: kind(&v["branch"]),
            files: v["files"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .map(|f| GitFile {
                    path: string(&f["path"]),
                    staged: kind(&f["staged"]),
                    unstaged: kind(&f["unstaged"]),
                })
                .collect(),
        })
    }

    /// Commits `paths` (every change when empty) with `message`; returns the short id.
    pub fn commit(&self, message: String, paths: Vec<String>) -> Result<String, MobileError> {
        let paths = if paths.is_empty() {
            self.git_status()?
                .files
                .into_iter()
                .map(|f| f.path)
                .collect()
        } else {
            paths
        };
        let v = self
            .session()
            .call("git.commit", json!({ "message": message, "paths": paths }))?;
        Ok(string(&v["commit"]["short_id"]))
    }
}

impl RemoteProject {
    fn start(self: Arc<Self>, params: Value) -> Result<Arc<RemoteRun>, MobileError> {
        let v = self.session().call("run.start", params)?;
        let streams = Streams::from_answer(&v, self.generation.load(Ordering::SeqCst));
        Ok(Arc::new(RemoteRun {
            id: string(&v["run"]),
            name: string(&v["name"]),
            epoch: self.epoch.load(Ordering::SeqCst),
            project: self,
            streams: Mutex::new(streams),
        }))
    }
}

struct Streams {
    stdout: u32,
    stderr: u32,
    /// Bytes of each output received so far, for `run.attach` after a reconnection.
    stdout_at: u64,
    stderr_at: u64,
    stdout_done: bool,
    stderr_done: bool,
    /// The connection the streams belong to.
    generation: u64,
}

impl Streams {
    fn from_answer(v: &Value, generation: u64) -> Self {
        Self {
            stdout: number(&v["stdout"]),
            stderr: number(&v["stderr"]),
            stdout_at: v["stdout_from"].as_u64().unwrap_or(0),
            stderr_at: v["stderr_from"].as_u64().unwrap_or(0),
            stdout_done: false,
            stderr_done: false,
            generation,
        }
    }
}

/// A run started from the phone.
#[derive(uniffi::Object)]
pub struct RemoteRun {
    project: Arc<RemoteProject>,
    id: String,
    name: String,
    /// The host session the run belongs to.
    epoch: u64,
    streams: Mutex<Streams>,
}

#[uniffi::export]
impl RemoteRun {
    /// The configuration's name.
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// What arrived since the last call, waiting up to `wait_ms` for the first bytes. After a
    /// reconnection it attaches again from what it has, so nothing is shown twice or lost.
    pub fn output(&self, wait_ms: u32) -> Result<RunOutput, MobileError> {
        let mut st = lock(&self.streams);
        let generation = self.project.generation.load(Ordering::SeqCst);
        // A new session on the host: the run ended with the old one.
        if self.epoch != self.project.epoch.load(Ordering::SeqCst) {
            st.stdout_done = true;
            st.stderr_done = true;
            return Ok(RunOutput {
                stdout: String::new(),
                stderr: String::new(),
                finished: true,
                exit_code: None,
            });
        }
        if st.generation != generation && !(st.stdout_done && st.stderr_done) {
            let v = self.project.session().call(
                "run.attach",
                json!({
                    "run": self.id, "stdout_from": st.stdout_at, "stderr_from": st.stderr_at,
                }),
            )?;
            *st = Streams::from_answer(&v, generation);
        }
        let conn = self
            .project
            .session()
            .connection()
            .ok_or_else(|| MobileError::Disconnected("not connected".to_owned()))?;
        let read = |id: u32, at: &mut u64, done: &mut bool, wait: Duration| {
            if *done {
                return Ok(String::new());
            }
            let (bytes, end) = conn.read_stream(id, wait);
            *at += bytes.len() as u64;
            match end.as_deref() {
                None => {}
                Some("done") => *done = true,
                Some(other) => return Err(MobileError::Disconnected(other.to_owned())),
            }
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        };
        let Streams {
            stdout,
            stderr,
            stdout_at,
            stderr_at,
            stdout_done,
            stderr_done,
            ..
        } = &mut *st;
        let out = read(
            *stdout,
            stdout_at,
            stdout_done,
            Duration::from_millis(u64::from(wait_ms)),
        )?;
        let err = read(*stderr, stderr_at, stderr_done, Duration::ZERO)?;
        let finished = *stdout_done && *stderr_done;
        let exit_code = if finished { self.exit_code()? } else { None };
        Ok(RunOutput {
            stdout: out,
            stderr: err,
            finished,
            exit_code,
        })
    }

    /// The host's test report, once a test run ended and the report arrived (v5 behaviour 31).
    pub fn test_report(&self) -> Option<TestReport> {
        drop(self.project.session());
        lock(&self.project.reports)
            .iter()
            .find(|(r, _)| *r == self.id)
            .filter(|_| self.epoch == self.project.epoch.load(Ordering::SeqCst))
            .map(|(_, v)| crate::tests_report::flatten(v))
    }

    /// Stops the run.
    pub fn stop(&self) -> Result<(), MobileError> {
        self.project
            .session()
            .call("run.stop", json!({ "run": self.id }))?;
        Ok(())
    }
}

impl RemoteRun {
    fn exit_code(&self) -> Result<Option<i32>, MobileError> {
        let v = self.project.session().call("run.list", json!({}))?;
        Ok(v["runs"]
            .as_array()
            .and_then(|runs| runs.iter().find(|r| r["run"] == self.id.as_str()))
            .and_then(|r| r["exit_code"].as_i64())
            .and_then(|c| i32::try_from(c).ok()))
    }
}
