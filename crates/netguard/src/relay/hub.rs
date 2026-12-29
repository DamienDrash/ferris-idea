//! The relay itself (`SPEC-0386` behaviours 13–16, 68): what it may do for the organisation, the keys
//! in memory, the ledger and the connections it takes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use ferris_idea_operations::ai_use::{AiUse, Charge, NoCall};
use ferris_idea_operations::org::{AiMode, Organisation};
use ferris_idea_operations::policy::{AiLedger, AiRefusal, AiRequest};
use zeroize::Zeroizing;

use super::pass::{Grant, Held, Passes};
use super::provider::{Provider, Upstream, known};
use super::{Refusal, forward};
use crate::proxy::Client;

/// Most connections at once.
pub const CONNECTIONS: usize = 128;
/// Most bytes of requests in memory.
pub const SPACE: u64 = 256 << 20;

/// What a request was, for the operator's records: no text of it, no header, credential or key
/// (behaviour 68f).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// The person's id; empty when the credential was refused.
    pub person: String,
    /// The project.
    pub project: String,
    /// The workspace the connection came from.
    pub workspace: String,
    /// The provider.
    pub provider: &'static str,
    /// `answer`, `count` or `models`.
    pub kind: &'static str,
    /// The status the agent got, or 0 when the connection ended before.
    pub status: u16,
    /// The code of the relay's own refusal, or [`ASKED`].
    pub code: String,
    /// Bytes of the request's body.
    pub sent: u64,
    /// Bytes of the answer's body.
    pub received: u64,
    /// Units charged under a cap, else what the answer said it used.
    pub units: u64,
}

/// The code of the record of a request that is about to leave; the one of its outcome follows
/// (behaviour 68h).
pub const ASKED: &str = "asked";

/// Takes the records; `false` when one could not be written.
pub type Recorder = Arc<dyn Fn(&Record) -> bool + Send + Sync>;

type Key = Arc<Zeroizing<String>>;

pub(super) struct Inner {
    pub passes: Passes,
    pub upstream: Upstream,
    pub record: Recorder,
    org: Organisation,
    off: AtomicBool,
    /// The organisation's key and ledger under `capped`.
    paid: Option<(Key, Mutex<AiUse>)>,
    /// Under `own_key`, by person and provider.
    keys: Mutex<HashMap<(String, &'static str), Key>>,
    taken: AtomicU64,
    connections: AtomicUsize,
}

/// A request's part of [`SPACE`].
pub(super) struct Space<'a>(&'a AtomicU64, u64);

impl Drop for Space<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(self.1, Ordering::SeqCst);
    }
}

struct Place(Arc<Inner>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.connections.fetch_sub(1, Ordering::SeqCst);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs())
}

/// A key as a header field can carry it, and long enough that nothing else looks like it.
fn sound(key: Zeroizing<String>) -> Option<Key> {
    let fits = (16..=512).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic());
    fits.then(|| Arc::new(key))
}

impl Inner {
    /// Whether the organisation allows `provider` at all (behaviours 13, 16).
    pub fn allowed(&self, provider: &str) -> Result<(), Refusal> {
        let ask = AiRequest {
            person: "",
            provider,
            estimate: 0,
            at: now(),
        };
        let refused = if self.off.load(Ordering::SeqCst) {
            Err(AiRefusal::Off {
                org: self.org.id.to_string(),
            })
        } else {
            AiLedger::default().check(&self.org, &ask)
        };
        refused.map_err(|why| Refusal::new(403, why.to_string()))
    }

    /// Whether requests are counted.
    pub fn counts(&self) -> bool {
        self.paid.is_some()
    }

    pub fn reserve(
        &self,
        person: &str,
        provider: &str,
        estimate: u64,
    ) -> Result<Option<Charge>, Refusal> {
        let Some((_, book)) = &self.paid else {
            return Ok(None);
        };
        let ask = AiRequest {
            person,
            provider,
            estimate,
            at: now(),
        };
        let charged = lock(book).reserve(&self.org, &ask);
        charged.map_err(|why| {
            // Not 429: an agent would try again until the month ends.
            let status = if matches!(why, NoCall::Unwritten(_)) {
                503
            } else {
                403
            };
            Refusal::new(status, why.to_string())
        })
    }

    /// After an error the file holds the estimate, and the next request finds the disk as it is.
    pub fn settle(&self, charge: Charge, units: u64) {
        if let Some((_, book)) = &self.paid
            && let Err(e) = lock(book).settle(charge, units)
        {
            eprintln!("ferris-idea serve: {units} units of an AI request not written: {e}");
        }
    }

    pub fn key(&self, person: &str, provider: &Provider) -> Result<Key, Refusal> {
        if let Some((key, _)) = &self.paid {
            return Ok(Arc::clone(key));
        }
        let key = lock(&self.keys)
            .get(&(person.to_owned(), provider.name))
            .cloned();
        key.ok_or_else(|| {
            let text = format!("ai_key: you have not given a key for {}", provider.name);
            Refusal::new(403, text)
        })
    }

    pub fn space(&self, size: u64) -> Result<Space<'_>, Refusal> {
        let before = self.taken.fetch_add(size, Ordering::SeqCst);
        // Given back when it is dropped, here too.
        let space = Space(&self.taken, size);
        if before + size > SPACE {
            let text = "ai_limit: the server has too many large requests; try again later";
            return Err(Refusal::new(429, text));
        }
        Ok(space)
    }
}

/// The relay of a server. Dropping it ends every credential.
pub struct Relay(Arc<Inner>);

impl Relay {
    /// The relay for `org`. Under `capped` it needs the organisation's key and ledger, and
    /// exactly one provider, since one key is for one provider.
    pub fn new(
        org: Organisation,
        paid: Option<(Zeroizing<String>, AiUse)>,
        upstream: Upstream,
        record: Recorder,
    ) -> Result<Self, String> {
        let paid = match (&org.ai, paid) {
            (AiMode::Capped { .. }, Some((key, book))) => {
                let [provider] = &org.ai_providers[..] else {
                    return Err("organisation.ai_providers must name exactly one provider with ai = \"capped\", the one the key is for".into());
                };
                known(provider).map_err(|e| format!("organisation.ai_providers: {e}"))?;
                let key = sound(key).ok_or("organisation.ai_key is no key of a provider")?;
                Some((key, Mutex::new(book)))
            }
            (AiMode::Capped { .. }, None) => {
                return Err("the key and the ledger are missing".into());
            }
            _ => None,
        };
        Ok(Self(Arc::new(Inner {
            passes: Passes::default(),
            upstream,
            record,
            org,
            off: AtomicBool::new(false),
            paid,
            keys: Mutex::default(),
            taken: AtomicU64::new(0),
            connections: AtomicUsize::new(0),
        })))
    }

    /// Keeps `person`'s own key for `provider` until [`Self::leave`] (behaviour 68).
    pub fn set_key(
        &self,
        person: &str,
        provider: &str,
        key: Zeroizing<String>,
    ) -> Result<(), Refusal> {
        self.0.allowed(provider)?;
        let provider = known(provider)?;
        if self.0.counts() {
            let text = "ai_key: this organisation pays with its own key; yours is not used";
            return Err(Refusal::new(400, text));
        }
        let key =
            sound(key).ok_or_else(|| Refusal::new(400, "ai_key: this is no key of a provider"))?;
        lock(&self.0.keys).insert((person.to_owned(), provider.name), key);
        Ok(())
    }

    /// Everyone who has given a key.
    pub fn holders(&self) -> Vec<String> {
        let keys = lock(&self.0.keys);
        let mut all: Vec<_> = keys.keys().map(|(who, _)| who.clone()).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The providers `person` has given a key for.
    pub fn keys_of(&self, person: &str) -> Vec<&'static str> {
        let keys = lock(&self.0.keys);
        let own = keys.keys().filter(|(who, _)| who == person);
        let mut all: Vec<_> = own.map(|(_, provider)| *provider).collect();
        all.sort_unstable();
        all
    }

    /// Takes back `person`'s key for `provider` and ends the credentials that use it; `false` when
    /// there was none.
    pub fn take_back(&self, person: &str, provider: &str) -> bool {
        let mut keys = lock(&self.0.keys);
        let before = keys.len();
        keys.retain(|(who, of), _| who != person || *of != provider);
        let had = keys.len() < before;
        drop(keys);
        let theirs = |g: &Grant| g.person == person && g.provider == provider;
        self.0.passes.end(theirs);
        had
    }

    /// Forgets the keys of `person` and ends their credentials: their sign-in ended.
    pub fn leave(&self, person: &str) {
        lock(&self.0.keys).retain(|(of, _), _| of != person);
        self.0.passes.end(|grant| grant.person == person);
    }

    /// Ends the credentials of `workspace`.
    pub fn end_workspace(&self, workspace: &str) {
        self.0.passes.end(|grant| grant.workspace == workspace);
    }

    /// Switches AI off: every credential and answer ends, and no key stays (behaviours 13, 17).
    pub fn switch_off(&self) {
        self.0.off.store(true, Ordering::SeqCst);
        lock(&self.0.keys).clear();
        self.0.passes.end(|_| true);
    }

    /// A credential for one agent, if it could be used now.
    pub fn issue(&self, grant: Grant) -> Result<Held, Refusal> {
        self.0.allowed(&grant.provider)?;
        self.0.key(&grant.person, known(&grant.provider)?)?;
        let held = self.0.passes.issue(grant, Instant::now())?;
        // Switched off meanwhile: the credential ends here, or already did there.
        if self.0.off.load(Ordering::SeqCst) {
            self.0.allowed("")?;
        }
        Ok(held)
    }

    /// Serves the one request of `client`, a connection that came out of `workspace`, in a thread of
    /// its own.
    pub fn take(&self, client: impl Client, workspace: &str) {
        let place = Place(Arc::clone(&self.0));
        if self.0.connections.fetch_add(1, Ordering::SeqCst) >= CONNECTIONS {
            return client.end(std::net::Shutdown::Both);
        }
        let workspace = workspace.to_owned();
        let _ = std::thread::Builder::new()
            .name("ai-relay-conn".into())
            .spawn(move || forward::serve(&place.0, client, &workspace));
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.switch_off();
    }
}
