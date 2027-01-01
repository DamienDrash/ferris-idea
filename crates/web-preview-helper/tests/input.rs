//! Sizes and input of the preview (`SPEC-0396` AK-6 to AK-10), with the real helper and the real engine. The page says what it
//! got by asking for files `said-…`, which the preview's log names.
#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ferris_idea_web_preview::session::{Event, Session};
use ferris_idea_web_preview::sizes::{Shown, Size};
use ferris_idea_web_preview::wire::{Button, Held, Motion, ToHelper};

const HELPER: &str = env!("CARGO_BIN_EXE_ferris-idea-web-preview-helper");
const LONG: Duration = Duration::from_secs(30);

const PAGE: &str = "<!doctype html><style>body{margin:0;height:3000px}button,input{position:absolute;left:200px;width:100px;height:40px}\
button{top:400px}input{top:500px}</style><button>b</button><input>
<script>
let n = 0;
const say = what => fetch('said-' + n++ + '-' + encodeURIComponent(what).replaceAll('.', '_').replaceAll('%', '~'));
const narrow = matchMedia('(max-width: 400px)');
narrow.onchange = () => say('narrow ' + narrow.matches);
const b = document.querySelector('button'), i = document.querySelector('input');
b.onclick = e => say('click ' + e.detail + (e.shiftKey ? ' shift' : ''));
b.onmouseenter = () => say('over');
addEventListener('scroll', () => say('scrolled'), {once: true});
for (const t of ['compositionstart', 'compositionend']) i.addEventListener(t, e => say(t + ' ' + e.data));
i.oninput = e => { if (!e.isComposing) say('value ' + i.value); };
i.onkeydown = e => say('key ' + e.key);
i.onfocus = () => say('field');
addEventListener('blur', () => say('blur'));
say('ready ' + narrow.matches);
</script>";

fn start(page: &str) -> (tempfile::TempDir, PathBuf, Session, Receiver<Event>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::write(root.join("index.html"), page).unwrap();
    let (tx, events) = channel();
    let on = move |e| drop(tx.send(e));
    let session = Session::start(&root, Path::new(HELPER), None, on).unwrap();
    (dir, root, session, events)
}

/// Everything the page said, in its order.
fn said(session: &Session) -> Vec<String> {
    let (log, _) = session.log();
    let mut all: Vec<(usize, String)> = log
        .iter()
        .filter_map(|r| r.address.split_once("/said-")?.1.split_once('-'))
        .map(|(n, what)| (n.parse().unwrap(), what.replace("~20", " ")))
        .collect();
    all.sort();
    all.into_iter().map(|(_, what)| what).collect()
}

/// Waits until the page has said `what` after the first `from` things, and gives the number of all until then.
fn hear(session: &Session, from: usize, what: &str) -> usize {
    let begun = Instant::now();
    loop {
        let all = said(session);
        if let Some(at) = all.iter().skip(from).position(|s| s == what) {
            return from + at + 1;
        }
        assert!(begun.elapsed() < LONG, "not said: {what}; {all:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn mouse(motion: Motion, at: (f64, f64), clicks: u8, held: Held) -> ToHelper {
    let button = Button::Left;
    ToHelper::Mouse {
        motion,
        button,
        at,
        clicks,
        held,
    }
}

fn press(session: &Session, text: &str, code: u16) {
    for down in [true, false] {
        assert!(session.input(&ToHelper::Key {
            down,
            text: text.into(),
            bare: text.into(),
            code,
            again: false,
            held: Held::default(),
        }));
    }
}

/// AK-6, AK-7, AK-10, and behaviour 13: only with the focus.
#[test]
fn a_person_uses_the_page_at_every_size() {
    let (_dir, _root, session, _events) = start(PAGE);
    let set = |size: Size, turned| {
        let (w, h) = size.page((900., 700.), turned);
        session.size(w, h);
        (w, h)
    };
    set(Size::Laptop, false);
    session.show("index.html");
    let mut at = hear(&session, 0, "ready false");
    set(Size::Phone, false);
    at = hear(&session, at, "narrow true");
    set(Size::Phone, true);
    at = hear(&session, at, "narrow false");
    set(Size::SmallPhone, false);
    at = hear(&session, at, "narrow true");
    let laptop = set(Size::Laptop, false);
    at = hear(&session, at, "narrow false");

    // Drawn at half its size, a click on the button's picture presses the button; without the focus nothing does.
    let shown = Shown::new(laptop, (640., 400.));
    assert_eq!(shown.percent(), 50);
    let button = shown.to_page((125., 210.)).unwrap();
    let click = |clicks, held| {
        [Motion::Down, Motion::Up].map(|m| session.input(&mouse(m, button, clicks, held)))
    };
    assert_eq!(click(1, Held::default()), [false, false]);
    session.focus(true);
    session.input(&mouse(Motion::Move, button, 0, Held::default()));
    at = hear(&session, at, "over");
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    assert_eq!(click(1, shift), [true, true]);
    at = hear(&session, at, "click 1 shift");
    assert!(
        !said(&session).contains(&"click 1".to_owned()),
        "a click without the focus"
    );
    click(1, Held::default());
    click(2, Held::default());
    at = hear(&session, at, "click 2");

    // Keys, then an input method, in the field.
    let field = (250., 520.);
    for m in [Motion::Down, Motion::Up] {
        session.input(&mouse(m, field, 1, Held::default()));
    }
    at = hear(&session, at, "field");
    press(&session, "a", 0);
    at = hear(&session, at, "value a");
    press(&session, "b", 11);
    at = hear(&session, at, "value ab");
    press(&session, "\u{7f}", 51);
    at = hear(&session, at, "key Backspace");
    at = hear(&session, at, "value a");
    let compose = |text: &str| session.input(&ToHelper::Compose { text: text.into() });
    compose("n");
    compose("ni");
    at = hear(&session, at, "compositionstart ");
    let text = "X".to_owned();
    session.input(&ToHelper::Commit { text });
    at = hear(&session, at, "compositionend X");

    let wheel = ToHelper::Wheel {
        at: (400., 300.),
        by: (0., -200.),
        held: Held::default(),
    };
    session.input(&wheel);
    at = hear(&session, at, "scrolled");
    session.focus(false);
    hear(&session, at, "blur");
    assert!(!session.input(&wheel));
}

/// The processes with a window on the screen, from the system's list.
fn owners_of_windows() -> Vec<u32> {
    let script = "ObjC.import('CoreGraphics');\
        ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, 0)))\
        .map(w => w.kCGWindowOwnerPID).join(' ')";
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", script])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    text.split_whitespace()
        .map(|p| p.parse().unwrap())
        .collect()
}

/// AK-8 but for its rate, AK-9: a page that moves gives pictures, one that stands still none, and no window is ever shown.
#[test]
fn pictures_come_while_the_page_moves_and_no_window_is_shown() {
    let page = "<!doctype html><style>div{width:100px;height:100px;background:red;position:absolute}</style><div></div>\
        <script>const d=document.querySelector('div');let on=true;setTimeout(()=>{on=false},8000);\
        const f=t=>{d.style.left=t/10%500+'px';if(on)requestAnimationFrame(f)};requestAnimationFrame(f)</script>";
    let (_dir, _root, session, events) = start(page);
    session.show("index.html");
    let pictures = |time: Duration| {
        let (begun, mut n) = (Instant::now(), 0);
        while let Some(left) = time.checked_sub(begun.elapsed()) {
            if let Ok(Event::Picture) = events.recv_timeout(left) {
                n += 1;
            }
        }
        n
    };
    assert!(pictures(Duration::from_secs(5)) >= 5);
    let owners = owners_of_windows();
    assert!(!owners.is_empty(), "the system gave no list");
    assert!(!owners.contains(&session.pid()));
    // It stands still 8 s after its start.
    pictures(Duration::from_secs(6));
    assert_eq!(pictures(Duration::from_secs(3)), 0);
}

/// AK-8, the rate, at 900 by 700 points. It depends on what else the computer does, so it is run by hand.
#[test]
#[ignore = "measures a rate: run it alone"]
fn at_least_twenty_pictures_a_second() {
    let page = "<!doctype html><div style='position:absolute;width:300px;height:300px;background:red'></div>\
        <script>const d=document.querySelector('div');const f=t=>{d.style.left=t/5%600+'px';requestAnimationFrame(f)};requestAnimationFrame(f)</script>";
    let (_dir, _root, session, events) = start(page);
    session.size(900, 700);
    session.show("index.html");
    std::thread::sleep(Duration::from_secs(3));
    while events.try_recv().is_ok() {}
    std::thread::sleep(Duration::from_secs(10));
    let n = events.try_iter().filter(|e| *e == Event::Picture).count();
    println!("{} pictures a second", n as f64 / 10.);
    assert!(n >= 200);
}
