//! SPEC-0387 AK-2: the egress gateway built from `egress_allow` entries, on real sockets on
//! 127.0.0.1 only.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use ferris_idea_netguard::Gateway;
use ferris_idea_operations::selfhost::Egress;

/// Sends `request` to the gateway and answers its status line and the open stream.
fn ask(gateway: SocketAddr, request: &str) -> (String, TcpStream) {
    let mut s = TcpStream::connect(gateway).unwrap();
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
fn the_gateway_tunnels_only_its_entries() {
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = target.local_addr().unwrap().port();
    let echo = std::thread::spawn(move || {
        let (mut c, _) = target.accept().unwrap();
        let mut b = [0u8; 4];
        c.read_exact(&mut b).unwrap();
        c.write_all(&b).unwrap();
    });
    // The configuration refuses loopback entries (SPEC-0386 behaviour 8); built directly here so
    // the test reaches a destination on this machine only.
    let entries = [
        Egress {
            host: "127.0.0.1".into(),
            port,
        },
        Egress {
            host: "localhost".into(),
            port,
        },
    ];
    let gateway = Gateway::start("127.0.0.1:0".parse().unwrap(), &entries).unwrap();
    let addr = gateway.addr();
    assert_eq!(addr.ip().to_string(), "127.0.0.1");
    assert_ne!(addr.port(), 0);

    let (line, mut tunnel) = ask(addr, &format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\n"));
    assert!(line.contains(" 200 "), "{line}");
    tunnel.write_all(b"ping").unwrap();
    let mut back = [0u8; 4];
    tunnel.read_exact(&mut back).unwrap();
    assert_eq!(&back, b"ping");
    echo.join().unwrap();

    let other = port.wrapping_add(1).max(1);
    let (line, _) = ask(addr, &format!("CONNECT 127.0.0.1:{other} HTTP/1.1\r\n\r\n"));
    assert!(line.contains(" 403 "), "{line}");
    // Listed by name, but the name resolves to loopback (behaviour 4).
    let (line, _) = ask(addr, &format!("CONNECT localhost:{port} HTTP/1.1\r\n\r\n"));
    assert!(line.contains(" 403 "), "{line}");
    // No clear text leaves through the gateway (behaviour 2).
    let (line, _) = ask(
        addr,
        &format!("GET http://127.0.0.1:{port}/ HTTP/1.1\r\n\r\n"),
    );
    assert!(line.contains(" 405 "), "{line}");

    let d = gateway.decisions();
    let allowed: Vec<bool> = d.iter().map(|d| d.allowed).collect();
    assert_eq!(allowed, [true, false, false, false], "{d:?}");
    assert_eq!(d[1].reason, "not in the allowlist");
    assert!(d[2].reason.contains("local or private"), "{d:?}");
    assert_eq!(d[3].reason, "only CONNECT is served");
    let env = gateway.env();
    for key in ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"] {
        assert!(
            env.contains(&(key.to_string(), format!("http://{addr}"))),
            "{key}: {env:?}"
        );
    }
    assert!(!env.iter().any(|(k, _)| k.eq_ignore_ascii_case("NO_PROXY")));
}

/// Behaviour 1: without entries nothing goes out.
#[test]
fn no_entry_lets_nothing_out() {
    let gateway = Gateway::start("127.0.0.1:0".parse().unwrap(), &[]).unwrap();
    let (line, _) = ask(gateway.addr(), "CONNECT example.com:443 HTTP/1.1\r\n\r\n");
    assert!(line.contains(" 403 "), "{line}");
    // An unspecified address is never a gateway's address (behaviour 2).
    assert!(Gateway::start("0.0.0.0:0".parse().unwrap(), &[]).is_err());
}
