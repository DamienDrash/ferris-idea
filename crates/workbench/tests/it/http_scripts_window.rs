//! `SPEC-0096` v8 AK-12 and AK-13 in a window of the test harness against a local server: a
//! response handler does not run until a person presses Approve and Run above the response (a
//! control the UI driver refuses), then its results reach Output and its global the next request;
//! the window's cookies go with Run All and Clear HTTP Cookies forgets them.

#![cfg(target_os = "macos")]

use std::io::{BufRead, Write};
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

#[gpui::test]
fn a_handler_runs_only_after_approval_in_the_window(cx: &mut TestAppContext) {
    let (port, seen) = server();
    let root =
        std::env::temp_dir().join(format!("ferris-idea-http-scripts-{}", std::process::id()));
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
