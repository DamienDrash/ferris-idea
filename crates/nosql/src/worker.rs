//! The worker of one console or value view (`SPEC-0310` behaviour 12): a thread with one session
//! that lasts between runs. It connects with the first piece of work and again after a stop or a
//! lost connection, in the database the last session was in.

use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ferris_idea_database::SecretStore;
use futures_util::future::{Either, select};
use tokio::sync::oneshot;

use crate::{StoreError, StoreProfile, StoreSession};

/// What a piece of work on the session returns.
pub type Work<'a, T> = Pin<Box<dyn Future<Output = Result<T, StoreError>> + 'a>>;

type Job = Box<dyn FnOnce(&tokio::runtime::Runtime, &mut Slot) + Send>;

struct Slot {
    profile: StoreProfile,
    secrets: Box<dyn SecretStore + Send>,
    session: Option<StoreSession>,
    database: Arc<Mutex<Option<String>>>,
}

/// A session on a thread of its own. Dropping it ends the thread after the work it has.
pub struct StoreWorker {
    jobs: mpsc::Sender<Job>,
    profile: StoreProfile,
    database: Arc<Mutex<Option<String>>>,
}

/// Work that was handed over.
pub struct Running<T> {
    /// The result; an error when the worker ended.
    pub reply: oneshot::Receiver<Result<T, StoreError>>,
    /// Ends the wait.
    pub stop: Stop,
}

/// Ends a wait: the session is closed and the reply is [`StoreError::Stopped`]. Dropping it does
/// nothing.
pub struct Stop(oneshot::Sender<()>);

impl Stop {
    /// Stops the wait. Whether the server still carries the command out is not known.
    pub fn stop(self) {
        let _ = self.0.send(());
    }
}

impl StoreWorker {
    /// Starts the thread; nothing is connected yet.
    pub fn open(profile: StoreProfile, secrets: Box<dyn SecretStore + Send>) -> Self {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let database = Arc::new(Mutex::new(None));
        let mut slot = Slot {
            profile: profile.clone(),
            secrets,
            session: None,
            database: database.clone(),
        };
        // A thread that cannot be started shows as a closed reply.
        let _ = std::thread::Builder::new()
            .name(format!("store-session-{}", profile.name))
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                for job in inbox {
                    job(&rt, &mut slot);
                }
            });
        Self {
            jobs,
            profile,
            database,
        }
    }

    /// The store it works on.
    pub fn profile(&self) -> &StoreProfile {
        &self.profile
    }

    /// The database the session is in; `None` before the first work.
    pub fn database(&self) -> Option<String> {
        self.database.lock().ok()?.clone()
    }

    /// Whether a session was opened, so that further work does not connect for the first time.
    pub fn connected(&self) -> bool {
        self.database().is_some()
    }

    /// Hands `work` to the session.
    pub fn run<T: Send + 'static>(
        &self,
        work: impl for<'a> FnOnce(&'a mut StoreSession) -> Work<'a, T> + Send + 'static,
    ) -> Running<T> {
        self.hand_over(true, work)
    }

    /// Like [`Self::run`], but without a session the reply is [`StoreError::Stopped`] and nothing
    /// is connected, for work that the person did not ask for.
    pub fn run_if_open<T: Send + 'static>(
        &self,
        work: impl for<'a> FnOnce(&'a mut StoreSession) -> Work<'a, T> + Send + 'static,
    ) -> Running<T> {
        self.hand_over(false, work)
    }

    fn hand_over<T: Send + 'static>(
        &self,
        connect: bool,
        work: impl for<'a> FnOnce(&'a mut StoreSession) -> Work<'a, T> + Send + 'static,
    ) -> Running<T> {
        let (tx, reply) = oneshot::channel();
        let (stop, stopped) = oneshot::channel();
        let job: Job = Box::new(move |rt, slot| {
            let reply = if connect || slot.session.is_some() {
                rt.block_on(slot.run(work, stopped))
            } else {
                Err(StoreError::Stopped)
            };
            let _ = tx.send(reply);
        });
        // Without the thread the job is dropped, and the reply with it.
        let _ = self.jobs.send(job);
        Running {
            reply,
            stop: Stop(stop),
        }
    }
}

impl Slot {
    async fn run<T>(
        &mut self,
        work: impl for<'a> FnOnce(&'a mut StoreSession) -> Work<'a, T>,
        stopped: oneshot::Receiver<()>,
    ) -> Result<T, StoreError> {
        let asked = pin!(async {
            if stopped.await.is_err() {
                // Nobody can stop it any more.
                std::future::pending::<()>().await;
            }
        });
        let result = {
            let done = pin!(self.connected(work));
            match select(done, asked).await {
                Either::Left((result, _)) => Some(result),
                Either::Right(_) => None,
            }
        };
        let Some(result) = result else {
            self.session = None;
            return Err(StoreError::Stopped);
        };
        if let Some(s) = &mut self.session {
            let lost = match &result {
                Err(
                    StoreError::Server { code: None, .. }
                    | StoreError::Lost { .. }
                    | StoreError::NotSent,
                ) => !s.alive().await,
                _ => false,
            };
            if let Ok(mut d) = self.database.lock() {
                *d = Some(s.database());
            }
            if lost {
                self.session = None;
            }
        }
        result
    }

    async fn connected<T>(
        &mut self,
        work: impl for<'a> FnOnce(&'a mut StoreSession) -> Work<'a, T>,
    ) -> Result<T, StoreError> {
        if self.session.is_none() {
            let password = self.profile.password(self.secrets.as_ref())?;
            let database = self.database.lock().ok().and_then(|d| d.clone());
            self.session =
                Some(StoreSession::connect(&self.profile, password, database.as_deref()).await?);
        }
        match &mut self.session {
            Some(s) => work(s).await,
            None => Err(StoreError::Stopped),
        }
    }
}

impl StoreSession {
    /// Whether the connection still answers. The MongoDB driver connects again by itself.
    async fn alive(&mut self) -> bool {
        match self {
            StoreSession::Mongodb(_) => true,
            StoreSession::Redis(s) => {
                let ping = s.run("PING", None, false);
                matches!(
                    tokio::time::timeout(Duration::from_secs(2), ping).await,
                    Ok(Ok(_))
                )
            }
        }
    }
}
