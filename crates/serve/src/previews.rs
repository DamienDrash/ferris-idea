//! The previews of a self-hosted server (`SPEC-0387` behaviours 8 to 21, 41 and 42): the proxy in front
//! of the ports of its workspaces, made and checked before anything listens. It opens no port; it gets
//! the connections to preview hosts that the server's one TLS listener took. No port is published until
//! a person does it.

use std::net::SocketAddr;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use ferris_idea_netguard::PreviewDomain;
use ferris_idea_netguard::auth::PreviewKeys;
use ferris_idea_netguard::proxy::PreviewProxy;
use ferris_idea_operations::selfhost::SelfHostConfig;
use ferris_idea_web::normalize_origin;
use ferris_idea_web::previews::Previews;
use serde_json::Value;

use crate::workspaces::Server;

/// Whether a person, `person:<id>` or the owner's `web:owner`, is signed in and may run something now.
pub type May = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// The proxy of one server, its tickets and who may use them.
pub struct Desk {
    pub(crate) domain: PreviewDomain,
    pub(crate) keys: Arc<PreviewKeys>,
    pub(crate) proxy: Arc<PreviewProxy>,
    pub(crate) may: May,
    /// Held while a port is published or taken back, so that list and proxy say the same.
    pub(crate) changing: Mutex<()>,
    /// Whose workspaces' ports these are, once it serves.
    pub(crate) server: OnceLock<Weak<Server>>,
}

impl Desk {
    /// The desk of previews below `domain`, beside the IDE at `origin`. The domain must be a site of its
    /// own, and the origin must be on port 443: a preview has no port in its host.
    pub fn new(domain: &str, origin: &str, may: May) -> Result<Arc<Self>, String> {
        let authority = normalize_origin(origin)?;
        let (host, port) = authority.rsplit_once(':').unwrap_or((&authority, "443"));
        if port != "443" {
            return Err(format!(
                "previews.domain needs a server.origin on port 443, not {port}"
            ));
        }
        let domain =
            PreviewDomain::new(domain, host).map_err(|e| format!("previews.domain: {e}"))?;
        let keys = Arc::new(PreviewKeys::new());
        Ok(Arc::new(Self {
            proxy: Arc::new(PreviewProxy::new(domain.clone(), Arc::clone(&keys))),
            domain,
            keys,
            may,
            changing: Mutex::new(()),
            server: OnceLock::new(),
        }))
    }

    /// Serves the one request of `conn`, a connection to a preview host whose other end is at `peer`.
    pub fn take(&self, conn: UnixStream, peer: SocketAddr) {
        self.proxy.take(conn, peer);
    }

    /// Every published port with its project, for the server's owner (behaviour 30): no ticket, and
    /// people by their names only.
    pub fn published(&self) -> Vec<Value> {
        let server = self.server.get().and_then(Weak::upgrade);
        server.map_or_else(Vec::new, |s| s.published(self))
    }

    /// What the listener needs to hand the connections over: `cert` and the owner-only `key` are the
    /// previews' own.
    pub fn door(self: &Arc<Self>, cert: &Path, key: &Path) -> Result<Previews, String> {
        let desk = Arc::clone(self);
        let take = Arc::new(move |conn, peer| desk.take(conn, peer));
        Previews::load(self.domain.as_str(), cert, key, take).map_err(|e| format!("previews: {e}"))
    }
}

/// The desk and the door of `config`, for the people `may` admits; `None` without a `[previews]` section, and then no port of a
/// workspace is reachable.
pub fn open(config: &SelfHostConfig, may: May) -> Result<Option<(Arc<Desk>, Previews)>, String> {
    let Some(p) = &config.previews else {
        return Ok(None);
    };
    let origin = config.origin.as_deref();
    let desk = Desk::new(&p.domain, origin.ok_or("previews need server.origin")?, may)?;
    let door = desk.door(&p.tls_cert, &p.tls_key)?;
    Ok(Some((desk, door)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::Desk;

    /// Behaviours 10 and 41: checked against the IDE's origin before anything listens.
    #[test]
    fn a_domain_that_is_no_site_of_its_own_is_refused() {
        let why = |domain, origin| Desk::new(domain, origin, Arc::new(|_: &str| false)).err();
        assert_eq!(why("ferris-preview.net", "https://ide.example.org"), None);
        for (domain, origin, says) in [
            ("preview.example.org", "https://ide.example.org", "domain"),
            ("ide.example.org", "https://ide.example.org", "domain"),
            ("ferris-preview.net", "https://ide.example.org:8443", "443"),
            ("ferris-preview.net", "http://ide.example.org", "https"),
        ] {
            let said = why(domain, origin).expect(domain);
            assert!(said.contains(says), "{said}");
        }
    }
}
