//! `SPEC-0383` AK-7 and AK-10: two people signed in with passkeys, each in a browser of their own,
//! edit one file at once against the real `ferris-idea-serve serve --wss` behind a slow line; a
//! guest's revoked link leads to the sign-in and to nothing else. Run it with the server built:
//! `cargo build -p ferris-idea-serve --bin ferris-idea-serve`, then
//! `cargo test -p ferris-idea-web --test wss -- --ignored two_people`
//! (`FERRIS_IDEA_TEST_SERVE` names another server binary).

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream as Tcp};
use std::process::Output;
use std::sync::mpsc;

use super::*;

const SOON: Duration = Duration::from_secs(20);
/// One way. Far longer than the pause between two keys, so both people type before either has
/// seen the other's text.
const LINE: Duration = Duration::from_millis(80);
const START: &str = "first\nmiddle\nlast\n";
/// What a page of the project shows somewhere, in its text or in an attribute.
const OF_THE_PROJECT: [&str; 6] = ["a.txt", "wonderland", "Ada", "Grace", "tea party", "middle"];

fn program() -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let name = format!("ferris-idea-serve{}", std::env::consts::EXE_SUFFIX);
    let built = || {
        test.ancestors()
            .map(|a| a.join(&name))
            .find(|p| p.is_file())
    };
    let named = std::env::var_os("FERRIS_IDEA_TEST_SERVE").map(PathBuf::from);
    named.or_else(built).expect("build ferris-idea-serve first")
}

/// The real server on a throwaway state folder, its key in a file there.
pub(super) struct Server {
    child: Child,
    state: PathBuf,
    pub(super) secret: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    pub(super) fn start(f: &Fixture, port: u16, origin: &str) -> Self {
        let secret = f.state.join("web-secret");
        let mut child = Command::new(program())
            .args(["serve", "--wss", "--key-file", "--wss-rights"])
            .arg(Right::ALL.map(Right::name).join(","))
            .args(["--wss-origin", origin, "--listen"])
            .arg(format!("127.0.0.1:{port}"))
            .arg("--state-dir")
            .arg(&f.state)
            .arg("--run-dir")
            .arg(f.state.join("run"))
            .arg("--wss-cert")
            .arg(&f.cert)
            .arg("--wss-key")
            .arg(&f.key)
            .arg("--wss-secret-file")
            .arg(&secret)
            .arg(&f.project)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let started = Instant::now();
        let secret = loop {
            match std::fs::read_to_string(&secret) {
                Ok(text) if text.trim().len() > 20 => break text.trim().to_owned(),
                _ => assert!(
                    started.elapsed() < SOON,
                    "no secret: {:?}",
                    child.try_wait()
                ),
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        Self {
            child,
            state: f.state.clone(),
            secret,
        }
    }

    /// The owner's command line beside the running server.
    fn owner(&self, args: &[&str]) -> String {
        let done: Output = Command::new(program())
            .args(["serve", "--key-file", "--state-dir"])
            .arg(&self.state)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "{args:?}: {said}");
        String::from_utf8(done.stdout).unwrap().trim().to_owned()
    }

    /// A new person and the enrolment code for their first passkey.
    pub(super) fn person(&self, name: &str) -> (String, String) {
        let id = self.owner(&["--add-person", name]);
        let file = self.state.join(format!("code-{name}"));
        self.owner(&["--enrol", &id, "--enrol-file", file.to_str().unwrap()]);
        let code = std::fs::read_to_string(&file).unwrap().trim().to_owned();
        (id, code)
    }
}

/// Carries bytes both ways between the browsers and `to`, each `LINE` late and in order.
fn slow_line(to: u16) -> u16 {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    fn carry(mut from: Tcp, mut to: Tcp) {
        let (late, due) = mpsc::channel::<(Instant, Vec<u8>)>();
        std::thread::spawn(move || {
            for (at, bytes) in due {
                std::thread::sleep(at.saturating_duration_since(Instant::now()));
                if to.write_all(&bytes).is_err() {
                    break;
                }
            }
            let _ = to.shutdown(Shutdown::Write);
        });
        std::thread::spawn(move || {
            let mut buffer = [0; 16 << 10];
            while let Ok(n @ 1..) = from.read(&mut buffer) {
                if late
                    .send((Instant::now() + LINE, buffer[..n].to_vec()))
                    .is_err()
                {
                    break;
                }
            }
        });
    }
    std::thread::spawn(move || {
        for browser in door.incoming().flatten() {
            let Ok(server) = Tcp::connect(("127.0.0.1", to)) else {
                continue;
            };
            carry(browser.try_clone().unwrap(), server.try_clone().unwrap());
            carry(server, browser);
        }
    });
    port
}

/// A page of the client with an authenticator of its own, and every error the page has.
pub(super) fn open_page(f: &Fixture, origin: &str) -> Browser {
    let mut page = Browser::start(f);
    page.call("WebAuthn.enable", json!({}));
    let authenticator = json!({"protocol": "ctap2", "transport": "internal",
        "hasResidentKey": true, "hasUserVerification": true, "isUserVerified": true,
        "automaticPresenceSimulation": true});
    let options = json!({"options": authenticator});
    page.call("WebAuthn.addVirtualAuthenticator", options);
    let watch = "window.failures = []; \
        addEventListener('error', (e) => failures.push(e.message)); \
        addEventListener('unhandledrejection', (e) => failures.push(String(e.reason))); \
        addEventListener('securitypolicyviolation', (e) => failures.push(e.violatedDirective));";
    page.call("Page.enable", json!({}));
    page.call(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({"source": watch}),
    );
    page.call("Page.navigate", json!({"url": origin}));
    page.until(
        "location.protocol === 'https:' && document.readyState === 'complete'",
        SOON,
    );
    page
}

impl Browser {
    pub(super) fn register(&mut self, code: &str) {
        self.fill("enrolment", code);
        self.eval("document.querySelector('#enrol button').id = 'register'");
        self.click("register");
        let done =
            "document.getElementById('signin-error').textContent.startsWith('Passkey registered')";
        self.until(done, SOON);
    }

    fn text(&mut self) -> String {
        let text = self.eval("document.getElementById('doc').value");
        text.as_str().unwrap().to_owned()
    }

    /// One key press, as the keyboard sends it.
    pub(super) fn key(&mut self, c: char) {
        let text = if c == '\n' {
            "\r".into()
        } else {
            c.to_string()
        };
        let mut key = json!({"type": "keyDown", "text": text, "key": c.to_string()});
        if c == '\n' {
            key = json!({"type": "keyDown", "text": "\r", "key": "Enter", "code": "Enter",
                "windowsVirtualKeyCode": 13});
        }
        self.call("Input.dispatchKeyEvent", key);
        self.call(
            "Input.dispatchKeyEvent",
            json!({"type": "keyUp", "key": c.to_string()}),
        );
    }

    /// A chord with the platform's `Mod` (⌘ on macOS, Ctrl elsewhere).
    fn chord(&mut self, letter: char, shift: bool) {
        let command = if cfg!(target_os = "macos") { 4 } else { 2 };
        let code = format!("Key{}", letter.to_ascii_uppercase());
        let key = letter.to_ascii_uppercase() as u32;
        self.keys(
            command + if shift { 8 } else { 0 },
            &code,
            &letter.to_string(),
            key,
        );
    }

    /// One key with `modifiers` held (1 Alt, 2 Ctrl, 4 ⌘, 8 Shift).
    pub(super) fn keys(&mut self, modifiers: u32, code: &str, key: &str, number: u32) {
        for kind in ["rawKeyDown", "keyUp"] {
            let key = json!({"type": kind, "modifiers": modifiers, "code": code, "key": key,
                "windowsVirtualKeyCode": number});
            self.call("Input.dispatchKeyEvent", key);
        }
    }

    /// Opens `a.txt` with a click in the tree.
    fn open_a(&mut self) {
        self.eval("document.querySelector('#tree [data-path=\"a.txt\"] > span').id = 'a-txt'");
        self.click("a-txt");
        let open = "document.getElementById('doc').getAttribute('aria-label') === 'Editor, a.txt'";
        self.until(open, SOON);
    }

    fn caret(&mut self, at: &str) {
        self.eval(&format!(
            "(() => {{ const d = document.getElementById('doc'); d.focus(); \
             const at = {at}; d.setSelectionRange(at, at); }})()"
        ));
    }

    /// The person's own text that no answer of the server has confirmed yet.
    fn under_way(&mut self) -> bool {
        self.eval("Boolean(docs.get(current).inflight || docs.get(current).pending)") == json!(true)
    }

    pub(super) fn fails_nowhere(&mut self) {
        assert_eq!(self.eval("window.failures"), json!([]));
    }

    /// The sign-in form, and nothing of the project anywhere in the page or kept by the browser.
    fn only_the_sign_in(&mut self) {
        self.until(SIGNED_OUT, SOON);
        assert_eq!(self.eval("document.getElementById('join').hidden"), true);
        let page = self.eval(
            "document.documentElement.outerHTML + '\\n' + document.title + '\\n' + \
             [...document.querySelectorAll('input, textarea')].map((e) => e.value).join('\\n')",
        );
        let page = page.as_str().unwrap();
        for left in OF_THE_PROJECT {
            let at = page
                .find(left)
                .map(|at| page[at..].chars().take(60).collect::<String>());
            assert_eq!(at, None, "{left} is left");
        }
        let kept = "[localStorage.length, sessionStorage.length, document.cookie, docs.size, \
            (await indexedDB.databases()).length, (await caches.keys()).length, location.href]";
        let origin = self.eval("location.origin");
        let kept = self.eval(&format!("(async () => {kept})()"));
        let home = format!("{}/", origin.as_str().unwrap());
        assert_eq!(kept, json!([0, 0, "", 0, 0, 0, home]));
    }
}

/// Both pages show the same text once nothing is under way.
fn agree(a: &mut Browser, b: &mut Browser, what: impl Fn(&str) -> bool) -> String {
    let started = Instant::now();
    loop {
        let (x, y) = (a.text(), b.text());
        if x == y && what(&x) && !a.under_way() && !b.under_way() {
            return x;
        }
        let state = "[docs.get(current), held.size, unsent.length, window.failures, \
            document.getElementById('live').textContent]";
        assert!(
            started.elapsed() < SOON,
            "one: {x:?} {}\nother: {y:?} {}",
            a.eval(state),
            b.eval(state)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "needs an installed Chromium and a built ferris-idea-serve"]
fn two_people_edit_one_file_in_real_browsers() {
    let f = fixture();
    let project = f.project.parent().unwrap().join("wonderland");
    std::fs::rename(&f.project, &project).unwrap();
    let f = Fixture {
        project: project.canonicalize().unwrap(),
        ..f
    };
    let file = f.project.join("a.txt");
    std::fs::write(&file, START).unwrap();
    let port = free_port();
    let line = slow_line(port);
    let origin = format!("https://localhost:{line}");
    let server = Server::start(&f, port, &origin);
    let (ada_id, ada_code) = server.person("Ada");
    let (grace_id, grace_code) = server.person("Grace");
    let door = SocketAddr::from(([127, 0, 0, 1], line));
    let (transport, _) = connect(door, "localhost", &f.ca, &origin, &server.secret).unwrap();
    let owner = open(transport, &f).unwrap();
    owner
        .call("room.create", json!({"name": "tea party"}))
        .unwrap();
    let share = |what: Value| {
        let made = owner.call("room.share", what).unwrap();
        let text = |name: &str| made[name].as_str().unwrap().to_owned();
        (text("link"), text("id"))
    };
    let (link, _) = share(json!({"role": "editor"}));
    let (withdrawn, id) = share(json!({"role": "editor"}));
    owner.call("room.revoke_link", json!({"id": id})).unwrap();

    // Both sign in with a passkey of their own; a place in the room takes a link that works.
    let mut ada = open_page(&f, &origin);
    let mut grace = open_page(&f, &origin);
    ada.register(&ada_code);
    grace.register(&grace_code);
    let asked = "!document.getElementById('join').hidden && \
        document.getElementById('ide').hidden && document.getElementById('signin').hidden";
    ada.click("passkey-signin");
    ada.until(asked, SOON);
    ada.fill("room-link", &link);
    ada.click("join-room");
    ada.until(SIGNED_IN, SOON);
    grace.click("passkey-signin");
    grace.until(asked, SOON);
    grace.fill("room-link", &withdrawn);
    grace.click("join-room");
    grace.only_the_sign_in();
    let said = "document.getElementById('signin-error').textContent";
    let refused = "Not signed in: the credential or link is wrong, expired or revoked.";
    assert_eq!(grace.eval(said), refused);
    grace.click("passkey-signin");
    grace.until(asked, SOON);
    grace.fill("room-link", &link);
    grace.click("join-room");
    grace.until(SIGNED_IN, SOON);
    let both = "['Ada · editor', 'Grace · editor'].every((who) => \
        [...document.querySelectorAll('#people li')].some((li) => li.textContent === who))";
    ada.until(both, SOON);
    grace.until(both, SOON);

    // A guest looks on with a link of their own.
    let (guest_link, guest_id) = share(json!({"audience": "anonymous"}));
    let mut guest = open_page(&f, &origin);
    guest.fill("credential", &guest_link);
    guest.eval("document.querySelector('#signin button').id = 'enter'");
    guest.click("enter");
    guest.until(SIGNED_IN, SOON);

    for page in [&mut ada, &mut grace, &mut guest] {
        page.open_a();
        assert_eq!(page.text(), START);
    }
    assert_eq!(guest.eval("document.getElementById('doc').readOnly"), true);

    // At once: a key of the one, a key of the other, in different places of the same file.
    ada.caret("0");
    grace.caret("d.value.length");
    let (hers, others) = ("Ada writes ü😀 here", "Grace writes 日本 there");
    let mut at_once = 0;
    let (mut left, mut right) = (hers.chars(), others.chars());
    loop {
        let (a, b) = (left.next(), right.next());
        if let Some(c) = a {
            ada.key(c);
        }
        if let Some(c) = b {
            grace.key(c);
        }
        if a.is_none() && b.is_none() {
            break;
        }
        at_once += usize::from(ada.under_way() && grace.under_way());
    }
    assert!(at_once >= 5, "only {at_once} keys were typed at once");
    let typed = format!("{hers}{START}{others}");
    let text = agree(&mut ada, &mut grace, |t| t.len() == typed.len());
    assert_eq!(text, typed);
    guest.until(
        &format!("document.getElementById('doc').value === {}", json!(typed)),
        SOON,
    );

    // Mod+Z takes back only one's own, also while the other goes on typing.
    let mut presses = 0;
    while ada.text().contains("Ada writes") || ada.text().starts_with('A') {
        assert!(presses < 5, "{:?}", ada.text());
        presses += 1;
        ada.chord('z', false);
        let more = format!("{presses}!");
        for c in more.chars() {
            grace.key(c);
        }
        let has = agree(&mut ada, &mut grace, |t| t.ends_with(&more));
        assert!(has.contains(others), "Grace's text stays: {has:?}");
        assert!(has.contains(START), "{has:?}");
        // The answer to the undo may still be on its way.
        std::thread::sleep(LINE * 4);
    }
    let after = agree(&mut ada, &mut grace, |t| t.starts_with(START));
    assert!(after.starts_with(&format!("{START}{others}")), "{after:?}");
    // She has nothing left to take back; Grace's text is not hers to take.
    ada.chord('z', false);
    std::thread::sleep(LINE * 6);
    assert_eq!(agree(&mut ada, &mut grace, |_| true), after);
    for _ in 0..presses {
        ada.chord('z', true);
        std::thread::sleep(LINE * 4);
    }
    let again = agree(&mut ada, &mut grace, |t| t.starts_with(hers));
    assert_eq!(again, format!("{hers}{after}"));
    let mut others_presses = 0;
    while grace.text() != format!("{hers}{START}") {
        assert!(others_presses < 8, "{:?}", grace.text());
        others_presses += 1;
        grace.chord('z', false);
        std::thread::sleep(LINE * 4);
        let now = agree(&mut ada, &mut grace, |_| true);
        assert!(now.starts_with(&format!("{hers}{START}")), "{now:?}");
    }

    // Undo right after typing takes back all of it, also what has not left the page yet.
    std::thread::sleep(Duration::from_millis(1200));
    let before = agree(&mut ada, &mut grace, |_| true);
    ada.caret("0");
    for c in "gone".chars() {
        ada.key(c);
    }
    assert!(ada.under_way());
    ada.chord('z', false);
    std::thread::sleep(LINE * 8);
    assert_eq!(agree(&mut ada, &mut grace, |_| true), before);

    // Both at the same place: whatever the order, both keep every letter and see the same.
    for page in [&mut ada, &mut grace] {
        page.caret("d.value.indexOf('middle')");
    }
    for _ in 0..12 {
        ada.key('x');
        grace.key('y');
    }
    let mixed = agree(&mut ada, &mut grace, |t| t.len() == before.len() + 24);
    let count = |c: char| mixed.matches(c).count() - before.matches(c).count();
    assert_eq!((count('x'), count('y')), (12, 12), "{mixed:?}");

    // A tab closed and opened again keeps taking what is typed.
    ada.eval("actions.close_editor()");
    assert_eq!(ada.text(), "");
    ada.open_a();
    ada.caret("0");
    ada.key('>');
    let last = agree(&mut ada, &mut grace, |t| t.starts_with('>'));
    assert_eq!(last, format!(">{mixed}"));

    ada.chord('s', false);
    ada.until(
        "document.getElementById('live').textContent === 'Saved a.txt'",
        SOON,
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), last);
    let journal = owner.call("room.history", json!({})).unwrap().to_string();
    for id in [&ada_id, &grace_id] {
        assert!(journal.contains(id.as_str()), "{id} is an author");
    }

    // The guest's link is withdrawn: the sign-in, and nothing else; the two go on.
    guest.until(
        &format!("document.getElementById('doc').value === {}", json!(last)),
        SOON,
    );
    let since = Instant::now();
    owner
        .call("room.revoke_link", json!({"id": guest_id}))
        .unwrap();
    guest.until(SIGNED_OUT, SOON);
    let took = since.elapsed();
    assert!(took < Duration::from_secs(1) + LINE * 4, "{took:?}");
    guest.only_the_sign_in();
    guest.fill("credential", &guest_link);
    guest.click("enter");
    guest.until(&format!("{said} === {refused:?}"), SOON);
    guest.only_the_sign_in();
    grace.caret("d.value.length");
    grace.key('.');
    agree(&mut ada, &mut grace, |t| t == format!("{last}."));

    for page in [&mut ada, &mut grace, &mut guest] {
        page.fails_nowhere();
    }
    eprintln!("typed at once: {at_once} keys, undo: {presses}, link ended after {took:?}");
}

/// `SPEC-0383` behaviours 20, 21, 24 and 25: signing in, finding a file, editing and saving it, a second
/// file, changing between them and closing one, with the keyboard alone and by the chords
/// a browser lets the page have outside fullscreen.
#[test]
#[ignore = "needs an installed Chromium and a built ferris-idea-serve"]
fn a_file_is_edited_by_keyboard_alone() {
    use super::sharing::Hand::Keys;
    let f = fixture();
    let file = f.project.join("a.txt");
    std::fs::write(&file, START).unwrap();
    std::fs::write(f.project.join("b.txt"), "second\n").unwrap();
    let port = free_port();
    let origin = format!("https://localhost:{port}");
    let server = Server::start(&f, port, &origin);
    let mut page = open_page(&f, &origin);
    page.enter(Keys, "credential");
    page.call("Input.insertText", json!({"text": server.secret}));
    page.press_key("Enter", 13);
    page.until(SIGNED_IN, SOON);

    let shows = |name: &str| {
        format!("document.getElementById('doc').getAttribute('aria-label') === 'Editor, {name}'")
    };
    // From the tree into a file: the arrows, Enter, then Escape for the editor.
    let into = |page: &mut Browser, name: &str| {
        let on = format!("document.activeElement.dataset.path === {name:?}");
        page.press_key("Home", 36);
        for _ in 0..20 {
            if page.eval(&on) == json!(true) {
                break;
            }
            page.press_key("ArrowDown", 40);
        }
        assert_eq!(page.eval(&on), true, "the arrows do not reach {name}");
        page.press_key("Enter", 13);
        page.until(&shows(name), SOON);
        page.press_key("Escape", 27);
        assert_eq!(page.eval("document.activeElement.id"), "doc");
    };
    into(&mut page, "a.txt");
    page.eval("document.getElementById('doc').setSelectionRange(0, 0)");
    for c in "keys ü\n".chars() {
        page.key(c);
    }
    assert_eq!(page.text(), format!("keys ü\n{START}"));
    page.chord('s', false);
    page.until(
        "document.getElementById('live').textContent === 'Saved a.txt'",
        SOON,
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        format!("keys ü\n{START}")
    );

    // Back to the tree, the other file, and between the two.
    let mac = cfg!(target_os = "macos");
    page.keys(if mac { 4 } else { 1 }, "Digit1", "1", 49);
    into(&mut page, "b.txt");
    if mac {
        page.keys(10, "BracketRight", "]", 221);
    } else {
        page.keys(1, "ArrowRight", "ArrowRight", 39);
    }
    page.until(&shows("a.txt"), SOON);
    if mac {
        page.keys(10, "BracketLeft", "[", 219);
    } else {
        page.keys(1, "ArrowLeft", "ArrowLeft", 37);
    }
    page.until(&shows("b.txt"), SOON);
    page.keys(if mac { 10 } else { 9 }, "KeyW", "w", 87);
    page.until(&shows("a.txt"), SOON);
    let tabs = "document.getElementById('tabs').children.length";
    assert_eq!(page.eval(tabs), 1);
    page.fails_nowhere();
}
