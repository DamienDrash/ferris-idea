//! A program in a workspace's container as a two-way byte channel (`SPEC-0386` behaviours 58, 59):
//! no terminal, its standard input and output carry the protocol as SSH does for a remote host.
//! Before each channel the engine's own answer must show the very container the server made. That
//! proves which container answers, not that it is honest: every byte read here is untrusted.

use std::io::{Error, ErrorKind, Read, Write};
use std::sync::{Arc, Mutex};

use ferris_idea_netguard::{egress::LABEL, gateway};

use crate::docker::{Conn, read_upgrade_head};
use crate::{DockerError, DockerHost, ExecOptions};

/// Most of the program's error output that is kept: its last bytes.
pub const ERRORS_TAIL: usize = 16 * 1024;

/// Why a channel was not opened.
#[derive(Debug, thiserror::Error)]
pub enum ChannelError {
    /// The container is not the one the server made, or does not run.
    #[error("no channel into the workspace: {0}")]
    Refused(String),
    /// The engine refused or could not be reached.
    #[error(transparent)]
    Docker(#[from] DockerError),
}

type Ender = Arc<dyn Fn(std::net::Shutdown) + Send + Sync>;

/// An open channel. Dropping it, or both of its halves, closes the program's input.
pub struct Channel {
    /// Exec id, for [`DockerHost::exec_exit_code`].
    pub id: String,
    /// What the program writes to its standard output.
    pub reader: ChannelReader,
    /// The program's standard input; dropping it ends the input.
    pub writer: ChannelWriter,
    /// The last of its error output.
    pub errors: Errors,
    /// Ends the channel from any thread.
    pub end: End,
}

/// Ends a channel at once, also while its halves wait: no byte goes either way afterwards.
#[derive(Clone)]
pub struct End(Ender);

impl End {
    /// Closes the connection to the program.
    pub fn end(&self) {
        (self.0)(std::net::Shutdown::Both);
    }

    pub(crate) fn of(end: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(move |_| end()))
    }
}

/// The last [`ERRORS_TAIL`] bytes of a program's error output, filled while the channel is read.
/// Untrusted text of the workspace: never a command, and shown only to people who may run there.
#[derive(Clone, Default)]
pub struct Errors(Arc<Mutex<Vec<u8>>>);

impl Errors {
    /// What was kept so far.
    pub fn tail(&self) -> String {
        let kept = self.0.lock().map(|b| b.clone()).unwrap_or_default();
        String::from_utf8_lossy(&kept).into_owned()
    }

    fn add(&self, bytes: &[u8]) {
        if let Ok(mut kept) = self.0.lock() {
            kept.extend_from_slice(bytes);
            let over = kept.len().saturating_sub(ERRORS_TAIL);
            kept.drain(..over);
        }
    }
}

/// The program's input.
pub struct ChannelWriter {
    inner: Box<dyn Write + Send>,
    end: Ender,
}

impl Write for ChannelWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.inner.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

impl Drop for ChannelWriter {
    fn drop(&mut self) {
        (self.end)(std::net::Shutdown::Write);
    }
}

/// The program's output.
pub struct ChannelReader {
    frames: Frames<Box<dyn Read + Send>>,
    end: Ender,
}

impl Read for ChannelReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.frames.read(buf)
    }
}

impl Drop for ChannelReader {
    fn drop(&mut self) {
        (self.end)(std::net::Shutdown::Both);
    }
}

/// Takes the engine's frames (stream, three zeros, length, bytes) apart while they arrive. A
/// frame is never held in memory, whatever length it names; one that is not a frame of standard
/// output or error ends the channel for good, as does a stream cut off within a frame.
struct Frames<R> {
    inner: R,
    head: Vec<u8>,
    left: usize,
    errors: Errors,
    broken: bool,
}

impl<R: Read> Frames<R> {
    fn new(inner: R, errors: Errors) -> Self {
        Self {
            inner,
            head: Vec::with_capacity(8),
            left: 0,
            errors,
            broken: false,
        }
    }

    fn fail(&mut self, kind: ErrorKind, what: &str) -> Error {
        self.broken = true;
        Error::new(kind, what.to_owned())
    }
}

impl<R: Read> Read for Frames<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.broken {
                return Err(Error::new(ErrorKind::InvalidData, "the channel is broken"));
            }
            if self.left == 0 {
                self.head.clear();
            }
            while self.head.len() < 8 {
                let mut b = [0u8; 8];
                let want = 8 - self.head.len();
                match self.inner.read(&mut b[..want])? {
                    0 if self.head.is_empty() => return Ok(0),
                    0 => return Err(self.fail(ErrorKind::UnexpectedEof, "cut off in a frame")),
                    n => self.head.extend_from_slice(&b[..n]),
                }
                if self.head.len() == 8 {
                    if !matches!(self.head[..4], [1 | 2, 0, 0, 0]) {
                        let what = "the engine sent something that is no output frame";
                        return Err(self.fail(ErrorKind::InvalidData, what));
                    }
                    let length = [self.head[4], self.head[5], self.head[6], self.head[7]];
                    self.left = u32::from_be_bytes(length) as usize;
                }
            }
            if self.left == 0 {
                continue;
            }
            let output = self.head[0] == 1;
            let mut scratch = [0u8; 4096];
            let into = if output { &mut *buf } else { &mut scratch[..] };
            let want = self.left.min(into.len());
            let n = self.inner.read(&mut into[..want])?;
            if n == 0 {
                return Err(self.fail(ErrorKind::UnexpectedEof, "cut off in a frame"));
            }
            self.left -= n;
            if output {
                return Ok(n);
            }
            self.errors.add(&scratch[..n]);
        }
    }
}

/// Checks by the engine's inspection that `container` is the whole id of a running container of
/// `workspace`, not its gateway (behaviour 59). An answer that leaves something out counts as wrong.
fn check(host: &DockerHost, container: &str, workspace: &str) -> Result<(), ChannelError> {
    let refused = |what: &str| Err(ChannelError::Refused(format!("its container {what}")));
    let answer = match host.json(&format!(
        "/containers/{}/json",
        crate::docker::checked_id(container)?
    )) {
        Err(DockerError::Http(404, _)) => return refused("is gone"),
        other => other?,
    };
    if answer["Id"] != container {
        return refused("has another id");
    }
    let labels = &answer["Config"]["Labels"];
    if workspace.is_empty() || labels[LABEL] != workspace || gateway::is_gateway(labels) {
        return refused("does not belong to this workspace");
    }
    let state = &answer["State"];
    if state["Running"] != true || state["Paused"] == true || state["Restarting"] == true {
        return refused("does not run");
    }
    Ok(())
}

impl DockerHost {
    /// Runs `command` in the container `container` (its whole id) of workspace `workspace` as a
    /// channel. The engine shows the command and `options.env` to whoever may inspect it, so
    /// neither may hold a secret. A program that does not read makes a write wait; [`End::end`]
    /// ends that.
    pub fn channel(
        &self,
        container: &str,
        workspace: &str,
        command: &[String],
        options: &ExecOptions,
    ) -> Result<Channel, ChannelError> {
        check(self, container, workspace)?;
        self.open_channel(container, command, options)
    }

    /// [`DockerHost::channel`] into a container the caller has checked already.
    pub(crate) fn open_channel(
        &self,
        container: &str,
        command: &[String],
        options: &ExecOptions,
    ) -> Result<Channel, ChannelError> {
        let id = self.exec_create(container, command, false, true, options)?;
        let mut conn = self.send(
            "POST",
            &format!("/exec/{id}/start"),
            Some(&serde_json::json!({"Detach": false, "Tty": false})),
            true,
        )?;
        // The engine takes input only after its answer's head.
        read_upgrade_head(conn.as_mut())?;
        conn.wait_forever();
        let (writer, end) = conn.handles().ok_or_else(|| {
            ChannelError::Refused("it needs the engine's Unix socket of this machine".into())
        })?;
        let end: Ender = Arc::from(end);
        let errors = Errors::default();
        let reader: Box<dyn Read + Send> = Box::new(Reading(conn));
        Ok(Channel {
            id,
            reader: ChannelReader {
                frames: Frames::new(reader, errors.clone()),
                end: Arc::clone(&end),
            },
            writer: ChannelWriter {
                inner: writer,
                end: Arc::clone(&end),
            },
            errors,
            end: End(end),
        })
    }
}

/// The reading side of a whole connection.
struct Reading(Box<dyn Conn>);

impl Read for Reading {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hands out one byte per read.
    struct Slow(Vec<u8>);
    impl Read for Slow {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.0.is_empty() {
                return Ok(0);
            }
            buf[0] = self.0.remove(0);
            Ok(1)
        }
    }

    fn frame(stream: u8, bytes: &[u8]) -> Vec<u8> {
        let mut f = vec![stream, 0, 0, 0];
        f.extend((bytes.len() as u32).to_be_bytes());
        f.extend(bytes);
        f
    }

    #[test]
    fn output_is_taken_from_its_frames_and_errors_are_kept_aside() {
        let mut bytes = frame(1, b"a\0\xff");
        bytes.extend(frame(2, &vec![b'x'; ERRORS_TAIL]));
        bytes.extend(frame(1, b""));
        bytes.extend(frame(2, b"why"));
        bytes.extend(frame(1, b"b"));
        let errors = Errors::default();
        let mut out = Vec::new();
        let mut frames = Frames::new(Slow(bytes), errors.clone());
        frames.read_to_end(&mut out).unwrap();
        assert_eq!(out, b"a\0\xffb");
        let tail = errors.tail();
        assert!(tail.len() == ERRORS_TAIL && tail.ends_with("xwhy"));
    }

    /// SPEC-0386 behaviour 59: bytes outside a frame never pass as output, also not afterwards.
    #[test]
    fn what_is_no_frame_ends_the_channel() {
        let whole = frame(1, b"after");
        for bad in [
            vec![0, 0, 0, 0, 0, 0, 0, 1, b'z'],
            vec![3, 0, 0, 0, 0, 0, 0, 1, b'z'],
            vec![1, 0, 9, 0, 0, 0, 0, 1, b'z'],
            b"HTTP/1.1".to_vec(),
        ] {
            let bytes = [bad, whole.clone()].concat();
            let mut frames = Frames::new(&bytes[..], Errors::default());
            let mut buf = [0u8; 64];
            assert!(frames.read(&mut buf).is_err());
            assert!(frames.read(&mut buf).is_err(), "it stays closed");
        }
        for cut in [3, 8, 10] {
            let mut frames = Frames::new(&whole[..cut], Errors::default());
            let e = frames.read_to_end(&mut Vec::new()).unwrap_err();
            assert_eq!(e.kind(), ErrorKind::UnexpectedEof, "cut at {cut}");
        }
    }
}
