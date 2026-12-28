//! SPEC-0347 AK-3: the allowlist proxy.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use ferris_idea_sandbox::proxy::METADATA_REFUSED;
use ferris_idea_sandbox::{AllowlistProxy, HostName, HostRule, Policy};

fn ask(proxy: &AllowlistProxy, request: &str) -> (String, TcpStream) {
    let mut s = TcpStream::connect(("127.0.0.1", proxy.port())).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    while !buf.ends_with(b"\r\n\r\n") && s.read(&mut byte).unwrap() == 1 {
        buf.push(byte[0]);
    }
    let line = String::from_utf8_lossy(&buf)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string();
    (line, s)
}

#[test]
fn proxy_tunnels_only_allowed_destinations() {
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = target.local_addr().unwrap().port();
    let echo = std::thread::spawn(move || {
        let (mut c, _) = target.accept().unwrap();
        let mut b = [0u8; 4];
        c.read_exact(&mut b).unwrap();
        c.write_all(&b).unwrap();
    });
    let rules = Policy {
        hosts: vec![format!("127.0.0.1:{port}"), format!("localhost:{port}")],
        ..Policy::default()
    }
    .validate(None)
    .unwrap()
    .hosts()
    .to_vec();
    let proxy = AllowlistProxy::start(rules).unwrap();

    let (line, mut tunnel) = ask(
        &proxy,
        &format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\n"),
    );
    assert!(line.contains(" 200 "), "{line}");
    tunnel.write_all(b"ping").unwrap();
    let mut back = [0u8; 4];
    tunnel.read_exact(&mut back).unwrap();
    assert_eq!(&back, b"ping");
    echo.join().unwrap();

    let other = port.wrapping_add(1).max(1);
    let (line, _) = ask(
        &proxy,
        &format!("CONNECT 127.0.0.1:{other} HTTP/1.1\r\n\r\n"),
    );
    assert!(line.contains(" 403 "), "{line}");
    let (line, _) = ask(&proxy, "CONNECT example.com:443 HTTP/1.1\r\n\r\n");
    assert!(line.contains(" 403 "), "{line}");
    // Listed, but the name leads to the machine itself.
    let (line, _) = ask(
        &proxy,
        &format!("CONNECT localhost:{port} HTTP/1.1\r\n\r\n"),
    );
    assert!(line.contains(" 403 "), "{line}");
    let (line, _) = ask(
        &proxy,
        &format!("GET http://127.0.0.1:{port}/ HTTP/1.1\r\n\r\n"),
    );
    assert!(line.contains(" 405 "), "{line}");

    let d = proxy.decisions();
    let allowed: Vec<bool> = d.iter().map(|d| d.allowed).collect();
    assert_eq!(allowed, [true, false, false, false, false], "{d:?}");
    assert_eq!(d[1].reason, "not in the allowlist");
    assert!(d[3].reason.contains("local or private"), "{d:?}");
    assert_eq!(d[4].reason, "only CONNECT is served");
    let env = proxy.env();
    assert!(env.contains(&(
        "HTTPS_PROXY".into(),
        format!("http://127.0.0.1:{}", proxy.port())
    )));
    assert!(env.iter().any(|(k, _)| k == "all_proxy"));
}

/// SPEC-0387 AK-1: a rule that names a metadata address directly still reaches nothing; the
/// refusal comes before any connection or name resolution.
#[test]
fn no_rule_reaches_a_metadata_address() {
    let ip = |s: &str| HostName::Ip(s.parse::<IpAddr>().unwrap());
    let rules = vec![
        HostRule {
            name: ip("169.254.169.254"),
            port: 80,
        },
        HostRule {
            name: ip("fd00:ec2::254"),
            port: 80,
        },
        HostRule {
            name: HostName::Exact("metadata.google.internal".into()),
            port: 80,
        },
    ];
    let proxy = AllowlistProxy::start(rules).unwrap();
    for target in [
        "169.254.169.254:80",
        "[fd00:ec2::254]:80",
        "metadata.google.internal:80",
        "[::ffff:169.254.169.254]:80",
    ] {
        let (line, _) = ask(&proxy, &format!("CONNECT {target} HTTP/1.1\r\n\r\n"));
        assert!(line.contains(" 403 "), "{target}: {line}");
    }
    let d = proxy.decisions();
    assert_eq!(d.len(), 4, "{d:?}");
    assert!(
        d.iter().all(|d| !d.allowed && d.reason == METADATA_REFUSED),
        "{d:?}"
    );
}

/// SPEC-0387 AK-2 (part): the gateway listens on the address it is given and points the
/// environment there; it never listens on every interface.
#[test]
fn the_gateway_listens_on_its_own_address_only() {
    let unspecified = SocketAddr::from(([0, 0, 0, 0], 0));
    let refused = AllowlistProxy::start_on(unspecified, Vec::new())
        .err()
        .expect("refused");
    assert_eq!(refused.kind(), std::io::ErrorKind::InvalidInput);
    let proxy =
        AllowlistProxy::start_on(SocketAddr::from(([127, 0, 0, 1], 0)), Vec::new()).unwrap();
    assert_eq!(proxy.addr().ip(), IpAddr::from([127, 0, 0, 1]));
    assert_ne!(proxy.port(), 0);
    assert!(
        proxy
            .env()
            .contains(&("ALL_PROXY".into(), format!("http://{}", proxy.addr())))
    );
    let (line, _) = ask(&proxy, "CONNECT example.com:443 HTTP/1.1\r\n\r\n");
    assert!(line.contains(" 403 "), "{line}");
}

/// SPEC-0347 v3.14 AK-23: on Linux the proxy listens on a socket in a folder of its own that only
/// the person can open, serves there as on a port, and takes the folder with it.
#[cfg(unix)]
#[test]
fn the_proxy_on_a_socket_serves_only_its_folder() {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixStream;
    let rules = Policy {
        hosts: vec!["192.0.2.1:443".into()],
        ..Policy::default()
    }
    .validate(None)
    .unwrap()
    .hosts()
    .to_vec();
    let proxy = AllowlistProxy::start_on_socket(rules.clone(), &[]).unwrap();
    let second = AllowlistProxy::start_on_socket(rules, &[]).unwrap();
    let socket = proxy.socket().unwrap().to_path_buf();
    let folder = socket.parent().unwrap().to_path_buf();
    assert_ne!(second.socket(), proxy.socket());
    let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    let mut s = UnixStream::connect(&socket).unwrap();
    s.write_all(b"CONNECT 192.0.2.2:443 HTTP/1.1\r\n\r\n")
        .unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 403 "), "{answer}");
    assert_eq!(proxy.decisions().len(), 1);
    drop(proxy);
    assert!(!folder.exists());
    // A socket somebody removed does not hold up the end of the proxy.
    let socket = second.socket().unwrap().to_path_buf();
    std::fs::remove_file(&socket).unwrap();
    drop(second);
    assert!(!socket.parent().unwrap().exists());
}
