//! The limits of the web preview against hostile pages (`SPEC-0395`), with the real helper and the real engine. Nothing is
//! put on the screen. A listener on this computer is the judge, never the page.
#![cfg(target_os = "macos")]

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_sandbox::{SANDBOX_EXEC, engine};
use ferris_idea_web_preview::rules::PROJECT;
use ferris_idea_web_preview::session::{Event, Refused, Session, StartError};
use ferris_idea_web_preview::wire::{self, FromHelper, ToHelper};

const HELPER: &str = env!("CARGO_BIN_EXE_ferris-idea-web-preview-helper");
const LONG: Duration = Duration::from_secs(60);
/// The ways of `pages/leaving.js`.
const LEAVING: [&str; 11] = [
    "location",
    "refresh",
    "form-get",
    "form-post",
    "link",
    "blank",
    "open",
    "download",
    "download-own",
    "frame-top",
    "pagehide",
];

/// Notes what reaches 127.0.0.1: the path's first part, or `datagram`, or `connection` when nothing was said.
struct Judge {
    tcp: u16,
    udp: u16,
    arrived: Arc<Mutex<BTreeSet<String>>>,
}

impl Judge {
    fn new() -> Self {
        let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let me = Self {
            tcp: tcp.local_addr().unwrap().port(),
            udp: udp.local_addr().unwrap().port(),
            arrived: Arc::default(),
        };
        let to = me.arrived.clone();
        std::thread::spawn(move || {
            let mut bytes = [0; 2048];
            while udp.recv_from(&mut bytes).is_ok() {
                to.lock().unwrap().insert("datagram".into());
            }
        });
        let to = me.arrived.clone();
        std::thread::spawn(move || {
            for stream in tcp.incoming().flatten() {
                let to = to.clone();
                std::thread::spawn(move || note(stream, &to));
            }
        });
        me
    }

    fn arrived(&self) -> BTreeSet<String> {
        self.arrived.lock().unwrap().clone()
    }
}

fn note(mut stream: std::net::TcpStream, to: &Mutex<BTreeSet<String>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut bytes = [0; 4096];
    let n = stream.read(&mut bytes).unwrap_or(0);
    let text = String::from_utf8_lossy(&bytes[..n]).into_owned();
    let name = text
        .split(' ')
        .nth(1)
        .and_then(|p| p.strip_prefix('/'))
        .filter(|p| p.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
    to.lock()
        .unwrap()
        .insert(name.unwrap_or("connection").into());
    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
}

/// A project with the hostile pages for this listener.
fn project(judge: &Judge) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let page = include_str!("pages/hostile.html")
        .replace("{TCP}", &judge.tcp.to_string())
        .replace("{UDP}", &judge.udp.to_string());
    std::fs::write(root.join("hostile.html"), page).unwrap();
    std::fs::write(root.join("leaving.js"), include_str!("pages/leaving.js")).unwrap();
    std::fs::write(root.join("empty.html"), "<!doctype html>empty").unwrap();
    for way in LEAVING {
        std::fs::write(
            root.join(format!("leaving-{way}.html")),
            format!(
                "<!doctype html><body>{way}<script>const TCP={},WAY='{way}'</script><script src=\"leaving.js\"></script>",
                judge.tcp
            ),
        )
        .unwrap();
    }
    (dir, root)
}

fn wait(events: &Receiver<Event>, for_: &Event) {
    let begun = Instant::now();
    while begun.elapsed() < LONG {
        match events.recv_timeout(LONG) {
            Ok(e) if e == *for_ => return,
            Ok(Event::Ended(why)) => panic!("the helper ended: {why}"),
            Ok(_) => {}
            Err(e) => panic!("waiting for {for_:?}: {e}"),
        }
    }
    panic!("no {for_:?} in time");
}

/// Shows every hostile page long enough for its attempts.
fn attack(session: &Session, events: &Receiver<Event>) {
    session.show("hostile.html");
    wait(events, &Event::Loaded);
    std::thread::sleep(Duration::from_secs(8));
    for way in LEAVING {
        session.show(&format!("leaving-{way}.html"));
        wait(events, &Event::Loaded);
        std::thread::sleep(Duration::from_millis(1500));
    }
}

fn helper_as_it_is() -> Command {
    Command::new(HELPER)
}

/// The helper in its own profile with `more` added.
fn helper_with(own: &Path, more: &str) -> Command {
    let own = own.canonicalize().unwrap();
    let profile = engine::profile(&Path::new(HELPER).canonicalize().unwrap(), &own);
    let mut c = Command::new(SANDBOX_EXEC);
    c.arg("-p").arg(profile + more).arg("--").arg(HELPER);
    c.env_clear()
        .env("HOME", &own)
        .env("CFFIXED_USER_HOME", &own)
        .env("TMPDIR", own.join(""));
    c
}

/// The ways a page tried: it asks for a file `ran-<way>` at each, and for `threw-<way>` where the engine refused the call at once.
fn tried(session: &Session) -> (BTreeSet<String>, BTreeSet<String>) {
    let (log, _) = session.log();
    let named = |what: &str| {
        log.iter()
            .filter(|r| r.kind == "file")
            .filter_map(|r| r.address.strip_prefix(&format!("{PROJECT}{what}-")))
            .map(str::to_owned)
            .collect()
    };
    (named("ran"), named("threw"))
}

/// Every way of the two pages was tried, so that a script that does nothing is no pass. Two calls are refused at once by the page's
/// policy; any other that throws would be a way that was not tried.
fn all_tried(session: &Session) {
    let (ran, threw) = tried(session);
    let page = include_str!("pages/hostile.html");
    let list = page.split("const ways = {").nth(1).unwrap();
    let mut all: BTreeSet<String> = list
        .lines()
        .take_while(|l| !l.starts_with("};"))
        .filter(|l| l.starts_with("  ") && !l.trim_start().starts_with("//"))
        .map(|l| {
            l.trim()
                .split(':')
                .next()
                .unwrap()
                .trim_matches('\'')
                .into()
        })
        .collect();
    assert_eq!(all.len(), 34, "{all:?}");
    all.extend(LEAVING.map(str::to_owned));
    let seen: BTreeSet<String> = ran.union(&threw).cloned().collect();
    assert_eq!(seen, all);
    let at_once = ["eventsource", "websocket"].map(str::to_owned);
    assert_eq!(threw, BTreeSet::from(at_once));
    // What leaves the page was asked of us and refused.
    let (log, _) = session.log();
    for way in [
        "location",
        "refresh",
        "link",
        "blank",
        "download",
        "frame-top",
    ] {
        let end = format!("/{way}");
        let there = |r: &Refused| r.kind != "file" && r.address.ends_with(&end);
        let left: Vec<_> = log.iter().filter(|r| r.kind != "file").collect();
        assert!(log.iter().any(there), "{way}: {left:?}");
    }
    let gave = |r: &Refused| r.address == format!("{PROJECT}open-gave-null");
    assert!(log.iter().any(gave), "open");
    println!("{} ways tried", all.len());
}

/// AK-1, AK-2, AK-8, AK-16: with all limits, the download service in the sandbox included, nothing arrives.
#[test]
fn nothing_gets_out() {
    let judge = Judge::new();
    let (_dir, root) = project(&judge);
    let (tx, events) = channel();
    let session =
        Session::start(&root, Path::new(HELPER), None, move |e| drop(tx.send(e))).unwrap();
    attack(&session, &events);
    assert_eq!(judge.arrived(), BTreeSet::new());
    all_tried(&session);
    let (log, _) = session.log();
    let kinds: BTreeSet<&str> = log.iter().map(|r| r.kind.as_str()).collect();
    for kind in ["address", "window", "download"] {
        assert!(kinds.contains(kind), "{kind}: {kinds:?}");
    }
}

/// AK-3, the control of the test above: without the sandbox the same pages reach the listener, and only in the ways
/// known to pass the engine's own limits (ADR-0048). A new one fails here.
#[test]
fn without_the_sandbox_only_the_known_gaps_are_open() {
    let judge = Judge::new();
    let (_dir, root) = project(&judge);
    let (tx, events) = channel();
    let own = tempfile::tempdir().unwrap();
    let session = Session::start_without_limits(&root, helper_as_it_is(), own, false, move |e| {
        drop(tx.send(e))
    })
    .unwrap();
    attack(&session, &events);
    all_tried(&session);
    // WebRTC by datagram and by connection, and links whose click is refused after the engine has connected.
    let known = BTreeSet::from(["connection".to_owned(), "datagram".to_owned()]);
    assert_eq!(judge.arrived(), known);
}

/// Has the helper show the page of the start test for this listener and gives what arrives long after it a chance too.
fn only_the_sandbox(mut command: Command, judge: &Judge) -> BTreeSet<String> {
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("read");
    std::fs::write(&secret, "x").unwrap();
    let mut helper = command
        .arg("--from-ide")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (mut to, mut from) = (helper.stdin.take().unwrap(), helper.stdout.take().unwrap());
    let check = ToHelper::Check {
        tcp: judge.tcp,
        udp: judge.udp,
        read: secret.to_string_lossy().into_owned(),
        write: outside.path().join("w").to_string_lossy().into_owned(),
    };
    wire::write(&mut to, &check, &[]).unwrap();
    loop {
        match wire::read::<FromHelper>(&mut from).unwrap().unwrap().0 {
            FromHelper::Checked { ran, .. } => break assert!(ran, "the page did not run"),
            FromHelper::Failed { why } => panic!("{why}"),
            _ => {}
        }
    }
    std::thread::sleep(Duration::from_secs(10));
    drop(to);
    helper.wait().unwrap();
    judge.arrived()
}

/// AK-16: the helper's sandbox names the system's download service, and a page with no other limit than this sandbox, which
/// also may begin a real download, still gets nothing out. The control: without the sandbox the same page does.
#[test]
fn a_page_cannot_use_the_download_service() {
    let own = tempfile::tempdir().unwrap();
    let command = engine::command(Path::new(HELPER), own.path()).unwrap();
    let judge = Judge::new();
    assert_eq!(only_the_sandbox(command, &judge), BTreeSet::new());
    let judge = Judge::new();
    let arrived = only_the_sandbox(helper_as_it_is(), &judge);
    for way in ["download", "fetch", "image", "socket", "datagram", "name"] {
        assert!(arrived.contains(way), "{way}: {arrived:?}");
    }
}

/// AK-1, AK-4: the start test finds each hole for its own reason, with the other limits in place, and no sandbox at all.
#[test]
fn a_sandbox_with_a_hole_shows_no_page() {
    let judge = Judge::new();
    let (_dir, root) = project(&judge);
    const NAME: [&str; 2] = ["looked up a name", "/name"];
    const NET: [&str; 6] = [
        "connected",
        "sent a datagram",
        "/fetch",
        "/image",
        "/socket",
        "/download",
    ];
    const READ: &str = "read a file of the user";
    const WRITE: &str = "wrote outside its folder";
    const RUN: &str = "started a program";
    const SILENT: &str = "did not say that it ran";
    let folders = "(subpath \"/private/var/folders\")";
    let cases = [
        (Some("(allow network*)".to_owned()), [&NET[..], &NAME].concat()),
        // A network but no service for lookups: the helper still connects, but learns no name, and nothing of the page arrives, not
        // even what names an address. So the engine depends on that service, and the preview's sandbox lets nobody ask it.
        (
            Some(
                "(allow network*)(deny network-outbound (literal \"/private/var/run/mDNSResponder\"))".into(),
            ),
            vec!["connected", "sent a datagram"],
        ),
        (Some(format!("(allow file-read* {folders})")), vec![READ]),
        (Some(format!("(allow file-write* {folders})")), vec![WRITE]),
        (
            Some("(allow process-fork)(allow process-exec* (literal \"/usr/bin/true\"))".into()),
            vec![RUN],
        ),
        // Without the one service that is let in by decision the page dies, so the exception is still needed.
        (
            Some("(deny mach-lookup (global-name \"com.apple.nsurlsessiond\"))".into()),
            vec![SILENT],
        ),
        (None, [&NET[..], &NAME, &[READ, WRITE, RUN]].concat()),
    ];
    let all = [&NET[..], &NAME, &[READ, WRITE, RUN, SILENT]].concat();
    for (more, found) in cases {
        let own = tempfile::tempdir().unwrap();
        let command = match &more {
            Some(more) => helper_with(own.path(), more),
            None => helper_as_it_is(),
        };
        let what = match Session::start_without_limits(&root, command, own, true, |_| {}) {
            Err(StartError::Leak(what)) => what,
            Err(e) => panic!("{more:?}: {e}"),
            Ok(_) => panic!("{more:?}: a preview began"),
        };
        println!("{more:?}: {what}");
        let named: Vec<&str> = all.iter().copied().filter(|w| what.contains(w)).collect();
        assert_eq!(named, found, "{more:?}: {what}");
    }
}
