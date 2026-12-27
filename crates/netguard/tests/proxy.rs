//! SPEC-0387 AK-6 to AK-8: the forwarding proxy over real sockets on 127.0.0.1.

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ferris_idea_netguard::proxy::{AUTH_PATH, NoWire, PreviewProxy, Route, Wire};
use ferris_idea_netguard::{
    Audience, Preview, PreviewDomain, PreviewKeys, Visibility, WorkspaceId,
};

const WAIT: Duration = Duration::from_secs(10);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// An application that records each request (head and body as received) and answers `reply`;
/// with `echo`, it answers `reply` and then echoes bytes until the other side closes.
fn app(reply: &'static str, echo: bool) -> (SocketAddr, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut c) = conn else { return };
            c.set_read_timeout(Some(WAIT)).unwrap();
            let mut got = Vec::new();
            let mut b = [0u8; 1];
            while !got.ends_with(b"\r\n\r\n") && c.read(&mut b).unwrap_or(0) == 1 {
                got.push(b[0]);
            }
            let text = String::from_utf8_lossy(&got).to_ascii_lowercase();
            if let Some(n) = text
                .lines()
                .find_map(|l| l.strip_prefix("content-length: "))
                .and_then(|n| n.trim().parse::<usize>().ok())
            {
                let mut body = vec![0u8; n];
                c.read_exact(&mut body).unwrap();
                got.extend(body);
            } else if text.contains("transfer-encoding: chunked") {
                while !got.ends_with(b"0\r\n\r\n") && c.read(&mut b).unwrap_or(0) == 1 {
                    got.push(b[0]);
                }
            }
            tx.send(String::from_utf8_lossy(&got).into_owned()).unwrap();
            c.write_all(reply.as_bytes()).unwrap();
            if echo {
                let mut buf = [0u8; 64];
                while let Ok(n @ 1..) = c.read(&mut buf) {
                    c.write_all(&buf[..n]).unwrap();
                }
            }
        }
    });
    (addr, rx)
}

const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nKeep-Alive: timeout=5\r\nSet-Cookie: __Host-ferris-preview=evil; Path=/\r\nSet-Cookie: x=1\r\n\r\nok";

struct Setup {
    proxy: PreviewProxy,
    keys: Arc<PreviewKeys>,
    domain: PreviewDomain,
    preview: Preview,
    host: String,
}

fn setup(target: SocketAddr, visibility: Visibility) -> Setup {
    let domain = PreviewDomain::new("preview.example.net", "ide.example.org").unwrap();
    let keys = Arc::new(PreviewKeys::new());
    let proxy = PreviewProxy::new(domain.clone(), keys.clone());
    let preview = Preview {
        workspace: WorkspaceId::new("k3x9q2m7ab").unwrap(),
        port: 3000,
    };
    let host = domain.host(&preview);
    proxy.publish(preview.clone(), route(target, visibility));
    Setup {
        proxy,
        keys,
        domain,
        preview,
        host,
    }
}

/// The writing half of a connection, whose drop the other side sees as the end.
struct Writing(TcpStream);

impl Write for Writing {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Write);
    }
}

fn wire(target: SocketAddr) -> Result<Wire, NoWire> {
    let c = TcpStream::connect(target).map_err(|_| NoWire::Silent)?;
    let end = c.try_clone().unwrap();
    Ok(Wire {
        reader: Box::new(c.try_clone().unwrap()),
        writer: Box::new(Writing(c)),
        end: Arc::new(move || {
            let _ = end.shutdown(Shutdown::Both);
        }),
    })
}

/// A visitor's end of a connection the proxy was handed.
fn visit(s: &Setup) -> TcpStream {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let c = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (taken, peer) = listener.accept().unwrap();
    s.proxy.take(taken, peer);
    c.set_read_timeout(Some(WAIT)).unwrap();
    c
}

fn route(target: SocketAddr, visibility: Visibility) -> Route {
    Route {
        dial: Arc::new(move || wire(target)),
        visibility,
        audience: Audience {
            owner: "ana".into(),
            room: ["ben".to_string()].into(),
        },
    }
}

/// Sends raw bytes and reads the whole answer.
fn send(s: &Setup, raw: &str) -> String {
    let mut c = visit(s);
    c.write_all(raw.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = c.read_to_string(&mut out);
    out
}

/// Signs `person` in through a ticket POST; answers the cookie token.
fn sign_in(s: &Setup, person: &str) -> String {
    let ticket = s.keys.ticket(&s.host, person, now()).unwrap();
    let body = format!("ticket={ticket}");
    let answer = send(
        s,
        &format!(
            "POST {AUTH_PATH} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
            s.host,
            body.len()
        ),
    );
    assert!(answer.starts_with("HTTP/1.1 303 "), "{answer}");
    assert!(answer.contains("\r\nLocation: /\r\n"), "{answer}");
    let cookie = answer
        .lines()
        .find_map(|l| l.strip_prefix("Set-Cookie: __Host-ferris-preview="))
        .expect("cookie");
    assert!(
        cookie.contains("; Secure; HttpOnly; SameSite=Lax; Path=/"),
        "{cookie}"
    );
    cookie.split(';').next().unwrap().to_string()
}

fn get(s: &Setup, token: Option<&str>, extra: &str) -> String {
    let cookie = token.map_or(String::new(), |t| {
        format!("Cookie: a=1; __Host-ferris-preview={t}; b=2\r\n")
    });
    send(
        s,
        &format!(
            "GET /x?y=1 HTTP/1.1\r\nHost: {}\r\n{cookie}{extra}\r\n",
            s.host
        ),
    )
}

/// SPEC-0387 AK-6.
#[test]
fn the_application_sees_only_the_proxys_forwarding_fields() {
    let (target, seen) = app(OK, false);
    let s = setup(target, Visibility::Private);
    assert!(get(&s, None, "").starts_with("HTTP/1.1 401 "));
    let ana = sign_in(&s, "ana");
    let answer = get(
        &s,
        Some(&ana),
        "X-Forwarded-For: 6.6.6.6\r\nX-Forwarded-Host: evil.example\r\nX-Forwarded-Proto: http\r\nX-Forwarded-Prefix: /evil\r\nForwarded: for=6.6.6.6\r\nX-Real-IP: 6.6.6.6\r\nX-Hop: 1\r\nConnection: keep-alive, X-Hop\r\n",
    );
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    assert!(answer.ends_with("\r\n\r\nok"), "{answer}");
    assert!(answer.contains("\r\nConnection: close\r\n"), "{answer}");
    assert!(answer.contains("\r\nSet-Cookie: x=1\r\n"), "{answer}");
    assert!(
        !answer.contains("evil") && !answer.contains("Keep-Alive"),
        "{answer}"
    );
    let request = seen.recv_timeout(WAIT).unwrap();
    let lines: Vec<&str> = request.lines().collect();
    assert_eq!(lines[0], "GET /x?y=1 HTTP/1.1");
    for want in [
        format!("Host: {}", s.host),
        "Cookie: a=1; b=2".into(),
        "X-Forwarded-For: 127.0.0.1".into(),
        format!("X-Forwarded-Host: {}", s.host),
        "X-Forwarded-Proto: https".into(),
        "X-Forwarded-Port: 443".into(),
        format!("Forwarded: for=127.0.0.1;host={};proto=https", s.host),
        "Connection: close".into(),
    ] {
        assert!(lines.contains(&want.as_str()), "{want} in {request}");
    }
    for gone in [
        "6.6.6.6",
        "evil",
        "X-Real-IP",
        "X-Hop",
        "keep-alive",
        "ferris-preview",
    ] {
        assert!(!request.contains(gone), "{gone} in {request}");
    }

    // `Host` is checked before anything reaches the application.
    let other = s.domain.host(&Preview {
        port: 3001,
        ..s.preview.clone()
    });
    for (raw, status) in [
        ("GET / HTTP/1.1\r\n\r\n".to_string(), " 400 "),
        (
            format!("GET / HTTP/1.1\r\nHost: {0}\r\nHost: {0}\r\n\r\n", s.host),
            " 400 ",
        ),
        (
            "GET / HTTP/1.1\r\nHost: evil.example.com\r\n\r\n".to_string(),
            " 421 ",
        ),
        (format!("GET / HTTP/1.1\r\nHost: {other}\r\n\r\n"), " 421 "),
        (
            format!("GET http://{0}/ HTTP/1.1\r\nHost: {0}\r\n\r\n", s.host),
            " 400 ",
        ),
        (
            format!("CONNECT {0}:443 HTTP/1.1\r\nHost: {0}\r\n\r\n", s.host),
            " 400 ",
        ),
    ] {
        let answer = send(&s, &raw);
        assert!(answer.contains(status), "{raw:?}: {answer}");
    }
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "refused requests reached the application"
    );

    // Visibility applies at the next request; a used ticket does not sign in again.
    let ben = sign_in(&s, "ben");
    let eve = sign_in(&s, "eve");
    assert!(get(&s, Some(&ben), "").starts_with("HTTP/1.1 403 "));
    s.proxy
        .publish(s.preview.clone(), route(target, Visibility::Room));
    assert!(get(&s, Some(&ben), "").starts_with("HTTP/1.1 200 "));
    assert!(get(&s, Some(&eve), "").starts_with("HTTP/1.1 403 "));
    s.proxy
        .publish(s.preview.clone(), route(target, Visibility::Public));
    assert!(get(&s, None, "").starts_with("HTTP/1.1 200 "));
    let forged = format!("{ana}x");
    s.proxy
        .publish(s.preview.clone(), route(target, Visibility::Private));
    assert!(get(&s, Some(&forged), "").starts_with("HTTP/1.1 401 "));
}

/// SPEC-0387 AK-7.
#[test]
fn ambiguous_requests_reach_nothing_and_bodies_are_framed_exactly() {
    let (target, seen) = app(OK, false);
    let s = setup(target, Visibility::Public);
    let big = "a".repeat(17 * 1024);
    for extra in [
        "Content-Length: 5\r\nTransfer-Encoding: chunked\r\n".to_string(),
        "Content-Length: 5\r\nContent-Length: 6\r\n".to_string(),
        "Transfer-Encoding: gzip\r\n".to_string(),
        "X-A: 1\r\n folded\r\n".to_string(),
        format!("X-Big: {big}\r\n"),
        "Upgrade: h2c\r\nConnection: Upgrade\r\n".to_string(),
    ] {
        let answer = send(
            &s,
            &format!("POST / HTTP/1.1\r\nHost: {}\r\n{extra}\r\nhello", s.host),
        );
        assert!(answer.starts_with("HTTP/1.1 400 "), "{extra:?}: {answer}");
    }
    assert!(seen.recv_timeout(Duration::from_millis(300)).is_err());

    let smuggled = format!("GET /second HTTP/1.1\r\nHost: {}\r\n\r\n", s.host);
    let answer = send(
        &s,
        &format!(
            "POST /first HTTP/1.1\r\nHost: {}\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n{smuggled}",
            s.host
        ),
    );
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    let first = seen.recv_timeout(WAIT).unwrap();
    assert!(first.starts_with("POST /first HTTP/1.1\r\n"), "{first}");
    assert!(
        first.ends_with("\r\n\r\n5\r\nhello\r\n0\r\n\r\n"),
        "{first:?}"
    );
    assert!(
        seen.recv_timeout(Duration::from_millis(300)).is_err(),
        "the pipelined request was forwarded"
    );
}

/// An open WebSocket to an application that echoes.
fn websocket(s: &Setup, token: &str, seen: &Receiver<String>) -> TcpStream {
    let mut c = visit(s);
    c.write_all(
        format!(
            "GET /ws HTTP/1.1\r\nHost: {}\r\nCookie: __Host-ferris-preview={token}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: k\r\nSec-WebSocket-Version: 13\r\n\r\n",
            s.host
        )
        .as_bytes(),
    )
    .unwrap();
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && c.read(&mut b).unwrap() == 1 {
        head.push(b[0]);
    }
    let head = String::from_utf8(head).unwrap();
    assert!(head.starts_with("HTTP/1.1 101 "), "{head}");
    assert!(
        head.contains("\r\nUpgrade: websocket\r\n")
            && head.contains("\r\nSec-WebSocket-Accept: x\r\n"),
        "{head}"
    );
    let request = seen.recv_timeout(WAIT).unwrap();
    assert!(
        request.contains("\r\nUpgrade: websocket\r\n")
            && request.contains("\r\nSec-WebSocket-Key: k\r\n"),
        "{request}"
    );
    c.write_all(b"ping").unwrap();
    let mut back = [0u8; 4];
    c.read_exact(&mut back).unwrap();
    assert_eq!(&back, b"ping");
    c
}

/// The connection ends without another byte.
fn ends(mut c: TcpStream) {
    let mut rest = Vec::new();
    match c.read_to_end(&mut rest) {
        Ok(_) => assert!(rest.is_empty(), "{rest:?}"),
        Err(e) => assert!(
            !matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ),
            "the connection stayed open: {e}"
        ),
    }
}

/// SPEC-0387 AK-8.
#[test]
fn websockets_pass_and_end_with_their_port() {
    let (target, seen) = app(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: x\r\n\r\n",
        true,
    );
    let s = setup(target, Visibility::Private);
    let ana = sign_in(&s, "ana");
    let c = websocket(&s, &ana, &seen);
    // Removing the port closes the open connection (behaviour 15), and so does another visibility.
    s.proxy.remove(&s.preview);
    ends(c);
    assert!(get(&s, Some(&ana), "").starts_with("HTTP/1.1 421 "));
    s.proxy
        .publish(s.preview.clone(), route(target, Visibility::Private));
    let c = websocket(&s, &ana, &seen);
    s.proxy
        .publish(s.preview.clone(), route(target, Visibility::Room));
    ends(c);
    assert_eq!(
        s.proxy.published(&s.preview.workspace),
        std::slice::from_ref(&s.preview)
    );
    let c = websocket(&s, &ana, &seen);
    drop(s.proxy);
    ends(c);
}

/// SPEC-0387 behaviour 21: what a visitor is told when there is no connection, never an address.
#[test]
fn a_port_without_a_connection_says_only_its_number() {
    let gone = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let s = setup(gone, Visibility::Public);
    let answer = get(&s, None, "");
    assert!(answer.starts_with("HTTP/1.1 502 "), "{answer}");
    assert!(answer.ends_with("The application on port 3000 does not answer."));
    let busy = Route {
        dial: Arc::new(|| Err(NoWire::Busy)),
        ..route(gone, Visibility::Public)
    };
    s.proxy.publish(s.preview.clone(), busy);
    assert!(get(&s, None, "").starts_with("HTTP/1.1 503 "));

    // An application that says something else than HTTP.
    let (target, _seen) = app("SSH-2.0-x\r\n\r\n", false);
    s.proxy
        .publish(s.preview.clone(), route(target, Visibility::Public));
    let answer = get(&s, None, "");
    assert!(answer.starts_with("HTTP/1.1 502 "), "{answer}");
    assert!(answer.ends_with("The application on port 3000 gave no valid answer."));
}
