//! The control socket of a running `ferris-idea serve --pair` or `--wss` (`SPEC-0364` v2
//! behaviours 19–23a): the process owner adds and removes workspaces while it runs with
//! `ferris-idea serve --add-workspace <folder>` and `--remove-workspace <id or folder>`, and reads which
//! ports people published.
//!
//! The socket `serve-<port>.sock` lies in the owner-only run folder, is 0600 itself, and a peer of
//! another user id is closed without an answer. One JSON line in, one JSON line out; nothing of the
//! session protocol is reachable through it.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub use ferris_idea_session::control::socket_path;

/// The longest command line read.
const MAX_LINE: usize = 8 << 10;

/// A command, by its JSON line.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Add a folder (absolute).
    Add(PathBuf),
    /// Remove a workspace by id or folder.
    Remove(String),
    /// Show the published ports (behaviour 23a).
    Previews,
}

/// The published ports of a server that has previews.
pub type Published = Box<dyn Fn() -> Vec<Value> + Send + Sync>;

/// Reads a command line; an error names what is wrong.
pub fn parse(line: &str) -> Result<Command, String> {
    let v: Value = serde_json::from_str(line).map_err(|_| "not a JSON command".to_owned())?;
    let obj = v.as_object().ok_or("not a JSON command")?;
    if obj.len() == 1 && obj.get("previews") == Some(&Value::Bool(true)) {
        return Ok(Command::Previews);
    }
    match (obj.len(), obj.get("add"), obj.get("remove")) {
        (1, Some(Value::String(p)), None) if Path::new(p).is_absolute() => {
            Ok(Command::Add(PathBuf::from(p)))
        }
        (1, Some(_), None) => Err("`add` takes an absolute folder".into()),
        (1, None, Some(Value::String(k))) if !k.is_empty() => Ok(Command::Remove(k.clone())),
        _ => Err("unknown command: the commands are `add`, `remove` and `previews`".into()),
    }
}

/// Carries a command out on `set`, or shows what `published` tells; the answer line.
pub fn answer(
    set: &ferris_idea_session::WorkspaceSet,
    published: Option<&Published>,
    line: &str,
) -> Value {
    let done = match parse(line) {
        Ok(Command::Add(folder)) => set.add(&folder),
        Ok(Command::Remove(key)) => set.remove(&key),
        Ok(Command::Previews) => {
            let all = published.map(|p| p());
            return json!({"ok": true, "on": all.is_some(), "previews": all.unwrap_or_default()});
        }
        Err(e) => Err(e),
    };
    match done {
        Ok(id) => json!({"ok": true, "workspace": id}),
        Err(e) => json!({"ok": false, "error": e}),
    }
}

#[cfg(unix)]
pub use {
    ferris_idea_session::control::send,
    unix::{Guard, open},
};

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

    use super::{MAX_LINE, Published, answer, socket_path};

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
    /// Without `published` the server has no previews.
    pub fn open(
        dir: &Path,
        port: u16,
        set: WorkspaceSet,
        published: Option<Published>,
    ) -> Result<Guard, String> {
        let published = Arc::new(published);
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
                let (set, published) = (set.clone(), Arc::clone(&published));
                std::thread::spawn(move || serve_one(stream, &set, published.as_ref().as_ref()));
            }
        });
        Ok(Guard { path, stop })
    }

    fn serve_one(mut stream: UnixStream, set: &WorkspaceSet, published: Option<&Published>) {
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
        let out = answer(set, published, line.trim_end());
        let _ = writeln!(stream, "{out}");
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

    #[test]
    fn the_previews_are_asked_with_one_line_of_their_own() {
        assert_eq!(parse(r#"{"previews":true}"#).unwrap(), Command::Previews);
        for bad in [r#"{"previews":false}"#, r#"{"previews":true,"remove":"p"}"#] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
