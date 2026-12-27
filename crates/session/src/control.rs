//! The asking side of the control socket of a running `ferris-idea serve --pair` or `--wss`
//! (`SPEC-0364` behaviours 19 to 23a): one JSON line out, one JSON line back, only to a process of the
//! same user. The answering side is `ferris-idea-serve`'s.

use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
use crate::reattach::{check_peer, own_uid, peer_uid};

/// The longest answer read.
#[cfg(unix)]
const MAX_ANSWER: u64 = 256 << 10;

/// The control socket of the listener on `port` in `dir`.
pub fn socket_path(dir: &Path, port: u16) -> PathBuf {
    dir.join(format!("serve-{port}.sock"))
}

/// Sends one command to the control socket in `dir`: the one of `port`, or the only one there.
#[cfg(unix)]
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
    // Another user's program under that name is not asked, and its words are not believed.
    let peer = peer_uid(&stream).map_err(|e| e.to_string())?;
    check_peer(peer, own_uid()).map_err(|e| format!("{}: {e}", path.display()))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    writeln!(stream, "{line}").map_err(|e| e.to_string())?;
    let mut answer = String::new();
    BufReader::new(stream.take(MAX_ANSWER))
        .read_line(&mut answer)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(answer.trim_end())
        .map_err(|_| "the running process gave no answer".to_owned())
}

#[cfg(unix)]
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
