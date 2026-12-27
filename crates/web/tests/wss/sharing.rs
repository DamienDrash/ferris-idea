//! `SPEC-0383` AK-12 to AK-14 with the real `ferris-idea-serve` and real browsers: the owner starts a room on
//! the page, makes a link and withdraws it; a person who signed in with a passkey becomes a runner and a
//! viewer again without signing in anew. The whole way is gone twice: with the mouse, and with the keyboard
//! alone. Run it with the server built, as `two_people.rs` says:
//! `cargo test -p ferris-idea-web --test wss -- --ignored an_owner_shares`
//! (`FERRIS_IDEA_TEST_PICTURES` names a folder for pictures of the page, written in base64).

use super::two_people::{Server, open_page};
use super::*;

const SOON: Duration = Duration::from_secs(20);

/// What a person works with.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Hand {
    Mouse,
    Keys,
}
use Hand::{Keys, Mouse};

impl Browser {
    /// One key by its name, as the keyboard sends it.
    pub(super) fn press_key(&mut self, key: &str, code: u32) {
        let text = if key == "Enter" { "\r" } else { "" };
        let down = json!({"type": "keyDown", "key": key, "code": key, "text": text, "windowsVirtualKeyCode": code});
        self.call("Input.dispatchKeyEvent", down);
        let up = json!({"type": "keyUp", "key": key, "code": key, "windowsVirtualKeyCode": code});
        self.call("Input.dispatchKeyEvent", up);
    }

    /// The next control. Past the last one a browser goes on into its own bars, and nothing on the
    /// page has the focus: then the other way, with Shift+Tab, as a person turns back.
    fn next_control(&mut self, back: &mut bool) {
        self.keys(if *back { 8 } else { 0 }, "Tab", "Tab", 9);
        let left = "document.activeElement === document.body";
        if self.eval(left) == json!(true) {
            *back = !*back;
        }
    }

    /// Tab until the control called `name` has the focus, then Enter.
    pub(super) fn by_keyboard(&mut self, name: &str) {
        let here = "(document.activeElement.getAttribute('aria-label') || document.activeElement.textContent)";
        let mut back = false;
        for _ in 0..40 {
            if self.eval(here) == json!(name) {
                let ring = "getComputedStyle(document.activeElement).outlineStyle !== 'none'";
                assert_eq!(self.eval(ring), true, "{name} shows no focus");
                return self.press_key("Enter", 13);
            }
            self.next_control(&mut back);
        }
        panic!("the keyboard does not reach {name}");
    }

    /// The button called `name`, with the hand the person uses.
    pub(super) fn press(&mut self, hand: Hand, name: &str) {
        match hand {
            Mouse => self.click_named(name),
            Keys => self.by_keyboard(name),
        }
    }

    /// The button `role` of the person `name` in the dialog "Share Project".
    pub(super) fn press_role(&mut self, hand: Hand, name: &str, role: &str) {
        let group = format!("[aria-label=\"Role of {name}\"]");
        if hand == Mouse {
            return self.click_on(&format!(
                "[...document.querySelectorAll('{group} button')].find((b) => b.textContent === {role:?})"
            ));
        }
        let there = format!(
            "document.activeElement.textContent === {role:?} && Boolean(document.activeElement.closest('{group}'))"
        );
        let mut back = false;
        for _ in 0..40 {
            if self.eval(&there) == json!(true) {
                return self.press_key("Enter", 13);
            }
            self.next_control(&mut back);
        }
        panic!("the keyboard does not reach {role} of {name}");
    }

    /// Moves into the field `id`, with Tab or a click.
    pub(super) fn enter(&mut self, hand: Hand, id: &str) {
        if hand == Mouse {
            return self.click(id);
        }
        let there = format!("document.activeElement.id === {id:?}");
        let mut back = false;
        for _ in 0..40 {
            if self.eval(&there) == json!(true) {
                return;
            }
            self.next_control(&mut back);
        }
        panic!("the keyboard does not reach {id}");
    }

    /// Registers a passkey, signs in with it and joins the room with `link`.
    pub(super) fn join_with(&mut self, hand: Hand, code: &str, link: &str) {
        self.enter(hand, "enrolment");
        self.call("Input.insertText", json!({"text": code}));
        self.press(hand, "Register a passkey");
        let done =
            "document.getElementById('signin-error').textContent.startsWith('Passkey registered')";
        self.until(done, SOON);
        self.press(hand, "Sign in with a passkey");
        self.until("!document.getElementById('join').hidden", SOON);
        self.enter(hand, "room-link");
        self.call("Input.insertText", json!({"text": link}));
        self.press(hand, "Join");
    }

    /// A click on the button called `name`.
    pub(super) fn click_named(&mut self, name: &str) {
        self.click_on(&format!(
            "[...document.querySelectorAll('button')].find((b) => b.offsetParent && \
             (b.getAttribute('aria-label') || b.textContent) === {name:?})"
        ));
    }

    /// Pictures of the page as it is, in both themes, wide and narrow; nothing is wider than the window.
    pub(super) fn pictures(&mut self, name: &str) {
        let usual = self.eval("[innerWidth, innerHeight]");
        for (width, height) in [(1440, 900), (390, 844)] {
            let size =
                json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": false});
            self.call("Emulation.setDeviceMetricsOverride", size);
            for theme in ["dark", "light"] {
                let media = json!({"features": [{"name": "prefers-color-scheme", "value": theme}]});
                self.call("Emulation.setEmulatedMedia", media);
                let wide = self.eval("document.documentElement.scrollWidth");
                assert!(wide.as_u64().unwrap() <= width, "{name} at {width}: {wide}");
                // An open project fills the window and does not scroll as a whole.
                let tall = "document.getElementById('ide').hidden ? 0 : document.documentElement.scrollHeight";
                let tall = self.eval(tall);
                assert!(
                    tall.as_u64().unwrap() <= height,
                    "{name} at {height}: {tall}"
                );
                let Some(folder) = std::env::var_os("FERRIS_IDEA_TEST_PICTURES") else {
                    continue;
                };
                let shot = self.call("Page.captureScreenshot", json!({"format": "png"}));
                let file = PathBuf::from(folder).join(format!("{name}-{theme}-{width}.png.base64"));
                std::fs::write(file, shot["data"].as_str().unwrap()).unwrap();
            }
        }
        self.call("Emulation.clearDeviceMetricsOverride", json!({}));
        // The page takes its own size back a moment later; a click aimed before that misses its button.
        self.until(
            &format!(
                "JSON.stringify([innerWidth, innerHeight]) === {:?}",
                usual.to_string()
            ),
            SOON,
        );
        self.call("Emulation.setEmulatedMedia", json!({"features": []}));
    }
}

pub(super) const ROOM: &str = "document.getElementById('room').textContent";
const OPEN: &str = "document.getElementById('share-dialog').open";
const LINK: &str = "document.getElementById('link-text').value";

/// The page of a person in the room with `role`.
fn has(page: &mut Browser, role: &str, limit: Duration) {
    let there = format!("{SIGNED_IN} && {ROOM} === 'Room project · {role}'");
    page.until(&there, limit);
}

/// Creates a link that gives the role `editor` and takes it from its field.
pub(super) fn new_link(owner: &mut Browser, hand: Hand) -> String {
    let role = "document.getElementById('link-role').value";
    // The dialog asks the server for the room's links before it offers a new one.
    owner.until("!document.getElementById('share-links').hidden", SOON);
    match hand {
        // The list of a choice is a window of the system, which DevTools' mouse does not reach.
        Mouse => drop(owner.eval(&format!("{role} = 'editor'"))),
        Keys => {
            owner.enter(hand, "link-role");
            owner.key('E');
        }
    }
    owner.until(&format!("{role} === 'editor'"), SOON);
    owner.press(hand, "Create Link");
    owner.until(&format!("{LINK} !== ''"), SOON);
    owner.eval(LINK).as_str().unwrap().to_owned()
}

#[test]
#[ignore = "needs an installed Chromium and a built ferris-idea-serve"]
fn an_owner_shares_the_project_with_the_mouse() {
    shares_the_project(Mouse);
}

#[test]
#[ignore = "needs an installed Chromium and a built ferris-idea-serve"]
fn an_owner_shares_the_project_by_keyboard_alone() {
    shares_the_project(Keys);
}

fn shares_the_project(hand: Hand) {
    let f = fixture();
    let port = free_port();
    let origin = format!("https://localhost:{port}");
    let server = Server::start(&f, port, &origin);
    let (_, ada_code) = server.person("Ada");
    let (_, grace_code) = server.person("Grace");
    let show = |page: &mut Browser, name: &str| {
        if hand == Mouse {
            page.pictures(name);
        }
    };

    // The owner signs in, starts the room, makes a link and leaves the dialog.
    let mut owner = open_page(&f, &origin);
    show(&mut owner, "sign-in");
    owner.enter(hand, "credential");
    owner.call("Input.insertText", json!({"text": server.secret}));
    owner.press(hand, "Sign in");
    owner.until(SIGNED_IN, SOON);
    assert_eq!(owner.eval(ROOM), "");
    owner.press(hand, "Share");
    owner.until("!document.getElementById('start-room').hidden", SOON);
    show(&mut owner, "no-room");
    owner.press(hand, "Start Room");
    owner.until(&format!("{ROOM} === 'Room project · admin'"), SOON);
    let link = new_link(&mut owner, hand);
    show(&mut owner, "link");
    match hand {
        Mouse => owner.click_named("Close"),
        Keys => owner.press_key("Escape", 27),
    }
    owner.until(&format!("!{OPEN} && {LINK} === ''"), SOON);
    assert_eq!(owner.eval("document.activeElement.id"), "share");

    let mut ada = open_page(&f, &origin);
    ada.join_with(hand, &ada_code, &link);
    has(&mut ada, "editor", SOON);
    let shell = "conn.call('term.open', { cols: 80, rows: 24 })\
        .then((t) => conn.call('term.close', { term: t.term })).then(() => 'runs', (e) => e.code)";
    assert_eq!(ada.eval(shell), "not_granted");

    // Ada becomes a runner and is one without a step of her own.
    owner.press(hand, "Share");
    let row = "document.getElementById('share-people').textContent.includes('Ada · editor')";
    owner.until(row, SOON);
    let question = "Boolean(document.querySelector('#share-dialog .question'))";
    owner.press_role(hand, "Ada", "Runner");
    owner.until(question, SOON);
    assert_eq!(owner.eval("document.activeElement.textContent"), "Cancel");
    show(&mut owner, "runner");
    owner.press(hand, "Cancel");
    owner.until(&format!("!{question}"), SOON);
    has(&mut ada, "editor", SOON);
    owner.press_role(hand, "Ada", "Runner");
    owner.until(question, SOON);
    owner.press(hand, "Make Runner");
    has(&mut ada, "runner", SOON);
    assert_eq!(ada.eval(shell), "runs");
    owner.until(&row.replace("editor", "runner"), SOON);
    show(&mut owner, "people");
    show(&mut ada, "project");

    // Lowered at once; the page is back after its pause.
    owner.press_role(hand, "Ada", "Viewer");
    ada.until(SIGNED_OUT, SOON);
    has(&mut ada, "viewer", SOON);
    assert_eq!(ada.eval(shell), "not_granted");
    ada.press(hand, "Share");
    ada.until(
        "document.getElementById('share-people').textContent.includes('Ada · viewer · you')",
        SOON,
    );
    let offered = "[...document.querySelectorAll('#share-dialog button')].filter((b) => b.offsetParent).length";
    assert_eq!(
        ada.eval(offered),
        1,
        "a viewer closes the dialog and no more"
    );
    ada.press(hand, "Close");

    // A link that was withdrawn admits nobody.
    let withdrawn = new_link(&mut owner, hand);
    assert_ne!(withdrawn, link);
    owner.until("document.querySelectorAll('#links li').length === 2", SOON);
    for left in [1, 0] {
        let name = "document.querySelector('#links button').getAttribute('aria-label')";
        let name = owner.eval(name).as_str().unwrap().to_owned();
        owner.press(hand, &name);
        owner.until(
            &format!("document.querySelectorAll('#links li').length === {left}"),
            SOON,
        );
    }
    let mut grace = open_page(&f, &origin);
    grace.join_with(hand, &grace_code, &withdrawn);
    let refused = "document.getElementById('signin-error').textContent.startsWith('Not signed in: the credential')";
    grace.until(&format!("{refused} && {SIGNED_OUT}"), SOON);

    // Removed, Ada has no place; signed out, the page stays with the form.
    owner.press(hand, "Remove Ada");
    owner.until(question, SOON);
    owner.press(hand, "Remove Person");
    ada.until("!document.getElementById('join').hidden", SOON);
    ada.press(hand, "Sign out");
    ada.until(SIGNED_OUT, SOON);
    std::thread::sleep(Duration::from_secs(11));
    assert_eq!(ada.eval(SIGNED_OUT), true);
    for page in [&mut owner, &mut ada, &mut grace] {
        page.fails_nowhere();
    }
}
