//! Preview hosts behind the server's one TLS listener (`SPEC-0387` behaviour 42): the name a client
//! asks for in the TLS handshake decides, before a byte of its request is read, whether it gets the
//! IDE or the preview proxy. The proxy gets the connection with TLS removed over a pair of sockets
//! without a name, so no other program can reach it and no port is opened for it.

use std::net::SocketAddr;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rustls::ServerConfig;
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, copy, split};

use crate::tls::{TlsError, load_certified};

/// Takes a connection to a preview host and the address of its other end; must not wait for it.
pub type Take = Arc<dyn Fn(UnixStream, SocketAddr) + Send + Sync>;

/// How long a client may take nothing of what is there for it.
const STALLED: Duration = Duration::from_secs(30);

/// How long a client may take for the end of the connection.
const GOODBYE: Duration = Duration::from_secs(5);

/// The preview hosts of a server.
#[derive(Clone)]
pub struct Previews {
    domain: String,
    key: Arc<CertifiedKey>,
    take: Take,
}

impl Previews {
    /// The hosts right below `domain` (lower case, checked by the caller), with the certificate and
    /// owner-only key for them; `take` gets each connection to one.
    pub fn load(domain: &str, cert: &Path, key: &Path, take: Take) -> Result<Self, TlsError> {
        Ok(Self {
            domain: domain.to_owned(),
            key: load_certified(cert, key)?,
            take,
        })
    }

    /// Where the page may send a form: the preview hosts, to hand over a ticket (`SPEC-0387`
    /// behaviour 12).
    pub(crate) fn forms(&self) -> String {
        format!("https://*.{}", self.domain)
    }

    /// Whether the client asked for a preview host: one label below the domain.
    pub(crate) fn holds(&self, name: Option<&str>) -> bool {
        below(name, &self.domain)
    }

    /// `config` that shows a client of a preview host the previews' certificate and any other client
    /// the certificate it showed before.
    pub(crate) fn beside(&self, config: &ServerConfig) -> ServerConfig {
        let mut both = config.clone();
        both.cert_resolver = Arc::new(ByName {
            domain: self.domain.clone(),
            previews: Arc::clone(&self.key),
            ide: Arc::clone(&config.cert_resolver),
        });
        both
    }

    /// Hands the connection over and carries its bytes until the proxy is done with it.
    pub(crate) async fn pass(
        &self,
        tls: impl AsyncRead + AsyncWrite,
        peer: SocketAddr,
    ) -> std::io::Result<()> {
        let (ours, theirs) = UnixStream::pair()?;
        ours.set_nonblocking(true)?;
        let (mut from_proxy, mut to_proxy) = tokio::net::UnixStream::from_std(ours)?.into_split();
        (self.take)(theirs, peer);
        let (mut from_client, mut to_client) = split(tls);
        let up = async {
            let _ = copy(&mut from_client, &mut to_proxy).await;
            let _ = to_proxy.shutdown().await;
            // Only the proxy's end ends the connection.
            std::future::pending::<()>().await;
        };
        tokio::select! {
            () = up => {}
            () = down(&mut from_proxy, &mut to_client) => {}
        }
        let _ = tokio::time::timeout(GOODBYE, to_client.shutdown()).await;
        Ok(())
    }
}

/// Carries what the proxy sends until its end, or until the client takes nothing any more.
async fn down(proxy: &mut (impl AsyncRead + Unpin), client: &mut (impl AsyncWrite + Unpin)) {
    let mut buf = vec![0u8; 16 * 1024];
    while let Ok(n @ 1..) = proxy.read(&mut buf).await {
        let send = async {
            client.write_all(&buf[..n]).await?;
            client.flush().await
        };
        if !matches!(tokio::time::timeout(STALLED, send).await, Ok(Ok(()))) {
            return;
        }
    }
}

fn below(name: Option<&str>, domain: &str) -> bool {
    let label = name
        .and_then(|n| n.split_once('.'))
        .filter(|(_, rest)| rest.eq_ignore_ascii_case(domain));
    label.is_some_and(|(l, _)| !l.is_empty())
}

#[derive(Debug)]
struct ByName {
    domain: String,
    previews: Arc<CertifiedKey>,
    ide: Arc<dyn ResolvesServerCert>,
}

impl ResolvesServerCert for ByName {
    fn resolve(&self, hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        if below(hello.server_name(), &self.domain) {
            Some(Arc::clone(&self.previews))
        } else {
            self.ide.resolve(hello)
        }
    }
}
