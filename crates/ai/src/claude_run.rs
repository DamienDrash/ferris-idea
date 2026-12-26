//! A plan session's Claude Code process (`SPEC-0368` behaviours 13, 15–17, 26 and 28): started
//! without a shell, with the allowlisted environment and the arguments of [`Start`], in the
//! project folder; its standard output read line by line into [`Event`]s on a thread of its own;
//! prompts and control requests written to standard input; standard error kept as the session's
//! log (control codes removed, secrets masked, the last 200 lines). Stop sends `interrupt`; only
//! without a `result` in time does the process get SIGINT, then SIGTERM, then SIGKILL, each sent to
//! its own process id.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::claude_session::{Event, MAX_LINE, Mismatch, Start, control_line, parse_line};

/// Lines of standard error kept (behaviour 26).
pub const LOG_LINES: usize = 200;
/// The variable that names Claude Code's folder for temporary files.
pub const TMPDIR_VAR: &str = "CLAUDE_CODE_TMPDIR";

/// What the reader thread reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    /// One line read.
    Event(Event),
    /// A line Ferris IDEA does not read (`protocol_mismatch`).
    Mismatch(Mismatch),
    /// Standard output closed: the process ended, with its exit code when it is known.
    Ended(Option<i32>),
}

/// The times of Stop's escalation (behaviour 28): without a `result` this long after `interrupt`
/// SIGINT, then SIGTERM, then SIGKILL after as long again each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Escalation {
    /// The wait after each step.
    pub step: Duration,
}

impl Default for Escalation {
    fn default() -> Self {
        Escalation {
            step: Duration::from_secs(5),
        }
    }
}

/// How long Claude Code may stay silent (behaviour 33, `no_answer`): `first_answer` for the
/// answer to `initialize` after the start, `silence` between two messages while a turn runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The wait for the answer to `initialize`.
    pub first_answer: Duration,
    /// The longest silence while a turn runs.
    pub silence: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            first_answer: Duration::from_secs(10),
            silence: Duration::from_secs(300),
        }
    }
}

/// The silence watch of a running turn (behaviour 33): every message moves it on; `silence`
/// without one is `no_answer`. The time is passed in, so tests need no clock of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watch {
    silence: Duration,
    /// While a turn runs: when Claude Code was last heard (or the turn started).
    last: Option<Instant>,
}

impl Watch {
    /// A watch with no turn running.
    pub fn new(limits: Limits) -> Watch {
        Watch {
            silence: limits.silence,
            last: None,
        }
    }

    /// A turn started (its prompt was sent) at `now`.
    pub fn turn_started(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// The turn ended: nothing is watched until the next one.
    pub fn turn_ended(&mut self) {
        self.last = None;
    }

    /// Claude Code sent something at `now`.
    pub fn heard(&mut self, now: Instant) {
        if self.last.is_some() {
            self.last = Some(now);
        }
    }

    /// How long until the watch is due at `now`; `None` with no turn running.
    pub fn due_in(&self, now: Instant) -> Option<Duration> {
        self.last
            .map(|l| (l + self.silence).saturating_duration_since(now))
    }

    /// `no_answer` when the turn has been silent for `silence` at `now`. The watch starts over
    /// then, so waiting on reports it again only after another `silence` (the fix Wait).
    pub fn overdue(&mut self, now: Instant) -> Option<crate::claude_plan::Reason> {
        let last = self.last?;
        if now.saturating_duration_since(last) < self.silence {
            return None;
        }
        self.last = Some(now);
        Some(crate::claude_plan::Reason::NoAnswer)
    }
}

/// Waits for the answer to the control request `id` (`initialize` after the start, behaviour
/// 28): at most `limit`, else `no_answer`; the process ending first is `program_exited`. What
/// arrived before the answer is returned, to be read in order after it.
pub fn await_answer(
    rx: &Receiver<Output>,
    id: &str,
    limit: Duration,
) -> Result<Vec<Output>, crate::claude_plan::Reason> {
    use crate::claude_plan::Reason;
    let end = Instant::now() + limit;
    let mut earlier = Vec::new();
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(Output::Event(Event::ControlResponse { request_id, .. })) if request_id == id => {
                return Ok(earlier);
            }
            Ok(Output::Ended(code)) => return Err(Reason::ProgramExited(code)),
            Ok(other) => earlier.push(other),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return Err(Reason::NoFirstAnswer),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(Reason::ProgramExited(None));
            }
        }
    }
}

/// A running Claude Code process of one plan session.
pub struct Process {
    child: Arc<Mutex<Child>>,
    stdin: Mutex<Option<ChildStdin>>,
    pid: u32,
    next: AtomicU64,
    log: Arc<Mutex<VecDeque<String>>>,
}

/// One line of standard error as kept: control codes removed, secrets masked.
fn clean(line: &str) -> String {
    let plain: String = line
        .chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .collect();
    crate::context::mask_secrets(&plain).0
}

impl Process {
    /// Starts `program` for `start` in `folder` (behaviours 13, 15, 16). The events arrive on the
    /// receiver; the first thing to send is [`Process::initialize`].
    pub fn start(
        program: &Path,
        start: &Start,
        folder: &Path,
    ) -> std::io::Result<(Process, Receiver<Output>)> {
        let args = start.arguments().map_err(std::io::Error::other)?;
        // Claude Code's temporary files lie in the session folder: its own default, one folder for
        // all sessions of the account below `/tmp`, is outside the sandbox (behaviour 13).
        let session = Path::new(&start.mcp_config)
            .parent()
            .filter(|f| f.is_absolute());
        let mut child = ferris_idea_core::program_path::command(program, folder)
            .args(args)
            .env_clear()
            .envs(crate::claude_plan::own_environment())
            .envs(crate::claude_plan::own_sign_in_environment())
            .envs(session.map(|f| (TMPDIR_VAR, f)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let pid = child.id();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::other("no output"))?;
        let stderr = child.stderr.take();
        let stdin = child.stdin.take();
        let child = Arc::new(Mutex::new(child));
        let log: Arc<Mutex<VecDeque<String>>> = Arc::default();
        if let Some(err) = stderr {
            let log = log.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(err).lines() {
                    let Ok(line) = line else { break };
                    let mut l = log.lock().unwrap_or_else(|e| e.into_inner());
                    l.push_back(clean(&line));
                    while l.len() > LOG_LINES {
                        l.pop_front();
                    }
                }
            });
        }
        let (tx, rx) = channel();
        let waiter = child.clone();
        std::thread::spawn(move || read(stdout, tx, waiter));
        Ok((
            Process {
                child,
                stdin: Mutex::new(stdin),
                pid,
                next: AtomicU64::new(1),
                log,
            },
            rx,
        ))
    }

    /// The process id (signals go to it alone, never to a process group).
    pub fn pid(&self) -> u32 {
        self.pid
    }

    fn write(&self, line: &str) -> std::io::Result<()> {
        let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        let s = stdin
            .as_mut()
            .ok_or_else(|| std::io::Error::other("standard input is closed"))?;
        s.write_all(line.as_bytes())?;
        s.write_all(b"\n")?;
        s.flush()
    }

    /// Sends one prompt with its attachments (behaviour 28).
    pub fn prompt(&self, text: &str, attachments: &[String]) -> std::io::Result<()> {
        self.write(&crate::claude_session::prompt_line(text, attachments))
    }

    /// Sends a control request; its id, for the answer.
    pub fn control(&self, subtype: &str, extra: Option<(&str, &str)>) -> std::io::Result<String> {
        let id = format!("ferris-{}", self.next.fetch_add(1, Ordering::Relaxed));
        self.write(&control_line(&id, subtype, extra))?;
        Ok(id)
    }

    /// `initialize`, right after the start: its answer is the first sign of life.
    pub fn initialize(&self) -> std::io::Result<String> {
        self.control("initialize", None)
    }

    /// Stop: `interrupt` (behaviour 28).
    pub fn interrupt(&self) -> std::io::Result<String> {
        self.control("interrupt", None)
    }

    /// Changes the model from the next turn (behaviour 30).
    pub fn set_model(&self, model: &str) -> std::io::Result<String> {
        if !crate::claude_session::plain_name(model) {
            return Err(std::io::Error::other("not a model name"));
        }
        self.control("set_model", Some(("model", model)))
    }

    /// Changes the mode (behaviour 30).
    pub fn set_mode(&self, mode: crate::claude_session::Mode) -> std::io::Result<String> {
        self.control("set_permission_mode", Some(("mode", mode.id())))
    }

    /// The session's log: the last lines of standard error.
    pub fn log(&self) -> Vec<String> {
        self.log
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Whether the process still runs.
    pub fn running(&self) -> bool {
        self.child
            .lock()
            .map(|mut c| matches!(c.try_wait(), Ok(None)))
            .unwrap_or(false)
    }

    /// Sends `signal` (`INT`, `TERM`, `KILL`) to the process alone.
    pub fn signal(&self, signal: &str) {
        if !self.running() {
            return;
        }
        let _ = Command::new("kill")
            .arg(format!("-{signal}"))
            .arg(self.pid.to_string())
            .stderr(Stdio::null())
            .status();
    }

    /// Ends the process at once, before its next step (v2.10 behaviour 27).
    pub fn kill(&self) {
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    /// Stop without an answer to `interrupt` (behaviour 28): waits `escalation.step` for
    /// `stopped` to turn true (a `result` arrived), else SIGINT, SIGTERM and SIGKILL, each after
    /// another step. Returns whether the process was ended this way (the next prompt then starts
    /// a new process with `--resume`).
    pub fn escalate(&self, stopped: &dyn Fn() -> bool, escalation: Escalation) -> bool {
        let wait = |d: Duration| {
            let end = std::time::Instant::now() + d;
            while std::time::Instant::now() < end {
                if stopped() || !self.running() {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            stopped() || !self.running()
        };
        if wait(escalation.step) && self.running() {
            return false;
        }
        for signal in ["INT", "TERM", "KILL"] {
            if !self.running() {
                return true;
            }
            self.signal(signal);
            let end = std::time::Instant::now() + escalation.step;
            while std::time::Instant::now() < end && self.running() {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        !self.running()
    }

    /// Closes standard input and ends the process (Close session, the window closing, idle).
    pub fn close(&self) {
        self.stdin.lock().map(|mut s| s.take()).ok();
        let end = std::time::Instant::now() + Duration::from_secs(3);
        while std::time::Instant::now() < end && self.running() {
            std::thread::sleep(Duration::from_millis(20));
        }
        if self.running() {
            self.signal("TERM");
            std::thread::sleep(Duration::from_millis(500));
            self.signal("KILL");
        }
        if let Ok(mut c) = self.child.lock() {
            let _ = c.wait();
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if self.running() {
            self.close();
        }
    }
}

/// Reads standard output line by line, each at most [`MAX_LINE`] bytes (behaviour 26).
fn read(stdout: impl Read, tx: Sender<Output>, child: Arc<Mutex<Child>>) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut buf = Vec::new();
        let n = match (&mut reader)
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut buf)
        {
            Ok(n) => n,
            Err(_) => break,
        };
        if n == 0 {
            break;
        }
        if buf.len() > MAX_LINE {
            let _ = tx.send(Output::Mismatch(Mismatch("a line longer than 16 MiB")));
            // The rest of the long line is skipped.
            let mut rest = Vec::new();
            if reader.read_until(b'\n', &mut rest).is_err() {
                break;
            }
            continue;
        }
        let line = String::from_utf8_lossy(&buf);
        if line.trim().is_empty() {
            continue;
        }
        let out = match parse_line(&line) {
            Ok(e) => Output::Event(e),
            Err(m) => Output::Mismatch(m),
        };
        if tx.send(out).is_err() {
            break;
        }
    }
    let code = child.lock().ok().and_then(|mut c| {
        let end = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            match c.try_wait() {
                Ok(Some(s)) => return s.code(),
                Ok(None) if std::time::Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                _ => return None,
            }
        }
    });
    let _ = tx.send(Output::Ended(code));
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::claude_session::{ConfigUse, Mode, Outcome, Rights, ToolSet};

    fn folder(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-run-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn start() -> Start {
        Start {
            session_id: Some("11111111-2222-4333-8444-555555555555".into()),
            resume: None,
            mode: Mode::Manual,
            tools: ToolSet::FerrisOnly,
            rights: Rights::default(),
            config: ConfigUse::Nothing,
            safe_mode: false,
            mcp_config: "/s/mcp.json".into(),
            project_mcp: None,
            model: None,
            effort: None,
            ask_edits: false,
        }
    }

    /// A stand-in that records its arguments, environment and input, answers `initialize`, a
    /// prompt with text and a result, and `interrupt` as OBS-0131 R6 records it.
    fn stand_in(dir: &Path) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join("claude");
        let seen = dir.join("seen");
        std::fs::write(
            &p,
            format!(
                r#"#!/bin/sh
printf '%s\n' "$@" > '{s}.args'
env > '{s}.env'
pwd > '{s}.cwd'
echo 'log line ANTHROPIC_API_KEY=sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA' >&2
while IFS= read -r line; do
  printf '%s\n' "$line" >> '{s}.in'
  case "$line" in
    *'"subtype":"initialize"'*) id=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/'); echo '{{"type":"control_response","response":{{"subtype":"success","request_id":"'"$id"'","response":{{}}}}}}';;
    *'"subtype":"interrupt"'*) id=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/'); echo '{{"type":"control_response","response":{{"subtype":"success","request_id":"'"$id"'","response":{{"still_queued":[]}}}}}}'; echo '{{"type":"user","message":{{"content":[{{"type":"text","text":"[Request interrupted by user]"}}]}}}}'; echo '{{"type":"result","subtype":"error_during_execution","is_error":true,"terminal_reason":"aborted_streaming"}}';;
    *'"type":"user"'*) echo '{{"type":"system","subtype":"init","session_id":"s","tools":[],"mcp_servers":[{{"name":"ferris-idea","status":"connected"}}],"permissionMode":"default","apiKeySource":"none","claude_code_version":"2.1.334"}}'; echo '{{"type":"stream_event","event":{{"delta":{{"type":"text_delta","text":"hi"}}}}}}'; echo 'not json'; echo '{{"type":"result","subtype":"success","is_error":false,"terminal_reason":"completed"}}';;
  esac
done
"#,
                s = seen.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn until(rx: &Receiver<Output>, want: impl Fn(&Output) -> bool) -> Vec<Output> {
        let mut seen = Vec::new();
        loop {
            let o = rx.recv_timeout(Duration::from_secs(10)).expect("in time");
            let done = want(&o);
            seen.push(o);
            if done {
                return seen;
            }
        }
    }

    /// AK-9 (environment of a session), AK-17 (interrupt keeps the process; `initialize` first).
    #[test]
    fn a_session_runs_and_stops_without_a_restart() {
        let dir = folder("session");
        let program = stand_in(&dir);
        let project = dir.join("project");
        std::fs::create_dir_all(&project).unwrap();
        let (p, rx) = Process::start(&program, &start(), &project).unwrap();
        let init = p.initialize().unwrap();
        until(
            &rx,
            |o| matches!(o, Output::Event(Event::ControlResponse { request_id, .. }) if *request_id == init),
        );
        p.prompt("hello", &[]).unwrap();
        let turn = until(&rx, |o| matches!(o, Output::Event(Event::Result(_))));
        assert!(turn.contains(&Output::Event(Event::Text("hi".into()))));
        assert!(turn.contains(&Output::Mismatch(Mismatch("a line that is not JSON"))));
        let stop = p.interrupt().unwrap();
        let stopped = until(&rx, |o| matches!(o, Output::Event(Event::Result(_))));
        assert!(stopped.iter().any(|o| matches!(o, Output::Event(Event::ControlResponse { request_id, .. }) if *request_id == stop)));
        assert!(stopped.contains(&Output::Event(Event::Interrupted)));
        let Some(Output::Event(Event::Result(r))) = stopped.last() else {
            panic!()
        };
        assert_eq!(r.outcome(), Outcome::Stopped);
        assert!(p.running(), "the process stays");
        p.prompt("again", &[]).unwrap();
        until(&rx, |o| matches!(o, Output::Event(Event::Result(_))));
        let seen = dir.join("seen");
        let input = std::fs::read_to_string(seen.with_extension("in")).unwrap();
        assert!(
            input.lines().next().unwrap().contains("\"initialize\""),
            "initialize first"
        );
        assert_eq!(
            input
                .lines()
                .filter(|l| l.contains("\"type\":\"user\""))
                .count(),
            2
        );
        let args = std::fs::read_to_string(seen.with_extension("args")).unwrap();
        assert!(
            !args.contains("hello"),
            "the prompt never on the command line"
        );
        assert!(args.lines().any(|l| l == "--restricted"));
        assert_eq!(
            std::fs::read_to_string(seen.with_extension("cwd"))
                .unwrap()
                .trim(),
            project.display().to_string()
        );
        let env = std::fs::read_to_string(seen.with_extension("env")).unwrap();
        assert!(!env.contains("ANTHROPIC_API_KEY") && env.contains("TERM=dumb"));
        assert!(
            env.lines().any(|l| l == "CLAUDE_CODE_TMPDIR=/s"),
            "temporary files in the session folder: {env}"
        );
        let log = p.log().join("\n");
        assert!(
            log.contains("log line") && !log.contains("AAAAAAAAAAAAAAAA"),
            "{log}"
        );
        p.close();
        assert!(!p.running());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `no_answer` (behaviour 33) with the time passed in: 300 s of silence in a turn, each
    /// message starting over, Wait reporting again only after another 300 s; no turn, no watch.
    #[test]
    fn a_silent_turn_is_no_answer_after_300_seconds() {
        let s = Duration::from_secs;
        let t0 = Instant::now();
        let mut w = Watch::new(Limits::default());
        assert_eq!((w.due_in(t0), w.overdue(t0 + s(900))), (None, None));
        w.heard(t0);
        assert_eq!(w.due_in(t0), None, "heard without a turn starts nothing");
        w.turn_started(t0);
        assert_eq!(w.due_in(t0 + s(100)), Some(s(200)));
        w.heard(t0 + s(200));
        assert_eq!(w.overdue(t0 + s(499)), None);
        assert_eq!(
            w.overdue(t0 + s(500)),
            Some(crate::claude_plan::Reason::NoAnswer)
        );
        assert_eq!(w.overdue(t0 + s(799)), None, "Wait: another 300 s");
        assert!(w.overdue(t0 + s(800)).is_some());
        w.turn_ended();
        assert_eq!(w.overdue(t0 + s(5000)), None);
    }

    /// `no_answer` after the start: the answer to `initialize` within the limit passes what
    /// came before it on; none is `no_answer`; the end of the process `program_exited`.
    #[test]
    fn the_first_answer_is_awaited_within_its_limit() {
        use crate::claude_plan::Reason;
        let limit = Limits::default().first_answer;
        assert_eq!(limit, Duration::from_secs(10));
        let (tx, rx) = channel();
        tx.send(Output::Event(Event::Text("early".into()))).unwrap();
        tx.send(Output::Event(Event::ControlResponse {
            request_id: "ferris-1".into(),
            ok: true,
            response: serde_json::Value::Null,
        }))
        .unwrap();
        assert_eq!(
            await_answer(&rx, "ferris-1", limit),
            Ok(vec![Output::Event(Event::Text("early".into()))])
        );
        let refused = await_answer(&rx, "ferris-1", Duration::ZERO).unwrap_err();
        assert_eq!(
            (refused.code(), refused.sentence(), refused.fix()),
            (
                "no_answer",
                "Claude Code did not answer after its start.".into(),
                "Retry"
            )
        );
        tx.send(Output::Ended(Some(3))).unwrap();
        assert_eq!(
            await_answer(&rx, "ferris-1", limit),
            Err(Reason::ProgramExited(Some(3)))
        );
    }

    /// AK-17: a stand-in that ignores `interrupt` and SIGINT gets SIGTERM, and with TERM
    /// ignored too SIGKILL, in the stated steps.
    #[test]
    fn stop_escalates_to_signals() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("escalate");
        let p = dir.join("claude");
        let marks = dir.join("signals");
        std::fs::write(
            &p,
            format!(
                "#!/bin/sh\ntrap 'echo INT >> {m}' INT\ntrap 'echo TERM >> {m}' TERM\nwhile true; do sleep 0.05; done\n",
                m = marks.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (proc_, _rx) = Process::start(&p, &start(), &dir).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let _ = proc_.interrupt();
        let began = std::time::Instant::now();
        let ended = proc_.escalate(
            &|| false,
            Escalation {
                step: Duration::from_millis(300),
            },
        );
        let took = began.elapsed();
        let got = std::fs::read_to_string(&marks).unwrap_or_default();
        assert!(ended && !proc_.running(), "{got}");
        // The wait for a result, then SIGINT and SIGTERM with a full step each; SIGKILL ends it.
        assert!(
            took >= Duration::from_millis(900),
            "three steps: {took:?} {got}"
        );
        assert!(got.contains("INT") && got.contains("TERM"), "{got}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
