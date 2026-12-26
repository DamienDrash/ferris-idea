//! Open editors follow a change of the spelling dictionaries (`SPEC-0159` v5 behaviour 3): made in
//! Settings › Editor › Natural Languages, or in the saved settings file by anything else, such as
//! `set_ide_settings` over MCP. The typo and variant marks change without a restart or an edit.

use std::time::Duration;

use gpui::{AppContext, Context};

use super::WorkbenchView;

/// Time between two looks at the dictionaries chosen.
pub const SPELLING_WATCH_INTERVAL: Duration = Duration::from_millis(500);

impl WorkbenchView {
    /// Every [`SPELLING_WATCH_INTERVAL`]: when the dictionaries in use changed (here, in another
    /// window, or from the settings file, `crate::settings_outside`), reads their word lists and the variant table
    /// off the UI thread, then checks every open editor again. The variant table is read at start
    /// too, so the first check does not wait for it.
    pub(crate) fn watch_spelling(cx: &mut Context<Self>) {
        cx.background_spawn(async { ferris_idea_languages::spelling_variants::prepare() })
            .detach();
        cx.spawn(async move |this, cx| {
            let mut checked = ferris_idea_languages::grazie::dictionary_generation();
            loop {
                cx.background_executor()
                    .timer(SPELLING_WATCH_INTERVAL)
                    .await;
                let now = ferris_idea_languages::grazie::dictionary_generation();
                if now == checked {
                    // The window may be closed.
                    if this.update(cx, |_, _| ()).is_err() {
                        break;
                    }
                    continue;
                }
                checked = now;
                cx.background_spawn(async {
                    let _ = ferris_idea_languages::grazie::Dictionary::current();
                    ferris_idea_languages::spelling_variants::prepare();
                })
                .await;
                if this
                    .update(cx, |this, cx| this.reinspect_editors(cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
}
