//! What a running workspace must still be (`SPEC-0387` behaviour 37): at each look the server asks the
//! engine whether network, gateway and container are as the start made them. A gateway that ended is
//! started again; anything else ends the workspace, at once and with the reason.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ferris_idea_containers::devcontainer::guard::{Guard, Kept, Ports};
use ferris_idea_containers::devcontainer::session;
use ferris_idea_operations::workspace::{Cause, State};

use super::{Live, Project, lock};

/// The guard of a running workspace.
pub(super) struct Guarded {
    guard: Guard,
    /// The way to its ports, counted together.
    pub ports: Arc<Ports>,
    /// Whether the engine is being asked now.
    asked: AtomicBool,
}

impl Guarded {
    pub fn new(guard: Guard) -> Arc<Self> {
        Arc::new(Self {
            ports: Arc::new(Ports::new(guard.clone())),
            guard,
            asked: AtomicBool::new(false),
        })
    }
}

/// A check under way. However it ends, the next look checks again: one that broke off must not leave
/// the workspace unguarded.
struct Asked(Arc<Guarded>);

impl Drop for Asked {
    fn drop(&mut self) {
        self.0.asked.store(false, Ordering::SeqCst);
    }
}

impl Project {
    /// Checks the workspace in a thread of its own, since a gateway that starts again takes a while.
    /// A check under way is not begun again.
    pub(super) fn guard(self: &Arc<Self>, seen: &Live) {
        if seen.guarded.asked.swap(true, Ordering::SeqCst) {
            return;
        }
        let (me, seen) = (Arc::clone(self), seen.clone());
        std::thread::spawn(move || {
            let _asked = Asked(Arc::clone(&seen.guarded));
            match seen.guarded.guard.keep() {
                Ok(Kept::Sound) => {}
                Ok(Kept::StartedAgain) => {
                    let outcome = "it had ended and was started again";
                    (me.server.audit)("server", "container.gateway", &me.name, outcome);
                }
                Err(why) => me.unsound(&seen, &why.to_string()),
            }
        });
    }

    /// The workspace `seen` failed the check: it ends, unless it ends already.
    fn unsound(&self, seen: &Live, why: &str) {
        let s = &self.server;
        // A container that ended has no way anywhere, and behaviour 70 of SPEC-0386 tells its reason.
        if let Ok(Some(_)) = session::ended(&s.host, &seen.place.container) {
            return;
        }
        {
            let mut held = lock(&s.held);
            let same = |l: &Live| l.place.workspace == seen.place.workspace;
            if !held.live.get(&self.name).is_some_and(same)
                || held.list.state(&self.name) != State::Running
                || !held.list.stop(&self.name, Cause::Unsound)
            {
                return;
            }
        }
        (s.audit)(
            "server",
            "container.check",
            &self.name,
            &format!("failed: {why}"),
        );
        s.changed(&self.name, None);
        self.finish(Some(why.to_owned()));
    }
}
