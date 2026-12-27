//! Short-lived OIDC credentials of the workspaces (`SPEC-0387` behaviours 24 to 26): the server signs a
//! token for each audience the operator named, writes it into the workspace as a file, never into its
//! environment, and replaces it at half its life. A token is in no record, message or argument.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ferris_idea_containers::devcontainer::private::{SecretWriter, WriteFresh};
use ferris_idea_netguard::SecretFiles;
use ferris_idea_netguard::oidc::{DEFAULT_LIFETIME, Issuer, Workload};
use ferris_idea_operations::selfhost::{Audience, SelfHostConfig};
use ferris_idea_operations::workspace::State;

use super::{Project, Server, lock};

/// Where the issuer's documents are, below the server's origin.
const DISCOVERY: &str = "/oidc/.well-known/openid-configuration";
const JWKS: &str = "/oidc/jwks";

/// The issuer and what it wrote where.
pub struct Tokens {
    issuer: Mutex<Issuer>,
    organisation: String,
    audiences: Vec<Audience>,
    /// By the id of the workspace.
    kept: Mutex<HashMap<String, Kept>>,
}

/// The tokens of one workspace.
#[derive(Clone)]
struct Kept {
    project: String,
    writer: SecretWriter,
    /// When they are replaced.
    due: u64,
    /// Whether new ones are being written now.
    busy: Arc<AtomicBool>,
}

/// The issuer of `config` with its key; `None` without an audience, or when nobody can start a workspace.
/// An error ends the server's start.
pub fn tokens(config: &SelfHostConfig, now: u64) -> Result<Option<Arc<Tokens>>, String> {
    if config.oidc_audiences.is_empty() || !config.starts_workspaces() {
        return Ok(None);
    }
    let origin = config.origin.as_deref();
    let origin = origin.ok_or("workspaces.oidc_audiences needs server.origin")?;
    let audiences = config.oidc_audiences.clone();
    let named = audiences.iter().map(|a| a.audience.clone()).collect();
    let issuer = Issuer::open(origin, named, &config.data_dir.join("keys"), now)
        .map_err(|e| format!("the OIDC issuer: {e}"))?;
    Ok(Some(Arc::new(Tokens {
        issuer: Mutex::new(issuer),
        organisation: config.organisation.id.to_string(),
        audiences,
        kept: Mutex::default(),
    })))
}

impl Tokens {
    /// The document at `path`, for anybody: the names of the claims, or the public keys.
    pub fn document(&self, path: &str, now: u64) -> Option<String> {
        match path {
            DISCOVERY => Some(lock(&self.issuer).discovery().to_string()),
            JWKS => Some(lock(&self.issuer).jwks(now).to_string()),
            _ => None,
        }
    }

    /// The files a workspace gets, for the record of its start.
    pub(super) fn files(&self) -> String {
        let files: Vec<_> = self.audiences.iter().map(|a| a.file.as_str()).collect();
        files.join(" ")
    }

    /// Makes new tokens for `workspace` of `project` and writes them.
    fn write(
        &self,
        project: &str,
        workspace: &str,
        writer: &SecretWriter,
        now: u64,
    ) -> Result<(), String> {
        let about = Workload {
            organisation: self.organisation.clone(),
            project: project.to_owned(),
            workspace: workspace.to_owned(),
        };
        let mut files = SecretFiles::default();
        for a in &self.audiences {
            let token = lock(&self.issuer).token(&about, &a.audience, DEFAULT_LIFETIME, now);
            let token = token.map_err(|e| format!("no OIDC token: {e}"))?;
            files
                .add(&format!("oidc/{}", a.file), token.into_bytes())
                .map_err(|e| e.to_string())?;
        }
        writer.write(&files).map_err(|e| e.to_string())
    }
}

impl Server {
    /// From now on every workspace that starts gets the tokens of `tokens`.
    pub fn tokens(&self, tokens: Arc<Tokens>) {
        let _ = self.tokens.set(tokens);
    }

    /// Replaces the tokens whose half life is over, each workspace's in a thread of its own, since the
    /// engine may take long, and an old key. Those of a workspace that is not there any more are forgotten.
    pub(super) fn renew_tokens(self: &Arc<Self>, now: u64) {
        let Some(tokens) = self.tokens.get() else {
            return;
        };
        let rotated = lock(&tokens.issuer).rotate_when_old(now);
        match rotated {
            Ok(false) => {}
            Ok(true) => {
                (self.audit)(
                    "server",
                    "oidc.key",
                    "the OIDC issuer",
                    "replaced after 90 days",
                );
            }
            Err(e) => eprintln!("ferris-idea serve: the OIDC signing key is not replaced yet: {e}"),
        }
        let there: Vec<String> = {
            let held = lock(&self.held);
            let all = held.list.listed();
            all.filter(|(_, state)| !matches!(state, State::Stopping(_)))
                .map(|(e, _)| e.id.clone())
                .collect()
        };
        let due: Vec<(String, Kept)> = {
            let mut kept = lock(&tokens.kept);
            kept.retain(|id, _| there.contains(id));
            let due = kept.iter().filter(|(_, k)| k.due <= now);
            due.map(|(id, k)| (id.clone(), k.clone())).collect()
        };
        for (id, k) in due {
            if k.busy.swap(true, Ordering::SeqCst) {
                continue;
            }
            let tokens = Arc::clone(tokens);
            std::thread::spawn(move || {
                match tokens.write(&k.project, &id, &k.writer, now) {
                    Ok(()) => {
                        if let Some(k) = lock(&tokens.kept).get_mut(&id) {
                            k.due = now + DEFAULT_LIFETIME / 2;
                        }
                    }
                    Err(why) => eprintln!(
                        "ferris-idea serve: workspace {id} has no new OIDC tokens yet: {why}"
                    ),
                }
                k.busy.store(false, Ordering::SeqCst);
            });
        }
    }
}

impl Project {
    /// What writes the first tokens of workspace `id` and has the looks replace them; `None` in a server
    /// without audiences.
    pub(super) fn first_tokens(self: &Arc<Self>, id: &str) -> Option<WriteFresh> {
        let tokens = Arc::clone(self.server.tokens.get()?);
        let (me, id) = (Arc::clone(self), id.to_owned());
        Some(Arc::new(move |writer: SecretWriter| {
            let now = me.server.now();
            tokens.write(&me.name, &id, &writer, now)?;
            let kept = Kept {
                project: me.name.clone(),
                writer,
                due: now + DEFAULT_LIFETIME / 2,
                busy: Arc::default(),
            };
            lock(&tokens.kept).insert(id.clone(), kept);
            Ok(())
        }))
    }
}
