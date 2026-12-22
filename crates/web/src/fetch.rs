//! HTTPS requests to an identity provider (`SPEC-0385` behaviours 2–4 and 7): the discovery
//! document, the key set and the token request. TLS 1.3 only, with `X25519MLKEM768` as the only
//! group unless the administrator allowed classical TLS 1.3 for that one provider; the system's
//! trusted roots; no redirects; answers and times bounded. The identity crate never opens a
//! connection itself, so this module is the one that does.

use std::sync::Arc;
use std::time::Duration;

use ferris_idea_identity::oidc::check_https_url;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use crate::pq::X25519_MLKEM768;
use crate::tls::{TlsError, provider};

/// A whole request, from the connection to the last byte, takes at most this long.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// The longest answer head.
pub const MAX_HEAD: usize = 16 << 10;

/// Why a request failed; it names the host and the reason, never a secret.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct FetchError(pub String);

/// The roots the system trusts; none at all refuses.
pub fn native_roots() -> Result<RootCertStore, TlsError> {
    let mut roots = RootCertStore::empty();
    let found = rustls_native_certs::load_native_certs();
    let (added, _) = roots.add_parsable_certificates(found.certs);
    if added == 0 {
        return Err(TlsError(
            "the system trusts no certificate authority".into(),
        ));
    }
    Ok(roots)
}

/// The client configuration for providers: TLS 1.3 with the hybrid group only, or with
/// `classic` (the provider's `allow_classic_tls`) also the classical groups after it.
pub fn client(roots: RootCertStore, classic: bool) -> Result<Arc<ClientConfig>, TlsError> {
    let mut p = provider();
    if classic {
        #[allow(deprecated)]
        let ring = rustls::crypto::ring::default_provider();
        p.kx_groups = std::iter::once(X25519_MLKEM768)
            .chain(ring.kx_groups)
            .collect();
    }
    let mut config = ClientConfig::builder_with_provider(Arc::new(p))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| TlsError(format!("TLS setup failed: {e}")))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

/// A `POST` body of `application/x-www-form-urlencoded`, with HTTP Basic credentials when the
/// client authenticates with `client_secret_basic`.
#[derive(Debug, Clone, Copy)]
pub struct Form<'a> {
    /// The encoded form.
    pub body: &'a str,
    /// Client id and secret, each already form-encoded (RFC 6749 section 2.3.1).
    pub basic: Option<(&'a str, &'a str)>,
}

/// `GET` (no `form`) or `POST` `url` with `config`; answers the body of a `200` of at most `max`
/// bytes. Anything else, a redirect too, is refused.
pub async fn fetch(
    config: Arc<ClientConfig>,
    url: &str,
    form: Option<Form<'_>>,
    max: usize,
) -> Result<Vec<u8>, FetchError> {
    check_https_url(url, true).map_err(|e| FetchError(e.to_string()))?;
    let rest = &url["https://".len()..];
    let (authority, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
    let (host, port) =
        split_authority(authority).ok_or_else(|| FetchError(format!("{authority}: not a host")))?;
    let fail = |reason: &str| FetchError(format!("{host}: {reason}"));
    let request = match form {
        None => format!(
            "GET {path} HTTP/1.1\r\nHost: {authority}\r\nAccept: application/json\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
        ),
        Some(f) => {
            let auth = f.basic.map_or(String::new(), |(id, secret)| {
                let pair = crate::assets::base64(format!("{id}:{secret}").as_bytes());
                format!("Authorization: Basic {pair}\r\n")
            });
            format!(
                "POST {path} HTTP/1.1\r\nHost: {authority}\r\nAccept: application/json\r\nAccept-Encoding: identity\r\nContent-Type: application/x-www-form-urlencoded\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                f.body.len(),
                f.body
            )
        }
    };
    let name = ServerName::try_from(host.to_owned()).map_err(|_| fail("not a host name"))?;
    let exchange = async {
        let tcp = TcpStream::connect((host, port))
            .await
            .map_err(|e| fail(&format!("cannot connect: {e}")))?;
        let mut tls = TlsConnector::from(config)
            .connect(name, tcp)
            .await
            .map_err(|e| fail(&format!("no TLS 1.3 handshake with X25519MLKEM768: {e}")))?;
        tls.write_all(request.as_bytes())
            .await
            .map_err(|e| fail(&e.to_string()))?;
        let limit = MAX_HEAD + 2 * max + 1024;
        let mut raw = Vec::new();
        (&mut tls)
            .take(limit as u64 + 1)
            .read_to_end(&mut raw)
            .await
            .map_err(|e| fail(&e.to_string()))?;
        if raw.len() > limit {
            return Err(fail("the answer is too large"));
        }
        Ok(raw)
    };
    let raw = tokio::time::timeout(TIMEOUT, exchange)
        .await
        .map_err(|_| fail("no answer in time"))??;
    body_of(&raw, max).map_err(|reason| fail(&reason))
}

/// Host and port of an authority; `[…]` for an IPv6 address, 443 without a port.
fn split_authority(a: &str) -> Option<(&str, u16)> {
    let (host, port) = match a.strip_prefix('[') {
        Some(v6) => {
            let (h, after) = v6.split_once(']')?;
            let port = match after {
                "" => None,
                p => Some(p.strip_prefix(':')?),
            };
            (h, port)
        }
        None => match a.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (a, None),
        },
    };
    let port = match port {
        Some(p) => p.parse().ok()?,
        None => 443,
    };
    (!host.is_empty()).then_some((host, port))
}

/// The body of a whole `200` answer.
fn body_of(raw: &[u8], max: usize) -> Result<Vec<u8>, String> {
    let mut fields = [httparse::EMPTY_HEADER; 64];
    let mut answer = httparse::Response::new(&mut fields);
    let head = match answer.parse(raw) {
        Ok(httparse::Status::Complete(n)) if n <= MAX_HEAD => n,
        _ => return Err("the answer is not HTTP".into()),
    };
    match answer.code {
        Some(200) => {}
        Some(c @ 300..400) => return Err(format!("answered {c}; redirects are not followed")),
        Some(c) => return Err(format!("answered {c}")),
        None => return Err("the answer is not HTTP".into()),
    }
    let header = |name: &str| {
        answer
            .headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .and_then(|h| std::str::from_utf8(h.value).ok())
    };
    let rest = &raw[head..];
    let body = if header("transfer-encoding").is_some_and(|t| t.eq_ignore_ascii_case("chunked")) {
        dechunk(rest, max)?
    } else if let Some(length) = header("content-length") {
        let n: usize = length.trim().parse().map_err(|_| "a bad Content-Length")?;
        if n > max {
            return Err("the answer is too large".into());
        }
        rest.get(..n).ok_or("the answer ended early")?.to_vec()
    } else {
        rest.to_vec()
    };
    if body.len() > max {
        return Err("the answer is too large".into());
    }
    Ok(body)
}

/// Decodes `Transfer-Encoding: chunked`.
fn dechunk(mut rest: &[u8], max: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let end = rest
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or("a chunk without a size")?;
        let line = std::str::from_utf8(&rest[..end]).map_err(|_| "a bad chunk size")?;
        let size = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size, 16).map_err(|_| "a bad chunk size")?;
        rest = &rest[end + 2..];
        if size == 0 {
            return Ok(out);
        }
        if out.len() + size > max {
            return Err("the answer is too large".into());
        }
        let chunk = rest.get(..size).ok_or("the answer ended early")?;
        out.extend_from_slice(chunk);
        rest = rest
            .get(size..)
            .and_then(|r| r.strip_prefix(b"\r\n"))
            .ok_or("a chunk without its end")?;
    }
}

#[cfg(test)]
pub(crate) mod tests;
