//! `SPEC-0363` behaviour 68 (AK-56): what a screen reader is told about the sessions of the AI Chat
//! window, each change once. A fake agent, no model, no network.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;
use std::time::Duration;

use ferris_idea_uidriver::Live;
use ferris_idea_workbench::semantics;
use gpui::{TestAppContext, VisualTestContext};

use crate::agents_window::until;
use crate::ai_window::{
    agent, close_and_clean, dock_agent, draw, folders, host, node, start, window,
};

/// The sentences spoken so far, by the id each one has.
type Heard = BTreeMap<String, (String, Live)>;

fn listen(cx: &mut VisualTestContext, heard: &mut Heard) {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        for n in tree.iter() {
            let id = n.test_id().unwrap_or_default();
            if let Some(live) = n.node.live().filter(|_| id.starts_with("spoken-")) {
                let words = n.raw_value().unwrap_or_default().to_owned();
                heard.insert(id.to_owned(), (words, live));
            }
        }
    });
}

/// How often `sentence` was spoken, and how urgent.
fn times(heard: &Heard, sentence: &str) -> Vec<Live> {
    let said = heard.values().filter(|(words, _)| words == sentence);
    said.map(|(_, live)| *live).collect()
}

/// Listens until `sentence` was spoken and for two seconds more.
#[track_caller]
fn hear(cx: &mut VisualTestContext, heard: &mut Heard, sentence: &str) -> Vec<Live> {
    until(cx, 10, sentence, |cx| {
        listen(cx, heard);
        !times(heard, sentence).is_empty()
    });
    more(cx, heard);
    times(heard, sentence)
}

fn more(cx: &mut VisualTestContext, heard: &mut Heard) {
    for _ in 0..8 {
        cx.executor().advance_clock(Duration::from_millis(250));
        listen(cx, heard);
    }
}

#[gpui::test]
fn a_request_and_its_active_button_are_spoken_once(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-spoken-ask", &dock_agent(true));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "dock");
    let field = bench.read_with(cx, |b, cx| b.ai_chat_view().unwrap().read(cx).focus(cx));
    cx.update(|window, cx| window.focus(&field, cx));
    let mut heard = Heard::new();
    listen(cx, &mut heard);
    host(&root).prompt(&id, "command").unwrap();
    until(cx, 10, "the request", |cx| {
        listen(cx, &mut heard);
        node(cx, "ai-allow-1").is_some()
    });
    let active = hear(cx, &mut heard, "Allow once is active");
    assert_eq!(active, [Live::Polite]);
    let asks: Vec<_> = heard
        .values()
        .filter(|(words, _)| words.contains("is waiting for your approval"))
        .collect();
    assert_eq!(asks.len(), 1, "{heard:?}");
    assert_eq!(asks[0].1, Live::Assertive, "the keyboard is in the window");
    close_and_clean(cx, &root);
}

#[gpui::test]
fn a_turn_is_spoken_once_with_the_window_closed(cx: &mut TestAppContext) {
    let (root, settings) = folders("ai-spoken-turn", &agent("one", "One"));
    let (bench, cx) = window(&root, &settings, cx);
    let id = start(&bench, cx, "one");
    let mut heard = Heard::new();
    more(cx, &mut heard);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    assert!(
        node(cx, "ai-session-switcher").is_none(),
        "the window is closed"
    );
    host(&root).prompt(&id, "hello").unwrap();
    assert_eq!(hear(cx, &mut heard, "One finished turn 1"), [Live::Polite]);
    assert!(
        heard.values().all(|(words, _)| !words.contains("working")),
        "work in progress is not spoken: {heard:?}"
    );
    host(&root).prompt(&id, "links").unwrap();
    let with_files = "One finished turn 2, 1 file changed";
    assert_eq!(hear(cx, &mut heard, with_files), [Live::Polite]);
    assert!(times(&heard, "One finished turn 2").is_empty(), "{heard:?}");
    // Open again, to end the session.
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    close_and_clean(cx, &root);
}
