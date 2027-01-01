//! OBS-0130 A24 and A25 (PARITY row F-082) without a screen: an inline suggestion taken word by
//! word and line by line and asked for with a key (`SPEC-0162` v3), and inline completion with a
//! model and an endpoint of its own and the fill-in-the-middle form of the completions API
//! (`SPEC-0157` v3). Real key and mouse events go to a window of the test harness; the assistant
//! talks to fake OpenAI-compatible endpoints on 127.0.0.1 (the harness of
//! `ai_assistant_handtests`). No real provider, no key, nothing beyond the loopback address.

#![cfg(target_os = "macos")]

use std::path::Path;

use ferris_idea_workbench::appearance::CurrentIdeSettings;
use ferris_idea_workbench::settings_model::Page;
use gpui::{TestAppContext, VisualTestContext, px};

use super::ai_assistant_handtests::{
    Bench, Fake, SUGGESTION_SECS, Seen, click, draw, ghost, keys, on, open_at, pause, settings,
    status, text, type_text, until, window, workspace,
};

/// The settings of the window now, with `change` made to them.
fn change_settings(
    cx: &mut VisualTestContext,
    change: impl FnOnce(&mut ferris_idea_core::IdeSettings),
) {
    cx.update(|_, cx| {
        let mut s = cx.global::<CurrentIdeSettings>().0.clone();
        change(&mut s);
        cx.set_global(CurrentIdeSettings(s));
    });
    draw(cx);
}

fn inline_requests(fake: &Fake) -> Vec<Seen> {
    fake.seen()
        .into_iter()
        .filter(|s| s.inline() || (s.line.contains("/completions ") && !s.chat()))
        .collect()
}

fn two_lines(s: &Seen) -> String {
    if s.inline() {
        " a + b;\n    s".into()
    } else {
        "Fine.".into()
    }
}

const LIB: &str = "pub fn add(a: i32, b: i32) -> i32 {\n    \n}\n";

/// SPEC-0162 v3 AK-7: with automatic inline completion off nothing goes while typing; the key
/// asks once; ⌥→ takes a word and ⌘→ a line with the rest kept, Tab the remainder, Undo one part;
/// without a suggestion ⌥→ moves the caret; with the assistant off the key names why.
#[gpui::test]
fn inline_suggestion_is_taken_word_by_word_line_by_line_and_asked_with_a_key(
    cx: &mut TestAppContext,
) {
    let fake = Fake::start(None, two_lines);
    let root = workspace("inline-parts", &[("src/lib.rs", LIB)]);
    let s = on(&fake.endpoint);
    assert!(
        !s.ai.inline_completion,
        "automatic inline completion stays off"
    );
    let (bench, cx) = window(&root, s, cx);
    let lib = root.join("src/lib.rs");
    open_at(&bench, cx, &lib, 1, 4);
    type_text(cx, "let s =");
    pause(cx, 900);
    assert!(
        inline_requests(&fake).is_empty(),
        "nothing is sent while typing"
    );

    // ⇧⌥\ asks once, at once.
    keys(cx, "shift-alt-\\");
    until(cx, SUGGESTION_SECS, "the asked suggestion is shown", |cx| {
        ghost(&bench, cx).as_deref() == Some(" a + b;\n    s")
    });
    assert_eq!(inline_requests(&fake).len(), 1);
    assert!(
        !status(&bench, cx).contains("Asking"),
        "{}",
        status(&bench, cx)
    );

    // ⌥→ takes the next word, the rest stays shown.
    keys(cx, "alt-right");
    assert!(
        text(&bench, cx).contains("    let s = a\n"),
        "{}",
        text(&bench, cx)
    );
    assert_eq!(ghost(&bench, cx).as_deref(), Some(" + b;\n    s"));
    // ⌘→ takes the rest of the line.
    keys(cx, "cmd-right");
    assert!(
        text(&bench, cx).contains("    let s = a + b;\n}"),
        "{}",
        text(&bench, cx)
    );
    assert_eq!(ghost(&bench, cx).as_deref(), Some("\n    s"));
    pause(cx, 900);
    assert_eq!(
        inline_requests(&fake).len(),
        1,
        "nothing new is asked for the rest"
    );
    // Tab the remainder; one Undo takes back that part only.
    keys(cx, "tab");
    assert!(
        text(&bench, cx).contains("let s = a + b;\n    s\n}"),
        "{}",
        text(&bench, cx)
    );
    assert_eq!(ghost(&bench, cx), None);
    keys(cx, "cmd-z");
    assert!(
        text(&bench, cx).contains("    let s = a + b;\n}"),
        "{}",
        text(&bench, cx)
    );

    // Without a suggestion ⌥→ moves the caret and inserts nothing.
    let before = text(&bench, cx);
    open_at(&bench, cx, &lib, 1, 4);
    keys(cx, "alt-right");
    assert_eq!(text(&bench, cx), before);
    let column = bench.read_with(cx, |b, cx| {
        b.active_editor_entity()
            .map(|e| e.read(cx).status().column)
            .unwrap_or_default()
    });
    assert!(column > 5, "the caret moved by a word: column {column}");

    // On macOS ⌃⌥↩ asks too (the backslash needs ⌥⇧ on German layouts), anywhere in the line.
    keys(cx, "ctrl-alt-enter");
    until(
        cx,
        SUGGESTION_SECS,
        "the second suggestion is shown",
        |cx| ghost(&bench, cx).is_some(),
    );
    assert_eq!(inline_requests(&fake).len(), 2);
    keys(cx, "escape");

    // Off: the key sends nothing and says why.
    change_settings(cx, |s| s.ai.enabled = false);
    keys(cx, "ctrl-alt-enter");
    pause(cx, 300);
    assert!(
        status(&bench, cx).contains("the AI Assistant is off"),
        "{}",
        status(&bench, cx)
    );
    assert_eq!(inline_requests(&fake).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

fn chat_endpoint(s: &Seen) -> String {
    if s.inline() {
        " + b".into()
    } else {
        "Chat answer.".into()
    }
}

fn completion_endpoint(s: &Seen) -> String {
    if s.line.contains("/completions ") && !s.chat() {
        " - 1".into()
    } else {
        " * 2".into()
    }
}

/// Types into the AI page's field `label` after a click into it, replacing its text, then Enter.
fn fill(cx: &mut VisualTestContext, label: &str, value: &str) {
    click(cx, &format!("settings-ai-field-{label}"));
    keys(cx, "cmd-a backspace");
    type_text(cx, value);
    keys(cx, "enter");
}

fn semantic_name(cx: &mut VisualTestContext, id: &str) -> String {
    draw(cx);
    cx.update(|window, _| {
        let tree = ferris_idea_workbench::semantics::tree(
            ferris_idea_workbench::semantics::window_id(window),
        )
        .expect("a tree is built");
        tree.iter()
            .find(|n| n.test_id() == Some(id))
            .and_then(|n| n.name().map(str::to_owned))
            .unwrap_or_else(|| panic!("{id} is drawn"))
    })
}

/// Types `typed` at `line`, `column` of `file` and waits for a suggestion.
fn suggest(
    bench: &Bench,
    cx: &mut VisualTestContext,
    file: &Path,
    line: usize,
    typed: &str,
) -> String {
    // The whole line is selected and typed over, so the line keeps its place and indentation.
    open_at(bench, cx, file, line, 0);
    keys(cx, "cmd-shift-right");
    type_text(cx, &format!("    {typed}"));
    let mut got = None;
    until(cx, SUGGESTION_SECS, "a suggestion is shown", |cx| {
        got = ghost(bench, cx);
        got.is_some()
    });
    got.unwrap()
}

/// SPEC-0157 v3 AK-7: Completion model and Completion endpoint from the settings page; the chat
/// keeps its model while the suggestion comes from the completion model at its own endpoint;
/// Fill in the middle sends `prompt` and `suffix` to `/completions`.
#[gpui::test]
fn completion_model_and_fill_in_the_middle_from_the_settings_page(cx: &mut TestAppContext) {
    let chat = Fake::start(None, chat_endpoint);
    let own = Fake::start(None, completion_endpoint);
    let root = workspace("completion-model", &[("src/lib.rs", LIB)]);
    let mut s = on(&chat.endpoint);
    s.ai.inline_completion = true;
    let (bench, cx) = window(&root, s, cx);
    cx.simulate_resize(gpui::size(px(1372.), px(1400.)));
    draw(cx);
    let settings_file = root.join(".test-settings/settings.toml");
    let lib = root.join("src/lib.rs");

    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    assert!(
        semantic_name(cx, "settings-ai-completion-note").contains("uses the chat's model"),
        "{}",
        semantic_name(cx, "settings-ai-completion-note")
    );
    fill(cx, "Completion model", "small-coder");
    // Its field is shown once Completion uses names an endpoint of its own (SPEC-0157 v4).
    click(cx, "settings-ai-9");
    click(cx, "settings-ai-completion-uses-other");
    fill(cx, "Completion endpoint", &own.endpoint);
    // A new address asks first (SPEC-0388 behaviour 48).
    keys(cx, "right enter");
    let saved = std::fs::read_to_string(&settings_file).unwrap();
    assert!(
        saved.contains("completion_model = \"small-coder\"")
            && saved.contains(&format!("completion_endpoint = \"{}\"", own.endpoint)),
        "{saved}"
    );
    until(
        cx,
        10,
        "the page names the completion model and its key",
        |cx| {
            let note = semantic_name(cx, "settings-ai-completion-note");
            note.contains("small-coder") && note.contains("no key: fine for a local server")
        },
    );
    keys(cx, "escape");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));

    // The suggestion comes from the completion model at its own endpoint.
    assert_eq!(suggest(&bench, cx, &lib, 1, "let x = 1"), " * 2");
    assert!(
        inline_requests(&chat).is_empty(),
        "the chat endpoint is not asked"
    );
    let asked = inline_requests(&own);
    assert!(
        asked[0].line.contains("/v1/chat/completions"),
        "{}",
        asked[0].line
    );
    assert!(
        asked[0].body.contains("\"model\":\"small-coder\""),
        "{}",
        asked[0].body
    );
    keys(cx, "escape");

    // Fill in the middle from the settings page.
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    click(cx, "settings-ai-request-style-fim");
    assert_eq!(
        settings(&bench, cx).read_with(cx, |v, _| v.ide().ai.completion_api),
        ferris_idea_core::CompletionApi::Fim
    );
    assert!(
        std::fs::read_to_string(&settings_file)
            .unwrap()
            .contains("completion_api = \"fim\"")
    );
    keys(cx, "escape");
    assert_eq!(suggest(&bench, cx, &lib, 1, "let y = 2"), " - 1");
    // Under load a pause can fall between the keys, so the request for the whole line counts.
    let fim = inline_requests(&own)
        .into_iter()
        .rev()
        .find(|s| s.body.contains("let y = 2\""))
        .expect("a request for the typed line");
    assert!(
        fim.line.starts_with("POST /v1/completions "),
        "{}",
        fim.line
    );
    let body: serde_json::Value = serde_json::from_str(&fim.body).unwrap();
    assert!(
        body["prompt"].as_str().unwrap().ends_with("    let y = 2"),
        "{body}"
    );
    assert!(
        body["suffix"].as_str().unwrap().starts_with("\n}"),
        "{body}"
    );
    assert_eq!(body["model"], "small-coder");
    let _ = std::fs::remove_dir_all(&root);
}
