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
        "proxy" => {
            let url = std::env::var("HTTPS_PROXY").map_err(|_| "no HTTPS_PROXY")?;
            let addr = url.trim_start_matches("http://");
            let mut s = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
            s.set_read_timeout(Some(Duration::from_secs(5))).ok();
            write!(s, "CONNECT {arg} HTTP/1.1\r\nHost: {arg}\r\n\r\n")
                .map_err(|e| e.to_string())?;
            let mut buf = [0u8; 256];
            let n = s.read(&mut buf).map_err(|e| e.to_string())?;
            let line = String::from_utf8_lossy(&buf[..n])
                .lines()
                .next()
                .unwrap_or_default()
                .to_string();
            if line.contains(" 200 ") {
                Ok(())
            } else {
                Err(line)
            }
        }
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
