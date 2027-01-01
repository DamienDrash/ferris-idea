//! One exchange with an address the caller has judged, within limits (`SPEC-0395` behaviour 14).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::time::{Duration, Instant};

use ferris_idea_http::{ExchangeLimits, exchange_at, parse_url};

const LIMITS: ExchangeLimits = ExchangeLimits {
    step: Duration::from_secs(10),
    whole: Duration::from_secs(20),
    bytes: 10_000,
};

/// A server for one request that answers `parts` with `pause` before each of them after the first; what it was asked.
fn server(parts: Vec<Vec<u8>>, pause: Duration) -> (SocketAddr, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let asked = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut bytes = [0; 4096];
        let n = stream.read(&mut bytes).unwrap();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                std::thread::sleep(pause);
            }
            if stream.write_all(part).is_err() {
                break;
            }
        }
        String::from_utf8_lossy(&bytes[..n]).into_owned()
    });
    (addr, asked)
}

#[test]
fn the_name_is_asked_at_the_given_address_only() {
    let (addr, asked) = server(
        vec![b"HTTP/1.1 302 Found\r\nLocation: /b\r\nContent-Length: 2\r\n\r\nok".to_vec()],
        Duration::ZERO,
    );
    // Nobody can look this name up.
    let target = parse_url("http://name.invalid:81/a?b=c").unwrap();
    let (status, headers, body) = exchange_at(addr, "GET", &target, &[], b"", &LIMITS).unwrap();
    assert_eq!((status, body.as_slice()), (302, &b"ok"[..]));
    assert!(headers.contains(&("Location".into(), "/b".into())));
    let asked = asked.join().unwrap();
    assert!(
        asked.starts_with("GET /a?b=c HTTP/1.1\r\nHost: name.invalid:81\r\n"),
        "{asked}"
    );
}

#[test]
fn too_many_bytes_too_much_time_and_a_huge_chunk_end_it() {
    let target = parse_url("http://name.invalid/").unwrap();
    let head = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
    let get = |parts, pause, limits: &ExchangeLimits| {
        let (addr, asked) = server(parts, pause);
        let got = exchange_at(addr, "GET", &target, &[], b"", limits);
        asked.join().unwrap();
        got
    };
    let small = get(
        vec![head.clone(), vec![b'x'; 9000]],
        Duration::ZERO,
        &LIMITS,
    );
    assert_eq!(small.unwrap().2.len(), 9000);
    let large = get(
        vec![head.clone(), vec![b'x'; 11_000]],
        Duration::ZERO,
        &LIMITS,
    );
    assert!(large.is_err());
    // A stream without an end: every read is in time, the whole is not.
    let begun = Instant::now();
    let mut drops = vec![head];
    drops.extend(vec![b"x".to_vec(); 40]);
    let short = ExchangeLimits {
        whole: Duration::from_secs(1),
        ..LIMITS
    };
    assert!(get(drops, Duration::from_millis(100), &short).is_err());
    assert!(begun.elapsed() < LIMITS.step);
    let chunk =
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nx".to_vec();
    assert!(get(vec![chunk], Duration::ZERO, &LIMITS).is_err());
}
