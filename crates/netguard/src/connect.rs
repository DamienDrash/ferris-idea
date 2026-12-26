//! One connection to a port of the workspace, carried over the standard input and output of a
//! program in the gateway's container (`SPEC-0387` behaviour 39): `gateway --within <range> --to
//! <address> --connect <port>`. Nothing listens and nothing is mounted; the server has the engine run
//! this program once for each connection of a preview, for a port that is registered.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::time::Duration;

use crate::gateway::parse_subnet;
use crate::proxy::CONNECT_TIMEOUT;

/// What the program writes once the connection exists, before the application's first byte.
pub const CONNECTED: &[u8] = b"connected\n";
/// How long the application may still send after the program's input ended.
pub const AFTER_INPUT: Duration = Duration::from_secs(10);
/// Most connections into one workspace at once: each is a program in its gateway's container and
/// counts against the processes the tunnels need.
pub const MOST: usize = 64;

/// The arguments after the image's entrypoint that connect to `port` at `to`, the workspace's
/// address in the private network `subnet`.
pub fn command(subnet: &str, to: Ipv4Addr, port: u16) -> Vec<String> {
    let (to, port) = (to.to_string(), port.to_string());
    [
        "gateway",
        "--within",
        subnet,
        "--to",
        &to,
        "--connect",
        &port,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Where a connection may go: `port` at `to`, when that is another member's address in `subnet`, so
/// neither the gateway itself (`own`) nor anything outside the private network.
pub(crate) fn target(
    subnet: &str,
    own: IpAddr,
    to: &str,
    port: &str,
) -> Result<SocketAddr, String> {
    let (base, mask) =
        parse_subnet(subnet).ok_or_else(|| format!("{subnet:?} is no private IPv4 range"))?;
    let member = |a: &Ipv4Addr| {
        let n = u32::from(*a);
        n & mask == u32::from(base) && n & !mask != 0 && n | mask != u32::MAX && own != *a
    };
    let to: Ipv4Addr = to
        .parse()
        .ok()
        .filter(member)
        .ok_or_else(|| format!("{to:?} is no other member of {subnet}"))?;
    match port.parse::<u16>() {
        Ok(port @ 1..) => Ok((to, port).into()),
        _ => Err(format!("{port:?} is no port")),
    }
}

/// Copies until `from` ends or `to` takes no more, each piece at once.
fn copy(from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
    let mut buf = [0u8; 16 * 1024];
    loop {
        match from.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                to.write_all(&buf[..n])?;
                to.flush()?;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Connects to `target` and carries the bytes until the application ends the connection, or until
/// `after` when `input` ended before. Nothing is written to `output` while there is no connection.
pub(crate) fn carry(
    target: SocketAddr,
    mut input: impl Read + Send + 'static,
    output: &mut impl Write,
    after: Duration,
) -> Result<(), String> {
    let failed = |e: io::Error| format!("{target}: {e}");
    let mut app = TcpStream::connect_timeout(&target, CONNECT_TIMEOUT).map_err(failed)?;
    let _ = app.set_nodelay(true);
    let mut up = app.try_clone().map_err(failed)?;
    output
        .write_all(CONNECTED)
        .and_then(|()| output.flush())
        .map_err(failed)?;
    std::thread::spawn(move || {
        let _ = copy(&mut input, &mut up);
        let _ = up.shutdown(Shutdown::Write);
        std::thread::sleep(after);
        let _ = up.shutdown(Shutdown::Both);
    });
    let done = copy(&mut app, output);
    let _ = app.shutdown(Shutdown::Both);
    done.map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    /// A pipe's reading end that waits until the other end is dropped.
    struct Waiting(std::sync::mpsc::Receiver<Vec<u8>>);
    impl Read for Waiting {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let Ok(bytes) = self.0.recv() else {
                return Ok(0);
            };
            buf[..bytes.len()].copy_from_slice(&bytes);
            Ok(bytes.len())
        }
    }

    /// SPEC-0387 behaviour 39: only another member of the private network, whoever asks.
    #[test]
    fn a_connection_goes_to_another_member_of_the_private_network_only() {
        let own: IpAddr = "172.20.0.2".parse().unwrap();
        let ask = |to: &str, port: &str| target("172.20.0.0/16", own, to, port);
        assert_eq!(
            ask("172.20.0.3", "3000"),
            Ok("172.20.0.3:3000".parse().unwrap())
        );
        for (to, port) in [
            ("172.20.0.2", "3128"),
            ("172.20.0.0", "80"),
            ("172.20.255.255", "80"),
            ("172.21.0.3", "80"),
            ("127.0.0.1", "3128"),
            ("169.254.169.254", "80"),
            ("0.0.0.0", "80"),
            ("::ffff:172.20.0.3", "80"),
            ("metadata", "80"),
            ("172.20.0.3", "0"),
            ("172.20.0.3", "65536"),
        ] {
            assert!(ask(to, port).is_err(), "{to} {port}");
        }
        assert!(target("8.8.8.0/24", own, "8.8.8.8", "53").is_err());
        assert_eq!(
            command("172.20.0.0/16", Ipv4Addr::new(172, 20, 0, 3), 3000).join(" "),
            "gateway --within 172.20.0.0/16 --to 172.20.0.3 --connect 3000"
        );
    }

    #[test]
    fn bytes_go_both_ways_after_the_line_that_says_so() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let app = std::thread::spawn(move || {
            let (mut c, _) = listener.accept().unwrap();
            let mut asked = Vec::new();
            // It answers only after the input's end, which therefore has to arrive.
            c.read_to_end(&mut asked).unwrap();
            c.write_all(b"\0answer").unwrap();
            asked
        });
        let mut out = Vec::new();
        carry(addr, &b"ask\xff"[..], &mut out, AFTER_INPUT).unwrap();
        assert_eq!(app.join().unwrap(), b"ask\xff");
        assert_eq!(out, [CONNECTED, b"\0answer"].concat());
    }

    /// Without a connection there is no line, and with one nothing stays behind for ever.
    #[test]
    fn a_connection_that_is_not_there_or_not_used_any_more_ends() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        // The application never ends by itself; the input does.
        let app = std::thread::spawn(move || {
            let (c, _) = listener.accept().unwrap();
            (c, listener)
        });
        let (input, waiting) = std::sync::mpsc::channel();
        input.send(b"x".to_vec()).unwrap();
        let after = Duration::from_millis(200);
        let ending = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(input);
        });
        let (began, mut out) = (Instant::now(), Vec::new());
        carry(addr, Waiting(waiting), &mut out, after).unwrap();
        assert!(
            began.elapsed() >= Duration::from_millis(450),
            "it ended too soon"
        );
        assert_eq!(out, CONNECTED);
        ending.join().unwrap();
        drop(app.join().unwrap());

        let mut out = Vec::new();
        assert!(carry(addr, io::empty(), &mut out, after).is_err());
        assert!(out.is_empty());
    }
}
