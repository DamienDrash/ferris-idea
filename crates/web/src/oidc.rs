//! The identity provider routes of the endpoint (`SPEC-0385` behaviours 1–9, 25 and 52):
//! `POST /auth/status` names the configured providers, `POST /auth/oidc/start` answers where to
//! send the browser and binds the sign-in to it with a cookie, and the provider sends the browser
//! back to `GET /auth/oidc/callback`. The identity crate decides; this module fetches the
//! discovery document, the key set and the token, and keeps the first two for 24 hours.

use std::sync::Arc;

use ferris_idea_identity::oidc::{
    self, MAX_DOCUMENT, PENDING_SECONDS, Provider, ProviderConfig, SignIns, form_encode,
};
use ferris_idea_identity::passkeys::Who;
use ferris_idea_identity::people::Rule;
use ferris_idea_identity::service::{Identity, ProviderInfo};
use ferris_idea_identity::sessions::set_cookie;
use ferris_idea_identity::{IdentityError, jose};
use rustls::{ClientConfig, RootCertStore};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use crate::fetch::{self, Form};
use crate::passkey::{Answer, Audit};
use crate::tls::TlsError;

/// Where the provider sends the browser back to, below the server's origin.
pub const CALLBACK: &str = "/auth/oidc/callback";
/// Where the page starts a sign-in.
pub(crate) const START: &str = "/auth/oidc/start";
/// What the page asks when it opens: the providers, and whether it is signed in already.
pub(crate) const STATUS: &str = "/auth/status";

/// The cookie that binds a started sign-in to its browser (behaviour 6). `Lax`, since the provider
/// sends the browser back from another site; it opens nothing by itself.
const BINDING: &str = "__Host-ferris-oidc";
/// How long the discovery document and the key set are kept (behaviour 2).
const KEEP: u64 = 86_400;
/// The least time between two fetches of the key set for an unknown `kid` (behaviour 3).
const KEYS_AGAIN: u64 = 300;
/// After a failed discovery the provider is not asked again for this long.
const PAUSE: u64 = 10;

/// The client secret a provider's configuration names, read for each token request; never kept.
pub type Secrets = Arc<dyn Fn(&str) -> Result<Zeroizing<String>, String> + Send + Sync>;

/// A provider as the administrator configured it.
#[derive(Clone, Debug)]
pub struct Settings {
    /// Issuer, client and authentication.
    pub config: ProviderConfig,
    /// Its membership rules; empty admits nobody.
    pub rules: Vec<Rule>,
}

/// What the server learnt from a provider.
#[derive(Default)]
struct Known {
    ready: Option<Ready>,
    /// The last failed discovery and its reason.
    failed: Option<(u64, String)>,
}

#[derive(Clone)]
struct Ready {
    provider: Arc<Provider>,
    /// When the discovery document was read.
    read: u64,
    /// When the key set was last asked for.
    keys_asked: u64,
}

struct Each {
    settings: Settings,
    tls: Arc<ClientConfig>,
    known: Mutex<Known>,
}

/// The configured providers and the sign-ins waiting for them.
pub struct Providers {
    identity: Arc<Identity>,
    pub(crate) audit: Audit,
    secrets: Secrets,
    redirect_uri: String,
    sign_ins: SignIns,
    each: Vec<Each>,
}

/// The audit action of a sign-in through a provider (behaviour 32).
pub(crate) const ACTION: &str = "signin.oidc";

/// Why a callback signs nobody in.
pub(crate) struct Refusal {
    /// For the audit log: the provider and the failed check, never a token.
    pub reason: String,
    /// For the person: the provider's error code when it sent one (behaviour 6).
    pub code: Option<String>,
}

impl Refusal {
    fn new(reason: impl std::fmt::Display) -> Self {
        Self {
            reason: reason.to_string(),
            code: None,
        }
    }
}

impl Providers {
    /// The providers `settings` of the server at `origin` (`https://<host>[:port]`), reached with
    /// the trusted `roots`. Nothing is fetched before the first sign-in.
    pub fn new(
        identity: Arc<Identity>,
        audit: Audit,
        secrets: Secrets,
        origin: &str,
        settings: Vec<Settings>,
        roots: &RootCertStore,
    ) -> Result<Self, TlsError> {
        let each = settings
            .into_iter()
            .map(|settings| {
                let classic = settings.config.allow_classic_tls;
                Ok(Each {
                    tls: fetch::client(roots.clone(), classic)?,
                    settings,
                    known: Mutex::default(),
                })
            })
            .collect::<Result<Vec<_>, TlsError>>()?;
        for Each { settings, .. } in &each {
            identity.set_provider(ProviderInfo {
                id: settings.config.id.clone(),
                issuer: settings.config.issuer.clone(),
                state: "not asked yet".into(),
                last_discovery: None,
            });
        }
        Ok(Self {
            identity,
            audit,
            secrets,
            redirect_uri: format!("{origin}{CALLBACK}"),
            sign_ins: SignIns::default(),
            each,
        })
    }

    fn each(&self, id: &str) -> Option<&Each> {
        self.each.iter().find(|e| e.settings.config.id == id)
    }

    /// The ids of the providers, for the page's buttons.
    pub(crate) fn ids(&self) -> Vec<&str> {
        self.each
            .iter()
            .map(|e| e.settings.config.id.as_str())
            .collect()
    }

    /// `POST /auth/oidc/start` (behaviour 5): `{"provider": id}` answers `{"url": …}` and the
    /// binding cookie. The error is for the server's own log.
    pub(crate) async fn start(
        &self,
        body: &[u8],
        address: &str,
        now: u64,
    ) -> Result<Answer, String> {
        let body: Value = serde_json::from_slice(body).unwrap_or_default();
        let Some(each) = body["provider"].as_str().and_then(|id| self.each(id)) else {
            return Ok(Answer::Refused("no such provider".into()));
        };
        if self.identity.sessions().allow_start(address, now).is_err() {
            let first = self.identity.sessions().newly_limited(address);
            return Ok(Answer::TooMany(first));
        }
        let provider = self.ready(each, now).await?;
        let started = self
            .sign_ins
            .start(&provider, &self.redirect_uri, now)
            .map_err(|e| e.to_string())?;
        let cookie = format!(
            "{BINDING}={}; Secure; HttpOnly; SameSite=Lax; Path=/; Max-Age={PENDING_SECONDS}",
            started.binding.as_str()
        );
        Ok(Answer::Cookie(
            json!({"url": started.url}),
            Zeroizing::new(cookie),
        ))
    }

    /// `GET /auth/oidc/callback` (behaviours 6–9, 19, 28): the session's `Set-Cookie` value, or why
    /// there is none.
    pub(crate) async fn callback(
        &self,
        query: &str,
        cookies: Option<&str>,
        address: &str,
        now: u64,
    ) -> Result<Zeroizing<String>, Refusal> {
        let params = parse_query(query).ok_or_else(|| Refusal::new("a malformed query"))?;
        let mut ready = Vec::new();
        for each in &self.each {
            ready.extend(each.known.lock().await.ready.clone());
        }
        let find = |id: &str| {
            ready
                .iter()
                .map(|r| r.provider.as_ref())
                .find(|p| p.config.id == id)
        };
        let binding = cookies.and_then(|c| crate::signed_in::cookie(c, BINDING));
        let request = self
            .sign_ins
            .callback(&params, binding, find, now)
            .map_err(|e| Refusal {
                reason: crate::passkey::reason(&e),
                code: provider_code(&e),
            })?;
        let named = |e: String| Refusal::new(format!("provider `{}`: {e}", request.provider));
        let each = self
            .each(&request.provider)
            .ok_or_else(|| named("not configured".into()))?;
        let config = &each.settings.config;
        let basic = match &request.basic_secret_item {
            None => None,
            Some(item) => {
                let secret = (self.secrets)(item).map_err(named)?;
                let encoded = Zeroizing::new(form_encode(&secret));
                Some((form_encode(&config.client_id), encoded))
            }
        };
        let form = Form {
            body: &request.body,
            basic: basic.as_ref().map(|(id, s)| (id.as_str(), s.as_str())),
        };
        let answer = fetch::fetch(each.tls.clone(), &request.url, Some(form), MAX_DOCUMENT)
            .await
            .map_err(|e| named(e.to_string()))?;
        let answer = Zeroizing::new(answer);
        let refused = |e: IdentityError| named(crate::passkey::reason(&e));
        let token = oidc::id_token_of(&answer).map_err(refused)?;
        let mut provider = self.ready(each, now).await.map_err(named)?;
        let kid = jose::parse(&token).map_err(refused)?.kid;
        let unknown = |p: &Provider| kid.is_some() && !p.keys.iter().any(|k| k.kid == kid);
        if unknown(&provider)
            && let Some(newer) = self.newer_keys(each, &provider, now).await
        {
            provider = newer;
        }
        let identity =
            oidc::verify_id_token(&provider, &token, &request.nonce, now).map_err(refused)?;
        let record = |who: &Who, action: &str, outcome: &str| {
            let target = format!("provider {}", config.id);
            (self.audit)(&who.actor(), action, &target, outcome, address)
        };
        let (_, cookie) = self
            .identity
            .sign_in_oidc(&identity, config, &each.settings.rules, now, &record)
            .map_err(refused)?;
        Ok(Zeroizing::new(set_cookie(&cookie)))
    }

    /// The provider with its discovery document and key set, read when there is none or it is
    /// older than 24 hours (behaviours 2 and 3). One request at a time per provider.
    async fn ready(&self, each: &Each, now: u64) -> Result<Arc<Provider>, String> {
        let mut known = each.known.lock().await;
        if let Some(r) = known.ready.as_ref().filter(|r| now < r.read + KEEP) {
            return Ok(r.provider.clone());
        }
        if let Some((_, reason)) = known.failed.as_ref().filter(|(at, _)| now < at + PAUSE) {
            return Err(reason.clone());
        }
        known.ready = None;
        let config = &each.settings.config;
        match read(each).await {
            Ok(provider) => {
                let provider = Arc::new(provider);
                known.ready = Some(Ready {
                    provider: provider.clone(),
                    read: now,
                    keys_asked: now,
                });
                known.failed = None;
                self.show(config, "ready", Some(now));
                Ok(provider)
            }
            Err(e) => {
                let reason = format!("provider `{}`: {e}", config.id);
                known.failed = Some((now, reason.clone()));
                self.show(config, &e, None);
                Err(reason)
            }
        }
    }

    /// The provider with a key set newer than `old`'s: another sign-in's, or one fetched now when
    /// the last fetch is at least 5 minutes ago (behaviour 3).
    async fn newer_keys(
        &self,
        each: &Each,
        old: &Arc<Provider>,
        now: u64,
    ) -> Option<Arc<Provider>> {
        let mut known = each.known.lock().await;
        let ready = known.ready.as_mut()?;
        if !Arc::ptr_eq(&ready.provider, old) {
            return Some(ready.provider.clone());
        }
        if now < ready.keys_asked + KEYS_AGAIN {
            return None;
        }
        ready.keys_asked = now;
        let keys = read_keys(each, &old.meta.jwks_uri).await.ok()?;
        ready.provider = Arc::new(Provider {
            keys,
            ..old.as_ref().clone()
        });
        Some(ready.provider.clone())
    }

    /// What `identity_status` shows of the provider (behaviour 49).
    fn show(&self, config: &ProviderConfig, state: &str, read: Option<u64>) {
        self.identity.set_provider(ProviderInfo {
            id: config.id.clone(),
            issuer: config.issuer.clone(),
            state: state.to_owned(),
            last_discovery: read,
        });
    }
}

async fn read(each: &Each) -> Result<Provider, String> {
    let config = &each.settings.config;
    let document = fetch::fetch(
        each.tls.clone(),
        &config.discovery_url(),
        None,
        MAX_DOCUMENT,
    )
    .await
    .map_err(|e| e.to_string())?;
    let meta = oidc::parse_discovery(config, &document).map_err(|e| e.to_string())?;
    let keys = read_keys(each, &meta.jwks_uri).await?;
    Ok(Provider {
        config: config.clone(),
        meta,
        keys,
    })
}

async fn read_keys(each: &Each, url: &str) -> Result<Vec<jose::Jwk>, String> {
    let set = fetch::fetch(each.tls.clone(), url, None, jose::MAX_JWKS)
        .await
        .map_err(|e| e.to_string())?;
    jose::parse_jwks(&set).map_err(|e| e.to_string())
}

/// The error code a provider sent, when that is why the callback is refused.
fn provider_code(e: &IdentityError) -> Option<String> {
    let text = e.to_string();
    let (_, code) = text.split_once("the provider answered `")?;
    Some(code.trim_end_matches('`').to_owned())
}

/// The pairs of a form-encoded query; `None` for one that is not valid.
fn parse_query(query: &str) -> Option<Vec<(String, String)>> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            Some((form_decode(k)?, form_decode(v)?))
        })
        .collect()
}

fn form_decode(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        out.push(match b {
            b'+' => b' ',
            b'%' => {
                let digit = |b: u8| char::from(b).to_digit(16);
                let (high, low) = (digit(bytes.next()?)?, digit(bytes.next()?)?);
                u8::try_from(high * 16 + low).ok()?
            }
            b => b,
        });
    }
    String::from_utf8(out).ok()
}

/// The `Set-Cookie` value that takes the binding cookie back.
pub(crate) fn binding_gone() -> String {
    format!("{BINDING}=; Secure; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
}

/// The page of a refused callback: the provider's error code when there is one, else no reason.
pub(crate) fn refusal_page(code: Option<&str>) -> String {
    let why = match code {
        // Letters, digits and `_` only, as the identity crate leaves them.
        Some(code) => format!("The identity provider answered <code>{code}</code>."),
        None => "The server's administrator finds the reason in the audit log.".to_owned(),
    };
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Not signed in</title>\
         <h1>Not signed in</h1><p>{why}</p><p><a href=\"/\">Back to Ferris IDEA</a></p></html>"
    )
}

#[cfg(test)]
mod tests;
