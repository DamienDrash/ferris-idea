//! The window's language (`SPEC-0369` behaviours 8–13): chosen at the application's start from
//! `appearance.language`, the system's languages and `FERRIS_IDEA_LANG`, and switched at once
//! when the setting changes. Only the application chooses; tests and other processes speak
//! English (behaviour 13).

use ferris_idea_i18n as i18n;
use gpui::App;

/// The environment variable that overrides the setting for one process (behaviour 10).
pub use ferris_idea_i18n::ENV;

/// Chooses the language at the application's start (behaviours 8–10).
pub fn apply_at_start(settings: &ferris_idea_core::IdeSettings) -> String {
    i18n::apply(&settings.appearance.language)
}

/// Makes `settings`' language current when it differs from `before`'s and redraws every window
/// in it (behaviour 11). A change of other settings leaves the language alone, so a process that
/// never chose one keeps speaking English.
pub fn follow_setting(
    before: &ferris_idea_core::IdeSettings,
    settings: &ferris_idea_core::IdeSettings,
    cx: &mut App,
) {
    if before.appearance.language != settings.appearance.language {
        i18n::apply(&settings.appearance.language);
        crate::menu_bar::follow_language(cx);
        // Later: the window whose settings page changed it is being updated now.
        cx.defer(retitle);
        cx.refresh_windows();
    }
}

/// Gives the open project windows their title in the language in use.
fn retitle(cx: &mut App) {
    for window in cx.windows() {
        let Some(window) = window.downcast::<crate::WorkbenchView>() else {
            continue;
        };
        // A window that closed meanwhile needs no title.
        let _ = window.update(cx, |bench, window, _| {
            if let Some(title) = bench.remote_title() {
                window.set_window_title(&title);
            }
        });
    }
}

/// The values the Language row offers, in order: `system`, then every shipped language
/// (behaviour 8).
pub fn choices() -> Vec<String> {
    std::iter::once(i18n::SYSTEM.to_owned())
        .chain(i18n::languages().into_iter().map(|l| l.tag))
        .collect()
}

/// What the Language row shows for the setting `choice`: `System (Deutsch)` or the language's
/// own name, with the share it translates and its review mark.
pub fn shown(choice: &str) -> String {
    let langs = i18n::languages();
    if choice.trim().is_empty() || choice == i18n::SYSTEM {
        let tag = i18n::resolve(i18n::SYSTEM, None, &i18n::system_languages());
        let name = langs
            .iter()
            .find(|l| l.tag == tag)
            .map_or(tag.clone(), |l| l.name.clone());
        return i18n::t!("settings-appearance-language-system", name = name);
    }
    match langs.iter().find(|l| l.tag.eq_ignore_ascii_case(choice)) {
        Some(l) if l.tag == i18n::SOURCE => l.name.clone(),
        Some(l) => {
            let share = (l.translated * 100).checked_div(l.total).unwrap_or(100);
            if l.needs_review {
                i18n::t!(
                    "settings-appearance-language-review",
                    name = &l.name,
                    share = share
                )
            } else {
                i18n::t!(
                    "settings-appearance-language-share",
                    name = &l.name,
                    share = share
                )
            }
        }
        None => choice.to_owned(),
    }
}

/// The note under the Language row while `FERRIS_IDEA_LANG` overrides the setting (behaviour
/// 10).
pub fn override_note() -> Option<String> {
    let v = std::env::var(i18n::ENV).ok()?;
    let v = v.trim();
    (!v.is_empty()).then(|| i18n::t!("settings-appearance-language-override", value = v))
}

/// The choice `by` steps from `current` through [`choices`].
pub fn step(current: &str, by: isize) -> String {
    let all = choices();
    let at = all
        .iter()
        .position(|c| c.eq_ignore_ascii_case(current))
        .unwrap_or(0) as isize;
    let next = (at + by).rem_euclid(all.len() as isize) as usize;
    all[next].clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0369 v2.1 behaviour 8: the share is that of the prepared texts, not of the program.
    #[test]
    fn the_share_says_what_it_counts() {
        let german = shown("de");
        assert!(german.starts_with("Deutsch · "), "{german}");
        assert!(german.contains("% of the prepared texts"), "{german}");
        let scope = i18n::t!("settings-appearance-language-scope");
        assert!(
            scope.contains("Welcome window") && scope.contains("English"),
            "{scope}"
        );
    }

    /// SPEC-0369 behaviour 8: System first, then the shipped languages; stepping wraps.
    #[test]
    fn the_row_steps_through_system_and_the_languages() {
        let all = choices();
        assert_eq!(all[0], "system");
        assert_eq!(all[1], "en");
        for tag in ["de", "bg", "zh-CN"] {
            assert!(all.iter().any(|c| c == tag), "{tag} in {all:?}");
        }
        assert_eq!(step("system", 1), "en");
        assert_eq!(step("system", -1), *all.last().unwrap());
        assert_eq!(step("unknown", 1), "en");
        assert_eq!(step(all.last().unwrap(), 1), "system");
    }
}
