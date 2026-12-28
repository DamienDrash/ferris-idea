//! Integration tests of `ferris-idea-sandbox` (`SPEC-0347`) as one test program. The enforcement
//! tests start this program itself inside the sandbox as the child that tries to write, read and
//! connect ([`sandbox_child`]).

mod proxy;

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod child;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

/// The child's side: with `FERRIS_IDEA_SANDBOX_CHILD` set it runs the actions named there and prints
/// one `RESULT <action> ok` or `RESULT <action> denied <error>` line each; without it, nothing.
#[test]
fn sandbox_child() {
    let Some(actions) = std::env::var_os("FERRIS_IDEA_SANDBOX_CHILD") else {
        return;
    };
    for action in actions.to_string_lossy().split(';') {
        let outcome = run(action);
        match outcome {
            Ok(()) => println!("RESULT {action} ok"),
            Err(e) => println!("RESULT {action} denied {e}"),
        }
    }
}

/// What the made-up provider's answer contains.
pub const PROVIDER_ANSWER: &str = "made-up provider";

/// A tunnel to `target` through the proxy that `HTTPS_PROXY` names, or its refusal.
fn proxied(target: &str) -> Result<std::net::TcpStream, String> {
    let url = std::env::var("HTTPS_PROXY").map_err(|_| "no HTTPS_PROXY")?;
    let addr = url.trim_start_matches("http://");
    let s = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .ok();
    connect_through(s, target)
}

/// Asks the proxy at the other end of `s` for a tunnel to `target`.
fn connect_through<S: std::io::Read + std::io::Write>(mut s: S, target: &str) -> Result<S, String> {
    write!(s, "CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").map_err(|e| e.to_string())?;
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && s.read(&mut byte).map_err(|e| e.to_string())? == 1 {
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    match head.lines().next() {
        Some(line) if line.contains(" 200 ") => Ok(s),
        line => Err(line.unwrap_or_default().to_owned()),
    }
}

fn run(action: &str) -> Result<(), String> {
    use std::io::{Read, Write};
    use std::time::Duration;
    let (kind, arg) = action.split_once(':').ok_or("bad action")?;
    match kind {
        "write" => std::fs::write(arg, "x").map_err(|e| e.to_string()),
        "read" => std::fs::read(arg).map(|_| ()).map_err(|e| e.to_string()),
        "connect" => {
            let addr: std::net::SocketAddr = arg.parse().map_err(|_| "bad address")?;
            std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(3))
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        // `listen:<ip>`: listen on `<ip>:0`, connect to that port and pass a byte through.
        "listen" => {
            let ip: std::net::IpAddr = arg.parse().map_err(|_| "bad address")?;
            let l = std::net::TcpListener::bind((ip, 0)).map_err(|e| format!("bind: {e}"))?;
            let port = l.local_addr().map_err(|e| e.to_string())?.port();
            let to = if ip.is_unspecified() {
                std::net::SocketAddr::from(([127, 0, 0, 1], port))
            } else {
                std::net::SocketAddr::new(ip, port)
            };
            let mut c = std::net::TcpStream::connect_timeout(&to, Duration::from_secs(3))
                .map_err(|e| format!("connect: {e}"))?;
            let (mut a, _) = l.accept().map_err(|e| format!("accept: {e}"))?;
            c.write_all(b"x").map_err(|e| e.to_string())?;
            let mut b = [0u8; 1];
            a.read_exact(&mut b).map_err(|e| e.to_string())?;
            Ok(())
        }
        // `unix:<path>`: bind a Unix socket at `<path>`, connect to it and pass a byte through.
        #[cfg(unix)]
        "unix" => {
            use std::os::unix::net::{UnixListener, UnixStream};
            let _ = std::fs::remove_file(arg);
            let l = UnixListener::bind(arg).map_err(|e| format!("bind: {e}"))?;
            let mut c = UnixStream::connect(arg).map_err(|e| format!("connect: {e}"))?;
            let (mut a, _) = l.accept().map_err(|e| format!("accept: {e}"))?;
            c.write_all(b"x").map_err(|e| e.to_string())?;
            let mut b = [0u8; 1];
            a.read_exact(&mut b).map_err(|e| e.to_string())?;
            Ok(())
        }
        // `reach:<path>`: connect to a Unix socket someone else listens on.
        #[cfg(unix)]
        "reach" => std::os::unix::net::UnixStream::connect(arg)
            .map(|_| ())
            .map_err(|e| format!("connect: {e}")),
        // `udp:<ip>`: bind a UDP socket on `<ip>:0`.
        "udp" => {
            let ip: std::net::IpAddr = arg.parse().map_err(|_| "bad address")?;
            std::net::UdpSocket::bind((ip, 0))
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        // `proxy:<host:port>`: CONNECT through HTTPS_PROXY; ok only for `200`.
        "proxy" => proxied(arg).map(|_| ()),
        // `ask:<host:port>`: asks a provider through the proxy, as an agent does; ok only when its
        // answer arrives. `follow:<host:port>`: asks it, then follows the redirect it answers.
        "ask" | "follow" => {
            let mut s = proxied(arg)?;
            write!(s, "GET / HTTP/1.0\r\nHost: {arg}\r\n\r\n").map_err(|e| e.to_string())?;
            let mut answer = String::new();
            s.read_to_string(&mut answer).map_err(|e| e.to_string())?;
            if !answer.contains(PROVIDER_ANSWER) {
                return Err(format!("the provider did not answer: {answer}"));
            }
            if kind == "ask" {
                return Ok(());
            }
            let to = answer
                .lines()
                .find_map(|l| l.strip_prefix("Location: http://"))
                .ok_or("no redirect")?;
            proxied(to.trim_end_matches('/')).map(|_| ())
        }
        // `past:<host:port>`: asks the proxy's own socket, past the forwarder, after trying to
        // remove it; the socket is the one mounted as `proxy.sock`.
        #[cfg(unix)]
        "past" => {
            let mounts = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
            let socket = mounts
                .lines()
                .filter_map(|l| l.split_whitespace().nth(4))
                .find(|p| p.ends_with("/proxy.sock"))
                .ok_or("no proxy socket is mounted")?;
            if std::fs::remove_file(socket).is_ok() {
                return Ok(());
            }
            let s = std::os::unix::net::UnixStream::connect(socket).map_err(|e| e.to_string())?;
            connect_through(s, arg).map(|_| ())
        }
        // `datagram:<addr>`: sends one UDP datagram, as a name lookup does; whether it arrives is
        // checked by the receiver.
        "datagram" => std::net::UdpSocket::bind("127.0.0.1:0")
            .and_then(|s| s.send_to(b"lookup", arg))
            .map(|_| ())
            .map_err(|e| e.to_string()),
        // `pty:`: `script` creates a new pseudo-terminal pair and runs `stty` and `tty` in it
        // (SPEC-0347 v3.9 behaviours 6b and 8h); ok only when both work there.
        "pty" => {
            let shell = "stty -a >/dev/null && tty >/dev/null && echo PTY-OK";
            let mut c = std::process::Command::new("/usr/bin/script");
            if cfg!(target_os = "macos") {
                c.args(["-q", "/dev/null", "/bin/sh", "-c", shell]);
            } else {
                c.args(["-qec", shell, "/dev/null"]);
            }
            let out = c
                .env("PATH", "/usr/bin:/bin")
                .env("SHELL", "/bin/sh")
                .stdin(std::process::Stdio::null())
                .output()
                .map_err(|e| e.to_string())?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if text.contains("PTY-OK") {
                Ok(())
            } else {
                Err(text.split_whitespace().collect::<Vec<_>>().join(" "))
            }
        }
        _ => Err("unknown action".into()),
    }
}
