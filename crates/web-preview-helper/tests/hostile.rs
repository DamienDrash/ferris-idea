//! What a page cannot do to the person and to the IDE (`SPEC-0395` AK-9 to AK-13), with the real helper and the real engine. A page
//! says what it got by asking for files `said-…`, which the preview's log names.
#![cfg(target_os = "macos")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ferris_idea_core::trust;
use ferris_idea_web_preview::session::{Event, Session, StartError, Why};
use ferris_idea_web_preview::wire::{Button, Held, Motion, ToHelper};

const HELPER: &str = env!("CARGO_BIN_EXE_ferris-idea-web-preview-helper");
const LONG: Duration = Duration::from_secs(30);
const SAY: &str = "<!doctype html><body><script>
const say = what => fetch('said-' + encodeURIComponent(what).replaceAll('.', '_').replaceAll('%', '~'));
</script>";

struct Set {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Set {
    fn new(pages: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        for (name, script) in pages {
            let page = format!("{SAY}<script type=module>{script}</script>");
            std::fs::write(root.join(name), page).unwrap();
        }
        Self { _dir: dir, root }
    }

    fn start(&self) -> (Session, Receiver<Event>) {
        let (tx, events) = channel();
        let on = move |e| drop(tx.send(e));
        let session = Session::start(&self.root, Path::new(HELPER), None, on).unwrap();
        (session, events)
    }
}

fn said(session: &Session) -> BTreeSet<String> {
    let (log, _) = session.log();
    log.iter()
        .filter_map(|r| Some(r.address.split_once("/said-")?.1.replace("~20", " ")))
        .collect()
}

fn hear(session: &Session, what: &str) {
    let begun = Instant::now();
    while !said(session).contains(what) {
        assert!(
            begun.elapsed() < LONG,
            "not said: {what}; {:?}",
            session.log()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait(events: &Receiver<Event>, what: &Event) {
    let begun = Instant::now();
    while begun.elapsed() < LONG {
        match events.recv_timeout(LONG) {
            Ok(e) if e == *what => return,
            Ok(Event::Ended(why)) => panic!("ended: {why}"),
            _ => {}
        }
    }
    panic!("no {what:?}");
}

/// Runs this test again in a process with a settings folder of its own, since trust belongs to the whole process.
fn alone(name: &str) -> bool {
    const HERE: &str = "FERRIS_IDEA_TEST_ALONE";
    if std::env::var_os(HERE).is_some() {
        return true;
    }
    let settings = tempfile::tempdir().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(HERE, "1")
        .env("FERRIS_IDEA_CONFIG_DIR", settings.path())
        .env_remove(trust::TRUST_ENV)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
    false
}

/// AK-9: no helper in an untrusted project, and a running one ends when trust is taken away.
#[test]
fn trust_begins_and_ends_a_preview() {
    if !alone("trust_begins_and_ends_a_preview") {
        return;
    }
    trust::enforce();
    let set = Set::new(&[("index.html", "say('here')")]);
    let ran = set.root.join("ran");
    let fake = set.root.join("helper");
    std::fs::write(&fake, format!("#!/bin/sh\ntouch '{}'\n", ran.display())).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o700);
    std::fs::set_permissions(&fake, mode).unwrap();
    let refused = Session::start(&set.root, &fake, None, |_| {});
    assert!(matches!(refused, Err(StartError::NotTrusted)));
    assert!(!ran.exists(), "a process was started");

    let file = trust::trust_file().unwrap();
    trust::add_location(&file, &set.root, trust::TrustKind::Project).unwrap();
    let (session, events) = set.start();
    session.show("index.html");
    hear(&session, "here");
    let helper = session.pid();
    trust::remove_location(&file, &set.root).unwrap();
    let begun = Instant::now();
    loop {
        if let Event::Ended(why) = events.recv_timeout(LONG).unwrap() {
            break assert_eq!(why, Why::Untrusted);
        }
        assert!(begun.elapsed() < LONG, "it goes on");
    }
    assert!(!lives(helper));
}

fn lives(pid: u32) -> bool {
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "pid=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    !out.stdout.is_empty()
}

/// AK-10: neither the page nor a frame finds a way to talk to the program around it.
#[test]
fn no_page_finds_a_bridge() {
    let look = "[typeof window.webkit?.messageHandlers, typeof window.ipc, typeof window.external?.invoke, \
        typeof window.__TAURI__].join(' ')";
    let page = format!(
        "say('page ' + {look});
        addEventListener('message', e => say(e.data));
        const inner = kind => `<script>parent.postMessage('${{kind}} ' + {look}, '*')</` + 'script>';
        for (const [kind, set] of [['srcdoc', h => ({{srcdoc: h}})], ['data', h => ({{src: 'data:text/html,' + encodeURIComponent(h)}})]])
          document.body.append(Object.assign(document.createElement('iframe'), set(inner(kind))));"
    );
    let set = Set::new(&[("index.html", &page)]);
    let (session, _events) = set.start();
    session.show("index.html");
    for place in ["page", "srcdoc", "data"] {
        hear(
            &session,
            &format!("{place} undefined undefined undefined undefined"),
        );
    }
}

/// AK-11: nothing a page asks a person for appears, and the log names what the engine asked us for. What the engine refuses by
/// itself the page is told.
#[test]
fn every_window_dialog_and_device_is_refused() {
    let page = "
        const no = (what, ask) => { try { Promise.resolve(ask()).then(v => say(what + ' ' + (v === undefined ? 'nothing' : v)), () => say(what + ' refused')); } catch { say(what + ' refused'); } };
        const file = Object.assign(document.createElement('input'), {type: 'file'});
        file.style = 'position:fixed;left:0;top:0;width:300px;height:100px';
        file.oncancel = () => say('file cancelled');
        document.body.append(file);
        no('window', () => String(window.open('about:blank')));
        no('alert', () => alert('a'));
        no('confirm', () => confirm('b'));
        no('prompt', () => String(prompt('c')));
        no('print', () => print());
        no('camera', () => navigator.mediaDevices.getUserMedia({video: true}).then(() => 'given'));
        no('microphone', () => navigator.mediaDevices.getUserMedia({audio: true}).then(() => 'given'));
        no('screen', () => navigator.mediaDevices.getDisplayMedia().then(() => 'given'));
        no('location', () => new Promise((ok, no) => navigator.geolocation.getCurrentPosition(() => ok('given'), no)));
        no('notification', () => Notification.requestPermission().then(p => { if (p !== 'granted') throw p; return 'given'; }));
        no('clipboard', () => navigator.clipboard.readText().then(() => 'given'));
        no('usb', () => navigator.usb.requestDevice({filters: []}).then(() => 'given'));
        no('bluetooth', () => navigator.bluetooth.requestDevice({acceptAllDevices: true}).then(() => 'given'));
        no('serial', () => navigator.serial.requestPort().then(() => 'given'));
        no('midi', () => navigator.requestMIDIAccess().then(() => 'given'));
        no('passkey', () => navigator.credentials.get({publicKey: {challenge: new Uint8Array(16)}}).then(() => 'given'));
        const a = Object.assign(document.createElement('a'), {href: 'mailto:a@example.com'});
        document.body.append(a);
        a.click();
        setTimeout(() => say('asked'), 3000);";
    let set = Set::new(&[("index.html", page)]);
    let (session, _events) = set.start();
    session.size(900, 700);
    session.show("index.html");
    hear(&session, "asked");
    session.focus(true);
    for motion in [Motion::Down, Motion::Up] {
        session.input(&ToHelper::Mouse {
            motion,
            button: Button::Left,
            at: (30., 15.),
            clicks: 1,
            held: Held::default(),
        });
    }
    std::thread::sleep(Duration::from_secs(2));
    let said = said(&session);
    println!("{said:?}");
    for no in [
        "window null",
        "alert nothing",
        "confirm false",
        "prompt null",
    ] {
        assert!(said.contains(no), "{no}: {said:?}");
    }
    for no in [
        "camera",
        "microphone",
        "screen",
        "location",
        "notification",
        "clipboard",
        "usb",
    ] {
        assert!(said.contains(&format!("{no} refused")), "{no}: {said:?}");
    }
    assert!(!said.iter().any(|s| s.ends_with("given")), "{said:?}");
    let (log, _) = session.log();
    let named = |kind: &str| log.iter().filter(|r| r.kind == kind).count();
    assert_eq!(named("message"), 3, "{log:?}");
    for kind in ["window", "link", "file dialog"] {
        assert!(named(kind) >= 1, "{kind}: {log:?}");
    }
}

/// Files below `folder` that hold the mark, or whose name does.
fn marked(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            marked(&path, found);
        } else if kind.is_file() {
            let bytes = std::fs::read(&path).unwrap_or_default();
            let wide: Vec<u8> = MARK.bytes().flat_map(|b| [b, 0]).collect();
            let holds = |mark: &[u8]| bytes.windows(mark.len()).any(|w| w == mark);
            if holds(MARK.as_bytes()) || holds(&wide) {
                found.push(path);
            }
        }
    }
}

const MARK: &str = "FERRISMARK";

/// AK-12: what a page keeps is gone with it, for the next page of the same preview and for the next preview, and never stood on
/// the disk.
#[test]
fn nothing_a_page_keeps_outlives_it() {
    let page = "
        const base = await new Promise((ok, no) => {
          const r = indexedDB.open('d', 1);
          r.onupgradeneeded = () => r.result.createObjectStore('s');
          r.onsuccess = () => ok(r.result);
          r.onerror = no;
        }).catch(() => null);
        const all = await new Promise(ok => {
          if (!base) return ok('none');
          const r = base.transaction('s').objectStore('s').getAll();
          r.onsuccess = () => ok(r.result.length);
        });
        const kept = [localStorage.length, sessionStorage.length, all, document.cookie.length];
        const time = new URLSearchParams(location.search).get('n');
        say('found ' + time + ' ' + kept.join(' '));
        localStorage.a = sessionStorage.a = 'FERRISMARK'.repeat(200);
        document.cookie = 'a=FERRISMARK; max-age=9999';
        if (base) await new Promise(ok => {
          const t = base.transaction('s', 'readwrite');
          t.objectStore('s').put('FERRISMARK'.repeat(200), 1);
          t.oncomplete = ok;
        });
        say('wrote ' + time + ' ' + localStorage.length + ' ' + (base ? 'base' : 'none'));";
    let set = Set::new(&[("one.html", page), ("two.html", page)]);
    let page = std::fs::read_to_string(set.root.join("two.html")).unwrap();
    std::fs::write(
        set.root.join("two.html"),
        page.replace("get('n')", "get('n') || 'two'"),
    )
    .unwrap();
    for time in ["first", "second"] {
        let (session, _events) = set.start();
        session.show("one.html");
        hear(&session, "wrote null 1 base");
        hear(&session, "found null 0 0 0 0");
        session.show("two.html");
        hear(&session, "wrote two 1 base");
        hear(&session, "found two 0 0 0 0");
        std::thread::sleep(Duration::from_secs(1));
        let mut found = Vec::new();
        marked(session.folder(), &mut found);
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        for place in ["WebKit", "Caches", "HTTPStorages"] {
            let name = "ferris-idea-web-preview-helper";
            marked(&home.join("Library").join(place).join(name), &mut found);
        }
        assert_eq!(found, Vec::<PathBuf>::new(), "{time}");
        let folder = session.folder().to_path_buf();
        assert!(folder.exists());
        drop(session);
        assert!(!folder.exists());
    }
}

/// AK-13: an endless loop, a flood and a killed engine. The preview says what happened and shows the next page.
#[test]
fn a_page_that_hangs_floods_or_dies_ends_alone() {
    let set = Set::new(&[
        (
            "loop.html",
            "say('loops'); setTimeout(() => { for (;;); }, 200)",
        ),
        (
            "flood.html",
            "say('floods'); setInterval(() => { for (let i = 0; i < 500; i++) { location.href = 'http://127.0.0.1:9/' + i; fetch('no-' + i + 'x'.repeat(3000)); } }, 1)",
        ),
        ("calm.html", "say('calm ' + Date.now())"),
    ]);
    let (session, events) = set.start();
    let calm = |times: usize| {
        let begun = Instant::now();
        session.show("calm.html");
        while said(&session)
            .iter()
            .filter(|s| s.starts_with("calm"))
            .count()
            < times
        {
            assert!(begun.elapsed() < LONG, "no calm page");
            std::thread::sleep(Duration::from_millis(20));
        }
        println!("calm again after {:?}", begun.elapsed());
    };
    session.show("loop.html");
    hear(&session, "loops");
    wait(&events, &Event::Stuck(true));
    calm(1);

    // The log keeps its size; the lines of the calm page are its last.
    // Five seconds of flood at least; a busy computer needs longer for a thousand refusals.
    session.show("flood.html");
    let begun = Instant::now();
    let (log, all) = loop {
        let (log, all) = session.log();
        let long = begun.elapsed();
        if long >= Duration::from_secs(5) && all > 1000 || long > LONG {
            break (log, all);
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    println!("{all} refusals");
    assert!(all > 1000 && log.len() == 1000, "{all} {}", log.len());
    calm(1);

    let begun = Instant::now();
    while session.page_pid() == 0 {
        assert!(begun.elapsed() < LONG, "the page's process is not known");
        std::thread::sleep(Duration::from_millis(50));
    }
    let killed = std::process::Command::new("/bin/kill")
        .args(["-9", &session.page_pid().to_string()])
        .status();
    assert!(killed.unwrap().success());
    wait(&events, &Event::PageDied);
    calm(2);
}

/// AK-13: a page that takes memory without end ends the preview; the limit is smaller here, so that the test does not take what
/// it forbids.
#[test]
fn a_page_that_takes_too_much_memory_ends_the_preview() {
    let set = Set::new(&[(
        "index.html",
        "say('takes'); const all = []; setInterval(() => { all.push(new Uint8Array(16 << 20).fill(all.length + 1)); }, 50)",
    )]);
    let (session, events) = set.start();
    session.page_memory(600 << 20);
    session.show("index.html");
    hear(&session, "takes");
    let begun = Instant::now();
    loop {
        if let Event::Ended(why) = events.recv_timeout(LONG).unwrap() {
            break assert_eq!(why, Why::Memory);
        }
        assert!(begun.elapsed() < LONG, "it goes on");
    }
    println!("after {:?}", begun.elapsed());
    let page = session.page_pid();
    std::thread::sleep(Duration::from_secs(2));
    assert!(!lives(session.pid()) && !lives(page));
}
