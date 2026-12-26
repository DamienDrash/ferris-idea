//! A debug session in a project room (`SPEC-0323` v17 behaviours 87–90): its owner shares it
//! read-only or for control, other members watch what the adapter sends, and members with the
//! `debug` right send requests of their own, which reach the adapter only between two of the
//! owner's messages and whose answers reach only them. Nothing here opens a port.

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ferris_idea_session::{Backend, Call, ErrorCode, Right, RpcError, StreamOut};
use serde_json::{Value, json};

use super::{Channel, Channels};
use crate::ring::Output;
use crate::{Whose, add, invalid, text};

/// The first sequence number of a member's request; an owner's client counts from 1 and never
/// gets this far.
const FIRST_SEQ: u64 = 1 << 30;
/// How long a member waits for the adapter's answer.
const ANSWER: Duration = Duration::from_secs(10);
/// The largest `arguments` of a member's request.
const MAX_ARGUMENTS: usize = 64 << 10;
/// A header longer than this is not DAP; the stream passes through unframed from then on.
const MAX_HEADER: usize = 1024;
/// The requests a member may send (behaviour 89); everything else stays the owner's.
const COMMANDS: [&str; 12] = [
    "continue",
    "next",
    "stepIn",
    "stepOut",
    "pause",
    "threads",
    "stackTrace",
    "scopes",
    "variables",
    "source",
    "exceptionInfo",
    "evaluate",
];

/// What goes to the adapter: the owner's bytes as they come, or a member's whole message.
pub(super) enum In {
    Owner(Vec<u8>),
    Member(Vec<u8>),
}

/// Cuts a byte stream into DAP messages (`Content-Length` header and body). A stream that does
/// not start like one passes through unchanged.
#[derive(Default)]
pub(super) struct Frames {
    buf: Vec<u8>,
    raw: bool,
}

const HEADER: &[u8] = b"content-length:";

impl Frames {
    /// The complete messages in what came so far, with `bytes`.
    pub(super) fn feed(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        if self.raw {
            return vec![bytes.to_vec()];
        }
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            let start = self.buf.len().min(HEADER.len());
            if !self.buf[..start].eq_ignore_ascii_case(&HEADER[..start]) {
                self.raw = true;
                out.push(std::mem::take(&mut self.buf));
                return out;
            }
            let Some(end) = self.buf.windows(4).position(|w| w == b"\r\n\r\n") else {
                if self.buf.len() > MAX_HEADER {
                    self.raw = true;
                    out.push(std::mem::take(&mut self.buf));
                }
                return out;
            };
            let length = std::str::from_utf8(&self.buf[HEADER.len()..end])
                .ok()
                .and_then(|h| h.lines().next())
                .and_then(|n| n.trim().parse::<usize>().ok());
            let Some(length) = length else {
                self.raw = true;
                out.push(std::mem::take(&mut self.buf));
                return out;
            };
            let total = end + 4 + length;
            if self.buf.len() < total {
                return out;
            }
            let rest = self.buf.split_off(total);
            out.push(std::mem::replace(&mut self.buf, rest));
        }
    }

    /// Whether the stream stands between two messages (never once it passes through unframed).
    pub(super) fn between(&self) -> bool {
        !self.raw && self.buf.is_empty()
    }

    /// What is left of an unfinished message.
    pub(super) fn rest(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.buf)
    }
}

/// Writes the owner's bytes and the members' messages to the adapter, a member's only between
/// two of the owner's messages (behaviour 89).
pub(super) fn write_loop(rx: mpsc::Receiver<In>, mut writer: Box<dyn Write + Send>) {
    let mut owner = Frames::default();
    let mut waiting: VecDeque<Vec<u8>> = VecDeque::new();
    let put = |w: &mut Box<dyn Write + Send>, b: &[u8]| w.write_all(b).and_then(|()| w.flush());
    while let Ok(i) = rx.recv() {
        let written = match i {
            In::Owner(bytes) => {
                let mut ok = owner
                    .feed(&bytes)
                    .iter()
                    .all(|m| put(&mut writer, m).is_ok());
                while ok
                    && owner.between()
                    && let Some(m) = waiting.pop_front()
                {
                    ok = put(&mut writer, &m).is_ok();
                }
                ok
            }
            In::Member(m) if owner.between() => put(&mut writer, &m).is_ok(),
            In::Member(m) => {
                waiting.push_back(m);
                true
            }
        };
        if !written {
            break;
        }
    }
}

/// How the owner shares a session (behaviour 87).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Off,
    Read,
    Control,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Read => "read",
            Mode::Control => "control",
        }
    }
}

/// The requests after whose success the program runs again.
const RESUMES: [&str; 4] = ["continue", "next", "stepIn", "stepOut"];

/// A member's request on its way.
struct Waiting {
    tx: mpsc::SyncSender<Value>,
    /// What everybody is told once the adapter resumed the program for it.
    continued: Option<Value>,
}

/// The room's part of one debug session: its mode and the members' requests on their way.
pub(super) struct Shared {
    mode: Mutex<Mode>,
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, Waiting>>,
    frames: Mutex<Frames>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            mode: Mutex::new(Mode::Off),
            next: AtomicU64::new(FIRST_SEQ),
            waiting: Mutex::default(),
            frames: Mutex::default(),
        }
    }
}

impl Shared {
    fn mode(&self) -> Mode {
        *self.mode.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Changes the mode; with `Off` every watcher's stream ends. One lock covers this and
    /// [`Shared::watch`], so nobody starts to watch a session that was just unshared.
    fn set_mode(&self, output: &Output, mode: Mode) {
        let mut now = self.mode.lock().unwrap_or_else(|e| e.into_inner());
        *now = mode;
        if mode == Mode::Off {
            output.unwatch("unshared");
        }
    }

    /// Sends the output from `from` to a member while the session is shared; the offset it
    /// starts at.
    fn watch(&self, output: &Output, out: StreamOut, from: u64) -> Option<u64> {
        let now = self.mode.lock().unwrap_or_else(|e| e.into_inner());
        if *now == Mode::Off {
            drop(now);
            out.close("unshared");
            return None;
        }
        let start = output.start_for(Some(from));
        output.watch(out, start);
        Some(start)
    }

    /// What the adapter sent: complete messages go to `output`, except the answers to members'
    /// requests, which go to those members and to nobody else. In place of an answer that says
    /// the program runs again, everybody gets a `continued` event with who did it: an adapter
    /// need not send one, and the owner would take the program for stopped (behaviour 94).
    pub(super) fn adapter_sent(&self, output: &Output, bytes: &[u8]) {
        let messages = self
            .frames
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .feed(bytes);
        let asked = self.next.load(Ordering::SeqCst) > FIRST_SEQ;
        for m in messages {
            match asked.then(|| self.members_answer(&m)).flatten() {
                None => output.push(&m),
                Some(Some(continued)) => output.push(&ferris_idea_debugger::frame(&continued)),
                Some(None) => {}
            }
        }
    }

    /// The adapter ended: an unfinished message still goes to the output, and no member waits on.
    pub(super) fn ended(&self, output: &Output) {
        let rest = self.frames.lock().unwrap_or_else(|e| e.into_inner()).rest();
        if !rest.is_empty() {
            output.push(&rest);
        }
        self.waiting
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// `Some` when `message` answers a member's request, with the event everybody gets for it;
    /// hands the answer over when the member still waits.
    fn members_answer(&self, message: &[u8]) -> Option<Option<Value>> {
        let at = message.windows(4).position(|w| w == b"\r\n\r\n")?;
        let v = serde_json::from_slice::<Value>(&message[at + 4..]).ok()?;
        let seq = v["request_seq"].as_u64().filter(|s| *s >= FIRST_SEQ)?;
        if v["type"] != "response" {
            return None;
        }
        let asked = self
            .waiting
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&seq);
        Some(asked.and_then(|w| {
            let continued = w.continued.filter(|_| v["success"] == true);
            let _ = w.tx.try_send(v);
            continued
        }))
    }

    /// Sends the request of the member `by` and waits for the adapter's answer. `granted` runs
    /// what it is given while the member's role grants `debug`, and says whether it did; no change
    /// of the role comes between the two (`SPEC-0323` v23 behaviour 99).
    fn request(
        &self,
        input: &mpsc::SyncSender<In>,
        granted: &dyn Fn(&mut dyn FnMut()) -> bool,
        by: &str,
        command: &str,
        arguments: Value,
    ) -> Result<Value, RpcError> {
        let seq = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::sync_channel(1);
        let continued = RESUMES.contains(&command).then(|| {
            json!({ "seq": 0, "type": "event", "event": "continued",
                "body": { "threadId": arguments["threadId"], "by": by } })
        });
        let resumes = continued.is_some();
        self.waiting
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(seq, Waiting { tx, continued });
        let message = json!({
            "seq": seq, "type": "request", "command": command, "arguments": arguments,
        });
        let unavailable = |why: &str| {
            self.waiting
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&seq);
            RpcError::new(ErrorCode::Unavailable, why.to_owned())
        };
        {
            // Under the lock of the mode: nothing is sent once the owner took control back.
            let now = self.mode.lock().unwrap_or_else(|e| e.into_inner());
            if *now != Mode::Control {
                let _ = unavailable("");
                return Err(watching_only());
            }
            // A member never waits for a full queue; that is the owner's.
            let mut sent = Ok(());
            if !granted(&mut || {
                sent = input.try_send(In::Member(ferris_idea_debugger::frame(&message)));
            }) {
                let _ = unavailable("");
                return Err(RpcError::new(
                    ErrorCode::NotGranted,
                    "your role in the room does not allow debugging any more",
                ));
            }
            sent.map_err(|e| match e {
                mpsc::TrySendError::Full(_) => unavailable("the debug adapter is busy"),
                mpsc::TrySendError::Disconnected(_) => unavailable("the debug session has ended"),
            })?;
        }
        rx.recv_timeout(ANSWER).map_err(|e| match e {
            // A late answer still tells everybody that the program runs.
            mpsc::RecvTimeoutError::Timeout if resumes => RpcError::new(
                ErrorCode::Unavailable,
                "the debug adapter did not answer within 10 s",
            ),
            mpsc::RecvTimeoutError::Timeout => {
                unavailable("the debug adapter did not answer within 10 s")
            }
            mpsc::RecvTimeoutError::Disconnected => unavailable("the debug session has ended"),
        })
    }
}

/// Where a member's request has passed its checks and has not been handed over yet; a test lets an
/// admin act at exactly this point.
#[cfg(test)]
static BEFORE_LOCK: Mutex<Option<Box<dyn FnOnce() + Send>>> = Mutex::new(None);

/// How many requests have been handed over or dropped after their first checks.
#[cfg(test)]
static HANDED_OVER: AtomicU64 = AtomicU64::new(0);

fn before_lock() {
    #[cfg(test)]
    {
        let act = BEFORE_LOCK.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(act) = act {
            act();
        }
    }
}

fn watching_only() -> RpcError {
    RpcError::new(
        ErrorCode::NotGranted,
        "this debug session is shared for watching only",
    )
}

fn missing(id: &str) -> RpcError {
    RpcError::new(ErrorCode::NotFound, format!("no debug session {id}"))
}

/// The session of the call: the caller's own, or another member's that is shared.
fn session_of(call: &Call, channels: &Channels) -> Result<(String, Arc<Channel>, Whose), RpcError> {
    let id = text(&call.params, "session")?.to_owned();
    let c = channels
        .map
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
        .cloned()
        .ok_or_else(|| missing(&id))?;
    let whose = crate::whose(call, &c.owner, "debug session", &id)?;
    if matches!(whose, Whose::Member(_)) && c.shared.mode() == Mode::Off {
        return Err(missing(&id));
    }
    Ok((id, c, whose))
}

/// Binds `dap.share`, `dap.list`, `dap.watch` and `dap.request`.
pub(super) fn bind(backend: &Backend, channels: &Arc<Channels>) {
    // Another sharing begins with nothing shared (`SPEC-0323` behaviour 112).
    let c = Arc::clone(channels);
    backend.on_room_end(Box::new(move || {
        let map = c.map.lock().unwrap_or_else(|e| e.into_inner());
        map.values()
            .for_each(|c| c.shared.set_mode(&c.output, Mode::Off));
    }));
    let c = Arc::clone(channels);
    add(
        backend,
        "dap",
        "dap.share",
        Right::Debug,
        true,
        move |call| {
            let (id, channel) = c.get(call)?;
            let mode = match call.params["mode"].as_str() {
                Some("off") => Mode::Off,
                Some("read") => Mode::Read,
                Some("control") => Mode::Control,
                _ => return Err(invalid("`mode` must be off, read or control")),
            };
            channel.shared.set_mode(&channel.output, mode);
            if let Some(b) = call.session.backend_now()
                && let Some(seat) = b.room_seat(call.session.id()).filter(|s| !s.guest)
            {
                b.notify_room_members(
                    "room.debug",
                    json!({ "session": id, "adapter": channel.adapter, "by": seat.name,
                    "client": seat.client, "mode": mode.name() }),
                    call.session.id(),
                );
            }
            Ok(json!({ "session": id, "mode": mode.name() }))
        },
    );
    let c = Arc::clone(channels);
    add(
        backend,
        "dap",
        "dap.list",
        Right::View,
        false,
        move |call| {
            let map = c.map.lock().unwrap_or_else(|e| e.into_inner());
            let mut list: Vec<Value> = map
                .iter()
                .filter_map(|(id, x)| {
                    let whose = crate::whose(call, &x.owner, "debug session", id).ok()?;
                    let mode = x.shared.mode();
                    let mut v = json!({ "session": id, "adapter": x.adapter, "mode": mode.name(),
                        "child": x.child, "seconds": x.started.elapsed().as_secs(),
                        // As `dap.stop`: only the owner's.
                        "stop": matches!(whose, Whose::Own) && crate::holds(call, Right::Debug) });
                    match whose {
                        Whose::Own => v["own"] = json!(true),
                        Whose::Member(_) if mode == Mode::Off => return None,
                        // `crate::whose` never says so; debug sessions are not shown this way.
                        Whose::Device(_) => return None,
                        Whose::Member(seat) => {
                            v["own"] = json!(false);
                            v["by"] = json!(seat.name);
                            v["client"] = json!(seat.client);
                        }
                    }
                    Some(v)
                })
                .collect();
            list.sort_by_key(|v| v["session"].as_str().unwrap_or_default().to_owned());
            Ok(json!({ "sessions": list }))
        },
    );
    let c = Arc::clone(channels);
    add(
        backend,
        "dap",
        "dap.watch",
        Right::View,
        false,
        move |call| {
            let (id, channel, whose) = session_of(call, &c)?;
            if matches!(whose, Whose::Own) {
                return Err(invalid("one's own debug session is joined with dap.attach"));
            }
            let out = call.session.open_stream().ok_or_else(|| {
                RpcError::new(ErrorCode::Unavailable, "the session has no connection now")
            })?;
            let stream = out.id();
            let from = call.params["from"].as_u64().unwrap_or(u64::MAX);
            let start = channel
                .shared
                .watch(&channel.output, out, from)
                .ok_or_else(|| missing(&id))?;
            Ok(json!({ "session": id, "stream": stream, "from": start }))
        },
    );
    let c = Arc::clone(channels);
    add(
        backend,
        "dap",
        "dap.request",
        Right::Debug,
        true,
        move |call| {
            let (id, channel, whose) = session_of(call, &c)?;
            let command = text(&call.params, "command")?;
            if matches!(whose, Whose::Own) {
                return Err(invalid("the owner sends requests on the session's stream"));
            }
            if channel.shared.mode() != Mode::Control {
                return Err(watching_only());
            }
            if !COMMANDS.contains(&command) {
                return Err(invalid(format!(
                    "{command} stays with the session's owner; a member may send {}",
                    COMMANDS.join(", ")
                )));
            }
            let arguments = match &call.params["arguments"] {
                Value::Null => json!({}),
                v @ Value::Object(_) if v.to_string().len() <= MAX_ARGUMENTS => v.clone(),
                _ => return Err(invalid("`arguments` must be an object of at most 64 KiB")),
            };
            let _ = call.capability.set(format!("dap {command}"));
            let b = crate::backend_of(call)?;
            let sid = call.session.id();
            let by = b.room_seat(sid).map(|s| s.name).unwrap_or_default();
            before_lock();
            let granted = |act: &mut dyn FnMut()| {
                let ran = b.while_granted(sid, Right::Debug, act);
                #[cfg(test)]
                HANDED_OVER.fetch_add(1, Ordering::SeqCst);
                ran
            };
            let answer =
                channel
                    .shared
                    .request(&channel.input, &granted, &by, command, arguments)?;
            Ok(json!({ "session": id, "response": answer }))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_debugger::frame;

    /// A member whose role stays.
    fn always(act: &mut dyn FnMut()) -> bool {
        act();
        true
    }

    fn message(seq: u64, kind: &str, extra: Value) -> Vec<u8> {
        let mut v = json!({ "seq": seq, "type": kind });
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        frame(&v)
    }

    /// A writer the test reads back.
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// SPEC-0323 v17 AK-57.
    #[test]
    fn a_members_request_waits_for_the_owners_message() {
        let owner = [
            message(1, "request", json!({"command": "threads"})),
            message(2, "request", json!({"command": "stackTrace"})),
        ]
        .concat();
        let member = message(FIRST_SEQ, "request", json!({"command": "pause"}));
        for cut in [1, 7, 20, owner.len() / 2 + 3] {
            let sink = Sink::default();
            let (tx, rx) = mpsc::sync_channel(16);
            let writer = Box::new(sink.clone());
            let t = std::thread::spawn(move || write_loop(rx, writer));
            tx.send(In::Owner(owner[..cut].to_vec())).unwrap();
            tx.send(In::Member(member.clone())).unwrap();
            tx.send(In::Owner(owner[cut..].to_vec())).unwrap();
            drop(tx);
            t.join().unwrap();
            let written = sink.0.lock().unwrap().clone();
            let mut frames = Frames::default();
            let got = frames.feed(&written);
            // The owner's bytes arrive unchanged and whole; the member's message stands between two.
            let first = message(1, "request", json!({"command": "threads"}));
            let at = got
                .iter()
                .position(|m| *m == member)
                .expect("member's message");
            assert!(
                got.iter()
                    .filter(|m| **m != member)
                    .cloned()
                    .collect::<Vec<_>>()
                    .concat()
                    == owner
            );
            assert!(at >= 1 && got[0] == first, "cut {cut}");
            assert!(frames.between());
        }
        // A stream that is not DAP passes through and never takes a member's message.
        let mut raw = Frames::default();
        assert_eq!(raw.feed(b"ping"), vec![b"ping".to_vec()]);
        assert!(!raw.between());
    }

    /// SPEC-0323 v17 AK-57.
    #[test]
    fn a_members_answer_reaches_only_the_member() {
        let shared = Arc::new(Shared::default());
        let output = Output::default();
        let (tx, rx) = mpsc::sync_channel(4);
        shared.set_mode(&output, Mode::Control);
        let asking = {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || shared.request(&tx, &always, "Rita", "threads", json!({})))
        };
        let In::Member(sent) = rx.recv().unwrap() else {
            panic!("a member's message")
        };
        assert!(String::from_utf8_lossy(&sent).contains(&format!("\"seq\":{FIRST_SEQ}")));
        let answer = message(
            9,
            "response",
            json!({"request_seq": FIRST_SEQ, "command": "threads",
            "success": true, "body": {"threads": []}}),
        );
        let owners = message(10, "response", json!({"request_seq": 1, "success": true}));
        let event = message(11, "event", json!({"event": "stopped"}));
        let all = [answer, owners.clone(), event.clone()].concat();
        for chunk in all.chunks(13) {
            shared.adapter_sent(&output, chunk);
        }
        let got = asking.join().unwrap().unwrap();
        assert_eq!(got["body"]["threads"], json!([]));
        // The output holds the owner's answer and the event, nothing of the member's answer.
        let seen = (owners.len() + event.len()) as u64;
        assert_eq!(output.start_for(None), 0);
        assert_eq!(output.start_for(Some(u64::MAX)), seen);
        // A late answer to a member is kept out too.
        let late = message(12, "response", json!({"request_seq": FIRST_SEQ + 5}));
        shared.adapter_sent(&output, &late);
        assert_eq!(output.start_for(Some(u64::MAX)), seen);
    }

    /// SPEC-0323 v20 AK-64: everybody learns that a member's step made the program run.
    #[test]
    fn a_members_step_tells_everybody_that_the_program_runs() {
        let shared = Arc::new(Shared::default());
        let output = Output::default();
        shared.set_mode(&output, Mode::Control);
        for (command, success, told) in [
            ("next", true, true),
            ("next", false, false),
            ("pause", true, false),
        ] {
            let (tx, rx) = mpsc::sync_channel(4);
            let before = output.start_for(Some(u64::MAX));
            let asking = {
                let shared = Arc::clone(&shared);
                std::thread::spawn(move || {
                    shared.request(&tx, &always, "Rita", command, json!({"threadId": 3}))
                })
            };
            let In::Member(sent) = rx.recv().unwrap() else {
                panic!("a member's message")
            };
            let at = sent.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
            let seq = serde_json::from_slice::<Value>(&sent[at + 4..]).unwrap()["seq"].clone();
            let answer = json!({"request_seq": seq, "command": command, "success": success});
            shared.adapter_sent(&output, &message(9, "response", answer));
            assert_eq!(asking.join().unwrap().unwrap()["success"], success);
            let event = frame(&json!({"seq": 0, "type": "event", "event": "continued",
                "body": {"threadId": 3, "by": "Rita"}}));
            let more = output.start_for(Some(u64::MAX)) - before;
            assert_eq!(more, if told { event.len() as u64 } else { 0 }, "{command}");
        }
    }

    /// SPEC-0323 v17 AK-57: a request counts only while the owner shares control, never blocks on
    /// a full queue, and ends with the session instead of waiting.
    #[test]
    fn a_members_request_needs_control_and_never_blocks() {
        let shared = Arc::new(Shared::default());
        let output = Output::default();
        let (tx, rx) = mpsc::sync_channel(1);
        for mode in [Mode::Off, Mode::Read] {
            shared.set_mode(&output, mode);
            let e = shared
                .request(&tx, &always, "Rita", "pause", json!({}))
                .unwrap_err();
            assert_eq!(e.code, ErrorCode::NotGranted);
            assert!(rx.try_recv().is_err(), "nothing reaches the adapter");
        }
        shared.set_mode(&output, Mode::Control);
        tx.send(In::Owner(b"x".to_vec())).unwrap();
        let e = shared
            .request(&tx, &always, "Rita", "pause", json!({}))
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Unavailable);
        assert!(e.message.contains("busy"), "{e}");
        assert!(shared.waiting.lock().unwrap().is_empty());
        let _ = rx.recv().unwrap();
        let asking = {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || shared.request(&tx, &always, "Rita", "pause", json!({})))
        };
        assert!(matches!(rx.recv().unwrap(), In::Member(_)));
        shared.ended(&output);
        let e = asking.join().unwrap().unwrap_err();
        assert!(e.message.contains("has ended"), "{e}");
    }

    /// SPEC-0323 v23 AK-69: `runner` taken away between the check of a request and the adapter.
    /// The adapter is `cat`, so the owner reads back whatever reaches it.
    #[cfg(unix)]
    #[test]
    fn taking_runner_away_at_the_moment_a_member_steps_wins() {
        use ferris_idea_session::room::{self, RoomConfig};
        use ferris_idea_session::{BackendConfig, ClientSession, Peer, in_process};
        const LIMIT: Duration = Duration::from_secs(30);
        let dir = std::env::temp_dir().join(format!("idc-dap-role-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("p")).unwrap();
        let dir = dir.canonicalize().unwrap();
        ferris_idea_core::trust::trust_for_process(&dir.join("p"));
        let b = Backend::new(BackendConfig {
            folder: Some(dir.join("p")),
            state_dir: Some(dir.join("state")),
            peer: "ssh:owner@10.0.0.9".into(),
            rights: Right::ALL.to_vec(),
            ..BackendConfig::default()
        });
        room::bind(&b, RoomConfig::default());
        crate::bind(
            &b,
            crate::HostOptions {
                language_servers: false,
                extra_adapters: vec![("echo".into(), vec!["cat".into()])],
                ..crate::HostOptions::default()
            },
        );
        let folder = dir.join("p").display().to_string();
        let open = |peer: Option<Peer>| {
            let (window, server) = in_process();
            let bb = b.clone();
            std::thread::spawn(move || match peer {
                Some(p) => bb.serve_as(server, p),
                None => bb.serve(server),
            });
            ClientSession::open(window, &folder, "t", "h", None).unwrap()
        };
        let own = open(None);
        own.call("room.create", json!({"name": "demo"})).unwrap();
        let link = own.call("room.share", json!({"role": "editor"})).unwrap()["link"].clone();
        let hers = || {
            open(Some(Peer {
                name: "device:rita:rita".into(),
                rights: Right::ALL.to_vec(),
            }))
        };
        let rita = hers();
        rita.call("room.join", json!({"link": link})).unwrap();
        let runner = json!({"person": "device:rita", "role": "runner"});
        own.call("room.set_role", runner).unwrap();
        let rita = hers();
        let back = rita.call("room.join", json!({})).unwrap();
        assert_eq!(back["role"], "runner");
        let started = own.call("dap.start", json!({"adapter": "echo"})).unwrap();
        let stream = started["stream"].as_u64().unwrap() as u32;
        let oc = own.connection().unwrap();
        oc.open_sending(stream);
        own.call(
            "dap.share",
            json!({"session": started["session"], "mode": "control"}),
        )
        .unwrap();

        let owner = oc.clone();
        *BEFORE_LOCK.lock().unwrap() = Some(Box::new(move || {
            let params = json!({"person": "device:rita", "role": "editor"});
            owner.call("room.set_role", params, LIMIT).unwrap();
        }));
        let step = json!({"session": started["session"], "command": "next"});
        assert!(rita.call("dap.request", step).is_err());
        assert!(BEFORE_LOCK.lock().unwrap().is_none(), "the owner acted");
        // Her session ended before the request was answered; wait until it was handled.
        let t0 = std::time::Instant::now();
        while HANDED_OVER.load(Ordering::SeqCst) == 0 && t0.elapsed() < LIMIT {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(HANDED_OVER.load(Ordering::SeqCst), 1);
        oc.send_data(
            stream,
            &message(1, "request", json!({"command": "threads"})),
            LIMIT,
        )
        .unwrap();
        let t0 = std::time::Instant::now();
        let mut seen = Vec::new();
        while t0.elapsed() < LIMIT && !String::from_utf8_lossy(&seen).contains("threads") {
            seen.extend(oc.read_stream(stream, Duration::from_millis(100)).0);
        }
        let seen = String::from_utf8_lossy(&seen).into_owned();
        assert!(seen.contains("threads") && !seen.contains("next"), "{seen}");
        drop((own, rita));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
