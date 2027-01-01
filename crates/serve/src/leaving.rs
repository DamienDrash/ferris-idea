//! How a program without a window ends (`SPEC-0393` behaviours 11 and 14): `ferris-idea serve` and
//! `ferris-idea mcp` end every agent they host, and what those started, before they end themselves,
//! whether they were told to by their client, by a signal or by an error. Only then may an agent
//! lead a process group of its own, which a Ctrl+C in the terminal does not reach.

use ferris_idea_core::agent_host::ending::Grace;
use ferris_idea_core::end_started_programs;

/// Held while a program without a window serves; when it goes, the agents end.
#[must_use = "the agents end when this goes"]
#[derive(Debug)]
pub struct Leaving(());

impl Drop for Leaving {
    fn drop(&mut self) {
        end_started_programs(Grace::QUIT);
    }
}

/// From here on this program ends what it hosts whichever way it ends: with what is returned, and
/// on Unix also on `TERM`, `INT`, `HUP` and `QUIT`; a second signal waits for nothing. A signal that
/// this program was started to ignore stays ignored (`nohup`). Call it before the first agent can
/// start; after an error the program must not serve, since it could not learn of its end.
pub fn agents_end_with_this_program() -> Result<Leaving, String> {
    #[cfg(unix)]
    unix::catch().map_err(|e| format!("the signals that end this program: {e}"))?;
    ferris_idea_core::agent_host::ending::agents_end_with_this_process();
    Ok(Leaving(()))
}

/// Ends what this program hosts, then this program.
pub(crate) fn leave(grace: Grace) -> ! {
    end_started_programs(grace);
    std::process::exit(0)
}

#[cfg(unix)]
mod unix {
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;

    use ferris_idea_core::agent_host::ending::Grace;
    use tokio::signal::unix::{Signal, SignalKind, signal};

    use super::leave;
    use crate::workspaces::ending::any;

    /// Waits for the signals on a thread of its own; returns once they are caught.
    pub(super) fn catch() -> Result<(), String> {
        // Asked side by side, before any of them is caught.
        let asked = [
            ("HUP", SignalKind::hangup()),
            ("INT", SignalKind::interrupt()),
            ("QUIT", SignalKind::quit()),
        ]
        .map(|(name, kind)| (try_on_a_child(name), kind));
        let mut kinds = vec![SignalKind::terminate()];
        for (child, kind) in asked {
            if !ignored(child) {
                kinds.push(kind);
            }
        }
        let (tell, told) = mpsc::channel();
        std::thread::Builder::new()
            .name("leaving".into())
            .spawn(move || match caught(&kinds) {
                Ok((runtime, mut signals)) => {
                    let _ = tell.send(Ok(()));
                    runtime.block_on(any(&mut signals));
                    // Whatever hangs meanwhile, the program is gone in time.
                    ferris_idea_core::arm_signal_deadline();
                    std::thread::spawn(|| leave(Grace::QUIT));
                    runtime.block_on(any(&mut signals));
                    leave(Grace::AT_ONCE)
                }
                Err(e) => {
                    let _ = tell.send(Err(e));
                }
            })
            .map_err(|e| e.to_string())?;
        told.recv().map_err(|e| e.to_string())?
    }

    fn caught(kinds: &[SignalKind]) -> Result<(tokio::runtime::Runtime, Vec<Signal>), String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
            .map_err(|e| e.to_string())?;
        let signals = {
            let _in = runtime.enter();
            let all: Result<Vec<_>, _> = kinds.iter().map(|k| signal(*k)).collect();
            all.map_err(|e| e.to_string())?
        };
        Ok((runtime, signals))
    }

    /// The status of a shell that outlived the signal it sent itself.
    const OUTLIVED: i32 = 7;

    /// A program inherits which signals are ignored, and only a child can tell without unsafe code:
    /// it sends `name` to itself.
    pub(super) fn try_on_a_child(name: &str) -> Option<Child> {
        Command::new("/bin/sh")
            .args([
                "-c",
                &format!("ulimit -c 0; kill -s {name} $$; exit {OUTLIVED}"),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    }

    pub(super) fn ignored(child: Option<Child>) -> bool {
        child
            .and_then(|mut c| c.wait().ok())
            .is_some_and(|s| s.code() == Some(OUTLIVED))
    }
}
