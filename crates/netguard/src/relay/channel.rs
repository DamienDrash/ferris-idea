//! Many connections over the standard input and output of one program in the gateway's container
//! (`SPEC-0386` behaviour 68a). A frame is the connection's number (4 bytes), its kind (1), its length
//! (2) and its bytes. Each side sends of a connection only what the other said it has room for, so
//! one that nobody reads holds up no other and fills no memory.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::proxy::Client;

/// Most connections of a workspace at once.
pub const MOST: usize = 32;
/// Room for each direction of a connection.
const ROOM: usize = 256 << 10;
const FRAME: usize = 16 << 10;

const OPEN: u8 = 0;
const DATA: u8 = 1;
/// Nothing more comes this way.
const END: u8 = 2;
/// The connection is gone both ways; what came before an [`END`] still counts.
const RESET: u8 = 3;
/// Four bytes: how much more may be sent.
const MORE: u8 = 4;

#[derive(Default)]
struct State {
    inbox: VecDeque<u8>,
    /// Read since the other side was told.
    owed: usize,
    /// How much may be sent.
    room: usize,
    ended: bool,
    reset: bool,
    /// This side ended its reading or writing.
    no_read: bool,
    no_write: bool,
    limit: Option<Duration>,
}

#[derive(Default)]
struct Line {
    state: Mutex<State>,
    changed: Condvar,
}

impl Line {
    fn new() -> Arc<Self> {
        let line = Self::default();
        lock(&line.state).room = ROOM;
        Arc::new(line)
    }

    fn change(&self, how: impl FnOnce(&mut State)) {
        how(&mut lock(&self.state));
        self.changed.notify_all();
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Shared {
    out: Mutex<Box<dyn Write + Send>>,
    lines: Mutex<HashMap<u32, Arc<Line>>>,
}

impl Shared {
    fn send(&self, id: u32, kind: u8, bytes: &[u8]) -> io::Result<()> {
        let mut frame = Vec::with_capacity(7 + bytes.len());
        frame.extend_from_slice(&id.to_be_bytes());
        frame.push(kind);
        frame.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
        frame.extend_from_slice(bytes);
        let mut out = lock(&self.out);
        out.write_all(&frame)?;
        out.flush()
    }
}

struct Handle {
    id: u32,
    line: Arc<Line>,
    shared: Arc<Shared>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        if lock(&self.shared.lines).remove(&self.id).is_some() {
            let _ = self.shared.send(self.id, RESET, &[]);
        }
    }
}

/// One of the connections; it ends when its last handle is dropped.
#[derive(Clone)]
pub struct Wire(Arc<Handle>);

impl Read for Wire {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let line = &self.0.line;
        let mut state = lock(&line.state);
        let until = state.limit.map(|l| Instant::now() + l);
        let n = loop {
            if state.no_read || buf.is_empty() {
                return Ok(0);
            }
            if !state.inbox.is_empty() {
                break state.inbox.read(buf)?;
            }
            if state.ended {
                return Ok(0);
            }
            if state.reset {
                return Err(io::ErrorKind::ConnectionReset.into());
            }
            state = match until {
                None => line.changed.wait(state),
                Some(until) => {
                    let left = until.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Err(io::ErrorKind::TimedOut.into());
                    }
                    let waited = line.changed.wait_timeout(state, left);
                    Ok(waited.unwrap_or_else(PoisonError::into_inner).0)
                }
            }
            .unwrap_or_else(PoisonError::into_inner);
        };
        state.owed += n;
        let told = (state.owed >= ROOM / 4).then(|| std::mem::take(&mut state.owed));
        drop(state);
        if let Some(more) = told {
            self.0
                .shared
                .send(self.0.id, MORE, &(more as u32).to_be_bytes())?;
        }
        Ok(n)
    }
}

impl Write for Wire {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let line = &self.0.line;
        let mut state = lock(&line.state);
        while state.room == 0 && !state.no_write && !state.reset {
            state = line
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        if state.no_write || state.reset {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let n = buf.len().min(state.room).min(FRAME);
        state.room -= n;
        drop(state);
        self.0.shared.send(self.0.id, DATA, &buf[..n])?;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Client for Wire {
    fn other(&self) -> io::Result<Self> {
        Ok(self.clone())
    }

    fn limit(&self, left: Option<Duration>) -> io::Result<()> {
        self.0.line.change(|s| s.limit = left);
        Ok(())
    }

    fn end(&self, how: Shutdown) {
        let mut tell = false;
        self.0.line.change(|s| {
            s.no_read |= how != Shutdown::Write;
            tell = how != Shutdown::Read && !std::mem::replace(&mut s.no_write, true);
        });
        if tell {
            let _ = self.0.shared.send(self.0.id, END, &[]);
        }
    }
}

/// The side that takes connections and opens each of them over the channel.
pub struct Opener {
    shared: Arc<Shared>,
    next: Mutex<u32>,
}

impl Opener {
    /// Over `out`; [`Self::read`] has to run beside it.
    pub fn new(out: impl Write + Send + 'static) -> Self {
        Self {
            shared: shared(out),
            next: Mutex::new(0),
        }
    }

    /// One more connection, unless [`MOST`] are open.
    pub fn open(&self) -> io::Result<Option<Wire>> {
        // Held until the other side was told, so numbers arrive in order.
        let mut next = lock(&self.next);
        let line = Line::new();
        {
            let mut lines = lock(&self.shared.lines);
            if lines.len() >= MOST {
                return Ok(None);
            }
            *next = next.checked_add(1).ok_or(io::ErrorKind::Other)?;
            lines.insert(*next, Arc::clone(&line));
        }
        let wire = Wire(Arc::new(Handle {
            id: *next,
            line,
            shared: Arc::clone(&self.shared),
        }));
        self.shared.send(*next, OPEN, &[])?;
        Ok(Some(wire))
    }

    /// Takes what comes from the other side until it ends.
    pub fn read(&self, from: impl Read) -> io::Result<()> {
        run(&self.shared, from, None)
    }
}

fn shared(out: impl Write + Send + 'static) -> Arc<Shared> {
    Arc::new(Shared {
        out: Mutex::new(Box::new(out)),
        lines: Mutex::default(),
    })
}

/// The server's side: `took` gets each connection the other side opened. It ends with the channel, and
/// at once when the other side breaks the rules; every connection ends with it.
pub fn serve(
    from: impl Read,
    out: impl Write + Send + 'static,
    took: impl Fn(Wire),
) -> io::Result<()> {
    run(&shared(out), from, Some(&took))
}

fn run(shared: &Arc<Shared>, mut from: impl Read, took: Option<&dyn Fn(Wire)>) -> io::Result<()> {
    let done = frames(shared, &mut from, took);
    let lines: Vec<_> = lock(&shared.lines).drain().map(|(_, line)| line).collect();
    lines
        .iter()
        .for_each(|line| line.change(|s| s.reset = true));
    done
}

fn frames(
    shared: &Arc<Shared>,
    from: &mut impl Read,
    took: Option<&dyn Fn(Wire)>,
) -> io::Result<()> {
    let wrong = || io::Error::new(io::ErrorKind::InvalidData, "a frame against the rules");
    let (mut newest, mut buf) = (0, [0; FRAME]);
    loop {
        let mut head = [0u8; 7];
        match from.read(&mut head[..1]) {
            Ok(0) => return Ok(()),
            Ok(_) => from.read_exact(&mut head[1..])?,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
        let [a, b, c, d, kind, x, y] = head;
        let (id, size) = (u32::from_be_bytes([a, b, c, d]), u16::from_be_bytes([x, y]));
        let bytes = buf.get_mut(..usize::from(size)).ok_or_else(wrong)?;
        from.read_exact(bytes)?;
        if kind == OPEN {
            let took = took
                .filter(|_| id > newest && size == 0)
                .ok_or_else(wrong)?;
            newest = id;
            let line = Line::new();
            {
                let mut lines = lock(&shared.lines);
                if lines.len() >= MOST {
                    return Err(wrong());
                }
                lines.insert(id, Arc::clone(&line));
            }
            took(Wire(Arc::new(Handle {
                id,
                line,
                shared: Arc::clone(shared),
            })));
            continue;
        }
        // One that this side ended already: what was still under way is dropped.
        let Some(line) = lock(&shared.lines).get(&id).cloned() else {
            continue;
        };
        match (kind, &*bytes) {
            (DATA, bytes) => {
                let mut over = false;
                line.change(|s| {
                    over = s.ended || s.inbox.len() + s.owed + bytes.len() > ROOM;
                    if !over && !s.no_read {
                        s.inbox.extend(bytes);
                    }
                });
                if over {
                    return Err(wrong());
                }
            }
            (END, []) => line.change(|s| s.ended = true),
            (RESET, []) => {
                lock(&shared.lines).remove(&id);
                line.change(|s| s.reset = true);
            }
            (MORE, &[a, b, c, d]) => {
                let more = u32::from_be_bytes([a, b, c, d]) as usize;
                let mut over = false;
                line.change(|s| {
                    s.room = s.room.saturating_add(more);
                    over = s.room > ROOM;
                });
                if over {
                    return Err(wrong());
                }
            }
            _ => return Err(wrong()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc::{Receiver, channel};

    /// Two ends of a channel over a real socket: the opener, and the connections the other side took.
    fn pair() -> (Arc<Opener>, Receiver<Wire>, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let here = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let there = listener.accept().unwrap().0;
        let opener = Arc::new(Opener::new(here.try_clone().unwrap()));
        let (reads, from) = (Arc::clone(&opener), here.try_clone().unwrap());
        std::thread::spawn(move || reads.read(from));
        let (tx, took) = channel();
        std::thread::spawn(move || {
            let out = there.try_clone().unwrap();
            let _ = serve(&there, out, |wire| drop(tx.send(wire)));
            let _ = there.shutdown(Shutdown::Both);
        });
        (opener, took, here)
    }

    /// SPEC-0386 AK-30 (behaviour 68a): more than fits goes through, both ways and in order, also
    /// beside one that nobody reads.
    #[test]
    fn a_connection_nobody_reads_holds_up_no_other() {
        let (opener, took, _here) = pair();
        let mut stuck = opener.open().unwrap().unwrap();
        let unread = took.recv().unwrap();
        let filled = std::thread::spawn(move || stuck.write_all(&vec![1; 4 * ROOM]));

        let mut mine = opener.open().unwrap().unwrap();
        let theirs = took.recv().unwrap();
        let echo = std::thread::spawn(move || {
            let (mut from, mut to) = (theirs.other().unwrap(), theirs);
            io::copy(&mut from, &mut to).unwrap();
            to.end(Shutdown::Both);
        });
        let sent: Vec<u8> = (0..5 * ROOM + 3).map(|i| (i % 251) as u8).collect();
        let (all, writes) = (sent.clone(), mine.other().unwrap());
        let writer = std::thread::spawn(move || {
            let mut writes = writes;
            writes.write_all(&all).unwrap();
            writes.end(Shutdown::Write);
        });
        let mut back = Vec::new();
        mine.read_to_end(&mut back).unwrap();
        assert!(back == sent);
        writer.join().unwrap();
        echo.join().unwrap();
        assert!(!filled.is_finished());
        drop(unread);
        assert!(
            filled.join().unwrap().is_err(),
            "it ends with its other side"
        );
    }

    /// Behaviour 68a: at most 32, a read has its limit, and everything ends with the channel.
    #[test]
    fn a_channel_has_its_limits_and_takes_all_with_it() {
        let (opener, took, here) = pair();
        let mut open: Vec<_> = (0..MOST).map(|_| opener.open().unwrap().unwrap()).collect();
        assert!(opener.open().unwrap().is_none());
        let theirs: Vec<_> = took.iter().take(MOST).collect();
        open.pop();
        assert!(opener.open().unwrap().is_some());
        open[0].limit(Some(Duration::from_millis(50))).unwrap();
        let why = open[0].read(&mut [0; 9]).unwrap_err();
        assert_eq!(why.kind(), io::ErrorKind::TimedOut);
        open[0].limit(None).unwrap();
        here.shutdown(Shutdown::Both).unwrap();
        assert!(open[0].read(&mut [0; 9]).is_err());
        assert!(theirs[0].clone().read(&mut [0; 9]).is_err());
        drop(theirs);
    }

    /// Behaviour 68a: whoever speaks for the gateway cannot fill the server's memory.
    #[test]
    fn frames_against_the_rules_end_the_channel() {
        let frame = |id: u32, kind: u8, bytes: &[u8]| {
            let size = (bytes.len() as u16).to_be_bytes();
            [&id.to_be_bytes()[..], &[kind], &size, bytes].concat()
        };
        let ends = |frames: &[Vec<u8>]| {
            let kept = Mutex::new(Vec::new());
            let took = |wire| lock(&kept).push(wire);
            serve(&frames.concat()[..], io::sink(), took).is_err()
        };
        let open = frame(1, OPEN, &[]);
        let full = frame(1, DATA, &[0; FRAME]);
        let fits: Vec<_> = std::iter::once(open.clone())
            .chain(vec![full.clone(); ROOM / FRAME])
            .collect();
        assert!(!ends(&fits));
        assert!(ends(&[fits, vec![frame(1, DATA, &[0])]].concat()));
        assert!(ends(&[open.clone(), open.clone()]));
        assert!(ends(&[open.clone(), frame(1, MORE, &[0, 0, 0, 1])]));
        assert!(ends(&[open.clone(), frame(1, 9, &[])]));
        assert!(ends(&[open.clone(), frame(1, DATA, &[0; FRAME + 1])]));
        assert!(ends(&[open, frame(1, END, &[]), full]));
        let many: Vec<_> = (1..=MOST as u32 + 1)
            .map(|id| frame(id, OPEN, &[]))
            .collect();
        assert!(ends(&many));
        assert!(!ends(&[frame(7, DATA, b"late")]), "for one that ended");
    }
}
