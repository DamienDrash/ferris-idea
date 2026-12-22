//! The identity providers of `ferris-idea-serve selfhost` (`SPEC-0385` behaviours 1, 4 and 28): the
//! checked `[identity.provider.<id>]` sections as the endpoint's routes need them.

use std::sync::Arc;

use ferris_idea_identity::oidc::{ClientAuth, ProviderConfig};
use ferris_idea_identity::people::Rule;
use ferris_idea_identity::service::Identity;
use ferris_idea_operations::org::SecretRef;
use ferris_idea_operations::selfhost::{Admits, ProviderSettings};
use ferris_idea_web::fetch::native_roots;
use ferris_idea_web::oidc::{Providers, Secrets, Settings};
use ferris_idea_web::passkey::Audit;

fn rule(admits: &Admits) -> Rule {
    match admits.clone() {
        Admits::Subjects(subjects) => Rule::Subjects(subjects),
        Admits::EmailDomains { domains, tenant } => Rule::EmailDomains { domains, tenant },
        Admits::Claim { name, value } => Rule::Claim { name, value },
    }
}

fn settings(p: &ProviderSettings) -> Result<Settings, String> {
    let auth = p
        .client_secret
        .as_ref()
        .map_or(ClientAuth::None, |r| ClientAuth::SecretBasic {
            item: r.to_string(),
        });
    let mut config = ProviderConfig::new(&p.id, &p.issuer, &p.client_id, auth);
    config.allow_classic_tls = p.allow_classic_tls;
    Ok(Settings {
        config: config.checked().map_err(|e| e.to_string())?,
        rules: p.admits.iter().map(rule).collect(),
    })
}

/// The routes of the `configured` providers for the server at `origin`; `None` without one, so
/// that nothing of OIDC is served. A secret that cannot be read refuses the start.
pub(crate) fn open(
    identity: &Arc<Identity>,
    audit: Audit,
    origin: &str,
    configured: &[ProviderSettings],
) -> Result<Option<Arc<Providers>>, String> {
    if configured.is_empty() {
        return Ok(None);
    }
    let mut all = Vec::with_capacity(configured.len());
    for p in configured {
        let named = |e: String| format!("identity.provider.{}: {e}", p.id);
        if let Some(secret) = &p.client_secret {
            secret.read().map_err(named)?;
        }
        let settings = settings(p).map_err(named)?;
        if let Some(warning) = settings.config.start_warning() {
            eprintln!("ferris-idea serve: {warning}");
        }
        all.push(settings);
    }
    // Read again for each token request, so a changed secret needs no restart and none is kept.
    let secrets: Secrets = Arc::new(|item| SecretRef::parse(item)?.read().map(Into::into));
    let roots = native_roots().map_err(|e| e.to_string())?;
    Providers::new(identity.clone(), audit, secrets, origin, all, &roots)
        .map(|p| Some(Arc::new(p)))
        .map_err(|e| e.to_string())
}
