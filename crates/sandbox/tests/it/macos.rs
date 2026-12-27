//! SPEC-0347 AK-4: the Seatbelt sandbox on macOS (this module is compiled on macOS only).

use std::net::TcpListener;

use std::path::{Path, PathBuf};

use ferris_idea_sandbox::Policy;

use super::child::{OutsideTerminal, exe_dir, policy, run};

#[test]
fn seatbelt_confines_writes_reads_and_connections() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let out_dir = std::fs::canonicalize(outside.path()).unwrap();
    let secret = out_dir.join("secret.txt");
    std::fs::write(&secret, "secret").unwrap();
    let allowed = TcpListener::bind("127.0.0.1:0").unwrap();
    let blocked = TcpListener::bind("127.0.0.1:0").unwrap();
    let (a, b) = (allowed.local_addr().unwrap(), blocked.local_addr().unwrap());
    let accept = |l: TcpListener| {
        std::thread::spawn(move || {
            for c in l.incoming().take(2) {
                drop(c);
            }
        })
    };
    let _ta = accept(allowed);
    let _tb = accept(blocked);

    let inside = work_dir.join("inside.txt");
    let escaped = out_dir.join("escaped.txt");
    let actions = vec![
        format!("write:{}", inside.display()),
        format!("write:{}", escaped.display()),
        format!("read:{}", secret.display()),
        format!("connect:{b}"),
        format!("proxy:{a}"),
        format!("proxy:{b}"),
    ];
    let p = policy(std::slice::from_ref(&work_dir), &[a.to_string()]);
    let r = run(p, &actions).expect("sandbox-exec is available on macOS");
    assert_eq!(r[&actions[0]], "ok", "{r:?}");
    assert!(r[&actions[1]].starts_with("denied"), "{r:?}");
    assert!(r[&actions[2]].starts_with("denied"), "{r:?}");
    assert!(r[&actions[3]].starts_with("denied"), "{r:?}");
    assert_eq!(r[&actions[4]], "ok", "{r:?}");
    assert!(r[&actions[5]].contains("403"), "{r:?}");
    assert!(inside.exists());
    assert!(!escaped.exists());

    // Without hosts there is no proxy and no network at all.
    let none = policy(std::slice::from_ref(&work_dir), &[]);
    let actions = vec![format!("connect:{a}")];
    let r = run(none, &actions).unwrap();
    assert!(r[&actions[0]].starts_with("denied"), "{r:?}");
}

/// SPEC-0347 v3.12 behaviour 5: the system's time zone data is readable and stays unwritable.
/// Claude Code ended at its first date without it (hand test 2026-12-23).
#[test]
fn time_zone_data_is_readable() {
    let work = tempfile::tempdir().unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let zone = std::fs::canonicalize("/usr/share/zoneinfo/UTC").unwrap();
    assert!(zone.starts_with("/private/var/db/timezone"), "{zone:?}");
    let actions = vec![
        "read:/usr/share/zoneinfo/UTC".to_owned(),
        format!("write:{}", zone.with_file_name("ferris").display()),
    ];
    let r = run(policy(std::slice::from_ref(&work_dir), &[]), &actions).unwrap();
    assert_eq!(r[&actions[0]], "ok", "{r:?}");
    assert!(r[&actions[1]].starts_with("denied"), "{r:?}");
}

/// SPEC-0347 v3.4 AK-13: with `listen_loopback` the process listens on `127.0.0.1:0` and `[::1]:0`
/// and connects to its own listener; without it binding fails. A connection to an address that is
/// not this machine's, a connection outward and UDP stay denied. Binding `0.0.0.0` is allowed too:
/// Seatbelt cannot narrow `bind` to loopback (behaviour 9a, residual risk R1), and this test notices
/// when a macOS release changes that.
#[test]
fn listen_loopback_lets_the_process_listen_and_connect_to_itself() {
    let work = tempfile::tempdir().unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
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
        "listen:::1".to_owned(),
        "connect:192.0.2.1:443".to_owned(),
        "udp:127.0.0.1".to_owned(),
        "listen:0.0.0.0".to_owned(),
    ];
    let r = run(listening, &actions).expect("sandbox-exec is available on macOS");
    assert_eq!(r[&actions[0]], "ok", "{r:?}");
    assert_eq!(r[&actions[1]], "ok", "{r:?}");
    assert!(r[&actions[2]].starts_with("denied"), "{r:?}");
    assert!(r[&actions[3]].starts_with("denied"), "{r:?}");
    assert_eq!(
        r[&actions[4]], "ok",
        "Seatbelt now refuses binding 0.0.0.0: narrow SPEC-0347 behaviour 9a and drop R1 ({r:?})"
    );

    let closed = policy(std::slice::from_ref(&work_dir), &[]);
    let actions = vec!["listen:127.0.0.1".to_owned()];
    let r = run(closed, &actions).unwrap();
    assert!(r[&actions[0]].starts_with("denied bind"), "{r:?}");
}

/// SPEC-0347 v3.10 AK-21: with `unix_socket` the process binds and connects to exactly that
/// socket below its write root; another socket in the same root, a socket another process
/// listens on outside the sandbox and a keychain file stay closed. Without the key the named
/// socket is closed too. The keychain file is a throwaway of this test, never the person's own.
#[test]
fn unix_socket_opens_exactly_one_socket_and_no_keychain() {
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let outside = tempfile::tempdir_in("/tmp").unwrap();
    let out_dir = std::fs::canonicalize(outside.path()).unwrap();
    let listened = out_dir.join("o.sock");
    let _listener = std::os::unix::net::UnixListener::bind(&listened).unwrap();
    let keychains = out_dir.join("Library/Keychains");
    std::fs::create_dir_all(&keychains).unwrap();
    let keychain = keychains.join("login.keychain-db");
    std::fs::write(&keychain, "not a keychain").unwrap();
    let own = work_dir.join("adapter.sock");
    let with = |socket: Option<PathBuf>| {
        Policy {
            read: vec![exe_dir()],
            write: vec![work_dir.clone()],
            unix_socket: socket,
            ..Policy::default()
        }
        .validate(std::env::var_os("HOME").map(PathBuf::from).as_deref())
        .unwrap()
    };
    let actions = vec![
        format!("unix:{}", own.display()),
        format!("unix:{}", work_dir.join("other.sock").display()),
        format!("reach:{}", listened.display()),
        format!("read:{}", keychain.display()),
    ];
    // The socket as the adapter names it, through the `/tmp` link, is the same one.
    let linked = Path::new("/tmp")
        .join(work.path().file_name().unwrap())
        .join("adapter.sock");
    let actions_linked = vec![format!("unix:{}", linked.display())];
    let r = run(with(Some(own.clone())), &actions).expect("sandbox-exec is available on macOS");
    assert_eq!(r[&actions[0]], "ok", "{r:?}");
    assert!(r[&actions[1]].starts_with("denied bind"), "{r:?}");
    assert!(r[&actions[2]].starts_with("denied connect"), "{r:?}");
    assert!(r[&actions[3]].starts_with("denied"), "{r:?}");
    let r = run(with(Some(linked.clone())), &actions_linked).unwrap();
    assert_eq!(r[&actions_linked[0]], "ok", "{r:?}");
    let r = run(with(None), &actions[..1]).unwrap();
    assert!(r[&actions[0]].starts_with("denied bind"), "{r:?}");
}

/// SPEC-0347 v3.11 AK-22: with `connect_socket` a sandboxed process connects to exactly the
/// host's socket, named directly or through the `/tmp` link, while it can neither remove nor bind
/// that path nor reach another socket listening in the same folder; without the key the host's
/// socket is closed too. The socket is still there afterwards.
#[test]
fn connect_socket_reaches_only_the_host_socket_and_cannot_replace_it() {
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
    let linked = Path::new("/tmp")
        .join(host.path().file_name().unwrap())
        .join("h.sock");
    let actions = vec![
        format!("reach:{}", socket.display()),
        format!("reach:{}", linked.display()),
        format!("reach:{}", other.display()),
        format!("unix:{}", socket.display()),
    ];
    let r = run(with(Some(socket.clone())), &actions).expect("sandbox-exec is available on macOS");
    assert_eq!(r[&actions[0]], "ok", "{r:?}");
    assert_eq!(r[&actions[1]], "ok", "{r:?}");
    assert!(r[&actions[2]].starts_with("denied connect"), "{r:?}");
    assert!(r[&actions[3]].starts_with("denied bind"), "{r:?}");
    use std::os::unix::fs::FileTypeExt;
    assert!(
        std::fs::metadata(&socket).unwrap().file_type().is_socket(),
        "the host's socket is still there"
    );
    let r = run(with(None), &actions[..1]).unwrap();
    assert!(r[&actions[0]].starts_with("denied connect"), "{r:?}");
}

/// SPEC-0347 v3.9 AK-20: inside the sandbox `script` creates a new pseudo-terminal pair and runs
/// `stty` and `tty` in it, while a terminal created outside the sandbox (standing in for one of
/// the person's) and `/dev/tty` cannot be opened, though the test itself can open that terminal.
#[test]
fn seatbelt_allows_new_pseudo_terminals_and_no_existing_one() {
    let work = tempfile::tempdir().unwrap();
    let work_dir = std::fs::canonicalize(work.path()).unwrap();
    let outside = OutsideTerminal::new();
    assert!(outside.path.starts_with("/dev/ttys"), "{}", outside.path);
    std::fs::OpenOptions::new()
        .write(true)
        .open(&outside.path)
        .expect("the test opens the outside terminal");
    let actions = vec![
        format!("write:{}", outside.path),
        "write:/dev/tty".to_owned(),
        "pty:".to_owned(),
    ];
    let r = run(policy(std::slice::from_ref(&work_dir), &[]), &actions)
        .expect("sandbox-exec is available on macOS");
    assert!(r[&actions[0]].starts_with("denied"), "{r:?}");
    assert!(r[&actions[1]].starts_with("denied"), "{r:?}");
    assert_eq!(r[&actions[2]], "ok", "{r:?}");
}

/// A throwaway keychain file below a throwaway home folder, removed with the value, and the
/// person's keychain search list as it was before: tests never read or create items of the
/// person's own keychains. Its name is not `login.keychain-db`, which `security` takes for the
/// person's own login keychain whatever the folder.
struct ThrowawayKeychain(PathBuf, String);

impl Drop for ThrowawayKeychain {
    fn drop(&mut self) {
        let _ = security(&["delete-keychain", &self.0.to_string_lossy()]);
        let list = search_list();
        if list != self.1 {
            let mut args = vec!["list-keychains", "-d", "user", "-s"];
            let before: Vec<String> = self
                .1
                .lines()
                .map(|l| l.trim().trim_matches('"').to_owned())
                .filter(|l| !l.is_empty())
                .collect();
            args.extend(before.iter().map(String::as_str));
            let _ = security(&args);
        }
    }
}

fn search_list() -> String {
    std::process::Command::new("/usr/bin/security")
        .args(["list-keychains", "-d", "user"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn security(args: &[&str]) -> bool {
    std::process::Command::new("/usr/bin/security")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// SPEC-0347 v3.7 AK-18: with `keychain` a sandboxed `/usr/bin/security` finds an item of a
/// keychain file in the given home folder's `Library/Keychains` and adds one; without the key it
/// does neither.
/// The keychain is a throwaway file of this test, never the person's own.
#[test]
fn keychain_lets_security_use_the_login_keychain_only_with_the_key() {
    let tmp = tempfile::tempdir().unwrap();
    let home = std::fs::canonicalize(tmp.path()).unwrap().join("home");
    let dir = home.join("Library/Keychains");
    std::fs::create_dir_all(&dir).unwrap();
    let kc = dir.join("ferris-idea-test.keychain-db");
    let path = kc.to_string_lossy().into_owned();
    let pass = "ferris-idea-throwaway";
    let before = search_list();
    let _guard = ThrowawayKeychain(kc.clone(), before.clone());
    assert!(security(&["create-keychain", "-p", pass, &path]));
    assert!(security(&["unlock-keychain", "-p", pass, &path]));
    assert!(security(&["set-keychain-settings", &path]));
    assert!(security(&[
        "add-generic-password",
        "-a",
        "ferris",
        "-s",
        "ferris-idea-sandbox-test",
        "-w",
        "not-a-secret",
        &path,
    ]));
    let sandboxed = |keychain: bool, args: &[&str]| {
        let p = Policy {
            keychain,
            ..Policy::default()
        }
        .validate(Some(&home))
        .unwrap();
        let mut c = ferris_idea_sandbox::SandboxCommand::new(p, "/usr/bin/security")
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("sandbox-exec is available on macOS");
        c.child.wait().unwrap().success()
    };
    let find = [
        "find-generic-password",
        "-s",
        "ferris-idea-sandbox-test",
        &path,
    ];
    assert!(
        !sandboxed(false, &find),
        "without the key the keychain is closed"
    );
    assert!(sandboxed(true, &find), "with the key the item is found");
    let add = [
        "add-generic-password",
        "-a",
        "ferris",
        "-s",
        "ferris-idea-sandbox-added",
        "-w",
        "not-a-secret",
        &path,
    ];
    assert!(!sandboxed(false, &add));
    assert!(sandboxed(true, &add), "with the key an item is added");
    assert!(security(&[
        "find-generic-password",
        "-s",
        "ferris-idea-sandbox-added",
        &path
    ]));
}
