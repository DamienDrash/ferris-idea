//! `SPEC-0016` v7 AK-20, in a window of the test harness: the connection dialog names what a
//! weaker SSL mode does not check, with "Use verify-full" one click away; a connection saved with
//! such a mode gets the same text in the status line.

#![cfg(target_os = "macos")]

use ferris_idea_database::SslMode;
use ferris_idea_workbench::{Dialect, WorkbenchView, semantics};
use gpui::{TestAppContext, VisualTestContext, px};

#[gpui::test]
fn a_weaker_ssl_mode_is_named_with_the_stronger_one_click_away(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("ferris-idea-ssl-warning-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(885.)));
    bench.update_in(cx, |b, window, cx| {
        b.open_connection_dialog(None, window, cx)
    });
    cx.run_until_parked();
    let dialog = bench
        .read_with(cx, |b, _| b.connection_dialog())
        .expect("the dialog is open");
    let shown = |cx: &mut VisualTestContext, id: &str| {
        cx.run_until_parked();
        cx.update(|window, _| {
            semantics::tree(semantics::window_id(window))
                .is_some_and(|t| t.iter().any(|n| n.test_id() == Some(id)))
        })
    };
    dialog.update(cx, |d, cx| {
        d.set_dialect(Dialect::PostgreSql, cx);
        d.set_field("Name", "shop", cx);
        d.set_field("Host", "db.example", cx);
    });
    assert!(
        !shown(cx, "conn-ssl-stronger"),
        "verify-full warns about nothing"
    );
    dialog.update(cx, |d, cx| d.set_ssl(SslMode::Require, cx));
    assert!(shown(cx, "conn-ssl-stronger"), "require is named");
    let text = dialog
        .read_with(cx, |d, _| d.ssl_warning())
        .expect("a warning for require")
        .text();
    assert!(text.contains("certificate is not verified"), "{text}");
    // One click on "Use verify-full" restores the checks, and the warning goes.
    dialog.update(cx, |d, cx| d.set_ssl(SslMode::VerifyFull, cx));
    assert!(!shown(cx, "conn-ssl-stronger"));
    // Saved with `require` anyway: kept, and the status line says what is not checked.
    dialog.update(cx, |d, cx| {
        d.set_ssl(SslMode::Require, cx);
        d.save(cx);
    });
    let mut status = None;
    for _ in 0..100 {
        cx.run_until_parked();
        status = bench.read_with(cx, |b, _| b.status_note().map(str::to_owned));
        if status.as_deref().is_some_and(|s| s.contains("saved")) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let status = status.unwrap_or_default();
    assert!(
        status.starts_with("Connection `shop` saved. SSL require: ")
            && status.contains("certificate is not verified"),
        "{status}"
    );
    let file = std::fs::read_to_string(root.join(".ferris-idea/connections.toml")).unwrap();
    assert!(
        file.contains("ssl = \"require\""),
        "the choice is kept: {file}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
