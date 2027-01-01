//! Settings › Tools › AI Assistant: Apply and Revert beside every text field, the field not
//! applied marked, and a stored API key shown masked with Replace and Remove (`SPEC-0138` v7
//! behaviour 13, AK-13; IMP-0592, hand test 220).
//!
//! Real clicks and keys go to a window of the test harness. The keys are obviously fake and go to
//! the test secrets folder of this process (debug builds only), never the keychain; the model list
//! is asked from fake endpoints on 127.0.0.1. The settings file is the test's own.
//!
//! Security checks on the way: the masked text holds the key's prefix and last 4 characters only;
//! the key is in no node of the semantic tree, not in the page's note and not in `settings.toml`;
//! a key applied with a changed endpoint is stored for the new endpoint's host, not the old one.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_workbench::semantics;
use ferris_idea_workbench::settings_model::Page;
use gpui::VisualTestContext;

use super::ai_assistant_handtests::{
    Bench, Fake, Seen, click, draw, keys, note, on, settings, type_text, until, window, workspace,
};

/// Obviously fake keys (no credential) of the Anthropic and the OpenAI shape.
const KEY: &str = "sk-ant-test-FAKEFAKEFAKEFAKEa1b2";
const KEY_MASKED: &str = "sk-ant-…a1b2";
const KEY2: &str = "sk-test-FAKEFAKEFAKEFAKE9z9z";
const KEY2_MASKED: &str = "sk-…9z9z";

const ENDPOINT: usize = 0;
const MODEL: usize = 1;
const API_KEY: usize = 2;
const COMPLETION_ENDPOINT: usize = 4;

fn answer(_: &Seen) -> String {
    "ok".into()
}

/// The file the test store keeps the key of `endpoint` in.
fn key_file(endpoint: &str) -> PathBuf {
    let account = endpoint
        .trim_start_matches("http://")
        .trim_end_matches("/v1");
    ferris_idea_database::SystemStore::test_secrets_dir()
        .expect("the test secrets folder is in use")
        .join("ferris-idea-ai")
        .join(account)
}

fn stored(endpoint: &str) -> Option<String> {
    std::fs::read_to_string(key_file(endpoint))
        .ok()
        .map(|s| s.trim_end().to_owned())
}

/// What `f` says of the node with test id `id` in the frame just drawn, if it is drawn.
fn node<T>(
    cx: &mut VisualTestContext,
    id: &str,
    f: impl Fn(&ferris_idea_uidriver::tree::UiNode) -> T,
) -> Option<T> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        tree.iter().find(|n| n.test_id() == Some(id)).map(&f)
    })
}

fn shown(cx: &mut VisualTestContext, id: &str) -> bool {
    node(cx, id, |_| ()).is_some()
}

fn enabled(cx: &mut VisualTestContext, id: &str) -> bool {
    node(cx, id, |n| n.enabled()).unwrap_or_else(|| panic!("{id} is drawn"))
}

/// Every name and value in the semantic tree.
fn tree_text(cx: &mut VisualTestContext) -> String {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        tree.iter()
            .flat_map(|n| [n.name().unwrap_or(""), n.raw_value().unwrap_or("")])
            .collect::<Vec<_>>()
            .join("\n")
    })
}

fn field(bench: &Bench, cx: &mut VisualTestContext, i: usize) -> String {
    settings(bench, cx).read_with(cx, |v, cx| v.ai_field_text(i, cx))
}

fn saved_model(bench: &Bench, cx: &mut VisualTestContext) -> String {
    settings(bench, cx).read_with(cx, |v, _| v.ide().ai.model.clone())
}

fn saved_endpoint(bench: &Bench, cx: &mut VisualTestContext) -> String {
    settings(bench, cx).read_with(cx, |v, _| v.ide().ai.endpoint.clone())
}

fn masked(bench: &Bench, cx: &mut VisualTestContext) -> Option<String> {
    settings(bench, cx).read_with(cx, |v, _| v.ai_key_masked().map(str::to_owned))
}

fn confirmation(bench: &Bench, cx: &mut VisualTestContext) -> String {
    settings(bench, cx).read_with(cx, |v, _| {
        v.ai_key_confirmation().unwrap_or_default().to_owned()
    })
}

fn removing(bench: &Bench, cx: &mut VisualTestContext) -> bool {
    settings(bench, cx).read_with(cx, |v, _| v.ai_key_removing())
}

/// Clicks into the field labelled `label` and replaces its text with `text`, without applying.
fn retype(cx: &mut VisualTestContext, label: &str, text: &str) {
    click(cx, &format!("settings-ai-field-{label}"));
    keys(cx, "cmd-a backspace");
    type_text(cx, text);
}

/// The key never shows: not in the semantic tree, not in the note, not in `settings.toml`; at most
/// its last 4 characters are drawn.
fn key_hidden(bench: &Bench, cx: &mut VisualTestContext, key: &str, settings_file: &Path) {
    let secret = &key[key.len() - 12..key.len() - 4];
    let text = tree_text(cx);
    assert!(!text.contains(key) && !text.contains(secret), "{text}");
    let n = note(bench, cx);
    assert!(!n.contains(secret), "the note: {n}");
    let saved = std::fs::read_to_string(settings_file).unwrap_or_default();
    assert!(!saved.contains(secret), "settings.toml never holds the key");
}

#[gpui::test]
fn apply_revert_and_the_masked_key(cx: &mut gpui::TestAppContext) {
    let _stay = super::settings_search_and_keys::places_stay();
    let a = Fake::start(Some(KEY), answer);
    let b = Fake::start(Some(KEY2), answer);
    let root = workspace("settings-apply", &[]);
    let (bench, cx) = window(&root, on(&a.endpoint), cx);
    let settings_file = root.join(".test-settings/settings.toml");
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    until(cx, 10, "the keychain was read: no key yet", |cx| {
        settings(&bench, cx).read_with(cx, |v, _| v.ai_key_stored()) == Some(false)
    });

    // A saved field: Apply inactive, nothing marked, no Revert (behaviour 13a, b).
    assert!(!enabled(cx, "settings-ai-apply-Model"));
    assert!(!shown(cx, "settings-ai-unsaved-Model"));
    assert!(!shown(cx, "settings-ai-revert-Model"));

    // Typing marks the field and activates its Apply; Apply takes that field alone.
    retype(cx, "Model", "fake-large");
    assert!(enabled(cx, "settings-ai-apply-Model"));
    assert_eq!(
        node(cx, "settings-ai-unsaved-Model", |n| n
            .name()
            .map(str::to_owned))
        .flatten(),
        Some("Model not applied".into())
    );
    assert_eq!(saved_model(&bench, cx), "fake-small", "nothing applied yet");
    retype(cx, "Endpoint", &b.endpoint);
    click(cx, "settings-ai-apply-Model");
    assert_eq!(saved_model(&bench, cx), "fake-large");
    assert!(!enabled(cx, "settings-ai-apply-Model"));
    assert!(!shown(cx, "settings-ai-unsaved-Model"));
    assert_eq!(
        saved_endpoint(&bench, cx),
        a.endpoint,
        "the Endpoint's change waits for its own Apply"
    );
    assert!(shown(cx, "settings-ai-unsaved-Endpoint"));

    // Revert brings the saved value back; so does Escape, which also leaves the field and keeps
    // Settings open.
    click(cx, "settings-ai-revert-Endpoint");
    assert_eq!(field(&bench, cx, ENDPOINT), a.endpoint);
    assert!(!shown(cx, "settings-ai-unsaved-Endpoint"));
    retype(cx, "Model", "something-else");
    keys(cx, "escape");
    assert_eq!(field(&bench, cx, MODEL), "fake-large");
    assert_eq!(saved_model(&bench, cx), "fake-large");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_some()));

    // The completion's own model and endpoint have their Apply and Revert too (SPEC-0157 v3
    // behaviour 6).
    let saved_completion = |cx: &mut VisualTestContext| {
        settings(&bench, cx).read_with(cx, |v, _| {
            (
                v.ide().ai.completion_model.clone(),
                v.ide().ai.completion_endpoint.clone(),
            )
        })
    };
    assert!(!enabled(cx, "settings-ai-apply-Completion model"));
    retype(cx, "Completion model", "small-coder");
    // Its field is shown once Completion uses names an endpoint of its own (SPEC-0157 v4).
    click(cx, "settings-ai-9");
    click(cx, "settings-ai-completion-uses-other");
    retype(cx, "Completion endpoint", &b.endpoint);
    assert!(shown(cx, "settings-ai-unsaved-Completion endpoint"));
    click(cx, "settings-ai-apply-Completion model");
    assert_eq!(saved_completion(cx), ("small-coder".into(), String::new()));
    assert_eq!(
        saved_model(&bench, cx),
        "fake-large",
        "the chat's model stays"
    );
    click(cx, "settings-ai-revert-Completion endpoint");
    assert_eq!(field(&bench, cx, COMPLETION_ENDPOINT), "");
    assert!(!shown(cx, "settings-ai-unsaved-Completion endpoint"));
    assert_eq!(saved_completion(cx), ("small-coder".into(), String::new()));

    // The key: Apply stores it, the field gives way to the key masked and a confirmation
    // (behaviour 13c, e).
    assert!(!enabled(cx, "settings-ai-apply-API key"));
    click(cx, "settings-ai-field-API key");
    type_text(cx, KEY);
    assert!(enabled(cx, "settings-ai-apply-API key"));
    click(cx, "settings-ai-apply-API key");
    until(cx, 10, "the key is stored", |cx| {
        confirmation(&bench, cx) == "Key stored in the keychain"
    });
    assert_eq!(stored(&a.endpoint).as_deref(), Some(KEY));
    assert_eq!(masked(&bench, cx).as_deref(), Some(KEY_MASKED));
    assert_eq!(
        node(cx, "settings-ai-key-masked", |n| n
            .raw_value()
            .map(str::to_owned))
        .flatten(),
        Some(KEY_MASKED.into())
    );
    assert!(!shown(cx, "settings-ai-field-API key"));
    assert!(shown(cx, "settings-ai-key-confirmation"));
    until(cx, 10, "the model list is asked with the key", |cx| {
        note(&bench, cx).contains("models: fake-large, fake-small")
    });
    key_hidden(&bench, cx, KEY, &settings_file);

    // Replace shows the field empty; Escape returns to the masked key without change, and so
    // does Revert (behaviour 13d).
    click(cx, "settings-ai-key-replace");
    assert!(shown(cx, "settings-ai-field-API key"));
    assert_eq!(field(&bench, cx, API_KEY), "");
    type_text(cx, "half-typed");
    keys(cx, "escape");
    assert!(shown(cx, "settings-ai-key-masked"));
    assert_eq!(field(&bench, cx, API_KEY), "");
    click(cx, "settings-ai-key-replace");
    click(cx, "settings-ai-revert-API key");
    assert!(shown(cx, "settings-ai-key-masked"));
    assert_eq!(stored(&a.endpoint).as_deref(), Some(KEY));

    // Remove asks first; Cancel keeps the key, Remove deletes it.
    click(cx, "settings-ai-key-remove");
    assert!(shown(cx, "settings-ai-key-remove-question"));
    click(cx, "settings-ai-key-remove-cancel");
    assert!(!shown(cx, "settings-ai-key-remove-question"));
    assert_eq!(stored(&a.endpoint).as_deref(), Some(KEY));
    click(cx, "settings-ai-key-remove");
    click(cx, "settings-ai-key-remove-confirm");
    until(cx, 10, "the key is removed", |cx| {
        confirmation(&bench, cx) == "Key removed"
    });
    assert_eq!(stored(&a.endpoint), None);
    assert_eq!(masked(&bench, cx), None);
    assert!(shown(cx, "settings-ai-field-API key"));

    // The key's Apply with a changed endpoint: the endpoint first, the key for its host.
    retype(cx, "Endpoint", &b.endpoint);
    click(cx, "settings-ai-field-API key");
    type_text(cx, KEY2);
    click(cx, "settings-ai-apply-API key");
    // A new address asks first; until then neither is applied (SPEC-0388 behaviour 48).
    assert_eq!(saved_endpoint(&bench, cx), a.endpoint);
    assert_eq!(stored(&b.endpoint), None);
    let asked = node(cx, "settings-exposes", |n| {
        n.name().unwrap_or_default().to_owned()
    });
    let asked = asked.expect("the question");
    assert!(
        asked.contains("API key") && asked.ends_with(&b.endpoint),
        "{asked}"
    );
    click(cx, "settings-exposes-turn-on");
    until(cx, 10, "the second key is stored", |cx| {
        confirmation(&bench, cx) == "Key stored in the keychain"
    });
    assert_eq!(saved_endpoint(&bench, cx), b.endpoint);
    assert_eq!(stored(&b.endpoint).as_deref(), Some(KEY2));
    assert_eq!(
        stored(&a.endpoint),
        None,
        "never stored for the endpoint saved before"
    );
    assert_eq!(masked(&bench, cx).as_deref(), Some(KEY2_MASKED));
    key_hidden(&bench, cx, KEY2, &settings_file);

    // Keyboard (behaviour 13g): the Apply left the keys on the key's row; Delete asks, Escape
    // keeps the key; Enter is Replace, Escape returns.
    keys(cx, "delete");
    assert!(removing(&bench, cx));
    keys(cx, "escape");
    assert!(!removing(&bench, cx));
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_some()));
    keys(cx, "enter");
    assert!(shown(cx, "settings-ai-field-API key"));
    type_text(cx, "x");
    keys(cx, "escape");
    assert!(shown(cx, "settings-ai-key-masked"));
    assert_eq!(stored(&b.endpoint).as_deref(), Some(KEY2));
    // Delete, then Enter removes.
    keys(cx, "delete enter");
    until(cx, 10, "the key is removed by keyboard", |cx| {
        confirmation(&bench, cx) == "Key removed"
    });
    assert_eq!(stored(&b.endpoint), None);
    keys(cx, "escape");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));

    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0138 AK-19 (v10 behaviour 14e, f): an address over plain http on another computer is named
/// where it is entered, saved as typed and never asked. 192.0.2.0/24 is for documentation only.
#[gpui::test]
fn an_http_address_of_another_computer_is_refused_where_it_is_entered(
    cx: &mut gpui::TestAppContext,
) {
    let _stay = super::settings_search_and_keys::places_stay();
    const REFUSED: &str = "http://192.0.2.7:11434/v1";
    let why = |cx: &mut VisualTestContext, label: &str| {
        let id = format!("settings-ai-refused-{label}");
        node(cx, &id, |n| n.name().unwrap_or_default().to_owned())
    };
    let root = workspace("settings-plain-http", &[]);
    let (bench, cx) = window(&root, on(REFUSED), cx);
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));

    // Saved by an earlier version: kept, and named as soon as the page is shown.
    assert_eq!(saved_endpoint(&bench, cx), REFUSED);
    let said = why(cx, "Endpoint").expect("the page says it");
    assert!(
        said.starts_with("http://192.0.2.7:11434 is not used"),
        "{said}"
    );
    assert!(said.contains("use https"), "{said}");

    // While typing, before anything is applied.
    retype(cx, "Endpoint", "https://192.0.2.7/v1");
    assert_eq!(why(cx, "Endpoint"), None);
    retype(cx, "Endpoint", "http://192.0.2.8:1/v1");
    assert!(why(cx, "Endpoint").is_some_and(|w| w.starts_with("http://192.0.2.8:1 ")));
    assert_eq!(saved_endpoint(&bench, cx), REFUSED);

    // Applied: saved as typed, the note gives the sentence, no model list is asked for.
    click(cx, "settings-ai-apply-Endpoint");
    assert_eq!(saved_endpoint(&bench, cx), "http://192.0.2.8:1/v1");
    assert_eq!(Some(note(&bench, cx)), why(cx, "Endpoint"));

    // The completion's own endpoint has the same line.
    click(cx, "settings-ai-9");
    click(cx, "settings-ai-completion-uses-other");
    assert_eq!(why(cx, "Completion endpoint"), None);
    retype(cx, "Completion endpoint", REFUSED);
    assert_eq!(why(cx, "Completion endpoint"), Some(said));

    let _ = std::fs::remove_dir_all(&root);
}

/// Settings on the AI page, high enough that all of it is in view.
fn ai_page<'a>(
    tag: &str,
    cx: &'a mut gpui::TestAppContext,
) -> (PathBuf, Bench, &'a mut VisualTestContext) {
    let root = workspace(tag, &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = ferris_idea_core::IdeSettings::default();
    s.ai.endpoint = "http://127.0.0.1:9/v1".into();
    let (bench, cx) = window(&root, s, cx);
    cx.simulate_resize(gpui::size(gpui::px(1372.), gpui::px(3200.)));
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    (root, bench, cx)
}

fn sessions(bench: &Bench, cx: &mut VisualTestContext) -> ferris_idea_core::AiSessionSettings {
    settings(bench, cx).read_with(cx, |v, _| v.ide().ai.sessions.clone())
}

/// SPEC-0363 AK-55: Sessions and agents applies at once, by clicks alone and by keys alone; a
/// keyboard approval other than Pointer only is asked about first, with the keys on Keep Off.
#[gpui::test]
fn sessions_and_agents_apply_at_once_and_approval_asks(cx: &mut gpui::TestAppContext) {
    let _stay = super::settings_search_and_keys::places_stay();
    use ferris_idea_core::KeyboardApproval::{Pointer, SpaceTwice};
    let (root, bench, cx) = ai_page("ai-sessions-rows", cx);
    let start = sessions(&bench, cx);
    assert_eq!(start.keyboard_approval, Pointer);

    // By clicks alone.
    click(cx, "settings-ai-notify-turn-end");
    assert_ne!(sessions(&bench, cx).notify_turn_end, start.notify_turn_end);
    click(cx, "settings-ai-notify-turn-end");
    click(cx, "settings-ai-silence-more");
    assert_eq!(
        sessions(&bench, cx).no_sign_of_life_secs,
        start.no_sign_of_life_secs + 15
    );
    click(cx, "settings-ai-silence-less");
    assert!(sessions(&bench, cx) == start);
    click(cx, "settings-ai-keyboard-space_twice");
    assert_eq!(sessions(&bench, cx).keyboard_approval, Pointer, "only asks");
    assert!(shown(cx, "settings-ai-approval-exposes"));
    assert_eq!(
        node(cx, "settings-ai-approval-turn-on", |n| (
            n.effects.clone(),
            n.reserved
        )),
        Some((
            Some(vec![ferris_idea_uidriver::tree::Effect::Trust]),
            Some(ferris_idea_uidriver::tree::Reserved::Settings)
        )),
        "the person's own"
    );
    click(cx, "settings-ai-approval-keep");
    assert!(!shown(cx, "settings-ai-approval-exposes"));
    assert_eq!(sessions(&bench, cx).keyboard_approval, Pointer);
    click(cx, "settings-ai-keyboard-space_twice");
    click(cx, "settings-ai-approval-turn-on");
    assert_eq!(sessions(&bench, cx).keyboard_approval, SpaceTwice);
    assert!(note(&bench, cx).starts_with("Exposes: "));
    // Back asks nothing.
    click(cx, "settings-ai-keyboard-pointer");
    assert!(sessions(&bench, cx) == start);

    // By keys alone: down to the rows from the first one.
    settings(&bench, cx).update(cx, |v, cx| v.select_row(0, cx));
    let to = |cx: &mut VisualTestContext, row: usize| {
        for _ in 0..30 {
            if settings(&bench, cx).read_with(cx, |v, _| v.selected()) == row {
                return;
            }
            keys(cx, "down");
        }
        panic!("the arrows never reach row {row}");
    };
    to(cx, 15);
    keys(cx, "space");
    assert_ne!(sessions(&bench, cx).notify_needs_me, start.notify_needs_me);
    keys(cx, "enter");
    to(cx, 16);
    keys(cx, "enter");
    assert_ne!(sessions(&bench, cx).notify_turn_end, start.notify_turn_end);
    keys(cx, "space");
    to(cx, 17);
    // One Space never opens a door; a repeated Enter keeps it off, as Escape does.
    keys(cx, "space enter");
    assert!(!shown(cx, "settings-ai-approval-exposes"));
    keys(cx, "right enter");
    assert!(!shown(cx, "settings-ai-approval-exposes"));
    keys(cx, "right escape");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog()).is_some());
    assert!(sessions(&bench, cx) == start);
    keys(cx, "right right enter");
    assert_eq!(sessions(&bench, cx).keyboard_approval, SpaceTwice);
    keys(cx, "left");
    assert!(sessions(&bench, cx) == start);
    to(cx, 18);
    keys(cx, "right right left");
    assert_eq!(
        sessions(&bench, cx).no_sign_of_life_secs,
        start.no_sign_of_life_secs + 15
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0138 AK-20: Enter in a field takes that field alone; closing with a field not applied asks,
/// and each of the three answers does what it says, by keys and by clicks.
#[gpui::test]
fn enter_takes_one_field_and_closing_asks(cx: &mut gpui::TestAppContext) {
    let _stay = super::settings_search_and_keys::places_stay();
    let (root, bench, cx) = ai_page("ai-close-asks", cx);
    let open =
        |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.settings_dialog()).is_some();
    let endpoint = saved_endpoint(&bench, cx);
    retype(cx, "Endpoint", "http://127.0.0.1:9/half");
    retype(cx, "Model", "one");
    keys(cx, "enter");
    assert_eq!(saved_model(&bench, cx), "one");
    assert_eq!(saved_endpoint(&bench, cx), endpoint, "the neighbour stays");
    assert!(shown(cx, "settings-ai-unsaved-Endpoint"));

    // By click: the question names the field; Keep Editing goes back into it.
    click(cx, "settings-close");
    assert!(open(cx));
    let said = settings(&bench, cx).read_with(cx, |v, cx| v.status_text(cx).0);
    assert_eq!(said, "Not applied yet: Endpoint. Close anyway?");
    click(cx, "settings-close-stay");
    assert!(open(cx) && !shown(cx, "settings-close-stay"));
    assert_eq!(field(&bench, cx, ENDPOINT), "http://127.0.0.1:9/half");
    type_text(cx, "2");
    assert!(
        field(&bench, cx, ENDPOINT).contains('2'),
        "the field has the keys"
    );
    // By keys: Tab leaves the field, Escape asks, Escape again stays, Discard closes.
    keys(cx, "tab escape");
    assert!(shown(cx, "settings-close-stay"));
    keys(cx, "escape");
    assert!(open(cx) && !shown(cx, "settings-close-stay"));
    keys(cx, "tab escape tab enter");
    assert!(!open(cx), "discarded");
    let in_effect = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| ferris_idea_workbench::appearance::ide_settings(cx).ai)
    };
    assert_eq!(in_effect(cx).endpoint, endpoint);

    // Apply and Close.
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    retype(cx, "Model", "two");
    click(cx, "settings-close");
    click(cx, "settings-close-apply");
    assert!(!open(cx));
    assert_eq!(in_effect(cx).model, "two");
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0388 behaviour 70: in a dialog of the usual height the question of "Approve with the
/// keyboard" rolls into view with its answers, which have the keys.
#[gpui::test]
fn the_question_about_approval_rolls_into_view(cx: &mut gpui::TestAppContext) {
    let _stay = super::settings_search_and_keys::places_stay();
    let (root, bench, cx) = ai_page("ai-approval-in-view", cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(800.)));
    draw(cx);
    settings(&bench, cx).update(cx, |v, cx| v.select_row(17, cx));
    keys(cx, "right");
    for _ in 0..3 {
        draw(cx);
    }
    for id in ["settings-ai-approval-keep", "settings-ai-approval-turn-on"] {
        let (whole, seen) = node(cx, id, |n| (n.bounds(), n.visible_bounds)).expect(id);
        let seen = seen.unwrap_or_else(|| panic!("{id} is out of view"));
        assert!(seen.h >= whole.h - 0.5, "{id}: {seen:?} of {whole:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0388 behaviour 70: the question of "Approve with the keyboard" stays in view with its
/// answers when what stands above it grows or the dialog gets smaller after it was shown; the
/// person's own rolling is left as it is.
#[gpui::test]
fn the_question_about_approval_stays_in_view_when_its_place_changes(cx: &mut gpui::TestAppContext) {
    let (root, bench, cx) = ai_page("ai-approval-stays", cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(800.)));
    draw(cx);
    settings(&bench, cx).update(cx, |v, cx| v.select_row(17, cx));
    keys(cx, "right");
    for _ in 0..3 {
        draw(cx);
    }
    let in_view = |cx: &mut VisualTestContext| {
        ["settings-ai-approval-keep", "settings-ai-approval-turn-on"]
            .iter()
            .all(|id| {
                let (whole, seen) = node(cx, id, |n| (n.bounds(), n.visible_bounds)).expect(id);
                seen.is_some_and(|seen| seen.h >= whole.h - 0.5)
            })
    };
    assert!(in_view(cx), "shown");

    // A field appears above the question.
    assert!(!shown(cx, "settings-ai-field-Completion endpoint"));
    settings(&bench, cx).update(cx, |v, cx| {
        v.change_ide(
            |s| s.ai.completion_endpoint = "http://127.0.0.1:9/v1".into(),
            cx,
        )
    });
    for _ in 0..3 {
        draw(cx);
    }
    assert!(shown(cx, "settings-ai-field-Completion endpoint"));
    assert!(in_view(cx), "after content grew above");

    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(700.)));
    for _ in 0..3 {
        draw(cx);
    }
    assert!(in_view(cx), "after the dialog got smaller");

    // The person rolls the page away from it: it stays rolled away.
    let at = node(cx, "settings-ai-approval-keep", |n| n.bounds()).expect("drawn");
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(gpui::px(at.x + 1.), gpui::px(at.y + 1.)),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(300.))),
        ..Default::default()
    });
    for _ in 0..3 {
        draw(cx);
    }
    assert!(!in_view(cx), "the person's rolling is kept");
    let _ = std::fs::remove_dir_all(&root);
}
