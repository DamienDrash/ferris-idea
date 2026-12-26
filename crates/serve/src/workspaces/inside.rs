//! The way into a workspace's container (`SPEC-0386` behaviours 54, 58–60): the backend as one
//! program of the engine, and a connection to it as another. Everything that comes back is the
//! workspace's own word.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use ferris_idea_containers::channel::{Channel, End};
use ferris_idea_containers::devcontainer::session::{self, BACKEND, HOME};
use ferris_idea_containers::{DockerHost, ExecOptions};
use ferris_idea_session::hello::random_id;
use ferris_idea_session::{Connection, Inbound, Transport};

use crate::inner::{ATTACH, Seat};

/// How long the backend may take until it answers a hello (behaviour 54), and each hello later.
const HELLO: Duration = Duration::from_secs(20);

/// Where a workspace's backend is.
#[derive(Clone)]
pub(super) struct Place {
    pub host: DockerHost,
    /// The container's whole id.
    pub container: String,
    /// The id in its label.
    pub workspace: String,
    /// The project folder inside.
    pub folder: String,
    /// The folder of the backend's socket, new for each start of the backend.
    pub run_dir: String,
}

/// A folder name nobody inside can guess before it exists.
pub(super) fn run_dir() -> String {
    format!("/tmp/{}", random_id())
}

impl Place {
    fn channel(&self, arguments: &[&str]) -> Result<Channel, String> {
        let command: Vec<String> = [BACKEND, "serve"]
            .iter()
            .chain(arguments)
            .map(|a| (*a).to_owned())
            .collect();
        // The container's own user; nothing here is a secret, since the engine shows it.
        let options = ExecOptions {
            workdir: Some("/".into()),
            env: vec![format!("HOME={HOME}"), session::mark(&self.run_dir)],
            user: None,
        };
        let open = self
            .host
            .channel(&self.container, &self.workspace, &command, &options);
        open.map_err(|e| e.to_string())
    }

    /// Starts the backend and waits until it answers a hello; `ended` gets the last of its error
    /// output when it ends later, whatever ended it. The connection is the server's own, without any
    /// right, for asking whether the backend still answers.
    pub fn start(
        &self,
        ended: impl FnOnce(String) + Send + 'static,
    ) -> Result<(End, Connection), String> {
        let arguments = [&self.folder, "--workspace", "--run-dir", &self.run_dir];
        let Channel {
            mut reader,
            writer,
            errors,
            end,
            ..
        } = self.channel(&arguments)?;
        let (tx, answered) = mpsc::channel::<()>();
        let said = errors.clone();
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut reader, &mut std::io::sink());
            // Its input stays open as long as it runs.
            drop(writer);
            // Only a backend that once answered can crash; else its start failed.
            if answered.recv().is_ok() {
                ended(said.tail());
            }
        });
        let since = Instant::now();
        let probe = Self::nobody();
        loop {
            let left = HELLO.saturating_sub(since.elapsed());
            match self.hello(&probe, left) {
                Ok((conn, _)) => {
                    let _ = tx.send(());
                    return Ok((end, conn));
                }
                Err(why) if since.elapsed() >= HELLO => {
                    end.end();
                    return Err(format!(
                        "its backend did not answer within 20 s: {why} {}",
                        errors.tail()
                    ));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    }

    /// Ends this backend and everything it started, also when it does not answer (behaviour 70).
    pub fn kill(&self) -> Result<(), String> {
        let mark = session::mark(&self.run_dir);
        session::end_backend(&self.host, &self.container, &mark).map_err(|e| e.to_string())
    }

    fn nobody() -> Seat {
        Seat {
            id: random_id(),
            ..Seat::default()
        }
    }

    /// Another connection of the server's own, as [`Self::start`] answers one.
    pub fn watch(&self) -> Result<Connection, String> {
        Ok(self.hello(&Self::nobody(), HELLO)?.0)
    }

    /// Opens the inner session of `seat`.
    pub fn attach(&self, seat: &Seat) -> Result<(Connection, mpsc::Receiver<Inbound>), String> {
        self.hello(seat, HELLO)
    }

    fn hello(
        &self,
        seat: &Seat,
        limit: Duration,
    ) -> Result<(Connection, mpsc::Receiver<Inbound>), String> {
        let c = self.channel(&["--attach", ATTACH, "--run-dir", &self.run_dir])?;
        let end = c.end.clone();
        let (conn, events) = Connection::start(Transport {
            reader: Box::new(c.reader),
            writer: Box::new(c.writer),
            closer: Arc::new(move || end.end()),
        });
        let answer = conn.call("session.hello", seat.hello(&self.folder), limit);
        let why = match answer {
            Ok(a) if a["build"] == ferris_idea_core::release::version_line() => {
                return Ok((conn, events));
            }
            Ok(_) => "the backend is another build".to_owned(),
            Err(e) => e.to_string(),
        };
        conn.close();
        Err(why)
    }
}
