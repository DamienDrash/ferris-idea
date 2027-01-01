//! The page is renewed at every change (`SPEC-0396` AK-1 to AK-3), with the real helper and the real engine. What the page
//! shows is read from its picture.
#![cfg(target_os = "macos")]

use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ferris_idea_web_preview::session::{Event, Session};

const HELPER: &str = env!("CARGO_BIN_EXE_ferris-idea-web-preview-helper");
/// Until a test gives up. How long it took is printed.
const LONG: Duration = Duration::from_secs(30);

/// The strongest of red, green and blue in the middle of the left (0) or the right (1) half of the picture.
fn colour(session: &Session, half: u32) -> Option<char> {
    let p = session.picture();
    if p.width == 0 {
        return None;
    }
    let at = ((p.height / 2 * p.width + p.width / 4 + half * p.width / 2) * 4) as usize;
    let (b, g, r) = (p.bytes[at], p.bytes[at + 1], p.bytes[at + 2]);
    match (r > 150, g > 150, b > 150) {
        (true, false, false) => Some('r'),
        (false, true, false) => Some('g'),
        (false, false, true) => Some('b'),
        _ => None,
    }
}

/// Waits until both halves show these colours; the pages that were loaded meanwhile.
fn until(session: &Session, events: &Receiver<Event>, left: char, right: char) -> usize {
    let begun = Instant::now();
    let mut loaded = 0;
    while begun.elapsed() < LONG {
        match events.recv_timeout(Duration::from_millis(100)) {
            Ok(Event::Loaded) => loaded += 1,
            Ok(Event::Ended(why)) => panic!("the helper ended: {why}"),
            _ => {}
        }
        if (colour(session, 0), colour(session, 1)) == (Some(left), Some(right)) {
            println!("{left}{right} after {:?}", begun.elapsed());
            return loaded;
        }
    }
    panic!(
        "not {left}{right}: {:?} {:?}",
        colour(session, 0),
        colour(session, 1)
    );
}

/// How often the page's script began, by the file it asks for at each time.
fn begun(session: &Session) -> usize {
    let (log, _) = session.log();
    log.iter().filter(|r| r.address.contains("/born-")).count()
}

/// AK-1, AK-2, AK-3: a style sheet alone keeps the page, a script, the editor's text and a file that was missing load it again,
/// a file it does not use does nothing.
#[test]
fn the_page_follows_every_change_of_what_it_uses() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
    write(
        "index.html",
        "<!doctype html><link rel=stylesheet href=left.css><style>body{margin:0}div{position:fixed;top:0;bottom:0;width:50%}\
         #a{left:0}#b{right:0;background:#00f}</style><div id=a></div><div id=b></div>\
         <script>fetch('born-'+Math.random())</script><script src=right.js></script><script src=later.js></script>",
    );
    write("left.css", "#a{background:#f00}");
    write("right.js", "");
    write("other.js", "");
    let (tx, events) = channel();
    let session =
        Session::start(&root, Path::new(HELPER), None, move |e| drop(tx.send(e))).unwrap();
    session.show("index.html");
    until(&session, &events, 'r', 'b');
    std::thread::sleep(Duration::from_secs(1));
    while events.try_recv().is_ok() {}
    assert_eq!(begun(&session), 1);

    // A style sheet alone: exchanged, the page and its scripts stay.
    write("left.css", "#a{background:#0f0}");
    assert_eq!(until(&session, &events, 'g', 'b'), 0);
    // A file the page does not use.
    write("other.js", "changed");
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(begun(&session), 1);
    // A script, on the disk.
    write(
        "right.js",
        "document.getElementById('b').style.background='#f00'",
    );
    until(&session, &events, 'g', 'r');
    assert_eq!(begun(&session), 2);
    // The editor's unsaved text stands in for the disk.
    let green = "document.getElementById('b').style.background='#0f0'";
    session.text(&root.join("right.js"), Some(green));
    until(&session, &events, 'g', 'g');
    assert!(
        !std::fs::read_to_string(root.join("right.js"))
            .unwrap()
            .contains("0f0")
    );
    session.text(&root.join("right.js"), None);
    until(&session, &events, 'g', 'r');
    // A file that was missing.
    write(
        "later.js",
        "document.getElementById('a').style.background='#00f'",
    );
    until(&session, &events, 'b', 'r');
    // Switched off, a change waits for the switch or for Reload.
    session.renew(false);
    write(
        "later.js",
        "document.getElementById('a').style.background='#f00'",
    );
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(colour(&session, 0), Some('b'));
    session.reload();
    until(&session, &events, 'r', 'r');
}
