//! The end of the server (`SPEC-0386` behaviour 69a, v3.8): asked to end, it starts no workspace any
//! more, stops all that exist and waits for them. What is left then goes at the next start.

use std::future::poll_fn;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::task::Poll;
use std::time::{Duration, Instant};

use ferris_idea_operations::workspace::{Cause, State};
use tokio::signal::unix::{Signal, SignalKind, signal};

use super::{Server, lock};

/// How long the server waits for its workspaces: the 10 s its programs have, and the removal.
const LIMIT: Duration = Duration::from_secs(30);

impl Server {
    /// Starts nothing any more and stops every workspace at the same time; `false` when one is left
    /// after `limit`.
    pub fn end(self: &Arc<Self>, limit: Duration) -> bool {
        let since = Instant::now();
        let mine: Vec<String> = {
            let mut held = lock(&self.held);
            held.closing = true;
            // One that the server before this one left is being cleared, or goes at the next start.
            let own = held.list.listed().filter(|(_, s)| **s != State::Checking);
            own.map(|(e, _)| e.project.clone()).collect()
        };
        for name in &mine {
            self.named(name).stop(Cause::Shutdown);
        }
        loop {
            let left = {
                let held = lock(&self.held);
                let mut listed = held.list.listed();
                listed.any(|(e, _)| mine.contains(&e.project))
            };
            // What is told of a stop comes after the workspace is gone.
            if !left && self.finishing.load(Ordering::SeqCst) == 0 {
                return true;
            }
            if since.elapsed() >= limit {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// From now on `TERM` and `INT` end the workspaces and then call `exit` with whether all are gone;
    /// a second one calls it at once. An error means that the server could not learn of its end.
    pub fn end_on_signal(
        self: &Arc<Self>,
        exit: impl Fn(bool) + Send + Sync + 'static,
    ) -> Result<(), String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
            .map_err(|e| e.to_string())?;
        let mut asked = {
            let _in = runtime.enter();
            let on = |kind| signal(kind).map_err(|e| e.to_string());
            [on(SignalKind::terminate())?, on(SignalKind::interrupt())?]
        };
        let (server, exit) = (Arc::clone(self), Arc::new(exit));
        std::thread::spawn(move || {
            runtime.block_on(any(&mut asked));
            eprintln!("ferris-idea serve: ending, workspaces stop first");
            let done = Arc::clone(&exit);
            std::thread::spawn(move || done(server.end(LIMIT)));
            runtime.block_on(any(&mut asked));
            exit(false);
        });
        Ok(())
    }
}

/// Waits for the next of `signals`.
pub(crate) async fn any(signals: &mut [Signal]) {
    poll_fn(|cx| {
        let mut all = signals.iter_mut();
        if all.any(|s| s.poll_recv(cx).is_ready()) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}
