//! `SPEC-0096` v8 AK-12 and AK-13 in a window of the test harness against a local server: a
//! response handler does not run until a person presses Approve and Run above the response (a
//! control the UI driver refuses), then its results reach Output and its global the next request;
//! the window's cookies go with Run All and Clear HTTP Cookies forgets them.

#![cfg(target_os = "macos")]

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics::{self, Effect};
use ferris_idea_workbench::{ServicesView, WorkbenchView};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

/// `/login` sets a cookie and answers a token; anything else answers `{}`. Each request's first
/// line and `Cookie` header go to the receiver.
fn server() -> (u16, Receiver<(String, Option<String>)>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
            let (mut first, mut cookie, mut line) = (String::new(), None, String::new());
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                if first.is_empty() {
                    first = line.trim_end().to_owned();
                } else if let Some(v) = line.to_ascii_lowercase().strip_prefix("cookie:") {
                    cookie = Some(v.trim().to_owned());
                }
                line.clear();
            }
            let (extra, body) = if first.starts_with("GET /login ") {
                ("Set-Cookie: session=abc; Path=/\r\n", r#"{"token": "t-1"}"#)
            } else {
                ("", "{}")
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\n\r\n{body}",
                body.len()
            );
            if tx.send((first, cookie)).is_err() {
                break;
            }
        }
    });
    (port, rx)
}

fn node(cx: &mut VisualTestContext, id: &str) -> Option<ferris_idea_uidriver::tree::UiNode> {
    cx.run_until_parked();
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))?
            .iter()
            .find(|n| n.test_id() == Some(id))
            .cloned()
    })
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let r = node(cx, id)
        .unwrap_or_else(|| panic!("no control {id} in view"))
        .bounds();
    let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// The Services window once its run ended and `until` holds.
fn services(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
    until: impl Fn(&ServicesView) -> bool,
) -> Entity<ServicesView> {
    for _ in 0..500 {
        cx.run_until_parked();
        if let Some(s) = bench.read_with(cx, |b, _| b.services_view())
            && s.read_with(cx, |s, _| !s.running() && until(s))
        {
            return s;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the run did not end as expected");
}

fn output(s: &Entity<ServicesView>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    s.read_with(cx, |s, _| s.output_entries().to_vec())
}

/// A project whose `api.http` has a login request with a response handler, open with the keys in the
/// editor.
struct Project {
    root: PathBuf,
    approvals: PathBuf,
    seen: Receiver<(String, Option<String>)>,
    bench: Entity<WorkbenchView>,
}

fn project<'a>(tag: &str, cx: &'a mut TestAppContext) -> (Project, &'a mut VisualTestContext) {
    let (port, seen) = server();
    let root = std::env::temp_dir().join(format!(
        "ferris-idea-http-scripts-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(
        root.join("api.http"),
        format!(
            "### login\nGET http://127.0.0.1:{port}/login\n\n> {{%\nclient.test(\"ok\", function () {{ client.assert(response.status === 200); }});\nclient.global.set(\"token\", response.body.token);\n%}}\n\n### me\nGET http://127.0.0.1:{port}/me?t={{{{token}}}}\n"
        ),
    )
    .unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let settings = root.join(".test-settings");
    std::fs::create_dir_all(&settings).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    let approvals = settings.join("http-script-approvals.json");
    bench.update(cx, |b, _| {
        b.set_http_scripts(
            ferris_idea_http_script::Runner::InProcess,
            approvals.clone(),
        )
    });
    let file = root.join("api.http");
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    let project = Project {
        root,
        approvals,
        seen,
        bench,
    };
    (project, cx)
}

#[gpui::test]
fn a_handler_runs_only_after_approval_in_the_window(cx: &mut TestAppContext) {
    let (project, cx) = project("click", cx);
    let Project {
        root,
        approvals,
        seen,
        bench,
    } = project;

    // ⌘↩ on the login request: the response comes, the handler waits for approval.
    cx.simulate_keystrokes("cmd-enter");
    let s = services(&bench, cx, |s| s.pending_script().is_some());
    assert_eq!(
        seen.recv().unwrap(),
        ("GET /login HTTP/1.1".to_owned(), None)
    );
    assert!(
        output(&s, cx)
            .iter()
            .any(|(l, red)| !red && l.contains("did not run") && l.contains("approve")),
        "{:?}",
        output(&s, cx)
    );
    assert!(bench.read_with(cx, |b, _| b.http_session().globals().is_empty()));
    assert!(!approvals.exists());
    // The script is shown in full, and Approve and Run is reserved for the person.
    let source = node(cx, "services-script-source").expect("the script is shown");
    assert!(
        source
            .name()
            .unwrap_or_default()
            .contains("client.global.set")
    );
    let approve = node(cx, "services-script-approve").expect("Approve and Run is drawn");
    assert_eq!(approve.effects, Some(vec![Effect::Trust]));

    // The person approves: the script runs on the response shown and sets the global.
    click(cx, "services-script-approve");
    let s = services(&bench, cx, |s| {
        s.output_entries()
            .iter()
            .any(|(l, _)| l.starts_with("Response handler script: 1 test, 0 failed"))
    });
    assert!(s.read_with(cx, |s, _| s.pending_script().is_none()));
    assert!(
        approvals.exists(),
        "the approval is stored outside the project"
    );
    assert_eq!(
        bench.read_with(cx, |b, _| b.http_session().globals().get("token").cloned()),
        Some("t-1".to_owned())
    );

    // Run All: the approved handler runs without a question, the global and the cookie go along.
    bench.update_in(cx, |b, window, cx| b.run_all_http_requests(window, cx));
    services(&bench, cx, |s| {
        s.output_entries()
            .iter()
            .filter(|(l, _)| l.starts_with("Response handler script"))
            .count()
            == 2
    });
    assert_eq!(seen.recv().unwrap().1.as_deref(), Some("session=abc"));
    assert_eq!(
        seen.recv().unwrap(),
        (
            "GET /me?t=t-1 HTTP/1.1".to_owned(),
            Some("session=abc".to_owned())
        )
    );

    // Tools › HTTP Client › Clear HTTP Cookies forgets cookies and globals.
    bench.update(cx, |b, cx| b.clear_http_cookies(cx));
    assert!(bench.read_with(cx, |b, _| {
        b.http_session()
            .cookies
            .list(std::time::SystemTime::now())
            .is_empty()
    }));
    assert!(bench.read_with(cx, |b, _| b.http_session().globals().is_empty()));
    // Nothing of the session reached a file of the project or of the settings: no file holds the
    // cookie or the token (the window's own state under `.ferris-idea` included).
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p != approvals {
                let text = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                assert!(
                    !text.contains("session=abc") && !text.contains("t-1"),
                    "{} holds a session value",
                    p.display()
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Longer than a key waits after the focus came to the button.
fn rest() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

/// Whether an approval was stored.
fn approved(p: &Project) -> bool {
    p.approvals.exists()
}

/// AK-14: Approve and Run by keyboard alone. A key of the person presses it, a key of a program, a
/// held key, a key pressed before the button was reached or right after, and the person's key on a button
/// that a program moved the focus to do not.
#[gpui::test]
fn only_the_persons_key_approves(cx: &mut TestAppContext) {
    let (p, cx) = project("keys", cx);
    cx.simulate_keystrokes("cmd-enter");
    let s = services(&p.bench, cx, |s| s.pending_script().is_some());
    let message = node(cx, "services-script-message").expect("the banner says why");
    assert_eq!(message.live(), Some("polite"));
    let button = |cx: &mut VisualTestContext| {
        let focused = cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            tree.focused().and_then(|n| n.test_id().map(str::to_owned))
        });
        focused.as_deref() == Some("services-script-approve")
    };
    let waits = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        s.read_with(cx, |s, _| s.pending_script().is_some())
    };

    // In the tool window, not on the button: Enter and Space approve nothing.
    cx.update(|window, cx| window.focus(&s.read(cx).focus(), cx));
    cx.simulate_keystrokes("enter space");
    assert!(waits(cx) && !button(cx));
    // Tab reaches it, Tab and Escape leave it.
    cx.simulate_keystrokes("tab");
    assert!(node(cx, "services-script-approve").is_some() && button(cx));
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert!(!button(cx));
    cx.simulate_keystrokes("shift-tab escape");
    cx.run_until_parked();
    assert!(!button(cx) && waits(cx));
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();

    // Enter right after Tab was meant for something else.
    cx.simulate_keystrokes("enter");
    assert!(waits(cx) && button(cx), "the script was not looked at yet");
    rest();

    // A program's key: refused, and it says so.
    for key in ["enter", "space"] {
        semantics::synthesizing(|| cx.simulate_keystrokes(key));
        assert!(waits(cx), "{key} of a program approved");
        assert!(node(cx, "services-script-refused").is_some());
    }
    // A key held down since before.
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert!(waits(cx), "a held key approved");
    assert!(!approved(&p));
    assert!(button(cx));

    // A program moves the focus to the button and waits for the person's next Enter.
    cx.simulate_keystrokes("escape");
    semantics::synthesizing(|| cx.simulate_keystrokes("tab"));
    cx.run_until_parked();
    assert!(button(cx) && node(cx, "services-script-refused").is_none());
    rest();
    cx.simulate_keystrokes("enter");
    assert!(waits(cx), "the person's key on a button a program chose");
    let why = node(cx, "services-script-refused").expect("it says why");
    assert!(why.raw_value().unwrap().contains("moved the focus"));
    cx.simulate_keystrokes("escape tab");
    cx.run_until_parked();
    assert!(button(cx) && node(cx, "services-script-refused").is_none());

    // Another run asks anew: the focus does not stay on the button above the new script.
    p.bench
        .update_in(cx, |b, window, cx| b.run_all_http_requests(window, cx));
    services(&p.bench, cx, |s| s.output_entries().len() > 2);
    cx.run_until_parked();
    assert!(!button(cx), "the new script was not looked at yet");
    p.bench
        .update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    cx.simulate_keystrokes("cmd-enter");
    let s = services(&p.bench, cx, |s| s.pending_script().is_some());
    cx.update(|window, cx| window.focus(&s.read(cx).focus(), cx));
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert!(button(cx));

    // The person's key.
    rest();
    cx.simulate_keystrokes("enter");
    let s = services(&p.bench, cx, |s| {
        s.output_entries()
            .iter()
            .any(|(l, _)| l.starts_with("Response handler script: 1 test, 0 failed"))
    });
    assert!(s.read_with(cx, |s, _| s.pending_script().is_none()));
    assert!(approved(&p));
    let keys = cx.update(|window, cx| s.read(cx).focus().is_focused(window));
    assert!(keys, "the tool window keeps the keys");
    let _ = std::fs::remove_dir_all(&p.root);
}
