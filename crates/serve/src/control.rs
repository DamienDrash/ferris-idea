//! The control socket of a running `ferris-idea serve --pair` or `--wss` (`SPEC-0364` v2
//! behaviours 19–23): the process owner adds and removes workspaces while it runs with
//! `ferris-idea serve --add-workspace <folder>` and `--remove-workspace <id or folder>`.
//!
//! The socket `serve-<port>.sock` lies in the owner-only run folder, is 0600 itself, and a peer of
//! another user id is closed without an answer. One JSON line in, one JSON line out; nothing of the
//! session protocol is reachable through it.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// The longest command line read.
const MAX_LINE: usize = 8 << 10;

/// The control socket of the listener on `port` in `dir`.
pub fn socket_path(dir: &Path, port: u16) -> PathBuf {
    dir.join(format!("serve-{port}.sock"))
}

/// A command, by its JSON line.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Add a folder (absolute).
    Add(PathBuf),
    /// Remove a workspace by id or folder.
    Remove(String),
}

/// Reads a command line; an error names what is wrong.
pub fn parse(line: &str) -> Result<Command, String> {
    let v: Value = serde_json::from_str(line).map_err(|_| "not a JSON command".to_owned())?;
    let obj = v.as_object().ok_or("not a JSON command")?;
    match (obj.len(), obj.get("add"), obj.get("remove")) {
        (1, Some(Value::String(p)), None) if Path::new(p).is_absolute() => {
            Ok(Command::Add(PathBuf::from(p)))
        }
        (1, Some(_), None) => Err("`add` takes an absolute folder".into()),
        (1, None, Some(Value::String(k))) if !k.is_empty() => Ok(Command::Remove(k.clone())),
        _ => Err("unknown command: the commands are `add` and `remove`".into()),
    }
}

/// Carries a command out on `set`; the answer line.
pub fn answer(set: &ferris_idea_session::WorkspaceSet, line: &str) -> Value {
    let done = parse(line).and_then(|c| match c {
        Command::Add(folder) => set.add(&folder),
        Command::Remove(key) => set.remove(&key),
    });
    match done {
        Ok(id) => json!({"ok": true, "workspace": id}),
        Err(e) => json!({"ok": false, "error": e}),
    }
}

#[cfg(unix)]
pub use unix::{Guard, open, send};

#[cfg(unix)]
mod unix {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use ferris_idea_session::WorkspaceSet;
    use ferris_idea_session::reattach::{own_uid, peer_uid, private_dir};

    use super::{MAX_LINE, answer, socket_path};

    /// The open control socket; dropping it removes the socket.
    pub struct Guard {
        path: PathBuf,
        stop: Arc<AtomicBool>,
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = UnixStream::connect(&self.path);
            let _ = std::fs::remove_file(&self.path);
        }
    }

    /// Opens the control socket of the listener on `port` in the owner-only folder `dir`.
    /// A socket left by an ended process is replaced; one of a running process is not.
    pub fn open(dir: &Path, port: u16, set: WorkspaceSet) -> Result<Guard, String> {
        let dir = private_dir(dir).map_err(|e| format!("run folder {}: {e}", dir.display()))?;
        let path = socket_path(&dir, port);
        if path.exists() {
            if UnixStream::connect(&path).is_ok() {
                return Err(format!("{} belongs to a running process", path.display()));
            }
            let _ = std::fs::remove_file(&path);
        }
        // The socket appears under its name only when it is 0600 and listening: bound under a
        // name no client looks for, made private, then renamed into place. A client that finds
        // `serve-<port>.sock` never meets the moment between bind and chmod.
        let fresh = dir.join(format!(".serve-{port}.new"));
        let _ = std::fs::remove_file(&fresh);
        let failed = |e: std::io::Error| {
            let _ = std::fs::remove_file(&fresh);
            format!("{}: {e}", path.display())
        };
        let listener = UnixListener::bind(&fresh).map_err(failed)?;
        std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o600)).map_err(failed)?;
        std::fs::rename(&fresh, &path).map_err(failed)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let set = set.clone();
                std::thread::spawn(move || serve_one(stream, &set));
            }
        });
        Ok(Guard { path, stop })
    }

    fn serve_one(mut stream: UnixStream, set: &WorkspaceSet) {
        if !peer_uid(&stream).is_ok_and(|uid| uid == own_uid()) {
            set.audit_event("workspace.control", None, "control_refused");
            return;
        }
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        let read = BufReader::new((&stream).take(MAX_LINE as u64)).read_line(&mut line);
        if read.is_err() || line.is_empty() {
            return;
        }
        let out = answer(set, line.trim_end());
        let _ = writeln!(stream, "{out}");
    }

    /// Sends one command to the control socket in `dir`: the one of `port`, or the only one there.
    pub fn send(dir: &Path, port: Option<u16>, line: &str) -> Result<serde_json::Value, String> {
        let path = match port {
            Some(port) => socket_path(dir, port),
            None => only_socket(dir)?,
        };
        let mut stream = UnixStream::connect(&path).map_err(|e| {
            format!(
                "no running ferris-idea serve listens there ({}: {e})",
                path.display()
            )
        })?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        writeln!(stream, "{line}").map_err(|e| e.to_string())?;
        let mut answer = String::new();
        BufReader::new(stream.take(MAX_LINE as u64))
            .read_line(&mut answer)
            .map_err(|e| e.to_string())?;
        serde_json::from_str(answer.trim_end())
            .map_err(|_| "the running process gave no answer".to_owned())
    }

    fn only_socket(dir: &Path) -> Result<PathBuf, String> {
        let mut ports: Vec<u16> = std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .filter_map(|e| {
                        let name = e.file_name().to_string_lossy().into_owned();
                        name.strip_prefix("serve-")?
                            .strip_suffix(".sock")?
                            .parse()
                            .ok()
                    })
                    .collect()
            })
            .unwrap_or_default();
        ports.sort_unstable();
        match ports.as_slice() {
            [] => Err(format!(
                "no running ferris-idea serve --pair or --wss has a control socket in {}",
                dir.display()
            )),
            [port] => Ok(socket_path(dir, *port)),
            several => Err(format!(
                "several listeners run (ports {}); name one with --listen <address>:<port>",
                several
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_commands_are_understood() {
        assert_eq!(
            parse(r#"{"add":"/srv/p"}"#).unwrap(),
            Command::Add("/srv/p".into())
        );
        assert_eq!(
            parse(r#"{"remove":"p"}"#).unwrap(),
            Command::Remove("p".into())
        );
        for bad in [
            r#"{"add":"relative"}"#,
            r#"{"add":"/a","remove":"b"}"#,
            r#"{"remove":""}"#,
            r#"{"method":"session.hello"}"#,
            "add /srv/p",
            "[]",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
