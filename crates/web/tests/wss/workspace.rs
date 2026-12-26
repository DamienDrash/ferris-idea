//! `SPEC-0383` AK-15 to AK-18: an isolated workspace used with nothing but a browser, on a self-hosted server
//! with a real container engine: once with the mouse, once with the keyboard alone, and what an editor sees of it.
//! The server is set up as
//! `docs/SELF_HOSTING.md` says, with one project that has `a.txt` and the run configurations below, on a machine
//! that may be thrown away. `FERRIS_IDEA_TEST_SELFHOST` names a folder that holds its `origin`, the owner's
//! `secret`, an enrolment code each in `Ada`, `Ben` and `Eve`, and `key.pem`, the key of its certificate:
//! `cargo test -p ferris-idea-web --test wss -- --ignored a_workspace_from_nothing_but_a_browser`
//! (`FERRIS_IDEA_TEST_RESOLVE` leads its name to another place: `MAP ide.example.org:443 127.0.0.1:18443`).
//!
//! ```toml
//! [[run]]
//! name = "hello"
//! command = ["sh", "-c", "echo out; echo '<b>bold</b>' >&2; exit 3"]
//! [[run]]
//! name = "slow"
//! command = ["sh", "-c", "echo begun; sleep 600"]
//! ```

use super::sharing::{
    Hand::{self, Keys, Mouse},
    ROOM, new_link,
};
use super::two_people::open_page;
use super::*;

const SOON: Duration = Duration::from_secs(20);
/// A first start may fetch an image.
const START: Duration = Duration::from_secs(300);

fn text(id: &str) -> String {
    format!("document.getElementById('{id}').textContent")
}

/// The text of the shown terminal, wrapped lines joined.
fn shows(what: &str) -> String {
    format!(
        "[...document.querySelectorAll('#term-back .row, #term-screen .row')]\
         .map((r) => r.textContent.trimEnd()).join('\\n').includes({what:?})"
    )
}

impl Browser {
    /// Types a line and Enter as the keyboard sends them, to whatever has the focus.
    fn line(&mut self, line: &str) {
        for c in line.chars() {
            self.key(c);
        }
        self.press_key("Enter", 13);
    }

    fn control(&mut self, letter: char, shift: bool) {
        let modifiers = 2 + if shift { 8 } else { 0 };
        for kind in ["rawKeyDown", "keyUp"] {
            let key = json!({"type": kind, "modifiers": modifiers, "key": letter.to_string(),
                "code": format!("Key{}", letter.to_ascii_uppercase()),
                "windowsVirtualKeyCode": letter.to_ascii_uppercase() as u32});
            self.call("Input.dispatchKeyEvent", key);
        }
    }

    fn width(&mut self, width: u32) {
        let size = json!({"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": false});
        self.call("Emulation.setDeviceMetricsOverride", size);
    }

    /// The terminal's size as the program in it sees it.
    fn stty(&mut self, mark: &str) -> u32 {
        self.line(&format!("echo {mark}=$(stty size | cut -d' ' -f2)="));
        let found = format!(
            "((document.getElementById('term-drawn').textContent.match(/{mark}=(\\d+)=/) || [])[1] || '')"
        );
        self.until(&format!("{found} !== ''"), SOON);
        self.eval(&found).as_str().unwrap().parse().unwrap()
    }
}

#[test]
#[ignore = "needs an installed Chromium and a self-hosted server with a container engine"]
fn a_workspace_from_nothing_but_a_browser() {
    let folder = PathBuf::from(std::env::var_os("FERRIS_IDEA_TEST_SELFHOST").expect("its folder"));
    let read = |name: &str| {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        text.trim().to_owned()
    };
    let f = Fixture {
        key: folder.join("key.pem"),
        ..fixture()
    };
    let origin = read("origin");
    let state = text("space-state");
    let is = |what: &str| format!("{state} === 'Workspace {what}'");

    let mut owner = open_page(&f, &origin);
    owner.fill("credential", &read("secret"));
    owner.press_key("Enter", 13);
    owner.until(SIGNED_IN, SOON);
    owner.click("share");
    owner.until("!document.getElementById('start-room').hidden", SOON);
    owner.click("start-room");
    owner.until(&format!("{ROOM}.endsWith(' · admin')"), SOON);
    // An editor runs nothing: the page says how to come to it and offers no such control.
    let offers_nothing = |page: &mut Browser| {
        let shown = "['term-open', 'run-open', 'space-start', 'space-stop', 'space-again'].filter((id) => \
            !document.getElementById(id).hidden)";
        assert_eq!(page.eval(shown), json!([]));
        let refused = "Promise.all([['term.open', { cols: 80, rows: 24 }], ['run.start', { name: 'hello' }], \
            ['container.plan'], ['container.start'], ['container.stop']].map(([m, p]) => \
            conn.call(m, p).then(() => m + ' ran', (e) => e.code)))";
        assert_eq!(page.eval(refused), json!(vec!["not_granted"; 5]));
    };
    let mut enter = |name: &str, hand: Hand| {
        let link = new_link(&mut owner, hand);
        let mut page = open_page(&f, &origin);
        page.join_with(hand, &read(name), &link);
        let there = |role: &str| format!("{SIGNED_IN} && {ROOM}.endsWith(' · {role}')");
        page.until(&there("editor"), SOON);
        offers_nothing(&mut page);
        let row = format!("{}.includes('{name} · editor')", text("share-people"));
        owner.until(&row, SOON);
        if name != "Eve" {
            owner.press_role(hand, name, "Runner");
            owner.until(
                "Boolean(document.querySelector('#share-dialog .question'))",
                SOON,
            );
            owner.press(hand, "Make Runner");
            page.until(&there("runner"), SOON);
        }
        page
    };
    let mut ada = enter("Ada", Mouse);
    let mut ben = enter("Ben", Keys);
    let mut eve = enter("Eve", Mouse);
    owner.click("share-close");

    // With the mouse: state, start, terminal, run. The others see the state without a step of their own.
    ada.until(&is("stopped"), SOON);
    ada.click("term-open");
    ada.click("term-workspace");
    ada.until("!document.getElementById('space-start').hidden", SOON);
    ada.pictures("workspace-stopped");
    ada.click("space-start");
    ada.until(&format!("{state}.startsWith('Workspace starting')"), SOON);
    ada.until(&is("running"), START);
    for page in [&mut ben, &mut eve, &mut owner] {
        page.until(&is("running"), SOON);
    }
    offers_nothing(&mut eve);
    eve.click("space-state");
    let how = "!document.getElementById('space-role').hidden && document.getElementById('space-changes').children.length === 0";
    eve.until(how, SOON);
    eve.pictures("workspace-editor");
    ada.pictures("workspace-running");
    ada.click("term-open");
    ada.click("term-new");
    ada.until("document.activeElement.id === 'term-input'", SOON);
    ada.line("echo $((6*7))-done; printf '<b id=x>bold</b> \\033[31mred\\033[0m \\033]8;;https://x.test\\007link\\n'");
    ada.until(&shows("42-done\n<b id=x>bold</b> red link"), SOON);
    let active = "document.querySelectorAll('#terminal a, #terminal b, #terminal [id=x]').length";
    assert_eq!(ada.eval(active), 0, "output is text");
    ada.pictures("terminal");
    ada.width(1400);
    let wide = ada.stty("wide");
    ada.width(700);
    let limit = Instant::now();
    let mut narrow = ada.stty("n0");
    while narrow >= wide {
        assert!(limit.elapsed() < SOON, "{narrow} columns, before {wide}");
        std::thread::sleep(Duration::from_millis(200));
        narrow = ada.stty(&format!("n{}", limit.elapsed().as_millis()));
    }
    ada.call("Emulation.clearDeviceMetricsOverride", json!({}));
    // Far more than the credit and the lines that stay.
    ada.line("seq 200000; echo flood-$((1+1))");
    ada.until(&shows("200000\nflood-2"), Duration::from_secs(60));
    let back = ada.eval("document.querySelectorAll('#term-back .row').length");
    assert_eq!(back, 1000);
    ada.click("run-open");
    ada.until(
        "document.querySelectorAll('#run-configs button').length === 2",
        SOON,
    );
    ada.click_named("Run hello");
    let about = text("run-about");
    ada.until(
        &format!("{about} === 'hello 1 ended with exit code 3.'"),
        SOON,
    );
    let rows = "[...document.querySelectorAll('#run-output .row')].map((r) => r.className + ':' + r.textContent).sort()";
    assert_eq!(ada.eval(rows), json!(["row error:<b>bold</b>", "row:out"]));
    ada.pictures("run");
    ada.click_named("Run slow");
    ada.until(&format!("{}.includes('begun')", text("run-output")), SOON);
    ada.click("run-stop");
    ada.until(&format!("{about} === 'slow 2 was stopped.'"), SOON);

    // With the keyboard alone, and out of the terminal by the chord it names.
    ben.eval("document.getElementById('signout').focus()");
    ben.by_keyboard("Terminal");
    ben.until("document.activeElement.id === 'term-new'", SOON);
    ben.press_key("Enter", 13);
    ben.until("document.activeElement.id === 'term-input'", SOON);
    ben.line("echo ben-$((2*4)); cat -v");
    ben.until(&shows("ben-8"), SOON);
    ben.press_key("Escape", 27);
    ben.press_key("Tab", 9);
    ben.line("x");
    // The program got both keys: `cat -v` writes Escape as ^[, and the tab is blanks on the screen.
    let both = r"[...document.querySelectorAll('#term-screen .row')].some((r) => /\^\[\s+x/.test(r.textContent))";
    ben.until(both, SOON);
    assert_eq!(ben.eval("document.activeElement.id"), "term-input");
    ben.control('c', false);
    ben.line("echo again-$((3*3))");
    ben.until(&shows("again-9"), SOON);
    ben.control('E', true);
    assert_eq!(ben.eval("document.activeElement.id"), "doc");
    ben.by_keyboard("Run");
    ben.until("document.activeElement.id === 'run-title'", SOON);
    ben.until(
        "document.querySelectorAll('#run-configs button').length === 2",
        SOON,
    );
    ben.by_keyboard("Run hello");
    ben.until(
        &format!("{about} === 'hello 1 ended with exit code 3.'"),
        SOON,
    );
    ben.by_keyboard("Hide Run");
    assert_eq!(ben.eval("document.activeElement.id"), "run-open");
    ben.by_keyboard("Workspace running");
    ben.by_keyboard("Stop…");
    ben.by_keyboard("Stop Workspace");

    // Everybody's programs ended, and each page says so.
    let ends = Duration::from_secs(60);
    for page in [&mut ada, &mut ben, &mut eve, &mut owner] {
        page.until(&is("stopped"), ends);
    }
    ada.click("term-open");
    let ended = format!(
        "{} === 'Terminal 1 ended with the workspace.'",
        text("term-end")
    );
    ada.until(&ended, SOON);
    assert_eq!(ada.eval("document.getElementById('term-new').hidden"), true);
    ada.pictures("terminal-ended");

    // The other way round: started by keyboard, stopped with the mouse after a second thought.
    ben.until("!document.getElementById('space-start').hidden", SOON);
    ben.by_keyboard("Start Workspace");
    ada.until(&is("running"), START);
    ada.click("space-state");
    ada.click("space-stop");
    ada.pictures("workspace-stop");
    ada.click("space-keep");
    assert_eq!(ada.eval("document.activeElement.id"), "space-stop");
    assert_eq!(ada.eval(&is("running")), true);

    // Ben's role is lowered while the workspace runs: his terminal ends, his page comes back as an editor's.
    ben.by_keyboard("Terminal");
    ben.by_keyboard("New Terminal");
    ben.until("document.activeElement.id === 'term-input'", SOON);
    owner.click("share");
    let row = format!("{}.includes('Ben · runner')", text("share-people"));
    owner.until(&row, SOON);
    owner.press_role(Mouse, "Ben", "Editor");
    let lowered = format!(
        "{SIGNED_IN} && {ROOM}.endsWith(' · editor') && {}",
        is("running")
    );
    ben.until(&lowered, SOON);
    offers_nothing(&mut ben);
    assert_eq!(ben.eval("document.getElementById('terminal').hidden"), true);
    owner.click("share-close");
    ada.click("space-stop");
    ada.click("space-end");
    for page in [&mut ada, &mut ben, &mut eve, &mut owner] {
        page.until(&is("stopped"), ends);
        page.fails_nowhere();
    }
}
