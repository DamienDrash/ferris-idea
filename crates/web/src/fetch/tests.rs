//! `SPEC-0385` behaviours 2–4 and 7 against a local TLS server with a throw-away certificate
//! authority: bodies with a length or in chunks, no redirects, bounded answers, the hybrid group
//! required unless the provider allows classical TLS 1.3, and the token request's form and Basic
//! credentials.

use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use super::*;

pub(crate) struct Pki {
    pub(crate) roots: RootCertStore,
    pub(crate) chain: Vec<CertificateDer<'static>>,
    key: Vec<u8>,
}

pub(crate) fn pki() -> Pki {
    let ca_key = KeyPair::generate().unwrap();
    let mut ca = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_cert = ca.self_signed(&ca_key).unwrap();
    let issuer = Issuer::from_params(&ca, &ca_key);
    let leaf_key = KeyPair::generate().unwrap();
    let leaf = CertificateParams::new(vec!["localhost".to_owned()])
        .unwrap()
        .signed_by(&leaf_key, &issuer)
        .unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(ca_cert.der().clone()).unwrap();
    Pki {
        roots,
        chain: vec![leaf.der().clone()],
        key: leaf_key.serialize_der(),
    }
}

pub(crate) fn key(p: &Pki) -> PrivateKeyDer<'static> {
    PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(p.key.clone()))
}

/// A server with only the classical groups, as an older provider.
fn classic_server(p: &Pki) -> Arc<ServerConfig> {
    #[allow(deprecated)]
    let ring = rustls::crypto::ring::default_provider();
    let config = ServerConfig::builder_with_provider(Arc::new(ring))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(p.chain.clone(), key(p))
        .unwrap();
    Arc::new(config)
}

/// Serves one connection with `answer`; the join handle gives the request as received.
async fn serve_once(
    config: Arc<ServerConfig>,
    answer: Vec<u8>,
) -> (u16, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let Ok(mut tls) = TlsAcceptor::from(config).accept(tcp).await else {
            return String::new();
        };
        let mut seen = Vec::new();
        let mut buf = [0u8; 4096];
        while !String::from_utf8_lossy(&seen).contains("\r\n\r\n") {
            let n = tls.read(&mut buf).await.unwrap();
            if n == 0 {
                break;
            }
            seen.extend_from_slice(&buf[..n]);
        }
        tls.write_all(&answer).await.unwrap();
        let _ = tls.shutdown().await;
        String::from_utf8_lossy(&seen).into_owned()
    });
    (port, task)
}

pub(crate) fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

pub(crate) fn ok(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

#[test]
fn bodies_with_a_length_or_in_chunks_are_read() {
    let p = pki();
    let server = crate::tls::server_config(p.chain.clone(), key(&p)).unwrap();
    let pq = client(p.roots.clone(), false).unwrap();
    rt().block_on(async {
        let (port, seen) = serve_once(Arc::clone(&server), ok(r#"{"issuer":"x"}"#)).await;
        let url = format!("https://localhost:{port}/.well-known/openid-configuration");
        let body = fetch(Arc::clone(&pq), &url, None, 1024).await.unwrap();
        assert_eq!(body, br#"{"issuer":"x"}"#);
        let request = seen.await.unwrap();
        assert!(request.starts_with("GET /.well-known/openid-configuration HTTP/1.1\r\n"));
        assert!(request.contains(&format!("Host: localhost:{port}\r\n")), "{request}");

        let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n{\"a\"\r\n3;x=y\r\n:1}\r\n0\r\n\r\n".to_vec();
        let (port, _) = serve_once(Arc::clone(&server), chunked).await;
        let url = format!("https://localhost:{port}/jwks");
        let body = fetch(Arc::clone(&pq), &url, None, 1024).await.unwrap();
        assert_eq!(body, br#"{"a":1}"#);
    });
}

#[test]
fn redirects_errors_and_large_answers_are_refused() {
    let p = pki();
    let server = crate::tls::server_config(p.chain.clone(), key(&p)).unwrap();
    let pq = client(p.roots.clone(), false).unwrap();
    rt().block_on(async {
        let moved =
            b"HTTP/1.1 302 Found\r\nLocation: https://elsewhere.test/\r\nContent-Length: 0\r\n\r\n";
        let (port, _) = serve_once(Arc::clone(&server), moved.to_vec()).await;
        let err = fetch(
            Arc::clone(&pq),
            &format!("https://localhost:{port}/"),
            None,
            1024,
        )
        .await
        .unwrap_err();
        assert!(
            err.to_string().contains("redirects are not followed"),
            "{err}"
        );

        let (port, _) = serve_once(Arc::clone(&server), ok(&"x".repeat(2000))).await;
        let err = fetch(
            Arc::clone(&pq),
            &format!("https://localhost:{port}/"),
            None,
            1024,
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("too large"), "{err}");

        for url in [
            "http://localhost/",
            "https://user@localhost/",
            "https://localhost:x/",
        ] {
            assert!(
                fetch(Arc::clone(&pq), url, None, 1024).await.is_err(),
                "{url}"
            );
        }
    });
}

#[test]
fn the_hybrid_group_is_required_unless_classic_tls_is_allowed() {
    let p = pki();
    let server = classic_server(&p);
    rt().block_on(async {
        let (port, _) = serve_once(Arc::clone(&server), ok("{}")).await;
        let url = format!("https://localhost:{port}/");
        let pq = client(p.roots.clone(), false).unwrap();
        let err = fetch(pq, &url, None, 1024).await.unwrap_err();
        assert!(
            err.to_string()
                .starts_with("localhost: no TLS 1.3 handshake"),
            "{err}"
        );

        let (port, _) = serve_once(Arc::clone(&server), ok("{}")).await;
        let url = format!("https://localhost:{port}/");
        let classic = client(p.roots.clone(), true).unwrap();
        assert_eq!(fetch(classic, &url, None, 1024).await.unwrap(), b"{}");
    });
}

#[test]
fn the_token_request_posts_its_form_with_basic_credentials() {
    let p = pki();
    let server = crate::tls::server_config(p.chain.clone(), key(&p)).unwrap();
    let pq = client(p.roots.clone(), false).unwrap();
    rt().block_on(async {
        let (port, seen) = serve_once(server, ok(r#"{"token_type":"Bearer"}"#)).await;
        let form = Form {
            body: "grant_type=authorization_code&code=abc",
            basic: Some(("app", "s%3Acret")),
        };
        let url = format!("https://localhost:{port}/token");
        fetch(pq, &url, Some(form), 1024).await.unwrap();
        let request = seen.await.unwrap();
        assert!(request.starts_with("POST /token HTTP/1.1\r\n"), "{request}");
        assert!(request.contains("Content-Type: application/x-www-form-urlencoded\r\n"));
        // base64("app:s%3Acret")
        assert!(
            request.contains("Authorization: Basic YXBwOnMlM0FjcmV0\r\n"),
            "{request}"
        );
    });
}

#[test]
fn authorities_split_into_host_and_port() {
    assert_eq!(split_authority("idp.test"), Some(("idp.test", 443)));
    assert_eq!(split_authority("idp.test:8443"), Some(("idp.test", 8443)));
    assert_eq!(split_authority("[::1]:8443"), Some(("::1", 8443)));
    assert_eq!(split_authority("[::1]"), Some(("::1", 443)));
    assert_eq!(split_authority("[::1]x"), None);
    assert_eq!(split_authority(":443"), None);
}
