//! The server's agents for the agent host in a workspace (`SPEC-0386` behaviours 67a, 67b, 67h): what
//! [`crate::agent_way::Desk`] opens for the person of one call, as the agent host speaks with it.

use std::io::{ErrorKind, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_core::agent_host::outside::{Agent, Offered, Outside};
use ferris_idea_session::StreamOut;
use ferris_idea_session::backend::SessionHandle;

use crate::agent_way::{Desk, Elsewhere};
use crate::mirror::Editors;

/// How long the server may take to say why an agent ended after its output did.
const REASON: Duration = Duration::from_secs(5);

/// The server for the person of one call.
pub struct Server {
    desk: Arc<Desk>,
    session: SessionHandle,
    offered: Vec<Offered>,
}

impl Server {
    /// For the call that `editors` are of; `offered` is what the server's hello named.
    pub fn of(editors: &Editors, desk: &Arc<Desk>, offered: Vec<Offered>) -> Self {
        Self::new(editors.session().clone(), desk, offered)
    }

    /// For a call of `session`.
    pub fn new(session: SessionHandle, desk: &Arc<Desk>, offered: Vec<Offered>) -> Self {
        Self {
            desk: Arc::clone(desk),
            session,
            offered,
        }
    }
}

impl Outside for Server {
    fn agents(&self) -> Vec<Offered> {
        self.offered.clone()
    }

    fn open(&self, agent: &str, worktree: &str) -> Result<Agent, String> {
        Ok(spoken_to(self.desk.open(&self.session, agent, worktree)?))
    }
}

/// Its input as a file: closed with the agent host's end of it, which ends the agent.
struct Input(Arc<StreamOut>);

impl Write for Input {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.0.write(bytes) {
            Ok(bytes.len())
        } else {
            Err(ErrorKind::BrokenPipe.into())
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        self.0.close("closed");
    }
}

struct Output {
    from: mpsc::Receiver<Vec<u8>>,
    /// What was received and not read yet, from `at` on.
    piece: Vec<u8>,
    at: usize,
    over: Arc<AtomicBool>,
}

impl Read for Output {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        while self.at == self.piece.len() {
            let Ok(piece) = self.from.recv() else {
                self.over.store(true, Ordering::SeqCst);
                return Ok(0);
            };
            (self.piece, self.at) = (piece, 0);
        }
        let n = into.len().min(self.piece.len() - self.at);
        into[..n].copy_from_slice(&self.piece[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

fn spoken_to(way: Elsewhere) -> Agent {
    let Elsewhere {
        input,
        output,
        ended,
        here,
    } = way;
    let over = Arc::new(AtomicBool::new(false));
    let closed = Arc::clone(&over);
    let mut since = None;
    let ends = Arc::clone(&input);
    Agent {
        input: Some(Box::new(Input(input))),
        output: Some(Box::new(Output {
            from: output,
            piece: Vec::new(),
            at: 0,
            over,
        })),
        end: Box::new(move || ends.close("stopped")),
        ended: Box::new(move || {
            let _here = &here;
            if let Ok(why) = ended.try_recv() {
                return Some(why);
            }
            if !closed.load(Ordering::SeqCst) {
                return None;
            }
            let since = *since.get_or_insert_with(Instant::now);
            (since.elapsed() > REASON).then(|| "the connection to the server ended".to_owned())
        }),
    }
}
