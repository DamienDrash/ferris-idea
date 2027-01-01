//! Another room member's debug session in the Debug tool window (`SPEC-0323` v21 behaviour
//! 95): a [`Controller`] like that of an own session, whose updates come from what the
//! adapter sends to its owner (`dap.watch`) and whose commands become requests of this member
//! (`dap.request`). The host decides on every request; nothing here is a check of rights.

use ferris_idea_i18n::{protected, t};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

use ferris_idea_debugger::{Frame, PathMap, Variable, parse_frames, parse_variables};
use ferris_idea_remote::LiveProject;
use ferris_idea_session::{Connection, RpcError};
use serde_json::{Value, json};

use crate::debug_model::{Command, Controller, Update};

/// How long the host may take for one request (it waits 10 s for the adapter).
const LIMIT: Duration = Duration::from_secs(15);
/// The largest message read; a longer one is skipped.
const MAX_MESSAGE: usize = 16 << 20;
/// Frames asked for at a stop.
const FRAMES: usize = 50;

/// A debug session of another member, as `dap.list` and `room.debug` name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedDebug {
    /// The host's session id.
    pub session: String,
    /// The adapter's name.
    pub adapter: String,
    /// Whose it is.
    pub by: String,
    /// Whether its owner allows acting on it.
    pub control: bool,
}

/// A name from the host in one line.
pub(crate) fn clean(v: &Value) -> Option<String> {
    let text: String = v.as_str()?.chars().filter(|c| !c.is_control()).collect();
    (!text.is_empty()).then(|| text.chars().take(80).collect())
}

impl SharedDebug {
    /// From one entry; `None` for an own, an unshared or a malformed one.
    pub fn from_json(v: &Value) -> Option<Self> {
        let control = match v["mode"].as_str()? {
            "read" => false,
            "control" => true,
            _ => return None,
        };
        (v["own"] != true).then_some(())?;
        Some(Self {
            session: v["session"].as_str()?.to_owned(),
            adapter: clean(&v["adapter"])?,
            by: clean(&v["by"])?,
            control,
        })
    }

    /// The session and whose it is.
    pub fn title(&self) -> String {
        t!(
            "d2-debug-of",
            adapter = self.adapter.as_str(),
            name = self.by.as_str()
        )
    }

    /// The row in the Debug tool window.
    pub fn label(&self) -> String {
        format!(
            "{} · {}",
            self.title(),
            if self.control {
                protected!("d2-may-watch-control").to_string()
            } else {
                protected!("d2-may-watch-only").to_string()
            }
        )
    }
}

/// Takes the `room.debug` notification `p` into `list`; the status line, if it is one.
pub fn news(list: &mut Vec<SharedDebug>, p: &Value) -> Option<String> {
    let id = p["session"].as_str()?;
    let known = list.iter().position(|s| s.session == id);
    match SharedDebug::from_json(p) {
        Some(s) => {
            let note = protected!(
                "d2-debug-shares",
                name = s.by.as_str(),
                adapter = s.adapter.as_str()
            )
            .to_string();
            match known {
                Some(i) => list[i] = s,
                None => list.push(s),
            }
            Some(note)
        }
        None if p["mode"] == "off" => {
            let gone = list.remove(known?);
            Some(t!("d2-debug-stopped", name = gone.by.as_str()))
        }
        None => None,
    }
}

/// Cuts what the adapter sends into messages, from the first whole one on.
#[derive(Default)]
struct Messages(Vec<u8>);

impl Messages {
    fn feed(&mut self, bytes: &[u8]) -> Vec<Value> {
        const HEADER: &[u8] = b"Content-Length:";
        self.0.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            // What the host kept may begin inside a message.
            let Some(at) = self.0.windows(HEADER.len()).position(|w| w == HEADER) else {
                let keep = self.0.len().min(HEADER.len() - 1);
                self.0.drain(..self.0.len() - keep);
                return out;
            };
            self.0.drain(..at);
            let Some(end) = self.0.windows(4).position(|w| w == b"\r\n\r\n") else {
                return out;
            };
            let length = std::str::from_utf8(&self.0[HEADER.len()..end])
                .ok()
                .and_then(|h| h.lines().next()?.trim().parse::<usize>().ok())
                .filter(|n| *n <= MAX_MESSAGE);
            let Some(length) = length else {
                self.0.drain(..HEADER.len());
                continue;
            };
            let total = end + 4 + length;
            if self.0.len() < total {
                return out;
            }
            match serde_json::from_slice(&self.0[end + 4..total]) {
                Ok(v) => {
                    out.push(v);
                    self.0.drain(..total);
                }
                Err(_) => {
                    self.0.drain(..HEADER.len());
                }
            }
        }
    }
}

/// What the watched session is doing, from the adapter's messages alone.
#[derive(Default)]
struct Seen {
    messages: Messages,
    paused: bool,
    thread: i64,
    /// A stop whose stack this member still has to ask for.
    stop: Option<String>,
    code: Option<i64>,
    ended: bool,
}

impl Seen {
    fn runs(&mut self) -> Vec<Update> {
        self.stop = None;
        if std::mem::replace(&mut self.paused, false) {
            vec![Update::Running]
        } else {
            Vec::new()
        }
    }

    /// The updates `message` gives; `control`: the stack of a stop is asked for, else it is the
    /// one its owner's window asked for.
    fn take(&mut self, message: &Value, control: bool) -> Vec<Update> {
        let body = &message["body"]; // not-shown: the debug protocol and the mark of our own lines
        // not-shown: a field of the protocol or of the room's answer
        if message["type"] == "response" && message["success"] == true {
            // not-shown: the debug protocol and the mark of our own lines
            return match message["command"].as_str().unwrap_or_default() {
                // not-shown: the debug protocol and the mark of our own lines
                "continue" | "next" | "stepIn" | "stepOut" => self.runs(),
                "stackTrace" if self.paused && !control => {
                    vec![Update::Frames(parse_frames(body), Vec::new())]
                }
                _ => Vec::new(),
            };
        }
        // not-shown: a field of the protocol or of the room's answer
        if message["type"] != "event" {
            // not-shown: the debug protocol and the mark of our own lines
            return Vec::new();
        }
        // not-shown: a field of the protocol or of the room's answer
        match message["event"].as_str().unwrap_or_default() {
            // not-shown: the debug protocol and the mark of our own lines
            "stopped" => {
                self.paused = true;
                self.thread = body["threadId"].as_i64().unwrap_or(self.thread);
                let reason = body["reason"].as_str().unwrap_or("paused").to_owned();
                if control {
                    self.stop = Some(reason);
                    return Vec::new();
                }
                vec![Update::Stopped {
                    reason,
                    frames: Vec::new(),
                    locals: Vec::new(),
                }]
            }
            "continued" => self.runs(),
            "output" if body["category"] != "telemetry" => body["output"]
                .as_str()
                .map(|t| Update::Output(t.to_owned()))
                .into_iter()
                .collect(),
            "exited" => {
                self.code = body["exitCode"].as_i64();
                Vec::new()
            }
            "terminated" => {
                self.ended = true;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}

/// Watches `shared`; the files of its frames are those of the window's stand-in folder.
pub fn watch(
    live: &LiveProject,
    shared: &SharedDebug,
    stand_in: &Path,
) -> Result<Controller, RpcError> {
    let news = live.listen_host("room.debug");
    // From the beginning of what the host kept: the program may have stopped already.
    let watched = live.host_call(
        "dap.watch",
        json!({ "session": shared.session, "from": 0 }),
        LIMIT,
    )?;
    let (commands, command_rx) = channel();
    let (tx, updates) = channel();
    let member = Member {
        live: live.clone(),
        conn: live.host_connection(),
        stream: watched["stream"].as_u64().unwrap_or_default() as u32,
        shared: shared.clone(),
        paths: PathMap::new(stand_in, &live.folder()),
        news,
        tx,
        seen: Seen::default(),
    };
    std::thread::Builder::new()
        .name("room-debug".into())
        .spawn(move || member.run(&command_rx))
        .map_err(|e| {
            RpcError::new(
                ferris_idea_session::ErrorCode::Internal,
                t!("d2-debug-no-thread", why = e.to_string()),
            )
        })?;
    Ok(Controller::from_parts(commands, updates))
}

struct Member {
    live: LiveProject,
    conn: Option<Connection>,
    stream: u32,
    shared: SharedDebug,
    paths: PathMap,
    news: Receiver<(String, Value)>,
    tx: Sender<Update>,
    seen: Seen,
}

impl Member {
    fn run(mut self, commands: &Receiver<Command>) {
        let _ = self.tx.send(Update::Running);
        let Some(conn) = self.conn.clone() else {
            let _ = self.tx.send(Update::Detached);
            return;
        };
        let last = loop {
            match commands.try_recv() {
                Ok(Command::Stop) | Err(TryRecvError::Disconnected) => {
                    conn.close_stream(self.stream, "done");
                    conn.drop_stream(self.stream);
                    break Update::Detached;
                }
                Ok(c) => self.command(c),
                Err(TryRecvError::Empty) => {}
            }
            while let Ok((_, p)) = self.news.try_recv() {
                if p["session"] == self.shared.session.as_str() {
                    self.shared.control = p["mode"] == "control";
                }
            }
            let (data, end) = conn.read_stream(self.stream, Duration::from_millis(50));
            let quiet = data.is_empty();
            for mut m in self.seen.messages.feed(&data) {
                self.paths.to_local(&mut m);
                for u in self.seen.take(&m, self.shared.control) {
                    let _ = self.tx.send(u);
                }
            }
            if self.seen.ended {
                conn.drop_stream(self.stream);
                break Update::Exited(self.seen.code);
            }
            if let Some(why) = end {
                if why == "done" {
                    break Update::Exited(self.seen.code);
                }
                self.say(&match why.as_str() {
                    "unshared" => t!("d2-debug-stopped-this", name = self.shared.by.as_str()),
                    _ => t!("d2-debug-watch-ended", why = why.as_str()),
                });
                break Update::Detached;
            }
            // Only the last stop of what came at once is looked at.
            if quiet && let Some(reason) = self.seen.stop.take() {
                self.stopped(reason);
            }
        };
        let _ = self.tx.send(last);
    }

    fn say(&self, text: &str) {
        let _ = self
            .tx
            .send(Update::Output(format!("[Ferris IDEA] {text}\n"))); // not-shown: the debug protocol and the mark of our own lines
    }

    /// One request of this member; the refusal or the adapter's own words when it fails.
    fn ask(&self, command: &str, mut arguments: Value) -> Result<Value, String> {
        // `source` carries a path; everything else passes unchanged.
        self.paths.to_host(&mut arguments);
        let answer = self
            .live
            .host_call(
                "dap.request",
                json!({ "session": self.shared.session, "command": command, "arguments": arguments }),
                LIMIT,
            )
            .map_err(|e| e.message)?;
        let mut response = answer["response"].clone();
        if response["success"] != true {
            // not-shown: the debug protocol and the mark of our own lines
            return Err(response["message"]
                .as_str()
                .map_or_else(|| t!("d2-debug-refused"), str::to_owned));
        }
        self.paths.to_local(&mut response);
        Ok(response["body"].take())
    }

    fn frames(&self, thread: i64) -> Result<Vec<Frame>, String> {
        self.ask(
            "stackTrace",
            json!({ "threadId": thread, "startFrame": 0, "levels": FRAMES }),
        )
        .map(|b| parse_frames(&b))
    }

    /// The variables of a frame's first cheap scope: its locals.
    fn locals(&self, frame: i64) -> Result<Vec<Variable>, String> {
        let body = self.ask("scopes", json!({ "frameId": frame }))?;
        let scope = body["scopes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|s| s["expensive"] != true)
            .and_then(|s| s["variablesReference"].as_i64());
        scope.map_or(Ok(Vec::new()), |r| self.children(r))
    }

    fn children(&self, reference: i64) -> Result<Vec<Variable>, String> {
        self.ask("variables", json!({ "variablesReference": reference }))
            .map(|b| parse_variables(&b).0)
    }

    fn stack(&self, thread: i64) -> Result<(Vec<Frame>, Vec<Variable>), String> {
        let frames = self.frames(thread)?;
        let locals = match frames.first() {
            Some(f) => self.locals(f.id)?,
            None => Vec::new(),
        };
        Ok((frames, locals))
    }

    fn stopped(&mut self, reason: String) {
        let (frames, locals) = self.stack(self.seen.thread).unwrap_or_else(|e| {
            self.say(&e);
            Default::default()
        });
        let _ = self.tx.send(Update::Stopped {
            reason,
            frames,
            locals,
        });
    }

    fn evaluate(&self, expression: &str, frame: i64) -> Result<String, String> {
        self.ask(
            "evaluate",
            json!({ "expression": expression, "frameId": frame, "context": "watch" }),
        )
        .map(|b| b["result"].as_str().unwrap_or_default().to_owned())
    }

    fn command(&mut self, command: Command) {
        let thread = json!({ "threadId": self.seen.thread });
        let step = match &command {
            Command::Continue => Some("continue"),
            Command::StepOver => Some("next"),
            Command::StepInto => Some("stepIn"),
            Command::StepOut => Some("stepOut"),
            Command::Pause => Some("pause"),
            _ => None,
        };
        if let Some(step) = step {
            // That the program runs again comes with the stream, in its order (behaviour 94).
            if let Err(e) = self.ask(step, thread) {
                self.say(&e);
            }
            return;
        }
        let update = match command {
            Command::Children(r) => self.children(r).map(|v| Update::Children(r, v)),
            Command::Frame(f) => self.locals(f).map(|v| Update::Locals(f, v)),
            Command::Thread(t) => self.stack(t).map(|(f, v)| {
                self.seen.thread = t;
                Update::Frames(f, v)
            }),
            Command::Evaluate(e, f) => {
                let value = self.evaluate(&e, f);
                Ok(Update::Evaluated(e, value))
            }
            Command::Watches(list, f) => Ok(Update::Watched(
                list.into_iter()
                    .map(|e| {
                        let v = self.evaluate(&e, f);
                        (e, v)
                    })
                    .collect(),
            )),
            // What the window sends by itself for an own session.
            Command::Breakpoints(..)
            | Command::Special(_)
            | Command::Settings(_)
            | Command::Render(..)
            | Command::Threads(..)
            | Command::Completions(..)
            | Command::SourcesChanged(_) => return,
            _ => Err(protected!("d2-debug-not-yours", name = self.shared.by.as_str()).to_string()),
        };
        match update {
            Ok(u) => {
                let _ = self.tx.send(u);
            }
            Err(e) => self.say(&e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_debugger::frame;

    /// SPEC-0323 v21 AK-66.
    #[test]
    fn what_others_share_is_listed_and_named_safely() {
        let mut list = Vec::new();
        let p = |mode: &str| {
            json!({"session": "d1", "adapter": "java-debug", "by": "Ada\u{1b}[31m", "client": "c2",
                "mode": mode})
        };
        let note = news(&mut list, &p("read")).unwrap();
        assert_eq!(note, "Ada[31m shares a debug session (java-debug)");
        assert_eq!(list[0].label(), "java-debug of Ada[31m · watch only");
        news(&mut list, &p("control"));
        assert_eq!((list.len(), list[0].control), (1, true));
        for odd in [json!({}), json!({"session": "d2", "mode": "x"}), p("off")] {
            news(&mut list, &odd);
        }
        assert!(list.is_empty());
        assert_eq!(news(&mut list, &p("off")), None, "it was not listed");
        let mut own = p("read");
        own["own"] = json!(true);
        assert_eq!(SharedDebug::from_json(&own), None);
    }

    /// SPEC-0323 v21 AK-66.
    #[test]
    fn the_adapters_messages_become_the_state_of_the_session() {
        let event = |e: &str, body: Value| json!({"type": "event", "event": e, "body": body});
        let answer = |c: &str, body: Value| json!({"type": "response", "command": c, "success": true, "body": body});
        let stopped = event("stopped", json!({"reason": "step", "threadId": 3}));
        // The host's buffer may begin inside a message, and pieces arrive in any size.
        let mut bytes = b"9, \"x\": 1}".to_vec();
        for m in [
            &event("output", json!({"category": "stdout", "output": "hi\n"})),
            &event("output", json!({"category": "telemetry", "output": "no"})),
            &stopped,
            &answer(
                "stackTrace",
                json!({"stackFrames": [{"id": 5, "name": "main", "line": 2}]}),
            ),
            &answer("next", json!({})),
        ] {
            bytes.extend(frame(m));
        }
        let mut seen = Seen::default();
        let mut got = Vec::new();
        for piece in bytes.chunks(7) {
            for m in seen.messages.feed(piece) {
                got.extend(seen.take(&m, false));
            }
        }
        assert_eq!(got.len(), 4, "{got:?}");
        assert_eq!(got[0], Update::Output("hi\n".into()));
        assert!(matches!(&got[1], Update::Stopped { reason, .. } if reason == "step"));
        assert!(matches!(&got[2], Update::Frames(f, _) if f[0].name == "main"));
        assert_eq!(
            got[3],
            Update::Running,
            "an adapter need not tell of a step"
        );

        // With control the member asks for the stack itself, once.
        assert!(seen.take(&stopped, true).is_empty());
        assert_eq!((seen.stop.as_deref(), seen.thread), (Some("step"), 3));
        seen.take(&event("exited", json!({"exitCode": 4})), true);
        seen.take(&event("terminated", json!({})), true);
        assert_eq!((seen.ended, seen.code), (true, Some(4)));
    }
}
