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
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use rustls::ClientConfig;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

struct Fixture {
    _dir: tempfile::TempDir,
    project: PathBuf,
    state: PathBuf,
    ca: PathBuf,
    cert: PathBuf,
    key: PathBuf,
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

    let ca = dir.path().join("ca.pem");
    let cert = dir.path().join("cert.pem");
    let key = dir.path().join("key.pem");
    std::fs::write(&ca, ca_cert.pem()).unwrap();
    std::fs::write(&cert, leaf.pem()).unwrap();
    std::fs::write(&key, leaf_key.serialize_pem()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    Fixture {
        _dir: dir,
        project,
        state,
        ca,
        cert,
        key,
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
    let tcp = TcpStream::connect(addr).await.map_err(|e| e.to_string())?;
    let mut tls = TlsConnector::from(config)
        .connect(
            rustls::pki_types::ServerName::try_from("localhost").unwrap(),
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
