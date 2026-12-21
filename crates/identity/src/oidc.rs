//! OIDC sign-in (`SPEC-0385` behaviours 1, 2, 5–9): configured providers only, the authorization
//! code flow with PKCE `S256`, single-use pending sign-ins bound to the browser, RFC 9207 `iss`,
//! and the ID token checks of OpenID Connect Core 3.1.3.7 and RFC 8725. No network: the caller
//! fetches the documents and sends the token request this module builds.

use std::collections::VecDeque;
use std::sync::Mutex;

use data_encoding::BASE64URL_NOPAD;
use serde_json::{Map, Value};
use zeroize::Zeroizing;

use crate::jose::{self, Alg, Jwk};
use crate::{IdentityError, eq_secret, random};

/// The longest discovery document or token response accepted.
pub const MAX_DOCUMENT: usize = 64 * 1024;
/// How long a sign-in may wait for its callback, in seconds.
pub const PENDING_SECONDS: u64 = 600;
/// The most sign-ins waiting at once.
pub const MAX_PENDING: usize = 256;
/// Clock skew allowed for `exp`, `iat` and `nbf`, in seconds.
pub const SKEW: u64 = 60;
/// The oldest `iat` accepted, in seconds.
pub const MAX_AGE: u64 = 600;

fn refused(what: impl Into<String>) -> IdentityError {
    IdentityError::Refused(what.into())
}

/// How the server authenticates to the token endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientAuth {
    /// A public client with PKCE.
    None,
    /// HTTP Basic with a secret the caller takes from the key store item it names.
    SecretBasic {
        /// The key store item holding the secret.
        item: String,
    },
}

/// A provider as the administrator configured it (behaviour 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderConfig {
    /// Its id in the configuration.
    pub id: String,
    /// The issuer URL.
    pub issuer: String,
    /// The client id at the provider.
    pub client_id: String,
    /// Client authentication.
    pub auth: ClientAuth,
    /// The named loosening key `allow_classic_tls` (behaviour 4 v2, PO-STATUS question 58 a): this
    /// provider may be reached over classical TLS 1.3 without the hybrid group. Off unless the
    /// administrator sets it for this provider.
    pub allow_classic_tls: bool,
}

/// What the caller's TLS connection to a provider must use (behaviour 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// TLS 1.3 with the hybrid post-quantum group `X25519MLKEM768`, nothing else.
    HybridPostQuantum,
    /// TLS 1.3, the hybrid group preferred but a classical exchange accepted
    /// (`allow_classic_tls`).
    ClassicTls13Allowed,
}

/// The audit action of an OIDC sign-in through a provider with the hybrid group required.
pub const AUDIT_SIGNIN: &str = "signin.oidc";
/// The audit action of an OIDC sign-in through a provider with `allow_classic_tls`.
pub const AUDIT_SIGNIN_CLASSIC_TLS: &str = "signin.oidc.classic_tls";

/// Checks an issuer or endpoint URL: absolute `https`, a host, no user information, query or
/// fragment, no spaces or control characters.
pub fn check_https_url(url: &str, query_allowed: bool) -> Result<(), IdentityError> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| refused(format!("{url:?} is not an https URL")))?;
    let authority = rest.split('/').next().unwrap_or("");
    let bad = authority.is_empty()
        || authority.contains('@')
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
        || url.contains('#')
        || (!query_allowed && url.contains('?'));
    if bad {
        return Err(refused(format!("{url:?} is not a plain https URL")));
    }
    Ok(())
}

impl ProviderConfig {
    /// A provider with the loosening key off.
    pub fn new(id: &str, issuer: &str, client_id: &str, auth: ClientAuth) -> Self {
        Self {
            id: id.into(),
            issuer: issuer.into(),
            client_id: client_id.into(),
            auth,
            allow_classic_tls: false,
        }
    }

    /// What the TLS connection to this provider must use.
    pub fn transport(&self) -> Transport {
        if self.allow_classic_tls {
            Transport::ClassicTls13Allowed
        } else {
            Transport::HybridPostQuantum
        }
    }

    /// The warning of the start line when the provider's loosening key is on.
    pub fn start_warning(&self) -> Option<String> {
        self.allow_classic_tls.then(|| {
            format!(
                "weaker setting: identity provider `{}` may be reached over classical TLS 1.3 \
                 without the post-quantum hybrid (allow_classic_tls)",
                self.id
            )
        })
    }

    /// The audit action of a sign-in through this provider.
    pub fn audit_action(&self) -> &'static str {
        if self.allow_classic_tls {
            AUDIT_SIGNIN_CLASSIC_TLS
        } else {
            AUDIT_SIGNIN
        }
    }

    /// The configuration after the checks of behaviour 1.
    pub fn checked(self) -> Result<Self, IdentityError> {
        check_https_url(&self.issuer, false)?;
        if self.id.is_empty() || self.client_id.is_empty() {
            return Err(refused("a provider needs an id and a client id"));
        }
        Ok(self)
    }

    /// Where its discovery document is.
    pub fn discovery_url(&self) -> String {
        format!(
            "{}/.well-known/openid-configuration",
            self.issuer.trim_end_matches('/')
        )
    }
}

/// What the discovery document says (behaviour 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    /// Authorization endpoint.
    pub authorization_endpoint: String,
    /// Token endpoint.
    pub token_endpoint: String,
    /// Key set.
    pub jwks_uri: String,
    /// The allowed algorithms the provider signs ID tokens with.
    pub algs: Vec<Alg>,
    /// Whether it sends `iss` in the authorization response (RFC 9207).
    pub iss_parameter: bool,
}

fn strings(doc: &Value, key: &str) -> Option<Vec<String>> {
    doc.get(key)?
        .as_array()?
        .iter()
        .map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// Checks the discovery document of `config` (behaviour 2).
pub fn parse_discovery(config: &ProviderConfig, bytes: &[u8]) -> Result<Metadata, IdentityError> {
    if bytes.len() > MAX_DOCUMENT {
        return Err(refused("the discovery document is larger than 64 KiB"));
    }
    let doc: Value =
        serde_json::from_slice(bytes).map_err(|_| refused("the discovery document is not JSON"))?;
    let text = |k: &str| {
        doc.get(k)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| refused(format!("the discovery document has no `{k}`")))
    };
    if text("issuer")? != config.issuer {
        return Err(refused("the discovery document names another `issuer`"));
    }
    let meta = Metadata {
        authorization_endpoint: text("authorization_endpoint")?,
        token_endpoint: text("token_endpoint")?,
        jwks_uri: text("jwks_uri")?,
        algs: strings(&doc, "id_token_signing_alg_values_supported")
            .unwrap_or_default()
            .iter()
            .filter_map(|a| Alg::parse(a))
            .collect(),
        iss_parameter: doc
            .get("authorization_response_iss_parameter_supported")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    check_https_url(&meta.authorization_endpoint, true)?;
    check_https_url(&meta.token_endpoint, true)?;
    check_https_url(&meta.jwks_uri, true)?;
    if !strings(&doc, "response_types_supported").is_some_and(|t| t.iter().any(|t| t == "code")) {
        return Err(refused(
            "the provider does not offer the `code` response type",
        ));
    }
    if strings(&doc, "code_challenge_methods_supported")
        .is_some_and(|m| !m.iter().any(|m| m == "S256"))
    {
        return Err(refused("the provider does not offer PKCE with S256"));
    }
    if meta.algs.is_empty() {
        return Err(refused(
            "the provider signs ID tokens with none of RS256, PS256, ES256, EdDSA",
        ));
    }
    Ok(meta)
}

/// A provider ready for sign-ins: configuration, discovery and key set.
#[derive(Debug, Clone)]
pub struct Provider {
    /// The configuration.
    pub config: ProviderConfig,
    /// The discovery document.
    pub meta: Metadata,
    /// The key set.
    pub keys: Vec<Jwk>,
}

fn sha256(bytes: &[u8]) -> Vec<u8> {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .to_vec()
}

fn b64_random() -> Result<Zeroizing<String>, IdentityError> {
    Ok(Zeroizing::new(
        BASE64URL_NOPAD.encode(random::<32>()?.as_ref()),
    ))
}

/// `application/x-www-form-urlencoded` of one value: unreserved characters stay, the rest is
/// percent-encoded.
pub fn form_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn query(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", form_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

struct Pending {
    state: Zeroizing<String>,
    provider: String,
    nonce: Zeroizing<String>,
    verifier: Zeroizing<String>,
    binding: Vec<u8>,
    redirect_uri: String,
    expires: u64,
}

/// A started sign-in: where to send the browser and the binding cookie's value.
pub struct Start {
    /// The authorization URL.
    pub url: String,
    /// The value of the pre-sign-in cookie; the server keeps only its hash.
    pub binding: Zeroizing<String>,
}

/// The request the caller sends to the token endpoint (behaviour 7).
pub struct TokenRequest {
    /// The provider.
    pub provider: String,
    /// The token endpoint.
    pub url: String,
    /// The form body.
    pub body: Zeroizing<String>,
    /// For `client_secret_basic`: the key store item of the secret; the caller sends HTTP Basic
    /// with the client id and that secret.
    pub basic_secret_item: Option<String>,
    /// The nonce the ID token must carry.
    pub nonce: Zeroizing<String>,
}

/// The sign-ins waiting for their callback, in memory only.
#[derive(Default)]
pub struct SignIns(Mutex<VecDeque<Pending>>);

impl SignIns {
    /// Starts a sign-in with `provider` (behaviour 5).
    pub fn start(
        &self,
        provider: &Provider,
        redirect_uri: &str,
        now: u64,
    ) -> Result<Start, IdentityError> {
        let (state, nonce, verifier, binding) =
            (b64_random()?, b64_random()?, b64_random()?, b64_random()?);
        let challenge = BASE64URL_NOPAD.encode(&sha256(verifier.as_bytes()));
        let c = &provider.config;
        let params = query(&[
            ("response_type", "code"),
            ("client_id", &c.client_id),
            ("redirect_uri", redirect_uri),
            ("scope", "openid email profile"),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ]);
        let ep = &provider.meta.authorization_endpoint;
        let url = format!("{ep}{}{params}", if ep.contains('?') { '&' } else { '?' });
        let mut pending = self.0.lock().unwrap_or_else(|e| e.into_inner());
        pending.retain(|p| p.expires > now);
        if pending.len() >= MAX_PENDING {
            pending.pop_front();
        }
        pending.push_back(Pending {
            state,
            provider: c.id.clone(),
            nonce,
            verifier,
            binding: sha256(binding.as_bytes()),
            redirect_uri: redirect_uri.into(),
            expires: now + PENDING_SECONDS,
        });
        Ok(Start { url, binding })
    }

    /// Checks a callback (behaviour 6) and builds the token request (behaviour 7). `params` are
    /// the callback's query parameters, `binding` the pre-sign-in cookie, `provider` finds a
    /// configured provider by id. The pending sign-in is gone after this call, whatever its
    /// outcome.
    pub fn callback<'a>(
        &self,
        params: &[(String, String)],
        binding: Option<&str>,
        provider: impl Fn(&str) -> Option<&'a Provider>,
        now: u64,
    ) -> Result<TokenRequest, IdentityError> {
        let get = |k: &str| {
            let mut it = params.iter().filter(|(n, _)| n == k);
            match (it.next(), it.next()) {
                (Some((_, v)), None) => Ok(Some(v.as_str())),
                (None, _) => Ok(None),
                _ => Err(refused(format!("the callback has `{k}` twice"))),
            }
        };
        let state = get("state")?.ok_or_else(|| refused("the callback has no `state`"))?;
        let p = {
            let mut pending = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let at = pending
                .iter()
                .position(|p| eq_secret(p.state.as_bytes(), state.as_bytes()))
                .ok_or_else(|| refused("the sign-in is unknown or was used"))?;
            pending
                .remove(at)
                .ok_or_else(|| refused("the sign-in is unknown"))?
        };
        if p.expires <= now {
            return Err(refused("the sign-in expired"));
        }
        let bound = binding.is_some_and(|b| eq_secret(&sha256(b.as_bytes()), &p.binding));
        if !bound {
            return Err(refused("the sign-in was started in another browser"));
        }
        let provider =
            provider(&p.provider).ok_or_else(|| refused("the provider is no longer configured"))?;
        match get("iss")? {
            Some(iss) if iss != provider.config.issuer => {
                return Err(refused("the callback's `iss` names another provider"));
            }
            None if provider.meta.iss_parameter => {
                return Err(refused(
                    "the callback has no `iss` although the provider sends it",
                ));
            }
            _ => {}
        }
        if let Some(e) = get("error")? {
            let code: String = e
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                .take(64)
                .collect();
            return Err(refused(format!("the provider answered `{code}`")));
        }
        let code = get("code")?.ok_or_else(|| refused("the callback has no `code`"))?;
        let mut body = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", p.redirect_uri.as_str()),
            ("code_verifier", p.verifier.as_str()),
        ];
        let basic_secret_item = match &provider.config.auth {
            ClientAuth::None => {
                body.push(("client_id", &provider.config.client_id));
                None
            }
            ClientAuth::SecretBasic { item } => Some(item.clone()),
        };
        Ok(TokenRequest {
            provider: provider.config.id.clone(),
            url: provider.meta.token_endpoint.clone(),
            body: Zeroizing::new(query(&body)),
            basic_secret_item,
            nonce: p.nonce,
        })
    }

    /// How many sign-ins wait.
    pub fn waiting(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

/// The ID token of a token response (behaviour 7); access and refresh tokens are not kept.
pub fn id_token_of(bytes: &[u8]) -> Result<Zeroizing<String>, IdentityError> {
    if bytes.len() > MAX_DOCUMENT {
        return Err(refused("the token response is larger than 64 KiB"));
    }
    let doc: Map<String, Value> = serde_json::from_slice(bytes)
        .map_err(|_| refused("the token response is not a JSON object"))?;
    if !doc
        .get("token_type")
        .and_then(Value::as_str)
        .is_some_and(|t| t.eq_ignore_ascii_case("bearer"))
    {
        return Err(refused("the token response's `token_type` is not Bearer"));
    }
    doc.get("id_token")
        .and_then(Value::as_str)
        .map(|t| Zeroizing::new(t.to_owned()))
        .ok_or_else(|| refused("the token response has no `id_token`"))
}

/// Who signed in (behaviour 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The issuer.
    pub iss: String,
    /// The subject.
    pub sub: String,
    /// For display only.
    pub name: Option<String>,
    /// For display, and for rules only with `email_verified`.
    pub email: Option<String>,
    /// Whether the provider verified the e-mail address.
    pub email_verified: bool,
    /// Every claim, for the membership rules.
    pub claims: Map<String, Value>,
}

/// Checks an ID token of `provider` against `nonce` at `now` (behaviour 8).
pub fn verify_id_token(
    provider: &Provider,
    token: &str,
    nonce: &str,
    now: u64,
) -> Result<Identity, IdentityError> {
    let jws = jose::parse(token)?;
    if !provider.meta.algs.contains(&jws.alg) {
        return Err(refused(format!(
            "the provider does not sign with {}",
            jws.alg.name()
        )));
    }
    jws.verify(&jws.key(&provider.keys)?.key)?;
    let claims: Map<String, Value> = serde_json::from_slice(&jws.payload)
        .map_err(|_| refused("the token's claims are not a JSON object"))?;
    let c = &provider.config;
    let s = |k: &str| claims.get(k).and_then(Value::as_str);
    let n = |k: &str| claims.get(k).and_then(Value::as_u64);
    if s("iss") != Some(c.issuer.as_str()) {
        return Err(refused("the token's `iss` is not the provider"));
    }
    let aud_ok = match claims.get("aud") {
        Some(Value::String(a)) => a == &c.client_id,
        Some(Value::Array(a)) => a.len() == 1 && a[0] == c.client_id.as_str(),
        _ => false,
    };
    if !aud_ok {
        return Err(refused("the token's `aud` is not exactly this client"));
    }
    if claims.contains_key("azp") && s("azp") != Some(c.client_id.as_str()) {
        return Err(refused("the token's `azp` is not this client"));
    }
    match n("exp") {
        Some(exp) if exp + SKEW > now => {}
        _ => return Err(refused("the token expired or has no `exp`")),
    }
    match n("iat") {
        Some(iat) if iat <= now + SKEW && iat + MAX_AGE >= now => {}
        _ => {
            return Err(refused(
                "the token's `iat` is missing, in the future or too old",
            ));
        }
    }
    if claims.contains_key("nbf") && !n("nbf").is_some_and(|nbf| nbf <= now + SKEW) {
        return Err(refused("the token is not valid yet (`nbf`)"));
    }
    let nonce_ok = s("nonce").is_some_and(|t| eq_secret(t.as_bytes(), nonce.as_bytes()));
    if !nonce_ok {
        return Err(refused("the token's `nonce` is not the sign-in's"));
    }
    let sub = s("sub").filter(|v| (1..=255).contains(&v.len()));
    let sub = sub.ok_or_else(|| refused("the token's `sub` is missing or too long"))?;
    Ok(Identity {
        iss: c.issuer.clone(),
        sub: sub.to_owned(),
        name: s("name").map(str::to_owned),
        email: s("email").map(str::to_owned),
        email_verified: claims.get("email_verified").and_then(Value::as_bool) == Some(true),
        claims,
    })
}

#[cfg(test)]
mod tests;
