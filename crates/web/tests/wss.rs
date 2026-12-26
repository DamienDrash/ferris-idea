//! `SPEC-0325`: the endpoint on real sockets with real TLS. Test certificates are generated here,
//! never committed.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_session::room::RoomConfig;
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, ErrorCode, Right, Transport, WorkspaceSet,
};
use ferris_idea_web::assets::{asset_path, check_script_path};
use ferris_idea_web::client::{connect, ticket, upgrade as upgrade_with};
use ferris_idea_web::http::SECURITY_HEADERS;
use ferris_idea_web::tls::{client_config, client_config_with, load_server_config, provider};
use ferris_idea_web::{Limits, Running, WebConfig, WebError, check_endpoint, listen};
#[cfg(unix)]
use ferris_idea_web::{listen_with_previews, previews::Previews};
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use rustls::ClientConfig;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

#[path = "wss/browser.rs"]
mod browser;
#[path = "wss/release.rs"]
mod release;

struct Fixture {
    _dir: tempfile::TempDir,
    project: PathBuf,
    state: PathBuf,
    ca: PathBuf,
    cert: PathBuf,
    key: PathBuf,
    /// Certificate and key of the preview hosts.
    previews: (PathBuf, PathBuf),
}

/// A throw-away certificate authority and a leaf for `localhost`.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    let state = dir.path().join("state");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(project.join("a.txt"), "hello\n").unwrap();
    let project = project.canonicalize().unwrap();

    let ca_key = KeyPair::generate().unwrap();
    let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca_params
        .distinguished_name
        .push(DnType::CommonName, "test ca");
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_cert = ca_params.self_signed(&ca_key).unwrap();
    let issuer = Issuer::from_params(&ca_params, &ca_key);
    let leaf_key = KeyPair::generate().unwrap();
    let leaf_params = CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
    let leaf = leaf_params.signed_by(&leaf_key, &issuer).unwrap();

    let previews = (dir.path().join("p.pem"), dir.path().join("p-key.pem"));
    let preview_key = KeyPair::generate().unwrap();
    let preview_params = CertificateParams::new(vec!["*.preview.example.net".to_owned()]).unwrap();
    let preview = preview_params.signed_by(&preview_key, &issuer).unwrap();
    std::fs::write(&previews.0, preview.pem()).unwrap();
    std::fs::write(&previews.1, preview_key.serialize_pem()).unwrap();

    let ca = dir.path().join("ca.pem");
    let cert = dir.path().join("cert.pem");
    let key = dir.path().join("key.pem");
    std::fs::write(&ca, ca_cert.pem()).unwrap();
    std::fs::write(&cert, leaf.pem()).unwrap();
    std::fs::write(&key, leaf_key.serialize_pem()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for key in [&key, &previews.1] {
            std::fs::set_permissions(key, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
    }
    Fixture {
        _dir: dir,
        project,
        state,
        ca,
        cert,
        key,
        previews,
    }
}

fn backend_for(f: &Fixture) -> Backend {
    let backend = Backend::new(BackendConfig {
        build: "test".into(),
        folder: Some(f.project.clone()),
        state_dir: Some(f.state.clone()),
        peer: "local:test".into(),
        ..BackendConfig::default()
    });
    ferris_idea_session::room::bind(&backend, RoomConfig::default());
    backend
}

fn limits() -> Limits {
    Limits {
        credential: Duration::from_millis(400),
        head: Duration::from_secs(2),
        ..Limits::default()
    }
}

fn start_with(f: &Fixture, rights: Vec<Right>, limits: Limits) -> (Running, Backend) {
    let backend = backend_for(f);
    let running = listen(
        WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: rights,
            signed_in: None,
            limits,
        },
        backend.clone(),
    )
    .unwrap();
    (running, backend)
}

fn origin_of(running: &Running) -> String {
    format!("https://localhost:{}", running.addr().port())
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

async fn raw(addr: SocketAddr, config: Arc<ClientConfig>, request: &str) -> Result<String, String> {
    raw_to("localhost", addr, config, request).await
}

/// [`raw`] with `name` asked for in the handshake.
async fn raw_to(
    name: &str,
    addr: SocketAddr,
    config: Arc<ClientConfig>,
    request: &str,
) -> Result<String, String> {
    let tcp = TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
    let mut tls = TlsConnector::from(config)
        .connect(
            rustls::pki_types::ServerName::try_from(name.to_owned()).unwrap(),
            tcp,
        )
        .await
        .map_err(|e| e.to_string())?;
    tls.write_all(request.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), tls.read_to_end(&mut out)).await;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn upgrade(port: u16, host: &str, origin: Option<&str>) -> String {
    let origin = origin.map_or(String::new(), |o| format!("Origin: {o}\r\n"));
    format!(
        "GET / HTTP/1.1\r\nHost: {host}:{port}\r\n{origin}Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
    )
}

fn open(transport: Transport, f: &Fixture) -> Result<ClientSession, ferris_idea_session::RpcError> {
    ClientSession::open(transport, &f.project.display().to_string(), "t", "h", None)
}

#[test]
fn ak1_only_the_hybrid_over_tls13_gets_through() {
    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let addr = running.addr();
    let rt = rt();
    let get = format!("GET / HTTP/1.1\r\nHost: localhost:{}\r\n\r\n", addr.port());

    // The hybrid works and is what was negotiated.
    let answer = rt
        .block_on(raw(addr, client_config(&f.ca).unwrap(), &get))
        .unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");

    // Only classical groups: no handshake.
    let mut classical = provider();
    classical.kx_groups = vec![rustls::crypto::ring::kx_group::X25519];
    let config = client_config_with(&f.ca, classical).unwrap();
    assert!(rt.block_on(raw(addr, config, &get)).is_err());

    // TLS 1.2 only: no handshake.
    let mut roots = rustls::RootCertStore::empty();
    use rustls::pki_types::CertificateDer;
    use rustls::pki_types::pem::PemObject;
    roots.add_parsable_certificates(
        CertificateDer::pem_file_iter(&f.ca)
            .unwrap()
            .map(Result::unwrap),
    );
    // A TLS 1.2 test client the endpoint must refuse; ring's provider is deprecated in rustls
    // 0.23.48 only for lacking post-quantum groups, which this refusal test does not need.
    #[allow(deprecated)]
    let tls12 =
        ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS12])
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
    assert!(rt.block_on(raw(addr, Arc::new(tls12), &get)).is_err());
}

#[test]
fn ak3_a_plain_request_gets_no_http_answer() {
    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let addr = running.addr();
    rt().block_on(async {
        let mut tcp = TcpStream::connect(addr).await.unwrap();
        tcp.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let mut buf = [0u8; 32];
        let n = tokio::time::timeout(Duration::from_secs(3), tcp.read(&mut buf))
            .await
            .map_or(0, |r| r.unwrap_or(0));
        assert!(
            !buf[..n].starts_with(b"HTTP/"),
            "plain HTTP answered: {:?}",
            &buf[..n]
        );
    });
}

#[test]
fn ak3_no_setting_drops_tls() {
    let server = include_str!("../src/server.rs");
    assert!(!server.contains("ws://"));
    for needle in ["insecure", "plaintext", "allow_plain", "no_tls"] {
        assert!(!server.contains(needle), "{needle}");
    }
    // The request head is only read after the TLS accept.
    let accept = server.find("inner.acceptor.accept").unwrap();
    let head = server.find("http::read_request_head").unwrap();
    assert!(accept < head);
}

#[test]
fn ak4_a_network_listener_needs_the_switch_and_an_origin() {
    let f = fixture();
    let tls = load_server_config(&f.cert, &f.key).unwrap();
    let base = |allow: bool, origins: Vec<String>| WebConfig {
        addr: SocketAddr::from(([192, 0, 2, 1], 0)),
        allow_network: allow,
        origins,
        tls: Arc::clone(&tls),
        owner_rights: vec![Right::View],
        signed_in: None,
        limits: Limits::default(),
    };
    assert!(matches!(
        listen(base(false, vec![]), backend_for(&f)),
        Err(WebError::NetworkNotAllowed(_))
    ));
    assert!(matches!(
        listen(base(true, vec![]), backend_for(&f)),
        Err(WebError::NoOrigin)
    ));
    let no_folder = Backend::new(BackendConfig {
        build: "t".into(),
        ..BackendConfig::default()
    });
    let mut cfg = base(false, vec![]);
    cfg.addr = SocketAddr::from(([127, 0, 0, 1], 0));
    assert!(matches!(listen(cfg, no_folder), Err(WebError::NoFolder)));
}

#[test]
fn ak5_origin_and_host_are_checked_before_any_credential() {
    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let addr = running.addr();
    let port = addr.port();
    let rt = rt();
    let config = client_config(&f.ca).unwrap();
    for origin in [
        Some("https://evil.example:9".to_owned()),
        Some("null".to_owned()),
        Some(format!("http://localhost:{port}")),
        None,
    ] {
        let answer = rt
            .block_on(raw(
                addr,
                Arc::clone(&config),
                &upgrade(port, "localhost", origin.as_deref()),
            ))
            .unwrap();
        assert!(answer.starts_with("HTTP/1.1 403"), "{origin:?}: {answer}");
    }
    let answer = rt
        .block_on(raw(
            addr,
            Arc::clone(&config),
            &upgrade(
                port,
                "evil.example",
                Some(&format!("https://localhost:{port}")),
            ),
        ))
        .unwrap();
    assert!(answer.starts_with("HTTP/1.1 421"), "{answer}");
    // Another method never gets further either.
    let put = format!("PUT / HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n");
    let answer = rt.block_on(raw(addr, Arc::clone(&config), &put)).unwrap();
    assert!(answer.starts_with("HTTP/1.1 405"), "{answer}");
}

#[test]
fn ak6_every_answer_has_the_security_headers() {
    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let addr = running.addr();
    let port = addr.port();
    let rt = rt();
    let config = client_config(&f.ca).unwrap();
    for (path, status) in [
        ("/", "200"),
        ("/check", "200"),
        (check_script_path(), "200"),
        (asset_path("client.css"), "200"),
        ("/nope", "404"),
    ] {
        let answer = rt
            .block_on(raw(
                addr,
                Arc::clone(&config),
                &format!("GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
            ))
            .unwrap();
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status}")),
            "{answer}"
        );
        for (name, value) in SECURITY_HEADERS {
            assert!(answer.contains(&format!("{name}: {value}")), "{name}");
        }
    }
}

#[test]
fn ak7_wrong_credentials_close_alike_and_reach_nothing() {
    let f = fixture();
    let (running, backend) = start_with(&f, vec![Right::View], limits());
    let origin = origin_of(&running);
    let port = running.addr().port();
    let wrong = connect(running.addr(), "localhost", &f.ca, &origin, "wrong")
        .map(|_| ())
        .unwrap_err();
    assert!(
        wrong.contains("401") && wrong.contains(r#"{"error":"not authenticated"}"#),
        "{wrong}"
    );
    // No credential within the limit: the same answer (v4: at `POST /ticket`).
    let silent = rt()
        .block_on(raw(
            running.addr(),
            client_config(&f.ca).unwrap(),
            &format!(
                "POST /ticket HTTP/1.1\r\nHost: localhost:{port}\r\nOrigin: {origin}\r\nContent-Type: application/json\r\nContent-Length: 40\r\n\r\n"
            ),
        ))
        .unwrap();
    assert!(silent.starts_with("HTTP/1.1 401"), "{silent}");
    assert!(
        silent.ends_with(r#"{"error":"not authenticated"}"#),
        "{silent}"
    );
    assert_eq!(backend.sessions(), 0);
    // The audit log names outcomes, never the secret.
    let log = std::fs::read_to_string(backend.audit_file().unwrap()).unwrap();
    assert!(log.contains("credential_refused") && log.contains("no_credential"));
    assert!(!log.contains("wrong"));
}

#[test]
fn ak8_the_owner_is_capped_to_the_granted_rights() {
    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let origin = origin_of(&running);
    let secret = running.take_owner_secret().unwrap();
    assert!(running.take_owner_secret().is_none(), "shown once");
    let (transport, answer) =
        connect(running.addr(), "localhost", &f.ca, &origin, &secret).unwrap();
    assert_eq!(answer["as"], "owner");
    let mut session = open(transport, &f).unwrap();
    let doc = session.open_doc("a.txt").unwrap();
    assert_eq!(doc.text(), "hello\n");
    let denied = session
        .call("fs.write", json!({"path": "a.txt", "text": "x"}))
        .unwrap_err();
    assert_eq!(denied.code, ErrorCode::NotGranted, "{denied}");
}

#[test]
fn ak8_a_session_cannot_name_another_project() {
    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let origin = origin_of(&running);
    let secret = running.take_owner_secret().unwrap();
    let (transport, _) = connect(running.addr(), "localhost", &f.ca, &origin, &secret).unwrap();
    let other = tempfile::tempdir().unwrap();
    let refused = ClientSession::open(
        transport,
        &other.path().canonicalize().unwrap().display().to_string(),
        "t",
        "h",
        None,
    );
    assert!(refused.is_err());
}

fn anonymous_link(f: &Fixture, running: &Running, secret: &str) -> (ClientSession, String, String) {
    let origin = origin_of(running);
    let (transport, _) = connect(running.addr(), "localhost", &f.ca, &origin, secret).unwrap();
    let owner = open(transport, f).unwrap();
    owner.call("room.create", json!({"name": "web"})).unwrap();
    let share = owner
        .call("room.share", json!({"audience": "anonymous"}))
        .unwrap();
    let link = share["link"].as_str().unwrap().to_owned();
    let id = share["id"].as_str().unwrap().to_owned();
    (owner, link, id)
}

#[test]
fn ak7_an_organisation_link_is_refused_at_the_door() {
    let f = fixture();
    let (running, backend) = start_with(&f, Right::ALL.to_vec(), limits());
    let origin = origin_of(&running);
    let secret = running.take_owner_secret().unwrap();
    let (owner, _, _) = anonymous_link(&f, &running, &secret);
    let share = owner.call("room.share", json!({})).unwrap();
    let link = share["link"].as_str().unwrap().to_owned();
    let sessions = backend.sessions();
    let refused = connect(running.addr(), "localhost", &f.ca, &origin, &link)
        .map(|_| ())
        .unwrap_err();
    assert!(refused.contains("401"), "{refused}");
    assert_eq!(backend.sessions(), sessions);
}

#[test]
fn ak9_a_guest_joins_by_link_is_a_viewer_and_leaves_with_it() {
    let f = fixture();
    let (running, _b) = start_with(&f, Right::ALL.to_vec(), limits());
    let origin = origin_of(&running);
    let secret = running.take_owner_secret().unwrap();
    let (owner, link, id) = anonymous_link(&f, &running, &secret);

    let (transport, answer) = connect(running.addr(), "localhost", &f.ca, &origin, &link).unwrap();
    assert_eq!(answer["as"], "guest");
    let guest = open(transport, &f).unwrap();
    // Without a place in the room nothing but joining works.
    let e = guest.call("fs.read", json!({"path": "a.txt"})).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotGranted, "{e}");
    let joined = guest.call("room.join", json!({"link": link})).unwrap();
    assert_eq!(joined["role"], "viewer");
    let e = guest
        .call("fs.write", json!({"path": "a.txt", "text": "x"}))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::NotGranted, "{e}");

    owner.call("room.revoke_link", json!({"id": id})).unwrap();
    // A new connection with the link is refused now.
    let refused = connect(running.addr(), "localhost", &f.ca, &origin, &link)
        .map(|_| ())
        .unwrap_err();
    assert!(refused.contains("401"), "{refused}");
    // The guest's session ends within a second or two (the room's tick).
    let t0 = Instant::now();
    while guest.call("room.status", json!({})).is_ok() {
        assert!(t0.elapsed() < Duration::from_secs(5), "still in");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn ak10_too_many_failures_block_the_address() {
    let f = fixture();
    let limits = Limits {
        failures: 3,
        window: Duration::from_secs(30),
        block: Duration::from_secs(30),
        ..limits()
    };
    let (running, _b) = start_with(&f, vec![Right::View], limits);
    let origin = origin_of(&running);
    let secret = running.take_owner_secret().unwrap();
    for _ in 0..3 {
        connect(running.addr(), "localhost", &f.ca, &origin, "wrong")
            .map(|_| ())
            .unwrap_err();
    }
    std::thread::sleep(Duration::from_millis(50));
    let e = connect(running.addr(), "localhost", &f.ca, &origin, &secret)
        .map(|_| ())
        .unwrap_err();
    assert!(e.contains("TLS"), "{e}");
}

#[test]
fn ak11_text_after_authentication_closes_and_message_boundaries_mean_nothing() {
    use ferris_idea_session::frame::Frame;
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::{Message, http::Request};

    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let origin = origin_of(&running);
    let secret = running.take_owner_secret().unwrap();
    let addr = running.addr();
    let rt = rt();

    async fn ws(
        addr: SocketAddr,
        origin: &str,
        ca: &Path,
        secret: &str,
    ) -> tokio_tungstenite::WebSocketStream<tokio_rustls::client::TlsStream<TcpStream>> {
        let tcp = TcpStream::connect(addr).await.unwrap();
        let tls = TlsConnector::from(client_config(ca).unwrap())
            .connect(
                rustls::pki_types::ServerName::try_from("localhost").unwrap(),
                tcp,
            )
            .await
            .unwrap();
        let (ticket, _) = {
            let (ca, origin, secret) = (ca.to_owned(), origin.to_owned(), secret.to_owned());
            tokio::task::spawn_blocking(move || {
                ticket(addr, "localhost", &ca, &origin, &secret).unwrap()
            })
            .await
            .unwrap()
        };
        let request = Request::builder()
            .uri(format!("wss://localhost:{}/", addr.port()))
            .header("Host", format!("localhost:{}", addr.port()))
            .header("Origin", origin)
            .header(
                "Sec-WebSocket-Protocol",
                format!("ferris-idea-session, ferris-idea-ticket.{ticket}"),
            )
            .header("Connection", "Upgrade")
            .header("Upgrade", "websocket")
            .header("Sec-WebSocket-Version", "13")
            .header(
                "Sec-WebSocket-Key",
                tokio_tungstenite::tungstenite::handshake::client::generate_key(),
            )
            .body(())
            .unwrap();
        let (mut ws, _) = tokio_tungstenite::client_async(request, tls).await.unwrap();
        assert!(matches!(ws.next().await, Some(Ok(Message::Text(_)))));
        ws
    }

    rt.block_on(async {
        // Text after authentication closes.
        let mut c = ws(addr, &origin, &f.ca, &secret).await;
        c.send(Message::text("oops")).await.unwrap();
        loop {
            match tokio::time::timeout(Duration::from_secs(5), c.next()).await {
                Ok(Some(Ok(Message::Close(_))) | None | Some(Err(_))) => break,
                Ok(Some(Ok(_))) => {}
                Err(_) => panic!("not closed"),
            }
        }

        // A hello split over two messages is answered.
        let mut c = ws(addr, &origin, &f.ca, &secret).await;
        let hello = json!({
            "jsonrpc": "2.0", "id": 1, "method": "session.hello",
            "params": {
                "protocol": "idecraft-session", "majors": [1], "build": "t", "client": "t",
                "project": f.project.display().to_string(), "capabilities": [],
            }
        })
        .to_string();
        let mut bytes = Vec::new();
        Frame::message(hello).write_to(&mut bytes).unwrap();
        let (a, b) = bytes.split_at(7);
        c.send(Message::binary(a.to_vec())).await.unwrap();
        c.send(Message::binary(b.to_vec())).await.unwrap();
        let answer = tokio::time::timeout(Duration::from_secs(5), c.next())
            .await
            .unwrap();
        assert!(matches!(answer, Some(Ok(Message::Binary(_)))), "{answer:?}");
    });
}

#[test]
fn ak12_the_check_tool_reports_the_real_endpoint() {
    let f = fixture();
    let (running, backend) = start_with(&f, vec![Right::View], limits());
    let url = format!("wss://localhost:{}", running.addr().port());
    let report = rt().block_on(check_endpoint(&url, &f.ca)).unwrap();
    assert_eq!(report.tls_version, "TLSv1_3");
    assert_eq!(report.key_exchange, "X25519MLKEM768");
    assert!(report.classical_refused);
    assert!(report.plain_refused);
    assert!(report.foreign_origin_refused);
    assert!(report.headers_missing.is_empty(), "{report:?}");
    // `SPEC-0383` AK-6: the client it serves, its assets intact, and the shortcut table.
    assert!(report.client.served);
    let paths: Vec<&str> = report
        .client
        .assets
        .iter()
        .map(|(p, _)| p.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            asset_path("client.css"),
            asset_path("ot.js"),
            asset_path("share.js"),
            asset_path("workspace.js"),
            asset_path("screen.js"),
            asset_path("cells.js"),
            asset_path("keys.js"),
            asset_path("terminal.js"),
            asset_path("runs.js"),
            asset_path("agents.js"),
            asset_path("client.js")
        ]
    );
    assert!(report.client.assets.iter().all(|(_, ok)| *ok), "{report:?}");
    assert_eq!(report.client.keymap, ferris_idea_web::keymap::to_json());
    assert_eq!(
        report.to_json()["client"]["shortcuts"]["mac"][0]["class"],
        "caught"
    );
    assert_eq!(backend.sessions(), 0);
}

/// `SPEC-0364` v2 AK-10: one endpoint serves two workspaces; the owner opens both with the
/// `--wss-rights` rights (the cap itself: `ak8_the_owner_is_capped_to_the_granted_rights`), a guest of one workspace's link opens only that one, is refused for the
/// other in the words of an unknown folder, and lists only its own.
#[test]
fn ak10_v2_one_endpoint_serves_two_workspaces_and_a_guest_only_its_own() {
    let f = fixture();
    let beta = f.project.parent().unwrap().join("beta");
    std::fs::create_dir_all(&beta).unwrap();
    std::fs::write(beta.join("b.txt"), "beta\n").unwrap();
    let beta = beta.canonicalize().unwrap();
    let set = WorkspaceSet::build(
        &[f.project.clone(), beta.clone()],
        &BackendConfig {
            build: "test".into(),
            state_dir: Some(f.state.clone()),
            peer: "local:test".into(),
            ..BackendConfig::default()
        },
        |b| {
            ferris_idea_session::room::bind(b, RoomConfig::default());
        },
    )
    .unwrap();
    let running = listen(
        WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: Right::ALL.to_vec(),
            signed_in: None,
            limits: limits(),
        },
        set,
    )
    .unwrap();
    let origin = origin_of(&running);
    let secret = running.take_owner_secret().unwrap();
    let path = |p: &Path| p.display().to_string();

    // The owner: both workspaces.
    let (transport, _) = connect(running.addr(), "localhost", &f.ca, &origin, &secret).unwrap();
    let mut in_beta = ClientSession::open(transport, &path(&beta), "t", "h", None).unwrap();
    assert_eq!(in_beta.open_doc("b.txt").unwrap().text(), "beta\n");
    in_beta
        .call("fs.write", json!({"path": "new.txt", "text": "x"}))
        .unwrap();
    let listed = in_beta.call("workspace.list", json!({})).unwrap();
    assert_eq!(
        listed["workspaces"].as_array().unwrap().len(),
        2,
        "{listed}"
    );
    let (owner, link, _) = anonymous_link(&f, &running, &secret);

    // A guest of the project's link: a hello without a folder opens the project.
    let (transport, answer) = connect(running.addr(), "localhost", &f.ca, &origin, &link).unwrap();
    assert_eq!(answer["as"], "guest");
    let guest = ClientSession::open(transport, "", "t", "h", None).unwrap();
    guest.call("room.join", json!({"link": link})).unwrap();
    let listed = guest.call("workspace.list", json!({})).unwrap();
    let ids: Vec<&str> = listed["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w["id"].as_str())
        .collect();
    assert_eq!(ids, ["project"], "{listed}");
    // Beta and a folder the endpoint does not serve are refused in the same words.
    let refusal = |folder: &str| {
        let (transport, _) = connect(running.addr(), "localhost", &f.ca, &origin, &link).unwrap();
        ClientSession::open(transport, folder, "t", "h", None)
            .map(|_| ())
            .unwrap_err()
    };
    let to_beta = refusal(&path(&beta));
    let elsewhere = tempfile::tempdir().unwrap();
    let to_other = refusal(&path(&elsewhere.path().canonicalize().unwrap()));
    assert_eq!(to_beta.code, ErrorCode::Denied, "{to_beta}");
    assert!(
        to_beta.message.contains("workspace-not-served"),
        "{to_beta}"
    );
    assert_eq!(to_beta.message, to_other.message);
    assert!(!to_beta.to_string().contains("beta"), "{to_beta}");
    drop(owner);
}

/// `SPEC-0325` v4 AK-16: nothing upgrades without a ticket; a ticket opens one session once.
#[test]
fn ak16_no_upgrade_without_a_ticket_and_a_ticket_only_once() {
    let f = fixture();
    let (running, backend) = start_with(&f, vec![Right::View], limits());
    let (addr, origin) = (running.addr(), origin_of(&running));
    let secret = running.take_owner_secret().unwrap();
    let port = addr.port();

    // A raw upgrade without any ticket: 401, never 101.
    let answer = rt()
        .block_on(raw(
            addr,
            client_config(&f.ca).unwrap(),
            &upgrade(port, "localhost", Some(&origin)),
        ))
        .unwrap();
    assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
    assert!(!answer.contains("101 Switching"), "{answer}");
    for bad in [None, Some("0".repeat(64))] {
        let e = upgrade_with(addr, "localhost", &f.ca, &origin, bad.as_deref())
            .map(|_| ())
            .unwrap_err();
        assert!(e.contains("401"), "{e}");
    }
    assert_eq!(backend.sessions(), 0);

    // A good credential buys a ticket that opens one session, and only one.
    let (good, kind) = ticket(addr, "localhost", &f.ca, &origin, &secret).unwrap();
    assert_eq!((good.len(), kind.as_str()), (64, "owner"));
    let (transport, answer) = upgrade_with(addr, "localhost", &f.ca, &origin, Some(&good)).unwrap();
    assert_eq!(answer["as"], "owner");
    let mut session = open(transport, &f).unwrap();
    assert_eq!(session.open_doc("a.txt").unwrap().text(), "hello\n");
    let again = upgrade_with(addr, "localhost", &f.ca, &origin, Some(&good))
        .map(|_| ())
        .unwrap_err();
    assert!(again.contains("401"), "{again}");
    // A ticket is not a credential.
    let e = ticket(addr, "localhost", &f.ca, &origin, &good).unwrap_err();
    assert!(e.contains("401"), "{e}");
    let log = std::fs::read_to_string(backend.audit_file().unwrap()).unwrap();
    assert!(log.contains("ticket_issued") && log.contains("ticket_refused"));
    assert!(!log.contains(&good) && !log.contains(&secret));
}

/// `SPEC-0325` v4 AK-16 with AK-10: failed upgrades count towards the block too.
#[test]
fn ak16_upgrades_without_a_ticket_count_towards_the_block() {
    let f = fixture();
    let limits = Limits {
        failures: 2,
        window: Duration::from_secs(30),
        block: Duration::from_secs(30),
        ..limits()
    };
    let (running, _b) = start_with(&f, vec![Right::View], limits);
    let (addr, origin) = (running.addr(), origin_of(&running));
    let secret = running.take_owner_secret().unwrap();
    for _ in 0..2 {
        upgrade_with(addr, "localhost", &f.ca, &origin, None)
            .map(|_| ())
            .unwrap_err();
    }
    std::thread::sleep(Duration::from_millis(50));
    let e = ticket(addr, "localhost", &f.ca, &origin, &secret).unwrap_err();
    assert!(e.contains("TLS"), "{e}");
}

/// `SPEC-0325` v4 AK-17: the ticket door checks origin, type and length before any credential.
#[test]
fn ak17_the_ticket_request_is_checked_before_its_body() {
    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let addr = running.addr();
    let port = addr.port();
    let origin = origin_of(&running);
    let config = client_config(&f.ca).unwrap();
    let rt = rt();
    let post = |origin: Option<&str>, ctype: &str, length: Option<usize>| {
        let origin = origin.map_or(String::new(), |o| format!("Origin: {o}\r\n"));
        let length = length.map_or(String::new(), |l| format!("Content-Length: {l}\r\n"));
        format!(
            "POST /ticket HTTP/1.1\r\nHost: localhost:{port}\r\n{origin}Content-Type: {ctype}\r\n{length}\r\n"
        )
    };
    let other =
        format!("POST /other HTTP/1.1\r\nHost: localhost:{port}\r\nOrigin: {origin}\r\n\r\n");
    let elsewhere = upgrade(port, "localhost", Some(&origin)).replacen("GET / ", "GET /x ", 1);
    for (request, status) in [
        (
            post(Some("https://evil.example"), "application/json", Some(2)),
            "403",
        ),
        (post(None, "application/json", Some(2)), "403"),
        (post(Some(&origin), "text/plain", Some(2)), "415"),
        (post(Some(&origin), "application/json", None), "411"),
        (post(Some(&origin), "application/json", Some(5000)), "413"),
        (other, "404"),
        (elsewhere, "404"),
    ] {
        let answer = rt
            .block_on(raw(addr, Arc::clone(&config), &request))
            .unwrap();
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status}")),
            "{request}: {answer}"
        );
        for (name, value) in SECURITY_HEADERS {
            assert!(answer.contains(&format!("{name}: {value}")), "{name}");
        }
    }
}

/// `SPEC-0325` v4 AK-18: the page and its script come from this binary, the script under its hash.
/// SPEC-0387 AK-18 (the listener): the name of the handshake alone decides who gets a connection, a
/// preview host has its own certificate, and a waiting preview keeps nobody from the IDE.
#[cfg(unix)]
#[test]
fn preview_hosts_share_the_listener_and_nothing_else() {
    use std::io::{Read, Write};
    let f = fixture();
    let (told, taken) = std::sync::mpsc::channel();
    let take = move |mut c: std::os::unix::net::UnixStream, peer: SocketAddr| {
        let told = told.clone();
        std::thread::spawn(move || {
            let mut got = [0u8; 5];
            c.read_exact(&mut got).unwrap();
            told.send((got, peer)).unwrap();
            c.write_all(b"from the proxy").unwrap();
        });
    };
    let load = |key: &Path| {
        let take = std::sync::Arc::new(take.clone());
        Previews::load("preview.example.net", &f.previews.0, key, take)
    };
    assert!(load(&f.key).is_err(), "another certificate's key");
    let backend = backend_for(&f);
    let running = listen_with_previews(
        WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: vec![Right::View],
            signed_in: None,
            limits: Limits {
                unauthenticated: 1,
                ..limits()
            },
        },
        backend,
        load(&f.previews.1).unwrap(),
    )
    .unwrap();
    let addr = running.addr();
    let rt = rt();
    let config = || client_config(&f.ca).unwrap();
    let host = "p3000-k3x9q2m7ab.preview.example.net";
    let ide = format!("GET / HTTP/1.1\r\nHost: localhost:{}\r\n\r\n", addr.port());

    // Not read as HTTP here: the bytes go on as they are.
    let answer = rt.block_on(raw_to(host, addr, config(), "\0\r\nab"));
    assert_eq!(answer.unwrap(), "from the proxy");
    let (got, peer) = taken.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!((&got, peer.ip()), (b"\0\r\nab", addr.ip()));
    assert_ne!(peer, addr);

    // A preview that waits holds none of the places before sign-in.
    let waiting = rt.block_on(async {
        let tcp = TcpStream::connect(addr).await.unwrap();
        let name = rustls::pki_types::ServerName::try_from(host).unwrap();
        TlsConnector::from(config())
            .connect(name, tcp)
            .await
            .unwrap()
    });
    let mut answers = (0..50).map(|_| {
        std::thread::sleep(Duration::from_millis(20));
        rt.block_on(raw(addr, config(), &ide))
    });
    let page = answers.find_map(Result::ok).unwrap();
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    drop(waiting);
    // Only the client's page sends forms, and only to preview hosts (behaviour 12).
    assert!(
        page.contains("; form-action https://*.preview.example.net; "),
        "{page}"
    );
    std::thread::sleep(Duration::from_millis(100));
    let check = ide.replace("GET / ", "GET /check ");
    let check = rt.block_on(raw(addr, config(), &check)).unwrap();
    assert!(check.starts_with("HTTP/1.1 200") && check.contains("; form-action 'none'; "));

    // The IDE's name with a preview's `Host` is refused, and never reaches the proxy.
    let crossed = format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n");
    std::thread::sleep(Duration::from_millis(100));
    let answer = rt.block_on(raw(addr, config(), &crossed)).unwrap();
    assert!(answer.starts_with("HTTP/1.1 421"), "{answer}");
    assert!(taken.try_recv().is_err());
    // Only one label below the domain is a preview host; any other name has no certificate here.
    for name in [
        "preview.example.net",
        "a.b.preview.example.net",
        "x.example.net",
    ] {
        assert!(
            rt.block_on(raw_to(name, addr, config(), "x")).is_err(),
            "{name}"
        );
    }
}

#[test]
fn ak18_the_page_and_its_script_are_one_build() {
    let f = fixture();
    let (running, _b) = start_with(&f, vec![Right::View], limits());
    let addr = running.addr();
    let port = addr.port();
    let config = client_config(&f.ca).unwrap();
    let rt = rt();
    let get = |path: &str| {
        rt.block_on(raw(
            addr,
            Arc::clone(&config),
            &format!("GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
        ))
        .unwrap()
    };
    let script = check_script_path();
    let hex = script.split('/').nth(2).unwrap();
    assert_eq!(hex.len(), 64);
    let page = get("/check");
    assert!(
        page.contains(&format!("<script src=\"{script}\" integrity=\"sha256-")),
        "{page}"
    );
    let js = get(script);
    assert!(js.starts_with("HTTP/1.1 200"), "{js}");
    assert!(js.contains(&format!("ETag: \"sha256-{hex}\"")), "{js}");
    assert!(js.contains("text/javascript"));
    for stale in [
        "/check.js".to_owned(),
        format!("/assets/{}/check.js", "0".repeat(64)),
    ] {
        assert!(get(&stale).starts_with("HTTP/1.1 404"), "{stale}");
    }
}

/// `SPEC-0383` AK-4: the web client's steps over the real endpoint. A guest with a room link says
/// hello without naming a project, joins with the link, lists the tree and opens a file, and is
/// refused an edit; the owner says hello without a project and edits.
#[test]
fn spec0383_ak4_the_clients_steps_work_for_a_guest_and_the_owner() {
    let f = fixture();
    std::fs::create_dir(f.project.join("src")).unwrap();
    std::fs::write(f.project.join("src/m.rs"), "fn main() {}\n").unwrap();
    let (running, _b) = start_with(&f, Right::ALL.to_vec(), limits());
    let origin = origin_of(&running);
    let secret = running.take_owner_secret().unwrap();
    let (_owner, link, _) = anonymous_link(&f, &running, &secret);

    let (transport, answer) = connect(running.addr(), "localhost", &f.ca, &origin, &link).unwrap();
    assert_eq!(answer["as"], "guest");
    let guest = ClientSession::open(transport, "", "web", "web", None).unwrap();
    assert_eq!(
        guest.call("room.join", json!({"link": link})).unwrap()["role"],
        "viewer"
    );
    let status = guest.call("room.status", json!({})).unwrap();
    assert_eq!(status["name"], "web");
    let root = guest.call("fs.list", json!({"path": "."})).unwrap();
    let names: Vec<&str> = root["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["src", "a.txt"]);
    let sub = guest.call("fs.list", json!({"path": "src"})).unwrap();
    assert_eq!(sub["entries"][0]["path"], "src/m.rs");
    let doc = guest.call("doc.open", json!({"path": "src/m.rs"})).unwrap();
    assert_eq!(doc["text"], "fn main() {}\n");
    let edit = json!({"doc": "src/m.rs", "base": doc["revision"], "cseq": 1,
        "ops": [{"at": 0, "insert": "x"}]});
    let e = guest.call("doc.edit", edit.clone()).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotGranted, "{e}");

    let (transport, _) = connect(running.addr(), "localhost", &f.ca, &origin, &secret).unwrap();
    let owner = ClientSession::open(transport, "", "web", "web", None).unwrap();
    assert_eq!(owner.call("room.join", json!({})).unwrap()["role"], "admin");
    let doc = owner.call("doc.open", json!({"path": "src/m.rs"})).unwrap();
    let edit = json!({"doc": "src/m.rs", "base": doc["revision"], "cseq": 1,
        "ops": [{"at": 0, "insert": "// ü\n"}]});
    let done = owner.call("doc.edit", edit).unwrap();
    assert_eq!(done["revision"], doc["revision"].as_u64().unwrap() + 1);
}

fn post_ticket(port: u16, origin: &str, cookie: &str) -> String {
    let body = "{}";
    format!(
        "POST /ticket HTTP/1.1\r\nHost: localhost:{port}\r\nOrigin: {origin}\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

/// `SPEC-0385` behaviour 23: the session cookie buys a ticket as its person, whose peer is
/// `person:<id>:<name>`; an unknown cookie is refused like a wrong credential.
#[test]
fn a_session_cookie_buys_a_ticket_as_its_person() {
    use ferris_idea_identity::sessions::{Method, Sessions};
    use ferris_idea_web::signed_in::SignedIn;
    let f = fixture();
    let sessions = Arc::new(Sessions::default());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cookie = sessions
        .create("prs_ada", Method::Oidc("corp".into()), now)
        .unwrap();
    let backend = backend_for(&f);
    let running = listen(
        WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: vec![Right::View],
            signed_in: Some(SignedIn {
                sessions: Arc::clone(&sessions),
                review: Arc::new(|| {}),
                names: Arc::new(|id: &str| (id == "prs_ada").then(|| "Ada".to_owned())),
                rights: vec![Right::View, Right::Run],
                passkeys: None,
                oidc: None,
            }),
            limits: limits(),
        },
        backend.clone(),
    )
    .unwrap();
    let origin = origin_of(&running);
    let port = running.addr().port();
    let config = client_config(&f.ca).unwrap();
    let answer = rt()
        .block_on(raw(
            running.addr(),
            Arc::clone(&config),
            &post_ticket(
                port,
                &origin,
                &format!("theme=dark; __Host-ferris-sid={}", *cookie),
            ),
        ))
        .unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let body: serde_json::Value =
        serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["as"], "person");
    let ticket = body["ticket"].as_str().unwrap();
    let (transport, hello) =
        upgrade_with(running.addr(), "localhost", &f.ca, &origin, Some(ticket)).unwrap();
    assert_eq!(hello["as"], "person");
    let mut session = open(transport, &f).unwrap();
    assert_eq!(session.open_doc("a.txt").unwrap().text(), "hello\n");
    let denied = session
        .call("fs.write", json!({"path": "a.txt", "text": "x"}))
        .unwrap_err();
    assert_eq!(denied.code, ErrorCode::NotGranted, "{denied}");
    let audit = std::fs::read_to_string(f.state.join("remote/audit.jsonl")).unwrap();
    assert!(audit.contains("person:prs_ada:Ada"), "{audit}");
    assert!(
        !audit.contains(cookie.as_str()),
        "the cookie is never logged"
    );
    // An unknown cookie, and no cookie, are refused alike.
    for cookie in ["__Host-ferris-sid=unknown", "theme=dark"] {
        let refused = rt()
            .block_on(raw(
                running.addr(),
                Arc::clone(&config),
                &post_ticket(port, &origin, cookie),
            ))
            .unwrap();
        assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    }
}

/// `SPEC-0385` AK-43 over the wire: with an editor's rights and no room, a signed-in person
/// reads and does not edit, the owner credential edits; once the project has a room the
/// person joins with an organisation link and edits in the same session.
#[test]
fn a_signed_in_person_edits_only_in_a_room() {
    use ferris_idea_identity::sessions::{Method, Sessions};
    let f = fixture();
    let sessions = Arc::new(Sessions::default());
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = since.unwrap().as_secs();
    let cookie = sessions
        .create("prs_ada", Method::Passkey(vec![1]), now)
        .unwrap();
    let running = listen(
        WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: Right::ALL.to_vec(),
            signed_in: Some(ferris_idea_web::signed_in::SignedIn {
                review: Arc::new(|| {}),
                sessions: Arc::clone(&sessions),
                names: Arc::new(|_: &str| Some("Ada".to_owned())),
                rights: vec![Right::View, Right::Edit, Right::VcsWrite],
                passkeys: None,
                oidc: None,
            }),
            limits: limits(),
        },
        backend_for(&f),
    )
    .unwrap();
    let origin = origin_of(&running);
    let request = post_ticket(
        running.addr().port(),
        &origin,
        &format!("__Host-ferris-sid={}", *cookie),
    );
    let answer = rt()
        .block_on(raw(running.addr(), client_config(&f.ca).unwrap(), &request))
        .unwrap();
    let ticket = json_of(&answer)["ticket"].as_str().unwrap().to_owned();
    let (transport, _) =
        upgrade_with(running.addr(), "localhost", &f.ca, &origin, Some(&ticket)).unwrap();
    let ada = open(transport, &f).unwrap();
    let edit = |s: &ClientSession, text: &str| {
        let doc = s.call("doc.open", json!({"path": "a.txt"})).unwrap();
        let change = json!({"doc": "a.txt", "base": doc["revision"], "cseq": 1,
            "ops": [{"at": 0, "insert": text}]});
        s.call("doc.edit", change)
    };
    let denied = edit(&ada, "x").unwrap_err();
    assert_eq!(denied.code, ErrorCode::NotGranted, "{denied}");

    let secret = running.take_owner_secret().unwrap();
    let (transport, _) = connect(running.addr(), "localhost", &f.ca, &origin, &secret).unwrap();
    let owner = open(transport, &f).unwrap();
    edit(&owner, "owner: ").unwrap();
    owner.call("room.create", json!({"name": "web"})).unwrap();
    let share = owner.call("room.share", json!({"role": "editor"})).unwrap();
    let joined = ada.call("room.join", json!({"link": share["link"]}));
    assert_eq!(joined.unwrap()["role"], "editor");
    edit(&ada, "Ada: ").unwrap();
}

/// `SPEC-0385` AK-45 over the wire: in a room a signed-in person does what the role, the rights of
/// the server and the sign-in all allow. A runner runs only in a passkey session, a lowered role
/// ends the connection within one second, and a server that gives `view` gives an editor no more.
#[test]
fn a_room_role_limits_a_signed_in_person() {
    use ferris_idea_identity::sessions::{Method, Sessions};
    let f = fixture();
    let backend = backend_for(&f);
    let ran = |_: &ferris_idea_session::Call| Ok(json!({"ran": true}));
    backend.register("run", "run.start", Right::Run, Arc::new(ran));
    let sessions = Arc::new(Sessions::default());
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = since.unwrap().as_secs();
    let passkey = Method::Passkey(vec![1]);
    let passkey = sessions.create("prs_ada", passkey, now).unwrap();
    let oidc = Method::Oidc("corp".into());
    let oidc = sessions.create("prs_ada", oidc, now).unwrap();
    let server = |rights: &[Right]| {
        let config = WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: rights.to_vec(),
            signed_in: Some(ferris_idea_web::signed_in::SignedIn {
                review: Arc::new(|| {}),
                sessions: Arc::clone(&sessions),
                names: Arc::new(|_: &str| Some("Ada".to_owned())),
                rights: rights.to_vec(),
                passkeys: None,
                oidc: None,
            }),
            limits: limits(),
        };
        listen(config, backend.clone()).unwrap()
    };
    let (all, only_view) = (server(&Right::ALL), server(&[Right::View]));
    let enter = |running: &Running, cookie: &str| {
        let origin = origin_of(running);
        let cookie = format!("__Host-ferris-sid={cookie}");
        let request = post_ticket(running.addr().port(), &origin, &cookie);
        let answer = raw(running.addr(), client_config(&f.ca).unwrap(), &request);
        let ticket = json_of(&rt().block_on(answer).unwrap())["ticket"].clone();
        let (addr, ticket) = (running.addr(), ticket.as_str());
        let (transport, _) = upgrade_with(addr, "localhost", &f.ca, &origin, ticket).unwrap();
        open(transport, &f).unwrap()
    };
    let edit = |s: &ClientSession| {
        let doc = s.call("doc.open", json!({"path": "a.txt"})).unwrap();
        let change = json!({"doc": "a.txt", "base": doc["revision"], "cseq": 1,
            "ops": [{"at": 0, "insert": "x"}]});
        s.call("doc.edit", change)
    };
    let names_passkey = |r: Result<serde_json::Value, ferris_idea_session::RpcError>| {
        let e = r.unwrap_err();
        assert_eq!(e.code, ErrorCode::NotGranted, "{e}");
        assert!(format!("{e:?}").contains("sign-in with a passkey"), "{e:?}");
    };
    let run = |s: &ClientSession| s.call("run.start", json!({}));
    let ends = |s: &ClientSession, since: Instant| {
        while s.call("session.ping", json!({})).is_ok() {
            assert!(since.elapsed() < Duration::from_secs(1), "still connected");
            std::thread::sleep(Duration::from_millis(10));
        }
    };

    let secret = all.take_owner_secret().unwrap();
    let origin = origin_of(&all);
    let (transport, _) = connect(all.addr(), "localhost", &f.ca, &origin, &secret).unwrap();
    let owner = open(transport, &f).unwrap();
    owner.call("room.create", json!({"name": "web"})).unwrap();
    let share = owner.call("room.share", json!({"role": "editor"})).unwrap();
    let role = |role: &str| {
        let change = json!({"person": "person:prs_ada", "role": role});
        owner.call("room.set_role", change)
    };

    // An editor edits and does not run, whatever the server would allow.
    let strong = enter(&all, &passkey);
    strong
        .call("room.join", json!({"link": share["link"]}))
        .unwrap();
    edit(&strong).unwrap();
    assert_eq!(run(&strong).unwrap_err().code, ErrorCode::NotGranted);

    // Nobody becomes a runner in a session that could not run.
    let weak = enter(&all, &oidc);
    edit(&weak).unwrap();
    names_passkey(role("runner"));
    weak.call("session.bye", json!({})).unwrap();
    let since = Instant::now();
    while role("runner").is_err() {
        assert!(since.elapsed() < Duration::from_secs(5), "she has left");
        std::thread::sleep(Duration::from_millis(20));
    }
    ends(&strong, Instant::now());
    let strong = enter(&all, &passkey);
    run(&strong).unwrap();
    // `SPEC-0323` AK-75: the same account, signed in once more with its passkey, does not run.
    let phone = Method::Passkey(vec![1]);
    let phone = sessions.create("prs_ada", phone, now).unwrap();
    let second = enter(&all, &phone);
    edit(&second).unwrap();
    names_passkey(run(&second));
    second.call("session.bye", json!({})).unwrap();
    let weak = enter(&all, &oidc);
    edit(&weak).unwrap();
    names_passkey(run(&weak));

    // An admin of the room administers it only after a passkey sign-in.
    weak.call("session.bye", json!({})).unwrap();
    let since = Instant::now();
    while role("admin").is_err() {
        assert!(since.elapsed() < Duration::from_secs(5), "she has left");
        std::thread::sleep(Duration::from_millis(20));
    }
    let weak = enter(&all, &oidc);
    names_passkey(weak.call("room.share", json!({})));
    let strong = enter(&all, &passkey);
    strong.call("room.share", json!({})).unwrap();

    // Lowered: both connections end, and the next one only reads.
    let since = Instant::now();
    role("viewer").unwrap();
    ends(&strong, since);
    ends(&weak, since);
    let strong = enter(&all, &passkey);
    assert_eq!(edit(&strong).unwrap_err().code, ErrorCode::NotGranted);

    // `--wss-rights view` gives an editor no more than looking.
    role("editor").unwrap();
    let looking = enter(&only_view, &passkey);
    assert_eq!(edit(&looking).unwrap_err().code, ErrorCode::NotGranted);
    edit(&enter(&all, &passkey)).unwrap();

    // `SPEC-0323` AK-75: Runner ends with the sign-in, and the next one starts without it.
    looking.call("session.bye", json!({})).unwrap();
    let since = Instant::now();
    while role("runner").is_err() {
        assert!(since.elapsed() < Duration::from_secs(5), "she has left");
        std::thread::sleep(Duration::from_millis(20));
    }
    let strong = enter(&all, &passkey);
    run(&strong).unwrap();
    let since = Instant::now();
    assert!(sessions.end(&passkey));
    ends(&strong, since);
    let strong = enter(&all, &phone);
    edit(&strong).unwrap();
    names_passkey(run(&strong));
}

/// base64url without padding, as WebAuthn fields travel.
fn b64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=c.len() {
            out.push(char::from(A[(n >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

/// A CBOR head: major type `major`, argument `n` (at most 16 bits here).
fn cbor(major: u8, n: usize) -> Vec<u8> {
    match n {
        0..24 => vec![major << 5 | n as u8],
        24..256 => vec![major << 5 | 24, n as u8],
        _ => [&[major << 5 | 25][..], &(n as u16).to_be_bytes()].concat(),
    }
}

fn cbor_int(i: i64) -> Vec<u8> {
    if i >= 0 {
        cbor(0, i as usize)
    } else {
        cbor(1, (-1 - i) as usize)
    }
}

fn cbor_bytes(major: u8, b: &[u8]) -> Vec<u8> {
    [cbor(major, b.len()), b.to_vec()].concat()
}

/// A software ES256 authenticator: what the browser hands to `/auth/passkey/register` and
/// `/auth/passkey/signin`.
struct SoftKey(ring::signature::EcdsaKeyPair, u32);

impl SoftKey {
    const ID: [u8; 32] = [0x5a; 32];

    fn new() -> Self {
        use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING as ALG, EcdsaKeyPair};
        let rng = ring::rand::SystemRandom::new();
        let doc = EcdsaKeyPair::generate_pkcs8(&ALG, &rng).unwrap();
        Self(
            EcdsaKeyPair::from_pkcs8(&ALG, doc.as_ref(), &rng).unwrap(),
            0,
        )
    }

    fn auth_data(&self, flags: u8, attested: &[u8]) -> Vec<u8> {
        let h = ring::digest::digest(&ring::digest::SHA256, b"localhost");
        [h.as_ref(), &[flags], &self.1.to_be_bytes(), attested].concat()
    }

    fn client(kind: &str, options: &serde_json::Value) -> Vec<u8> {
        let o = json!({"type": kind, "challenge": options["challenge"], "origin": "https://localhost:8443"});
        o.to_string().into_bytes()
    }

    fn create(&self, options: &serde_json::Value) -> serde_json::Value {
        use ring::signature::KeyPair;
        let p = self.0.public_key().as_ref();
        let cose = [
            cbor(5, 5),
            cbor_int(1),
            cbor_int(2),
            cbor_int(3),
            cbor_int(-7),
            cbor_int(-1),
            cbor_int(1),
            cbor_int(-2),
            cbor_bytes(2, &p[1..33]),
            cbor_int(-3),
            cbor_bytes(2, &p[33..]),
        ]
        .concat();
        let attested = [&[0u8; 16][..], &[0, 32], &Self::ID, &cose].concat();
        let att = [
            cbor(5, 3),
            cbor_bytes(3, b"fmt"),
            cbor_bytes(3, b"none"),
            cbor_bytes(3, b"attStmt"),
            cbor(5, 0),
            cbor_bytes(3, b"authData"),
            cbor_bytes(2, &self.auth_data(0x45, &attested)),
        ]
        .concat();
        json!({"user": options["user"]["id"], "clientDataJSON": b64(&Self::client("webauthn.create", options)),
               "attestationObject": b64(&att), "transports": ["internal"], "name": "Laptop"})
    }

    fn get(&mut self, options: &serde_json::Value) -> serde_json::Value {
        self.1 += 1;
        let cd = Self::client("webauthn.get", options);
        let ad = self.auth_data(0x05, &[]);
        let hash = ring::digest::digest(&ring::digest::SHA256, &cd);
        let msg = [&ad[..], hash.as_ref()].concat();
        let sig = self.0.sign(&ring::rand::SystemRandom::new(), &msg).unwrap();
        json!({"id": b64(&Self::ID), "clientDataJSON": b64(&cd), "authenticatorData": b64(&ad),
               "signature": b64(sig.as_ref())})
    }
}

fn post(port: u16, origin: Option<&str>, path: &str, cookie: &str, body: &str) -> String {
    let origin = origin.map_or(String::new(), |o| format!("Origin: {o}\r\n"));
    format!(
        "POST {path} HTTP/1.1\r\nHost: localhost:{port}\r\n{origin}Cookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

fn json_of(answer: &str) -> serde_json::Value {
    serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

/// `SPEC-0385` behaviours 11–15, 19, 22, 23 and 52 over the wire: an enrolment link registers a
/// passkey, the passkey signs in and sets the session cookie, the cookie buys a ticket with `run`
/// (a strong session), a replayed sign-in is refused, sign-out clears the cookie and ends the
/// session. Each success is an audit record that holds no cookie.
#[test]
fn a_passkey_registers_signs_in_and_signs_out_over_the_wire() {
    use ferris_idea_identity::passkeys::Desk;
    use ferris_idea_identity::people::People;
    use ferris_idea_identity::sessions::{Method, Sessions};
    use ferris_idea_identity::webauthn::RelyingParty;
    use ferris_idea_identity::{KeyRing, MemoryProvider};
    use ferris_idea_web::passkey::Passkeys;
    use ferris_idea_web::signed_in::SignedIn;
    let f = fixture();
    let dir = f.state.join("identity");
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let mut people = People::load(&dir, keys.clone()).unwrap();
    let ada = people.add("Ada", false, 0).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let link = people.create_enrolment(&ada, now).unwrap().to_string();
    let sessions = Arc::new(Sessions::default());
    let rp = RelyingParty::new("localhost", 8443);
    let desk = Arc::new(Desk::new(rp, &dir, keys.clone(), Arc::clone(&sessions)));
    let records = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let kept = Arc::clone(&records);
    let writable = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let open_log = Arc::clone(&writable);
    let audit = Arc::new(
        move |actor: &str, action: &str, target: &str, outcome: &str, _: &str| {
            if !open_log.load(std::sync::atomic::Ordering::SeqCst) {
                return false;
            }
            kept.lock()
                .unwrap()
                .push(format!("{actor} {action} {target} {outcome}"));
            true
        },
    );
    let names_of = {
        let ada = ada.clone();
        move |id: &str| (id == ada).then(|| "Ada".to_owned())
    };
    let running = listen(
        WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: vec![Right::View],
            signed_in: Some(SignedIn {
                sessions: Arc::clone(&sessions),
                review: Arc::new(|| {}),
                names: Arc::new(names_of),
                rights: vec![Right::View, Right::Run],
                passkeys: Some(Passkeys { desk, audit }),
                oidc: None,
            }),
            limits: limits(),
        },
        backend_for(&f),
    )
    .unwrap();
    let origin = origin_of(&running);
    let port = running.addr().port();
    let config = client_config(&f.ca).unwrap();
    let send = |path: &str, cookie: &str, body: &serde_json::Value, origin: Option<&str>| {
        let request = post(port, origin, path, cookie, &body.to_string());
        rt().block_on(raw(running.addr(), Arc::clone(&config), &request))
            .unwrap()
    };
    let o = Some(origin.as_str());

    let refused = send("/auth/passkey/register/options", "", &json!({}), o);
    assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    // AK-41: a provider's session and a passkey session of ten minutes get no options, and the
    // refusal is a record.
    let options_for = |method, signed_in| {
        let value = sessions.create(&ada, method, signed_in).unwrap();
        let cookie = format!("__Host-ferris-sid={}", *value);
        send("/auth/passkey/register/options", &cookie, &json!({}), o)
    };
    for (method, signed_in) in [
        (Method::Oidc("corp".into()), now),
        (Method::Passkey(vec![1]), now - 600),
    ] {
        let before = records.lock().unwrap().len();
        let refused = options_for(method, signed_in);
        assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
        let written = records.lock().unwrap()[before..].join("\n");
        assert!(
            written.starts_with("system passkey.register another passkey needs a sign-in")
                && written.ends_with(" refused")
                && written.lines().count() == 1,
            "{written}"
        );
    }
    let fresh = options_for(Method::Passkey(vec![1]), now);
    assert!(fresh.starts_with("HTTP/1.1 200"), "{fresh}");
    assert_eq!(sessions.end_person(&ada, None), 3);
    // AK-44: options of a session that ended meanwhile store nothing, also with a live session of
    // the same person in the request; the refusal is one record.
    let before = records.lock().unwrap().len();
    let live = sessions.create(&ada, Method::Owner, now).unwrap();
    let live = format!("__Host-ferris-sid={}", *live);
    let late = SoftKey::new().create(&json_of(&fresh));
    let refused = send("/auth/passkey/register", &live, &late, o);
    assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    assert_eq!(
        records.lock().unwrap()[before..],
        [
            "system passkey.register the session that started this registration is over; sign in again refused"
        ]
    );
    let on_disk = People::load(&dir, keys.clone()).unwrap();
    assert!(on_disk.get(&ada).unwrap().passkeys.is_empty());
    assert_eq!(sessions.end_person(&ada, None), 1);
    // AK-42: the first passkey comes with an administrator's code, refused sessions or not.
    let foreign = send("/auth/passkey/signin/options", "", &json!({}), None);
    assert!(foreign.starts_with("HTTP/1.1 403"), "{foreign}");
    let options = send(
        "/auth/passkey/register/options",
        "",
        &json!({"enrolment": link}),
        o,
    );
    assert!(options.starts_with("HTTP/1.1 200"), "{options}");
    let mut key = SoftKey::new();

    // Without a writable audit log no passkey is stored (behaviours 13, 32).
    writable.store(false, std::sync::atomic::Ordering::SeqCst);
    let unrecorded = send(
        "/auth/passkey/register",
        "",
        &key.create(&json_of(&options)),
        o,
    );
    assert!(unrecorded.starts_with("HTTP/1.1 503"), "{unrecorded}");
    writable.store(true, std::sync::atomic::Ordering::SeqCst);
    let kept = || People::load(&dir, keys.clone()).unwrap();
    assert!(kept().get(&ada).unwrap().passkeys.is_empty());
    let stored = |r: &String| r.starts_with("person:");
    assert!(!records.lock().unwrap().iter().any(stored));
    let link = kept().create_enrolment(&ada, now).unwrap().to_string();
    let options = send(
        "/auth/passkey/register/options",
        "",
        &json!({"enrolment": link}),
        o,
    );
    let done = send(
        "/auth/passkey/register",
        "",
        &key.create(&json_of(&options)),
        o,
    );
    assert!(done.starts_with("HTTP/1.1 200"), "{done}");

    // Without a writable audit log nobody signs in.
    writable.store(false, std::sync::atomic::Ordering::SeqCst);
    let options = json_of(&send("/auth/passkey/signin/options", "", &json!({}), o));
    let unrecorded = send("/auth/passkey/signin", "", &key.get(&options), o);
    assert!(unrecorded.starts_with("HTTP/1.1 503"), "{unrecorded}");
    assert!(!unrecorded.contains("Set-Cookie"), "{unrecorded}");
    writable.store(true, std::sync::atomic::Ordering::SeqCst);

    let options = json_of(&send("/auth/passkey/signin/options", "", &json!({}), o));
    let assertion = key.get(&options);
    let signed = send("/auth/passkey/signin", "", &assertion, o);
    assert!(signed.starts_with("HTTP/1.1 200"), "{signed}");
    assert_eq!(json_of(&signed)["name"], "Ada");
    let set = signed
        .lines()
        .find_map(|l| l.strip_prefix("Set-Cookie: "))
        .unwrap();
    assert!(
        set.ends_with("; Secure; HttpOnly; SameSite=Strict; Path=/"),
        "{set}"
    );
    let cookie = set.split(';').next().unwrap().to_owned();
    let replayed = send("/auth/passkey/signin", "", &assertion, o);
    assert!(replayed.starts_with("HTTP/1.1 401"), "{replayed}");

    let ticket = json_of(&send("/ticket", &cookie, &json!({}), o));
    let (transport, hello) = upgrade_with(
        running.addr(),
        "localhost",
        &f.ca,
        &origin,
        ticket["ticket"].as_str(),
    )
    .unwrap();
    assert_eq!(hello["as"], "person");
    let session = open(transport, &f).unwrap();
    drop(session);

    let out = send("/auth/signout", &cookie, &json!({}), o);
    assert!(out.contains("Set-Cookie: __Host-ferris-sid=; "), "{out}");
    assert!(out.contains("Max-Age=0"), "{out}");
    let after = send("/ticket", &cookie, &json!({}), o);
    assert!(after.starts_with("HTTP/1.1 401"), "{after}");

    let records = records.lock().unwrap().join("\n");
    let actor = format!("person:{ada} (Ada)");
    for action in [
        "passkey.register passkey:",
        "signin.passkey passkey:",
        "signout session",
    ] {
        assert!(records.contains(&format!("{actor} {action}")), "{records}");
    }
    let secret = cookie.split_once('=').unwrap().1;
    assert!(!records.contains(secret), "no cookie in the audit");
    // Each refused attempt has its reason (behaviour 32), and none of them a secret.
    for refused in [
        "passkey.register neither an enrolment code nor a session refused",
        "signin.passkey the request comes from another origin refused",
        "signin.passkey the challenge is unknown or was used refused",
        "session the session is unknown or over refused",
    ] {
        let line = format!("system {refused}");
        assert!(records.lines().any(|r| r == line), "{line}: {records}");
    }
    assert!(!records.contains(&link), "no enrolment code in the audit");
}

/// `SPEC-0385` AK-15, AK-16 (behaviours 17, 22): signing out ends the live connection of that
/// session within one second, and so does ending the sessions of a passkey; another session of the
/// same person stays, and a ticket bought before the sign-out opens nothing after it.
#[test]
fn a_live_connection_ends_with_its_session_within_one_second() {
    use ferris_idea_identity::passkeys::Desk;
    use ferris_idea_identity::sessions::{Method, Sessions};
    use ferris_idea_identity::webauthn::RelyingParty;
    use ferris_idea_identity::{KeyRing, MemoryProvider};
    use ferris_idea_web::passkey::Passkeys;
    use ferris_idea_web::signed_in::SignedIn;
    const LIMIT: Duration = Duration::from_secs(1);
    let f = fixture();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let sessions = Arc::new(Sessions::default());
    let cookie = |credential: u8| {
        let method = Method::Passkey(vec![credential]);
        let value = sessions.create("prs_ada", method, now).unwrap();
        format!("__Host-ferris-sid={}", *value)
    };
    let (laptop, phone) = (cookie(1), cookie(2));
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let rp = RelyingParty::new("localhost", 8443);
    let desk = Desk::new(rp, &f.state.join("identity"), keys, Arc::clone(&sessions));
    let running = listen(
        WebConfig {
            addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            allow_network: false,
            origins: Vec::new(),
            tls: load_server_config(&f.cert, &f.key).unwrap(),
            owner_rights: vec![Right::View],
            signed_in: Some(SignedIn {
                sessions: Arc::clone(&sessions),
                review: Arc::new(|| {}),
                names: Arc::new(|_: &str| Some("Ada".to_owned())),
                rights: vec![Right::View],
                passkeys: Some(Passkeys {
                    desk: Arc::new(desk),
                    audit: Arc::new(|_: &str, _: &str, _: &str, _: &str, _: &str| true),
                }),
                oidc: None,
            }),
            limits: limits(),
        },
        backend_for(&f),
    )
    .unwrap();
    let origin = origin_of(&running);
    let port = running.addr().port();
    let config = client_config(&f.ca).unwrap();
    let send = |path: &str, cookie: &str| {
        let request = post(port, Some(&origin), path, cookie, "{}");
        rt().block_on(raw(running.addr(), Arc::clone(&config), &request))
            .unwrap()
    };
    let ticket = |cookie: &str| {
        let answer = json_of(&send("/ticket", cookie));
        answer["ticket"].as_str().unwrap().to_owned()
    };
    let enter = |ticket: &str| {
        upgrade_with(running.addr(), "localhost", &f.ca, &origin, Some(ticket)).map(|(t, _)| t)
    };
    let works = |s: &ClientSession| s.call("fs.read", json!({"path": "a.txt"})).is_ok();
    let ends = |s: &ClientSession, since: Instant| {
        while works(s) {
            assert!(since.elapsed() < LIMIT, "still connected");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(since.elapsed() < LIMIT, "{:?}", since.elapsed());
    };
    let on_laptop = open(enter(&ticket(&laptop)).unwrap(), &f).unwrap();
    let on_phone = open(enter(&ticket(&phone)).unwrap(), &f).unwrap();
    // Longer than a few looks at the session: a live one is left alone.
    std::thread::sleep(Duration::from_millis(700));
    assert!(works(&on_laptop) && works(&on_phone));

    let unspent = ticket(&laptop);
    let out = send("/auth/signout", &laptop);
    let signed_out = Instant::now();
    assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    ends(&on_laptop, signed_out);
    let refused = enter(&unspent).map(|_| ()).unwrap_err();
    assert!(refused.contains("401"), "{refused}");
    assert!(works(&on_phone), "the other session of the person stays");

    assert_eq!(sessions.end_person("prs_ada", Some(&[2])), 1);
    ends(&on_phone, Instant::now());
}

/// A server for signed-in people and its certificate: `sessions`, held by `review` against what the
/// test calls the people store.
fn people_server(
    f: &Fixture,
    sessions: &Arc<ferris_idea_identity::sessions::Sessions>,
    review: ferris_idea_web::signed_in::Review,
    passkeys: Option<ferris_idea_web::passkey::Passkeys>,
) -> Running {
    let signed_in = ferris_idea_web::signed_in::SignedIn {
        sessions: Arc::clone(sessions),
        review,
        names: Arc::new(|_: &str| Some("Ada".to_owned())),
        rights: vec![Right::View],
        passkeys,
        oidc: None,
    };
    let config = WebConfig {
        addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        allow_network: false,
        origins: Vec::new(),
        tls: load_server_config(&f.cert, &f.key).unwrap(),
        owner_rights: vec![Right::View],
        signed_in: Some(signed_in),
        limits: limits(),
    };
    listen(config, backend_for(f)).unwrap()
}

/// The ticket the session `cookie` buys.
fn ticket_of(f: &Fixture, running: &Running, cookie: &str) -> String {
    let config = client_config(&f.ca).unwrap();
    let cookie = format!("__Host-ferris-sid={cookie}");
    let request = post_ticket(running.addr().port(), &origin_of(running), &cookie);
    let answer = rt()
        .block_on(raw(running.addr(), config, &request))
        .unwrap();
    json_of(&answer)["ticket"].as_str().unwrap().to_owned()
}

fn now() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.unwrap().as_secs()
}

/// `SPEC-0385` AK-38 (behaviour 21): a page nobody touches is signed out at the idle limit although
/// it keeps acknowledging and calling; one whose person does something stays.
#[test]
fn an_open_page_without_input_is_signed_out_at_the_idle_limit() {
    use ferris_idea_identity::sessions::{IDLE_SECONDS, Method, Sessions};
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
    const IDLE: u64 = 3;
    let f = fixture();
    let sessions = Arc::new(Sessions::default());
    let running = people_server(&f, &sessions, Arc::new(|| {}), None);
    let cookie = || {
        let method = Method::Oidc("corp".into());
        sessions.create("prs_ada", method, now()).unwrap()
    };
    // Leaves the session `IDLE` seconds of its idle limit. The page is opened under the whole limit
    // and its clock set only then: a slow handshake takes nothing from the time that is measured.
    let leave_idle = |cookie: &str| {
        let last_input = now() - (IDLE_SECONDS - IDLE);
        assert!(sessions.check(cookie, last_input).is_some(), "signed out");
    };
    let framed = |message: serde_json::Value| {
        let text = message.to_string().into_bytes();
        let mut frame = (u32::try_from(text.len()).unwrap() + 5)
            .to_be_bytes()
            .to_vec();
        frame.extend_from_slice(&[1, 0, 0, 0, 0]);
        frame.extend_from_slice(&text);
        frame
    };
    let hello = framed(json!({
        "jsonrpc": "2.0", "id": 1, "method": "session.hello",
        "params": {
            "protocol": "idecraft-session", "majors": [1], "build": "t", "client": "t",
            "project": f.project.display().to_string(), "capabilities": [],
        }
    }));
    // What the page sends by itself: an acknowledgement and a call.
    let ack = framed(json!({"jsonrpc": "2.0", "method": "session.ack", "params": {"seq": 1}}));
    let call = framed(json!({
        "jsonrpc": "2.0", "id": 2, "method": "fs.read", "params": {"path": "a.txt"}
    }));
    // How long the server keeps the connection of a page that sends `extra` beside its own calls.
    let lasts = |extra: Option<&'static str>, most: Duration| {
        let cookie = cookie();
        let ticket = ticket_of(&f, &running, &cookie);
        let (addr, origin) = (running.addr(), origin_of(&running));
        let config = client_config(&f.ca).unwrap();
        let (hello, ack, call) = (hello.clone(), ack.clone(), call.clone());
        rt().block_on(async move {
            let tcp = TcpStream::connect(addr).await.unwrap();
            let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
            let tls = TlsConnector::from(config).connect(name, tcp).await.unwrap();
            let url = format!("wss://localhost:{}/", addr.port());
            let mut request = url.into_client_request().unwrap();
            let protocols = format!("ferris-idea-session, ferris-idea-ticket.{ticket}");
            let fields = request.headers_mut();
            fields.insert("Origin", origin.parse().unwrap());
            fields.insert("Sec-WebSocket-Protocol", protocols.parse().unwrap());
            let (mut ws, _) = tokio_tungstenite::client_async(request, tls).await.unwrap();
            ws.send(Message::binary(hello)).await.unwrap();
            leave_idle(&cookie);
            let opened = Instant::now();
            // Input counts each time, not only once: the clock of a page in use is set again.
            let mut again = extra.map(|_| Duration::from_secs(IDLE - 1));
            let mut beat = tokio::time::interval(Duration::from_millis(200));
            while opened.elapsed() < most {
                if again.is_some_and(|at| opened.elapsed() >= at) {
                    again = None;
                    leave_idle(&cookie);
                }
                tokio::select! {
                    _ = beat.tick() => {
                        if ws.send(Message::binary(ack.clone())).await.is_err()
                            || ws.send(Message::binary(call.clone())).await.is_err()
                        {
                            break;
                        }
                        if let Some(text) = extra
                            && ws.send(Message::text(text)).await.is_err()
                        {
                            break;
                        }
                    }
                    got = ws.next() => match got {
                        Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                        Some(Ok(_)) => {}
                    },
                }
            }
            opened.elapsed()
        })
    };
    let limit = Duration::from_secs(IDLE);
    let untouched = lasts(None, 3 * limit);
    assert!(untouched < limit + Duration::from_secs(1), "{untouched:?}");
    assert!(untouched > limit / 3, "{untouched:?}");
    let touched = lasts(Some("active"), 2 * limit);
    assert!(touched >= 2 * limit, "{touched:?}");
}

/// `SPEC-0385` AK-37 (behaviours 17, 22) over real connections: a passkey removed and a person
/// removed by another process end the connections of their sessions within one second, and a ticket
/// bought before opens nothing.
#[test]
fn a_removed_passkey_or_person_ends_its_live_connections_within_one_second() {
    use ferris_idea_identity::people::{Passkey, People};
    use ferris_idea_identity::service::Identity;
    use ferris_idea_identity::sessions::{Method, Sessions};
    use ferris_idea_identity::{KeyRing, MemoryProvider};
    const LIMIT: Duration = Duration::from_secs(1);
    let f = fixture();
    let dir = f.state.join("identity");
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let mut people = People::load(&dir, keys.clone()).unwrap();
    let ada = people.add("Ada", false, 0).unwrap();
    for id in ["01", "02"] {
        let key = json!({"id": id, "alg": -7, "key": "", "counter": 0, "backup": [false, false],
            "name": "key", "created": 0, "last_used": 0, "cloned": false});
        let key: Passkey = serde_json::from_value(key).unwrap();
        people.add_passkey(&ada, key, 0).unwrap();
    }
    let sessions = Arc::new(Sessions::default());
    let identity = Arc::new(Identity::new(&dir, keys.clone(), Arc::clone(&sessions)));
    let review = Arc::new(move || identity.review_sessions());
    let running = people_server(&f, &sessions, review, None);
    let cookie = |credential: u8| {
        let method = Method::Passkey(vec![credential]);
        sessions.create(&ada, method, now()).unwrap()
    };
    let enter = |ticket: &str| {
        let origin = origin_of(&running);
        upgrade_with(running.addr(), "localhost", &f.ca, &origin, Some(ticket)).map(|(t, _)| t)
    };
    let works = |s: &ClientSession| s.call("fs.read", json!({"path": "a.txt"})).is_ok();
    let ends = |s: &ClientSession, since: Instant| {
        while works(s) {
            assert!(since.elapsed() < LIMIT, "still connected");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(since.elapsed() < LIMIT, "{:?}", since.elapsed());
    };
    let eve = people.add("Eve", false, 0).unwrap();
    let (lost, other_key) = (cookie(1), cookie(2));
    let kept = sessions.create(&eve, Method::Oidc("corp".into()), now());
    let kept = kept.unwrap();
    let on_lost = open(enter(&ticket_of(&f, &running, &lost)).unwrap(), &f).unwrap();
    let on_kept = open(enter(&ticket_of(&f, &running, &kept)).unwrap(), &f).unwrap();
    let on_other = open(enter(&ticket_of(&f, &running, &other_key)).unwrap(), &f).unwrap();
    let unspent = ticket_of(&f, &running, &lost);
    // Another process: its own view of the store, the running server is not told.
    let other = || People::load(&dir, keys.clone()).unwrap();
    other().remove_passkey(&ada, &[1], now()).unwrap();
    let removed = Instant::now();
    ends(&on_lost, removed);
    ends(&on_other, removed);
    assert!(enter(&unspent).is_err());
    std::thread::sleep(Duration::from_millis(600));
    assert!(works(&on_kept), "another person's session stays");

    other().remove(&eve, 2).unwrap();
    ends(&on_kept, Instant::now());
}

/// `SPEC-0385` AK-44 (behaviours 13, 17, 22): the passkey that signed a person in is removed by
/// another process after the options were issued; nobody else looks at the store meanwhile, and the
/// registration is refused all the same and stores nothing.
#[test]
fn a_registration_does_not_outlive_a_passkey_another_process_removed() {
    use ferris_idea_identity::passkeys::Desk;
    use ferris_idea_identity::people::{Passkey, People};
    use ferris_idea_identity::service::Identity;
    use ferris_idea_identity::sessions::{Method, Sessions};
    use ferris_idea_identity::webauthn::RelyingParty;
    use ferris_idea_identity::{KeyRing, MemoryProvider};
    let f = fixture();
    let dir = f.state.join("identity");
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    let mut people = People::load(&dir, keys.clone()).unwrap();
    let ada = people.add("Ada", false, 0).unwrap();
    let key = json!({"id": "01", "alg": -7, "key": "", "counter": 0, "backup": [false, false],
        "name": "key", "created": 0, "last_used": 0, "cloned": false});
    let key: Passkey = serde_json::from_value(key).unwrap();
    people.add_passkey(&ada, key, 0).unwrap();
    let sessions = Arc::new(Sessions::default());
    let identity = Arc::new(Identity::new(&dir, keys.clone(), Arc::clone(&sessions)));
    let rp = RelyingParty::new("localhost", 8443);
    let desk = Desk::new(rp, &dir, keys.clone(), Arc::clone(&sessions));
    let passkeys = ferris_idea_web::passkey::Passkeys {
        desk: Arc::new(desk),
        audit: Arc::new(|_: &str, _: &str, _: &str, _: &str, _: &str| true),
    };
    let review = Arc::new(move || identity.review_sessions());
    let running = people_server(&f, &sessions, review, Some(passkeys));
    let cookie = sessions.create(&ada, Method::Passkey(vec![1]), now());
    let cookie = format!("__Host-ferris-sid={}", *cookie.unwrap());
    let (origin, port) = (origin_of(&running), running.addr().port());
    let send = |path: &str, body: &serde_json::Value| {
        let request = post(port, Some(&origin), path, &cookie, &body.to_string());
        let config = client_config(&f.ca).unwrap();
        rt().block_on(raw(running.addr(), config, &request))
            .unwrap()
    };
    let options = send("/auth/passkey/register/options", &json!({}));
    assert!(options.starts_with("HTTP/1.1 200"), "{options}");
    let other = || People::load(&dir, keys.clone()).unwrap();
    other().remove_passkey(&ada, &[1], now()).unwrap();
    let late = SoftKey::new().create(&json_of(&options));
    let refused = send("/auth/passkey/register", &late);
    assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    assert!(other().get(&ada).unwrap().passkeys.is_empty());
}
