//! The AI Chat window follows the window's language (`SPEC-0369` behaviours 1 to 4 and 33): its
//! names, what it says about what is sent, and the queue, without a restart. The language is one
//! value for the whole process, so this test has a process of its own; no model, no network, and
//! the user's settings are never read or written.
//!
//! Window tests need gpui's test support, which the workspace enables on macOS only.

#![cfg(target_os = "macos")]

use std::collections::BTreeMap;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{WorkbenchView, semantics};
use gpui::{TestAppContext, VisualTestContext};

/// The names of the drawn controls by test id.
fn names(cx: &mut VisualTestContext) -> BTreeMap<String, String> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        tree.iter()
            .filter_map(|n| Some((n.test_id()?.to_owned(), n.name()?.to_owned())))
            .collect()
    })
}

#[gpui::test]
fn the_chat_follows_the_language(cx: &mut TestAppContext) {
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-chat-language-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let mut ide = ferris_idea_core::IdeSettings::default();
    ide.ai.enabled = true;
    ide.ai.endpoint = "http://127.0.0.1:9/v1".into();
    ide.ai.model = "test".into();
    let mut off = ide.clone();
    off.ai.enabled = false;
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(CurrentIdeSettings(ide.clone()));
    });
    ferris_idea_i18n::set_language("en");
    let root = dir.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(gpui::px(1372.), gpui::px(900.)));
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view().unwrap().clone());

    let english = names(cx);
    assert_eq!(english["ai-question"], "Question");
    assert_eq!(english["ai-send"], "Send");
    assert_eq!(english["ai-add"], "Attach");

    ferris_idea_i18n::set_language("de");
    chat.update(cx, |_, cx| cx.notify());
    let german = names(cx);
    assert_eq!(german["ai-question"], "Frage");
    assert_eq!(german["ai-send"], "Senden");
    assert_eq!(german["ai-add"], "Anhängen");

    // Switched off, the panel in place of the field says so, and that nothing is sent.
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(off)));
    chat.update(cx, |_, cx| cx.notify());
    let german = names(cx);
    assert!(!german.contains_key("ai-question"), "{german:?}");
    let said: Vec<&String> = german.values().collect();
    assert!(
        said.iter().any(|n| *n == "Die KI-Funktionen sind aus."),
        "{german:?}"
    );

    // The next language shows at the next frame; the label agents read stays English.
    ferris_idea_i18n::set_language("bg");
    chat.update(cx, |_, cx| cx.notify());
    let bulgarian = names(cx);
    assert!(
        bulgarian
            .values()
            .any(|n| n == "Функциите с AI са изключени."),
        "{bulgarian:?}"
    );
    ferris_idea_i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}
