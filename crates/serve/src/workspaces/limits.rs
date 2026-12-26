//! What ends a workspace that nobody stops (`SPEC-0386` behaviours 19–23, 28, 54, 69, 70, 73, 74): the
//! server looks at each one four times a minute, charges its use, judges from outside whether anybody
//! works in it, and asks its backend whether it still answers. The rules are `operations::workspace`'s.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::{session, usage, usage::Usage};
use ferris_idea_operations::activity::SuspendReason;
use ferris_idea_operations::budget::{Meter, Resource, Scope};
use ferris_idea_operations::month::rfc3339;
use ferris_idea_operations::workspace::{Action, Cause, Sign, State};
use serde_json::{Value, json};

use super::status::end_name;
use super::{Held, Live, Project, Server, lock};

/// How often the server looks, which is also how often it asks a backend (behaviour 70).
const LOOK: Duration = Duration::from_secs(15);
/// How long a backend may be silent, in milliseconds.
pub(super) const SILENCE: u64 = 45_000;
/// Processor time is judged, and dropped messages are recorded, once a minute.
pub(super) const MINUTE: u64 = 60;
/// Milliseconds a minute that gVisor's sandbox may use by itself, which the engine's figures hold too:
/// an idle workspace showed 1300 to 2000 (measured), more than the second that counts as work.
pub(super) const GVISOR: u64 = 2_000;
/// How long the server waits for a look at the processor time before it goes on without it.
const ANSWER: Duration = Duration::from_secs(1);

/// The looks at who uses a workspace's processor time. Each is made beside, since a container may take
/// long to answer or never do.
pub(super) struct Looks {
    look: Arc<dyn Fn() -> Option<Usage> + Send + Sync>,
    /// The last one that gave a figure, and when it was asked for.
    last: Option<(u64, Usage)>,
    /// The one under way, and when it was asked for.
    coming: Option<(u64, mpsc::Receiver<Option<Usage>>)>,
}

impl Looks {
    pub fn new(host: &DockerHost, container: &str, runtime: &str, now: u64) -> Arc<Mutex<Self>> {
        let (host, id, gvisor) = (host.clone(), container.to_owned(), runtime == "runsc");
        let mut looks = Self {
            look: Arc::new(move || usage::look(&host, &id, gvisor)),
            last: None,
            coming: None,
        };
        looks.work(now);
        Arc::new(Mutex::new(looks))
    }

    /// Milliseconds a minute people's programs used since the last look, once a new one is there and
    /// a minute has passed. A look without a figure judges nothing; the next one then judges longer.
    fn work(&mut self, now: u64) -> Option<u64> {
        let due = |(at, _): &(u64, Usage)| now.saturating_sub(*at) >= MINUTE;
        // One that did not answer in time is only looked after, so it holds up the others once.
        let mut patience = Duration::ZERO;
        if self.coming.is_none() && self.last.as_ref().is_none_or(due) {
            patience = ANSWER;
            let (tx, rx) = mpsc::channel();
            let look = Arc::clone(&self.look);
            std::thread::spawn(move || tx.send(look()));
            self.coming = Some((now, rx));
        }
        let (at, rx) = self.coming.take()?;
        match rx.recv_timeout(patience) {
            Ok(Some(is)) => {
                let before = self.last.replace((at, is.clone()));
                let (then, was) = before?;
                Some(is.work_since(&was).saturating_mul(MINUTE) / (at - then).max(1))
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.coming = Some((at, rx));
                None
            }
            _ => None,
        }
    }
}

/// The use of the workspaces and where it is written (behaviour 74): when it cannot be read or
/// written, no workspace starts and none goes on.
pub(super) struct Books {
    dir: PathBuf,
    meter: Option<Meter>,
    written: bool,
}

impl Books {
    pub fn open(dir: PathBuf) -> Self {
        let meter = Meter::open(&dir);
        if let Err(why) = &meter {
            eprintln!("ferris-idea serve: no workspace starts: {why}");
        }
        Self {
            written: meter.is_ok(),
            meter: meter.ok(),
            dir,
        }
    }

    /// The meter while use can be recorded.
    pub fn meter(&mut self) -> Option<&mut Meter> {
        self.meter.as_mut().filter(|_| self.written)
    }

    /// The meter also while the disk refuses: what is charged now is written once it takes it again.
    pub fn even_unwritten(&mut self) -> Option<&mut Meter> {
        self.meter.as_mut()
    }

    /// Writes the use, and says once when that begins to fail; `false` when it failed.
    pub fn write(&mut self) -> bool {
        let Some(meter) = &mut self.meter else {
            return false;
        };
        let done = meter.save(&self.dir);
        if let (Err(why), true) = (&done, self.written) {
            eprintln!("ferris-idea serve: workspaces stop, their use is not recorded: {why}");
        }
        self.written = done.is_ok();
        self.written
    }

    /// Tries again to write what an earlier try could not, so that a plan says how it is now.
    pub fn retry(&mut self) {
        if !self.written {
            self.write();
        }
    }

    /// Before a start: the month of `now` has its file, so its use can be recorded.
    pub fn begin(&mut self, now: u64) {
        if let Some(meter) = &mut self.meter {
            meter.begin(now);
        }
        self.write();
    }
}

/// Looks at the workspaces of `server` as long as it lives.
pub(super) fn watch(server: &Arc<Server>) {
    let server = Arc::downgrade(server);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(LOOK);
            let Some(server) = server.upgrade() else {
                return;
            };
            server.look();
        }
    });
}

impl Server {
    /// How long a backend may be silent before it counts as crashed: 45 seconds unless said otherwise.
    pub fn silent_after(&self, time: Duration) {
        let ms = u64::try_from(time.as_millis()).unwrap_or(SILENCE);
        self.silence.store(ms, Ordering::Relaxed);
    }

    /// How many bytes must stay free on the disk of the data folder: 2 GiB unless said otherwise.
    pub fn keep_free(&self, bytes: u64) {
        self.spare.store(bytes, Ordering::Relaxed);
    }

    /// One look at every workspace; the server does it by itself every 15 seconds.
    pub fn look(self: &Arc<Self>) {
        let now = self.now();
        let live: Vec<(String, Live)> = {
            let held = lock(&self.held);
            let running = held.live.iter();
            let running = running.filter(|(p, _)| held.list.state(p) == State::Running);
            running.map(|(p, l)| (p.clone(), l.clone())).collect()
        };
        for (name, seen) in live {
            // Nobody holds the project, or its backend was retired: it left the served set.
            let known = lock(&self.projects)
                .get(&name)
                .and_then(std::sync::Weak::upgrade);
            let served = |p: &Arc<Project>| {
                let backend = p.backend.get();
                backend.is_none_or(|b| b.upgrade().is_some_and(|b| !b.is_retired()))
            };
            let Some(project) = known.filter(served) else {
                self.named(&name).stop(Cause::Unserved);
                continue;
            };
            project.judge(&seen, now);
            seen.keep();
            project.ask(&seen);
            project.guard(&seen);
            project.withdraw(&seen);
        }
        self.renew_tokens(now);
        self.look_at_agents(now);
        let free = session::free_space(&self.config.data_dir);
        let due = {
            let mut held = lock(&self.held);
            let Held { list, books, .. } = &mut *held;
            let mut due = list.tick(books.meter(), now);
            if !books.write() {
                due.extend(list.tick(None, now));
            }
            // A disk that does not say how much is free counts as full.
            if free < Some(self.spare.load(Ordering::Relaxed)) {
                let stopped = list.stop_for_disk().into_iter();
                due.extend(stopped.map(|name| (name, Action::Stop(Cause::Disk))));
            }
            due
        };
        for (name, action) in due {
            match action {
                Action::Stop(cause) => self.named(&name).end(
                    cause == Cause::StartTooLong || {
                        // Nothing is live before the start is through.
                        !lock(&self.held).live.contains_key(&name)
                    },
                ),
                Action::EndAgent(id, cause) => self.agent_due(&id, &cause),
                Action::Notice(why, at) => self.changed(&name, Some(&notice(why, at))),
                Action::Warning(scope, resource) => {
                    self.changed(&name, Some(&warning(&scope, resource)))
                }
            }
        }
    }

    /// The project `name`, also when nobody holds it any more.
    pub(super) fn named(self: &Arc<Self>, name: &str) -> Arc<Project> {
        let known = lock(&self.projects)
            .get(name)
            .and_then(std::sync::Weak::upgrade);
        known.unwrap_or_else(|| self.project(&self.config.data_dir.join("projects").join(name)))
    }
}

fn notice(why: SuspendReason, at: u64) -> Value {
    json!({"notice": end_name(why), "at": rfc3339(at)})
}

fn warning(scope: &Scope, resource: Resource) -> Value {
    let whose = match scope {
        Scope::Organisation => "organisation",
        Scope::Person(_) => "person",
    };
    let what = match resource {
        Resource::Vcpu => "vcpu-hours",
        Resource::Memory => "gib-hours",
    };
    json!({"notice": "budget", "budget": whose, "resource": what, "used": 80})
}

impl Live {
    /// A sign of life for each inner session of its people: the backend inside takes one without any
    /// traffic for 45 seconds for broken and ends its programs, and a person who only waits for a
    /// long run sends nothing (behaviour 70). Nobody waits for an answer, so nothing inside delays it.
    fn keep(&self) {
        for conn in self.people.values() {
            let _ = conn.notify("session.ping", json!({}));
        }
    }
}

impl Project {
    /// Judges from outside whether anybody works in the workspace (behaviour 69), and records once a
    /// minute how much from inside was dropped (behaviour 73).
    fn judge(&self, seen: &Live, now: u64) {
        let s = &self.server;
        let work = lock(&seen.looks).work(now);
        let inputs = self.backend.get().and_then(|b| b.upgrade());
        let inputs = inputs.map_or(0, |b| b.inputs());
        let typed = self.inputs.swap(inputs, Ordering::Relaxed) < inputs;
        let dropped = {
            let mut held = lock(&s.held);
            let Held { list, live, .. } = &mut *held;
            if typed {
                // Only a person with `edit` gets such a request past the backend's own check.
                list.observe(
                    &self.name,
                    Sign::Input(ferris_idea_operations::org::Role::Editor),
                    now,
                );
            }
            let Some(live) = live.get_mut(&self.name) else {
                return;
            };
            if work.is_some() {
                let known = live
                    .opened
                    .iter()
                    .any(|s| live.people.get(s).is_some_and(|c| c.alive()));
                let work = Sign::Work {
                    known,
                    cpu_ms: work,
                };
                list.observe(&self.name, work, now);
            }
            let (dropped, since) = live.dropped;
            if dropped == 0 || now.saturating_sub(since) < MINUTE {
                0
            } else {
                live.dropped = (0, now);
                dropped
            }
        };
        if dropped > 0 {
            let outcome = format!("{dropped} messages from inside were dropped");
            (s.audit)("server", "container.dropped", &self.name, &outcome);
        }
    }

    /// Asks the backend whether it still answers; one that is silent too long is ended, which counts
    /// as a crash (behaviour 70). A question under way is not asked again.
    fn ask(self: &Arc<Self>, seen: &Live) {
        if seen.asked.swap(true, Ordering::SeqCst) {
            return;
        }
        let (me, seen) = (Arc::clone(self), seen.clone());
        std::thread::spawn(move || {
            let limit = Duration::from_millis(me.server.silence.load(Ordering::Relaxed));
            let answers = |c: &ferris_idea_session::Connection| {
                c.call("session.ping", json!({}), limit).is_ok()
            };
            let again = |live: &mut Live| live.place.run_dir == seen.place.run_dir;
            if !answers(&seen.watch) {
                // Only the connection may have ended: then another one answers.
                match (!seen.watch.alive()).then(|| seen.place.watch()) {
                    Some(Ok(conn)) if answers(&conn) => {
                        me.with_live(|live| {
                            if again(live) {
                                live.watch = conn;
                            }
                        });
                    }
                    _ => {
                        eprintln!(
                            "ferris-idea serve: the backend in workspace {} does not answer",
                            seen.place.workspace
                        );
                        seen.backend.end();
                    }
                }
            }
            seen.asked.store(false, Ordering::SeqCst);
        });
    }
}
