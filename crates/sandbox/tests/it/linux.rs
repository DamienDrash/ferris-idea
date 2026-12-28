//! SPEC-0347 AK-5: the Landlock sandbox on Linux (this module is compiled on Linux only). A launch
//! may be refused only where the launcher's real probe says the layers cannot give every
//! protection (behaviour 8d), and then with that reason; where the namespace path is offered, a
//! refusal fails the test.

use std::net::TcpListener;

use ferris_idea_sandbox::{SandboxError, layers, offered_by};

use super::child::{OutsideTerminal, policy, run};

#[test]
fn landlock_confines_writes_and_connections_or_refuses() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let out_dir = std::fs::canonicalize(outside.path()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let inside = work_dir.join("inside.txt");
    let escaped = out_dir.join("escaped.txt");
    let actions = vec![
        format!("write:{}", inside.display()),
        format!("write:{}", escaped.display()),
        format!("connect:{addr}"),
    ];
    let launcher = std::path::Path::new(env!("CARGO_BIN_EXE_ferris-idea-sandbox-launch"));
    let offered = offered_by(launcher).unwrap();
    let check = layers::check(offered, false, false);
    match run(policy(std::slice::from_ref(&work_dir), &[]), &actions) {
        Ok(r) => {
            assert!(check.is_ok(), "{check:?}");
            assert_eq!(r[&actions[0]], "ok", "{r:?}");
            assert!(r[&actions[1]].starts_with("denied"), "{r:?}");
            assert!(r[&actions[2]].starts_with("denied"), "{r:?}");
            assert!(inside.exists());
        }
        Err(SandboxError::Refused(m)) => {
            let Err(refusal) = check else {
                panic!("refused although the kernel offers every layer ({offered:?}): {m}");
            };
            assert!(m.contains("ferris-idea-sandbox: refused:"), "{m}");
            assert!(m.contains(&refusal.reason), "{m}");
            eprintln!("sandbox not available here, the launch was refused: {m}");
            assert!(!inside.exists());
        }
        Err(e) => panic!("{e}"),
    }
    assert!(!escaped.exists());
}

/// SPEC-0347 v3.14 AK-23: a made-up agent whose policy names its provider reaches the provider
/// through the allowlist proxy and nothing else: no other host, no address directly (IPv4, IPv6,
/// loopback of the machine), no datagram (name lookups), no redirect to a host that is not
/// listed, no listed name that leads to the machine. Without the namespaces layer it does not
/// start, with the reason of behaviour 8d.
#[test]
fn a_network_agent_reaches_only_its_provider() {
    use std::io::{Read, Write};
    use std::net::UdpSocket;

    use ferris_idea_sandbox::Policy;

    use super::PROVIDER_ANSWER;
    use super::child::{exe_dir, run_with_summary};

    let work = tempfile::tempdir().unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let provider = TcpListener::bind("127.0.0.1:0").unwrap();
    let provider_addr = provider.local_addr().unwrap();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    other.set_nonblocking(true).unwrap();
    let other_addr = other.local_addr().unwrap();
    let nameserver = UdpSocket::bind("127.0.0.1:0").unwrap();
    nameserver.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        for s in provider.incoming() {
            let Ok(mut s) = s else { continue };
            let mut request = [0u8; 512];
            let _ = s.read(&mut request);
            let _ = write!(
                s,
                "HTTP/1.0 302 Found\r\nLocation: http://{other_addr}/\r\n\r\n{PROVIDER_ANSWER}"
            );
        }
    });
    let reached = format!("ask:{provider_addr}");
    let mut actions = vec![reached.clone()];
    actions.extend([
        format!("follow:{provider_addr}"),
        format!("proxy:{other_addr}"),
        format!("proxy:localhost:{}", provider_addr.port()),
        "proxy:10.0.0.1:443".to_owned(),
        "proxy:169.254.169.254:80".to_owned(),
        "proxy:[::1]:443".to_owned(),
        format!("past:{other_addr}"),
        format!("connect:{provider_addr}"),
        format!("connect:{other_addr}"),
        "connect:192.0.2.1:443".to_owned(),
        "connect:[2001:db8::1]:443".to_owned(),
    ]);
    let sent = format!("datagram:{}", nameserver.local_addr().unwrap());
    let hosts = [
        provider_addr.to_string(),
        format!("localhost:{}", provider_addr.port()),
    ];
    let mut all = actions.clone();
    all.push(sent);
    let launcher = std::path::Path::new(env!("CARGO_BIN_EXE_ferris-idea-sandbox-launch"));
    let offered = offered_by(launcher).unwrap();
    // With `listen_loopback` Landlock restricts no TCP, so the network namespace holds alone.
    for listen_loopback in [false, true] {
        let check = layers::check(offered, true, listen_loopback);
        let policy = Policy {
            read: vec![exe_dir()],
            write: vec![work_dir.clone()],
            hosts: hosts.to_vec(),
            listen_loopback,
            ..Policy::default()
        }
        .validate(None)
        .unwrap();
        match run_with_summary(policy, &all) {
            Ok((r, summary)) => {
                assert!(check.is_ok(), "{check:?}");
                assert_eq!(r[&reached], "ok", "{r:?}");
                for a in &actions[1..] {
                    assert!(r[a].starts_with("denied"), "{a}: {r:?}");
                    // A refusal of the proxy, not a proxy that is not there.
                    if ["proxy", "follow", "past"].iter().any(|k| a.starts_with(k)) {
                        assert!(r[a].contains(" 403 "), "{a}: {r:?}");
                    }
                }
                let of = |allowed| {
                    summary
                        .decisions
                        .iter()
                        .filter(move |d| d.allowed == allowed)
                };
                assert!(
                    of(true).all(|d| d.destination == provider_addr.to_string()),
                    "{summary:?}"
                );
                assert_eq!((of(true).count(), of(false).count()), (2, 7), "{summary:?}");
            }
            Err(SandboxError::Refused(m)) => {
                let Err(refusal) = check else {
                    panic!("refused although the kernel offers every layer ({offered:?}): {m}");
                };
                assert!(m.contains(&refusal.reason), "{m}");
                eprintln!("namespaces layer not available here, the launch was refused: {m}");
            }
            Err(e) => panic!("{e}"),
        }
    }
    let not_reached = |e: std::io::Error| e.kind() == std::io::ErrorKind::WouldBlock;
    assert!(other.accept().is_err_and(not_reached));
    let mut b = [0u8; 16];
    assert!(nameserver.recv_from(&mut b).is_err_and(not_reached));
}

/// SPEC-0347 v3.14 AK-24: the launcher refuses hosts without the proxy's socket, the socket
/// without hosts, and a path that is no socket, before it asks the kernel for anything.
#[test]
fn the_launcher_needs_the_proxy_socket_exactly_with_hosts() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    std::fs::write(&file, "x").unwrap();
    let file = file.to_str().unwrap();
    for (policy, args, why) in [
        (
            r#"{"hosts":["a.example.com"]}"#,
            vec!["--probe"],
            "needs `--proxy",
        ),
        (
            "{}",
            vec!["--proxy", file, "--probe"],
            "only for a policy with hosts",
        ),
        (
            r#"{"hosts":["a.example.com"]}"#,
            vec!["--proxy", file, "--probe"],
            "not a Unix socket",
        ),
        (
            r#"{"hosts":["a.example.com"]}"#,
            vec!["--proxy"],
            "needs `--proxy",
        ),
    ] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_ferris-idea-sandbox-launch"))
            .arg(policy)
            .args(&args)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(125), "{args:?}: {said}");
        assert!(said.contains(why), "{args:?}: {said}");
    }
}

/// SPEC-0347 v3.5 AK-15: with `listen_loopback` the process listens on `127.0.0.1:0` of its
/// sandbox's own network namespace and connects to itself, while a listener of the machine on
/// `127.0.0.1` stays out of reach; without the key binding or connecting on `127.0.0.1` fails.
/// Where the launcher's probe says the namespaces layer is missing, the launch must be refused
/// naming the key (behaviour 8d).
#[test]
fn listen_loopback_listens_inside_the_sandbox_only() {
    use std::path::PathBuf;

    use ferris_idea_sandbox::Policy;

    use super::child::exe_dir;

    let work = tempfile::tempdir().unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let outside = TcpListener::bind("127.0.0.1:0").unwrap();
    let outside_addr = outside.local_addr().unwrap();
    let listening = Policy {
        read: vec![exe_dir()],
        write: vec![work_dir.clone()],
        listen_loopback: true,
        keychain: false,
        ..Policy::default()
    }
    .validate(std::env::var_os("HOME").map(PathBuf::from).as_deref())
    .unwrap();
    let actions = vec![
        "listen:127.0.0.1".to_owned(),
        format!("connect:{outside_addr}"),
    ];
    let launcher = std::path::Path::new(env!("CARGO_BIN_EXE_ferris-idea-sandbox-launch"));
    let offered = offered_by(launcher).unwrap();
    let check = layers::check(offered, false, true);
    match run(listening, &actions) {
        Ok(r) => {
            assert!(check.is_ok(), "{check:?}");
            assert_eq!(r[&actions[0]], "ok", "{r:?}");
            assert!(r[&actions[1]].starts_with("denied"), "{r:?}");
        }
        Err(SandboxError::Refused(m)) => {
            let Err(refusal) = check else {
                panic!("refused although the kernel offers every layer ({offered:?}): {m}");
            };
            assert!(m.contains("listen_loopback"), "{m}");
            assert!(m.contains(&refusal.reason), "{m}");
            eprintln!("namespaces layer not available here, the launch was refused: {m}");
        }
        Err(e) => panic!("{e}"),
    }

    let closed = policy(std::slice::from_ref(&work_dir), &[]);
    let actions = vec!["listen:127.0.0.1".to_owned()];
    match run(closed, &actions) {
        Ok(r) => assert!(r[&actions[0]].starts_with("denied"), "{r:?}"),
        Err(SandboxError::Refused(m)) => {
            assert!(layers::check(offered, false, false).is_err(), "{m}")
        }
        Err(e) => panic!("{e}"),
    }
}

/// SPEC-0347 v3.9 AK-20: with the namespaces layer `script` creates a new pseudo-terminal pair in
/// the sandbox's private `devpts` and runs `stty` and `tty` in it; a terminal created outside the
/// sandbox (standing in for one of the person's) and `/dev/tty` cannot be opened. With Landlock
/// alone the host's `/dev/pts` is shared, so no pseudo-terminal is allowed at all (behaviour 8h).
#[test]
fn new_pseudo_terminals_only_in_the_private_devpts() {
    let work = tempfile::tempdir().unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let outside = OutsideTerminal::new();
    assert!(outside.path.starts_with("/dev/pts/"), "{}", outside.path);
    std::fs::OpenOptions::new()
        .write(true)
        .open(&outside.path)
        .expect("the test opens the outside terminal");
    let actions = vec![
        format!("write:{}", outside.path),
        "write:/dev/tty".to_owned(),
        "pty:".to_owned(),
    ];
    let launcher = std::path::Path::new(env!("CARGO_BIN_EXE_ferris-idea-sandbox-launch"));
    let offered = offered_by(launcher).unwrap();
    match run(policy(std::slice::from_ref(&work_dir), &[]), &actions) {
        Ok(r) => {
            assert!(r[&actions[0]].starts_with("denied"), "{r:?}");
            assert!(r[&actions[1]].starts_with("denied"), "{r:?}");
            if offered.user_namespaces {
                assert_eq!(r[&actions[2]], "ok", "{offered:?} {r:?}");
            } else {
                assert!(r[&actions[2]].starts_with("denied"), "{offered:?} {r:?}");
            }
        }
        Err(SandboxError::Refused(m)) => {
            assert!(layers::check(offered, false, false).is_err(), "{m}");
            eprintln!("sandbox not available here, the launch was refused: {m}");
        }
        Err(e) => panic!("{e}"),
    }
}

/// SPEC-0347 v3.11 AK-22: with `connect_socket` a sandboxed process connects to the host's
/// socket, while it can neither remove nor bind that path nor reach another socket listening in
/// the same folder; without the key the host's socket is closed. Where neither the namespaces
/// layer nor Landlock ABI 9 applies, the seccomp filter allows no Unix socket, so the host's
/// socket stays closed too (behaviour 9d).
#[test]
fn connect_socket_reaches_only_the_host_socket_and_cannot_replace_it() {
    use std::os::unix::fs::FileTypeExt;
    use std::path::PathBuf;

    use ferris_idea_sandbox::Policy;

    use super::child::exe_dir;

    let work = tempfile::tempdir_in("/tmp").unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let host = tempfile::tempdir_in("/tmp").unwrap();
    let host_dir = std::fs::canonicalize(host.path()).unwrap();
    let socket = host_dir.join("h.sock");
    // A connection completes into the listener's backlog; nobody needs to accept it.
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let other = host_dir.join("o.sock");
    let _other = std::os::unix::net::UnixListener::bind(&other).unwrap();
    let with = |connect: Option<PathBuf>| {
        Policy {
            read: vec![exe_dir()],
            write: vec![work_dir.clone()],
            connect_socket: connect,
            ..Policy::default()
        }
        .validate(std::env::var_os("HOME").map(PathBuf::from).as_deref())
        .unwrap()
    };
    let actions = vec![
        format!("reach:{}", socket.display()),
        format!("reach:{}", other.display()),
        format!("unix:{}", socket.display()),
    ];
    let launcher = std::path::Path::new(env!("CARGO_BIN_EXE_ferris-idea-sandbox-launch"));
    let offered = offered_by(launcher).unwrap();
    let check = layers::check(offered, false, false);
    match run(with(Some(socket.clone())), &actions) {
        Ok(r) => {
            assert!(check.is_ok(), "{check:?}");
            if offered.user_namespaces || offered.landlock_abi >= 9 {
                assert_eq!(r[&actions[0]], "ok", "{r:?}");
            } else {
                assert!(r[&actions[0]].starts_with("denied"), "{r:?}");
            }
            assert!(r[&actions[1]].starts_with("denied"), "{r:?}");
            assert!(r[&actions[2]].starts_with("denied"), "{r:?}");
            let r = run(with(None), &actions[..1]).unwrap();
            assert!(r[&actions[0]].starts_with("denied"), "{r:?}");
        }
        Err(SandboxError::Refused(m)) => {
            let Err(refusal) = check else {
                panic!("refused although the kernel offers every layer ({offered:?}): {m}");
            };
            assert!(m.contains(&refusal.reason), "{m}");
            eprintln!("sandbox not available here, the launch was refused: {m}");
        }
        Err(e) => panic!("{e}"),
    }
    assert!(
        std::fs::metadata(&socket).unwrap().file_type().is_socket(),
        "the host's socket is still there"
    );
}
