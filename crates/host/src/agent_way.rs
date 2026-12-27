//! An AI agent for a person's call (`SPEC-0386` behaviours 67b, 67h): the agent host in a workspace asks
//! the server with [`OPEN`], and the server makes the agent only while a call of that person that names it
//! is under way, once for each call. Its input and output are one stream of the person's inner session,
//! whose bytes the server carries and does not read.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::Duration;

use ferris_idea_session::backend::{Call, SessionHandle};
use ferris_idea_session::{
    Backend, Connection, Handler, Right, RpcError, StreamIn, StreamOut, TOO_LARGE,
};
use serde_json::{Value, json};

use crate::workspace::{Workspace, lock};

/// What the inner agent host asks with, an event of the person's inner session.
pub const OPEN: &str = "agent.open";
/// How the server answers there: `{n, error}`, without `error` when the agent runs.
pub const OPENED: &str = "agent.opened";
/// How it tells there that the agent ended: `{n, why}`.
pub const ENDED: &str = "agent.ended";
/// Why an agent ends with the inner session of its person.
pub(crate) const GONE: &str = "the person's session ended";
/// Why it ends with the workspace's end of its input or with the connection there.
const LOST: &str = "the workspace ended it";
/// The tool whose call starts an agent.
const TOOL: &str = "agent_host_start";
/// Most bytes in one piece.
const PIECE: usize = 64 * 1024;
/// Most bytes on the way to the agent that it has not taken.
const MOST: usize = 1 << 20;
/// How long the inner backend may take to answer.
const STEP: Duration = Duration::from_secs(20);
/// Longer than any agent runs.
const FOREVER: Duration = Duration::from_secs(100 * 3600);
/// How often it is looked whether both sides live.
const TICK: Duration = Duration::from_millis(200);

/// What the server needs to start an agent; everything else is in its own file.
pub struct AgentCall<'a> {
    /// The person's session with the server.
    pub session: &'a SessionHandle,
    /// The definition's id, as the person's call names it.
    pub agent: &'a str,
    /// The name of the agent's worktree, as the workspace says it: the server checks it.
    pub worktree: &'a str,
}

/// Ends an agent for a reason.
pub type End = Arc<dyn Fn(&str) + Send + Sync>;

/// The way to an agent that runs.
pub struct AgentWay {
    /// Its output; it ends with the agent.
    pub reader: Box<dyn Read + Send>,
    /// Its input.
    pub writer: Box<dyn Write + Send>,
    /// Ends the agent for this reason, credential first; once, also when called again.
    pub end: End,
    /// Why it ended, asked after its output ended.
    pub why: Box<dyn Fn() -> String + Send>,
}

/// The calls of one person under way that start an agent, and whether each was used.
#[derive(Default)]
pub(crate) struct Starting(Mutex<Vec<(Arc<AtomicBool>, String)>>);

/// One such call; it is over when this is dropped.
pub(crate) struct Permit(Arc<Starting>, Arc<AtomicBool>);

impl Drop for Permit {
    fn drop(&mut self) {
        lock(&self.0.0).retain(|(used, _)| !Arc::ptr_eq(used, &self.1));
    }
}

impl Starting {
    /// The call `method` begins, when it starts an agent: the agent it names, as it passed outside.
    pub fn begin(self: &Arc<Self>, method: &str, params: &Value) -> Option<Permit> {
        let arguments = &params["arguments"];
        let starts =
            method == "mcp.call" && params["tool"] == TOOL && arguments["dry_run"] == false;
        let agent = arguments["agent"].as_str().filter(|_| starts)?;
        let used = Arc::new(AtomicBool::new(false));
        lock(&self.0).push((Arc::clone(&used), agent.to_owned()));
        Some(Permit(Arc::clone(self), used))
    }

    /// Whether a call under way names `agent` and was not used; it is now.
    fn take(&self, agent: &str) -> bool {
        lock(&self.0)
            .iter()
            .any(|(used, named)| named == agent && !used.swap(true, Ordering::SeqCst))
    }
}

/// The agents of one inner session, ended with it.
#[derive(Default)]
pub(crate) struct Agents {
    pub starting: Arc<Starting>,
    /// How each is ended; `None` after [`Agents::end`].
    ends: Mutex<Option<Vec<End>>>,
    begun: AtomicBool,
}

/// What [`OPEN`] says, in its exact form.
struct Asked {
    n: String,
    agent: String,
    worktree: String,
    stream: u32,
}

impl Asked {
    /// `None` for any other form: an image, a command or an option cannot be said.
    fn read(params: &Value) -> Option<Self> {
        const FIELDS: [&str; 4] = ["n", "agent", "worktree", "stream"];
        // `seq` is the session's own, in every event.
        let known = |k: &String| k == "seq" || FIELDS.contains(&k.as_str());
        let all = params.as_object().filter(|p| p.keys().all(known))?;
        let text = |key: &str, most: usize| {
            let v = all.get(key)?.as_str()?;
            (!v.is_empty() && v.len() <= most).then(|| v.to_owned())
        };
        Some(Self {
            n: text("n", 64)?,
            agent: text("agent", 64)?,
            worktree: text("worktree", 64)?,
            stream: all.get("stream")?.as_u64()?.try_into().ok()?,
        })
    }
}

impl Agents {
    /// Ends every agent for `why`, and each that still starts when it is there.
    pub fn end(&self, why: &str) {
        self.begun.store(true, Ordering::SeqCst);
        for end in lock(&self.ends).take().unwrap_or_default() {
            end(why);
        }
    }

    /// Follows [`OPEN`] on a thread of its own, since a start takes a while; `false` when it is to be
    /// dropped and counted.
    pub fn open(
        self: &Arc<Self>,
        params: &Value,
        conn: &Connection,
        session: &SessionHandle,
        workspace: &Arc<dyn Workspace>,
    ) -> bool {
        let Some(asked) = Asked::read(params) else {
            return false;
        };
        let may = self.starting.take(&asked.agent);
        let (me, conn, session) = (Arc::clone(self), conn.clone(), session.clone());
        let workspace = Arc::clone(workspace);
        std::thread::spawn(move || {
            let made = if may {
                workspace.agent(&AgentCall {
                    session: &session,
                    agent: &asked.agent,
                    worktree: &asked.worktree,
                })
            } else {
                Err("no call that starts this agent is under way; nothing was started".into())
            };
            match made {
                Ok(way) => me.carry(&asked, way, &conn),
                Err(why) => {
                    conn.close_stream(asked.stream, "refused");
                    let _ = conn.call(OPENED, json!({"n": asked.n, "error": why}), STEP);
                }
            }
        });
        may
    }

    /// Keeps how `way` is ended; `false` when the session ended meanwhile, and the agent with it.
    fn keep(&self, way: &AgentWay) -> bool {
        let mut ends = lock(&self.ends);
        if !self.begun.load(Ordering::SeqCst) {
            ends.get_or_insert_with(Vec::new).push(Arc::clone(&way.end));
            return true;
        }
        drop(ends);
        (way.end)(GONE);
        false
    }

    /// Carries the agent's input and output until one side ends.
    fn carry(&self, asked: &Asked, way: AgentWay, conn: &Connection) {
        let kept = self.keep(&way);
        let AgentWay {
            mut reader,
            mut writer,
            end,
            why,
        } = way;
        let n = asked.stream;
        conn.open_sending(n);
        let told = kept && conn.call(OPENED, json!({ "n": asked.n }), STEP).is_ok();
        if !told {
            // One reason for a lost connection, however early it is lost.
            end(if conn.alive() {
                "the workspace does not answer"
            } else {
                LOST
            });
        }
        // What the workspace sends goes to the agent through a queue of its own: one that does not read
        // holds up nobody, and a workspace that does not wait for it loses it.
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        let waiting = Arc::new(AtomicUsize::new(0));
        let taken = Arc::clone(&waiting);
        std::thread::spawn(move || {
            for bytes in rx {
                for piece in bytes.chunks(PIECE) {
                    if writer
                        .write_all(piece)
                        .and_then(|()| writer.flush())
                        .is_err()
                    {
                        return;
                    }
                    taken.fetch_sub(piece.len(), Ordering::SeqCst);
                }
            }
        });
        let over = Arc::new(AtomicBool::new(false));
        let (from, halt, stop) = (conn.clone(), Arc::clone(&over), Arc::clone(&end));
        let input = std::thread::spawn(move || {
            let why = loop {
                let (data, done) = from.read_stream(n, TICK);
                let more = data.len();
                // Past the connection's own limit what came is gone, and only the reason tells of it.
                let flood = done.as_deref() == Some(TOO_LARGE);
                if flood || waiting.fetch_add(more, Ordering::SeqCst) + more > MOST {
                    break "the workspace sent more than 1 MiB before the agent took it";
                }
                if more > 0 && tx.send(data).is_err() {
                    break "it takes no input any more";
                }
                if done.is_some() || !from.alive() {
                    break LOST;
                }
                if halt.load(Ordering::SeqCst) {
                    return;
                }
            };
            stop(why);
            // The output may wait for credit that never comes.
            from.close_stream(n, "closed");
        });
        let mut piece = vec![0u8; PIECE];
        while let Ok(got @ 1..) = reader.read(&mut piece) {
            // Without the workspace's credit the agent's output waits, as long as the connection lives and
            // the stream is open.
            let sent = conn.send_data(n, &piece[..got], FOREVER).is_ok();
            if !sent {
                break;
            }
        }
        over.store(true, Ordering::SeqCst);
        end("its program ended");
        let _ = input.join();
        if let Some(ends) = lock(&self.ends).as_mut() {
            ends.retain(|e| !Arc::ptr_eq(e, &end));
        }
        conn.close_stream(n, "done");
        conn.drop_stream(n);
        let _ = conn.call(ENDED, json!({"n": asked.n, "why": why()}), STEP);
    }
}

/// How long the inner agent host waits for its agent, whose image the engine may have to pull.
const START: Duration = Duration::from_secs(600);

/// Session and number of an agent.
type Key = (String, String);

/// Who is told why an agent ended, and whether somebody still waits for it.
type Waits = (mpsc::Sender<String>, Weak<()>);

/// The other side, in the workspace: how the inner backend asks the server for an agent.
#[derive(Default)]
pub struct Desk {
    next: AtomicU64,
    asked: Mutex<HashMap<Key, mpsc::Sender<Result<(), String>>>>,
    running: Mutex<HashMap<Key, Waits>>,
}

/// An agent that the server runs for a session of this backend.
pub struct Elsewhere {
    /// Its input; closing it ends the agent.
    pub input: Arc<StreamOut>,
    /// Its output, which ends with it.
    pub output: mpsc::Receiver<Vec<u8>>,
    /// Why it ended, in the server's words.
    pub ended: mpsc::Receiver<String>,
    /// Kept as long as `ended` is of interest.
    pub here: Arc<()>,
}

impl Desk {
    /// Takes the server's answers in the inner `backend`.
    pub fn bind(backend: &Backend) -> Arc<Self> {
        let desk = Arc::new(Self::default());
        let key = |call: &Call| {
            let n = call.params["n"].as_str().unwrap_or_default();
            (call.session.id().to_owned(), n.to_owned())
        };
        let d = Arc::clone(&desk);
        let opened: Handler = Arc::new(move |call: &Call| {
            if let Some(tx) = lock(&d.asked).remove(&key(call)) {
                let why = call.params["error"].as_str();
                let _ = tx.send(why.map_or(Ok(()), |why| Err(why.to_owned())));
            }
            Ok::<_, RpcError>(Value::Null)
        });
        backend.register("agent", OPENED, Right::View, opened);
        let d = Arc::clone(&desk);
        let ended: Handler = Arc::new(move |call: &Call| {
            if let Some((tx, _)) = lock(&d.running).remove(&key(call)) {
                let _ = tx.send(call.params["why"].as_str().unwrap_or_default().to_owned());
            }
            Ok::<_, RpcError>(Value::Null)
        });
        backend.register("agent", ENDED, Right::View, ended);
        desk
    }

    /// Has the server start `agent` in `worktree` for `session`, during a call of it that names this agent.
    pub fn open(
        &self,
        session: &SessionHandle,
        agent: &str,
        worktree: &str,
    ) -> Result<Elsewhere, String> {
        let input = session
            .open_stream()
            .ok_or("the session has no connection now")?;
        let input = Arc::new(input);
        let (tx, output) = mpsc::channel();
        // Dropped with the stream's end, which ends `output`.
        let tx = Mutex::new(Some(tx));
        let sink = move |i: StreamIn| match i {
            StreamIn::Data(bytes) => {
                if let Some(tx) = &*lock(&tx) {
                    let _ = tx.send(bytes);
                }
            }
            StreamIn::Closed(_) => drop(lock(&tx).take()),
        };
        session.on_input(input.id(), Arc::new(sink));
        let n = self.next.fetch_add(1, Ordering::SeqCst).to_string();
        let key = (session.id().to_owned(), n.clone());
        let ((tx, answer), (gone, ended)) = (mpsc::channel(), mpsc::channel());
        lock(&self.asked).insert(key.clone(), tx);
        let here = Arc::new(());
        {
            let mut running = lock(&self.running);
            // One whose connection was lost never says why it ended.
            running.retain(|_, (_, here)| here.strong_count() > 0);
            running.insert(key.clone(), (gone, Arc::downgrade(&here)));
        }
        let ask = json!({"n": n, "agent": agent, "worktree": worktree, "stream": input.id()});
        session.notify(OPEN, ask);
        let answer = answer.recv_timeout(START);
        let answer = answer.unwrap_or_else(|_| Err("the server does not answer".into()));
        if let Err(why) = answer {
            lock(&self.asked).remove(&key);
            lock(&self.running).remove(&key);
            input.close("refused");
            session.drop_input(input.id());
            return Err(why);
        }
        Ok(Elsewhere {
            input,
            output,
            ended,
            here,
        })
    }
}
