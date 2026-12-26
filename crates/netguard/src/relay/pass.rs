//! The relay's credentials (`SPEC-0386` behaviour 68b): one per agent, bound to person, project,
//! workspace and provider. Only the SHA-256 of a credential is kept.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use data_encoding::HEXLOWER;
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};

use super::Refusal;

/// Ends a credential after this long without a request.
pub const UNUSED: Duration = Duration::from_secs(60 * 60);
/// Ends it this long after it was made.
pub const LONGEST: Duration = Duration::from_secs(12 * 60 * 60);
/// Most credentials of a workspace at once.
pub const MOST: usize = 16;
/// Most requests at once and in a minute, of one credential.
pub const PER_PASS: (usize, usize) = (8, 120);
/// The same of one person, over all their credentials.
pub const PER_PERSON: (usize, usize) = (16, 240);

const MINUTE: Duration = Duration::from_secs(60);
const PREFIX: &str = "fai_";

/// Whether the person is still signed in, may still run something and the agent still exists. It is asked
/// for each request and five times a second while an answer runs, never under a lock of the relay.
pub type Alive = Arc<dyn Fn() -> bool + Send + Sync>;

/// What a credential is bound to.
#[derive(Clone)]
pub struct Grant {
    /// The person's id, without a name.
    pub person: String,
    /// The project.
    pub project: String,
    /// The workspace, as its container's label names it.
    pub workspace: String,
    /// The provider's name.
    pub provider: String,
    /// Whether it still holds.
    pub alive: Alive,
}

type Hash = [u8; 32];

fn hash(token: &str) -> Hash {
    let mut out = [0; 32];
    out.copy_from_slice(digest(&SHA256, token.as_bytes()).as_ref());
    out
}

/// Requests at once and in the last minute.
#[derive(Default)]
struct Load {
    open: usize,
    begun: VecDeque<Instant>,
}

impl Load {
    fn forget(&mut self, now: Instant) {
        while self
            .begun
            .front()
            .is_some_and(|t| now.duration_since(*t) >= MINUTE)
        {
            self.begun.pop_front();
        }
    }

    fn idle(&mut self, now: Instant) -> bool {
        self.forget(now);
        self.open == 0 && self.begun.is_empty()
    }

    fn has_room(&mut self, (open, minute): (usize, usize), now: Instant) -> bool {
        self.forget(now);
        self.open < open && self.begun.len() < minute
    }

    fn begin(&mut self, now: Instant) {
        self.open += 1;
        self.begun.push_back(now);
    }
}

struct Pass {
    grant: Grant,
    made: Instant,
    used: Instant,
    load: Load,
    ended: Arc<AtomicBool>,
}

impl Pass {
    fn expired(&self, now: Instant) -> bool {
        // An answer that still runs is use.
        let unused = self.load.open == 0 && now.duration_since(self.used) >= UNUSED;
        unused || now.duration_since(self.made) >= LONGEST
    }
}

#[derive(Default)]
struct State {
    passes: HashMap<Hash, Pass>,
    people: HashMap<String, Load>,
}

impl State {
    fn end(&mut self, which: impl Fn(&Hash, &Pass) -> bool) {
        self.passes.retain(|hash, pass| {
            let ends = which(hash, pass);
            if ends {
                pass.ended.store(true, Ordering::SeqCst);
            }
            !ends
        });
    }
}

/// Every credential of a server.
#[derive(Clone, Default)]
pub struct Passes(Arc<Mutex<State>>);

/// An agent's credential; it ends when this is dropped.
pub struct Held {
    token: String,
    hash: Hash,
    passes: Passes,
}

impl Held {
    /// The credential itself, for the agent's environment only.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Whether a request of it was under way in the minute before `now` (behaviour 67j).
    pub fn working(&self, now: Instant) -> bool {
        self.passes.state().passes.get(&self.hash).is_some_and(|p| {
            let since = now.saturating_duration_since(p.used);
            p.load.open > 0 || (p.used != p.made && since < MINUTE)
        })
    }
}

impl fmt::Debug for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Held")
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.passes.state().end(|hash, _| *hash == self.hash);
    }
}

/// A request that was let in; it counts as open until this is dropped.
pub struct Admitted {
    grant: Grant,
    hash: Hash,
    until: Instant,
    ended: Arc<AtomicBool>,
    passes: Passes,
}

impl Admitted {
    /// What the credential is bound to.
    pub fn grant(&self) -> &Grant {
        &self.grant
    }

    /// Whether the answer may still go on at `now`.
    pub fn holds(&self, now: Instant) -> bool {
        !self.ended.load(Ordering::SeqCst) && now < self.until && (self.grant.alive)()
    }
}

impl Drop for Admitted {
    fn drop(&mut self) {
        let mut state = self.passes.state();
        if let Some(pass) = state.passes.get_mut(&self.hash) {
            pass.load.open = pass.load.open.saturating_sub(1);
            pass.used = Instant::now().max(pass.used);
        }
        if let Some(load) = state.people.get_mut(&self.grant.person) {
            load.open = load.open.saturating_sub(1);
        }
    }
}

impl Passes {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new credential for `grant`.
    pub fn issue(&self, grant: Grant, now: Instant) -> Result<Held, Refusal> {
        let mut random = [0u8; 16];
        SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| Refusal::new(503, "ai_relay: the system gives no random numbers"))?;
        let token = format!("{PREFIX}{}", HEXLOWER.encode(&random));
        let hash = hash(&token);
        let mut state = self.state();
        state.end(|_, pass| pass.expired(now));
        let of_workspace = |p: &&Pass| p.grant.workspace == grant.workspace;
        if state.passes.values().filter(of_workspace).count() >= MOST {
            let text = format!("ai_limit: a workspace has at most {MOST} agents with AI at once");
            return Err(Refusal::new(429, text));
        }
        let pass = Pass {
            grant,
            made: now,
            used: now,
            load: Load::default(),
            ended: Arc::default(),
        };
        state.passes.insert(hash, pass);
        drop(state);
        Ok(Held {
            token,
            hash,
            passes: self.clone(),
        })
    }

    /// Ends every credential whose grant is `gone`, and with it its answers.
    pub fn end(&self, gone: impl Fn(&Grant) -> bool) {
        self.state().end(|_, pass| gone(&pass.grant));
    }

    /// Lets a request in that came from `workspace` with `token` and asks for `provider`.
    pub fn admit(
        &self,
        token: &str,
        workspace: &str,
        provider: &str,
        now: Instant,
    ) -> Result<Admitted, Refusal> {
        let hash = hash(token);
        let mut state = self.state();
        state.end(|_, pass| pass.expired(now));
        let found = state.passes.get(&hash);
        let grant = found
            .map(|pass| pass.grant.clone())
            .filter(|grant| grant.workspace == workspace)
            .ok_or_else(Refusal::token)?;
        drop(state);
        if !(grant.alive)() {
            self.state().end(|h, _| *h == hash);
            return Err(Refusal::token());
        }
        if grant.provider != provider {
            let text = format!("ai_provider: this credential is for {}", grant.provider);
            return Err(Refusal::new(403, text));
        }
        let mut state = self.state();
        let State { passes, people } = &mut *state;
        // It may have ended while nobody held the lock.
        let pass = passes.get_mut(&hash).ok_or_else(Refusal::token)?;
        people.retain(|_, load| !load.idle(now));
        let person = people.entry(grant.person.clone()).or_default();
        if !pass.load.has_room(PER_PASS, now) || !person.has_room(PER_PERSON, now) {
            return Err(Refusal::new(
                429,
                "ai_limit: too many requests at once or in this minute; try again later",
            ));
        }
        pass.load.begin(now);
        person.begin(now);
        pass.used = now;
        Ok(Admitted {
            grant,
            hash,
            until: pass.made + LONGEST,
            ended: Arc::clone(&pass.ended),
            passes: self.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant(person: &str, workspace: &str) -> Grant {
        Grant {
            person: person.into(),
            project: "shop".into(),
            workspace: workspace.into(),
            provider: "anthropic".into(),
            alive: Arc::new(|| true),
        }
    }

    /// SPEC-0386 AK-30 (behaviour 68b): only from its own workspace and for its own provider, and
    /// nothing tells an unknown credential from a foreign one.
    #[test]
    fn a_credential_is_worthless_elsewhere() {
        let (passes, now) = (Passes::default(), Instant::now());
        let held = passes.issue(grant("ann", "workspace1"), now).unwrap();
        let ask = |token: &str, workspace: &str, provider: &str| {
            let asked = passes.admit(token, workspace, provider, now);
            asked.map(|a| a.grant().person.clone())
        };
        let token = held.token();
        assert_eq!(token.len(), 36);
        assert_eq!(ask(token, "workspace1", "anthropic").as_deref(), Ok("ann"));
        let unknown = ask(
            "fai_00000000000000000000000000000000",
            "workspace1",
            "anthropic",
        );
        assert_eq!(unknown, Err(Refusal::token()));
        assert_eq!(ask(token, "workspace2", "anthropic"), unknown);
        assert_eq!(ask("", "workspace1", "anthropic"), unknown);
        let other = ask(token, "workspace1", "openai").unwrap_err();
        assert_eq!((other.status, other.code()), (403, "ai_provider"));
        assert!(!format!("{held:?}").contains(&token[4..]));
    }

    /// Behaviour 68b: it ends with the agent, the person's right, the workspace, unused after an hour
    /// and in any case after twelve; a request that is under way sees each of them.
    #[test]
    fn a_credential_ends_with_what_it_is_for() {
        let (passes, now) = (Passes::default(), Instant::now());
        let admit = |token: &str, at| passes.admit(token, "workspace1", "anthropic", at);
        let refused = |token: &str, at| admit(token, at).err() == Some(Refusal::token());

        let held = passes.issue(grant("ann", "workspace1"), now).unwrap();
        let (token, open) = (held.token().to_owned(), admit(held.token(), now).unwrap());
        assert!(open.holds(now));
        drop(held);
        assert!(!open.holds(now) && refused(&token, now));

        let role = Arc::new(AtomicBool::new(true));
        let asked = Arc::clone(&role);
        let bound = Grant {
            alive: Arc::new(move || asked.load(Ordering::SeqCst)),
            ..grant("ann", "workspace1")
        };
        let held = passes.issue(bound, now).unwrap();
        let open = admit(held.token(), now).unwrap();
        role.store(false, Ordering::SeqCst);
        assert!(!open.holds(now) && refused(held.token(), now));
        role.store(true, Ordering::SeqCst);
        assert!(
            refused(held.token(), now),
            "a right that comes back revives nothing"
        );

        let held = passes.issue(grant("ann", "workspace1"), now).unwrap();
        let open = admit(held.token(), now).unwrap();
        passes.end(|g| g.workspace == "workspace1");
        assert!(!open.holds(now) && refused(held.token(), now));

        let held = passes.issue(grant("ann", "workspace1"), now).unwrap();
        let nearly = now + UNUSED - Duration::from_secs(1);
        assert!(admit(held.token(), nearly).is_ok());
        assert!(admit(held.token(), nearly + Duration::from_secs(60)).is_ok());
        assert!(refused(
            held.token(),
            nearly + UNUSED + Duration::from_secs(60)
        ));

        let held = passes.issue(grant("ann", "workspace1"), now).unwrap();
        let open = admit(held.token(), now).unwrap();
        assert!(open.holds(now + LONGEST - Duration::from_secs(1)));
        assert!(!open.holds(now + LONGEST) && refused(held.token(), now + LONGEST));
    }

    /// SPEC-0386 AK-35 (behaviour 67j): at work is a request under way or one that ended within a minute.
    #[test]
    fn a_credential_is_at_work_only_with_a_request() {
        let (passes, now) = (Passes::default(), Instant::now());
        let held = passes.issue(grant("ann", "workspace1"), now).unwrap();
        assert!(!held.working(now), "nobody asked yet");
        let asked = now + Duration::from_millis(1);
        let open = passes.admit(held.token(), "workspace1", "anthropic", asked);
        assert!(held.working(now + 10 * MINUTE), "it still runs");
        drop(open.unwrap());
        // The request was made a millisecond ahead of the clock.
        let ended = Instant::now().max(asked);
        assert!(held.working(ended));
        assert!(!held.working(ended + MINUTE));
        passes.end(|_| true);
        assert!(!held.working(Instant::now()));
    }

    /// Behaviour 68d: at once and in a minute, for a credential and, over all of them, a person.
    #[test]
    fn the_limits_hold_for_a_credential_and_a_person() {
        let (passes, now) = (Passes::default(), Instant::now());
        let issue = |person: &str| passes.issue(grant(person, "workspace1"), now).unwrap();
        let admit = |held: &Held, at| passes.admit(held.token(), "workspace1", "anthropic", at);
        let mine = [issue("ann"), issue("ann"), issue("ann")];
        let mut open: Vec<Admitted> = (0..8).map(|_| admit(&mine[0], now).unwrap()).collect();
        assert_eq!(admit(&mine[0], now).err().unwrap().code(), "ai_limit");
        open.extend((0..8).map(|_| admit(&mine[1], now).unwrap()));
        assert_eq!(admit(&mine[2], now).err().unwrap().status, 429);
        let hers = issue("bob");
        assert!(admit(&hers, now).is_ok(), "another person is not held up");
        drop(open);
        for _ in 0..112 {
            assert!(admit(&mine[0], now).is_ok());
        }
        assert!(admit(&mine[0], now).is_err(), "120 in a minute");
        for _ in 0..112 {
            assert!(admit(&mine[1], now).is_ok());
        }
        assert!(admit(&mine[2], now).is_err(), "240 of a person");
        assert!(admit(&mine[0], now + MINUTE).is_ok());

        let many: Vec<_> = (0..MOST - 4).map(|_| issue("cy")).collect();
        let more = passes.issue(grant("cy", "workspace1"), now).unwrap_err();
        assert_eq!(more.code(), "ai_limit");
        assert!(passes.issue(grant("cy", "workspace2"), now).is_ok());
        drop(many);
        assert!(passes.issue(grant("cy", "workspace1"), now).is_ok());
    }
}
