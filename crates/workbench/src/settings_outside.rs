//! A running application takes over what somebody else changed in `settings.toml` (`SPEC-0129` v10
//! behaviour 13): by hand, through an agent's tool or in another process. What lowers security
//! waits for the person or the next start, and every window says what happened.

use ferris_idea_i18n::{protected, t};
use std::time::{Duration, SystemTime};

use ferris_idea_core::IdeSettings;
use gpui::{App, AppContext, Context, Global};

use crate::appearance::{ide_settings, ide_settings_file, put_in_effect};

/// Time between two looks at the settings file.
pub const SETTINGS_WATCH_INTERVAL: Duration = Duration::from_millis(500);

/// The settings the file held when it was last read or written here.
struct FileSettings(IdeSettings);

impl Global for FileSettings {}

/// What the windows say about the settings file: the number of the note and its text.
pub struct OutsideNote(pub u64, pub String);

impl Global for OutsideNote {}

/// Why the MCP server over HTTP is not running although it is switched on; the application sets it
/// at every start, Settings says it in the row (`SPEC-0221` behaviour 9).
#[derive(Default)]
pub struct McpHttpProblem(pub Option<String>);

impl Global for McpHttpProblem {}

/// How often what the file is known to hold has changed: a read asked for before the latest
/// change is out of date.
#[derive(Default)]
struct FileRevision(u64);

impl Global for FileRevision {}

fn revision(cx: &App) -> u64 {
    cx.try_global::<FileRevision>().map_or(0, |r| r.0)
}

/// Remembers what the file holds, without taking anything over (start-up).
pub(crate) fn file_holds(settings: &IdeSettings, cx: &mut App) {
    let known = cx.try_global::<FileSettings>();
    if known.is_none_or(|known| known.0 != *settings) {
        cx.set_global(FileRevision(revision(cx) + 1));
    }
    cx.set_global(FileSettings(settings.clone()));
}

/// Notes `text` for every window, an open Settings dialog included.
fn note(text: String, cx: &mut App) {
    let last = cx.try_global::<OutsideNote>();
    if last.is_none_or(|n| n.1 != text) {
        let number = last.map_or(1, |n| n.0 + 1);
        cx.set_global(OutsideNote(number, text));
    }
}

/// A note that waits for a window to say it.
struct Waiting(String);

impl Global for Waiting {}

/// [`note`] as soon as a window is there to say it: at the start there is none yet.
pub(crate) fn note_in_a_window(text: String, cx: &mut App) {
    cx.set_global(Waiting(text));
}

/// The first three of `keys` in words.
fn named(keys: &[String]) -> String {
    match keys.len() {
        0..=3 => keys.join(", "),
        n => t!(
            "settings-outside-more",
            keys = keys[..3].join(", "),
            n = n - 3
        ),
    }
}

/// Takes over what differs between the file as it was known and `saved`, what it holds now; the
/// changes made here stay. `confirmed` puts back values the person agreed to just now. Returns the
/// keys taken over and the keys held back.
fn take(
    saved: &IdeSettings,
    confirmed: impl FnOnce(&mut IdeSettings),
    cx: &mut App,
) -> (Vec<String>, Vec<String>) {
    let now = ide_settings(cx);
    let known = cx.try_global::<FileSettings>().map(|f| f.0.clone());
    file_holds(saved, cx);
    let known = known.unwrap_or_else(|| now.clone());
    let nothing = Default::default();
    if known == *saved {
        return nothing;
    }
    let Ok(mut next) = ferris_idea_core::with_changes(&now, &known, saved) else {
        return nothing;
    };
    let mut held = ferris_idea_core::hold_back(&now, &mut next);
    confirmed(&mut next);
    let next = next.clamped();
    // What was confirmed is not held back.
    let waits = ferris_idea_core::changed_setting_keys(&next, saved);
    held.retain(|key| waits.iter().any(|w| w == key));
    let taken = ferris_idea_core::changed_setting_keys(&now, &next);
    if next != now {
        put_in_effect(&next, cx);
    }
    (taken, held.into_iter().map(str::to_owned).collect())
}

/// Says what was taken over and what was held back.
fn say(taken: &[String], held: &[String], cx: &mut App) {
    let mut words = Vec::new();
    if !taken.is_empty() {
        words.push(t!("settings-outside-taken", keys = named(taken)));
    }
    if !held.is_empty() {
        words.push(protected!("settings-outside-held", keys = named(held)).to_string());
    }
    if !words.is_empty() {
        note(words.join(". "), cx);
    }
}

/// Takes over what others had changed when a change of this window was saved: `saved` is what the
/// file holds now.
pub(crate) fn take_saved(saved: &IdeSettings, cx: &mut App) {
    let (taken, held) = take(saved, |_| {}, cx);
    say(&taken, &held, cx);
}

/// Whether nothing was written or read here since `asked`: a read from before a change of this
/// window holds the old value and would undo the change.
fn still_current(asked: u64, cx: &App) -> bool {
    revision(cx) == asked
}

/// Uses what an import wrote (`SPEC-0303` behaviour 12). The person saw and confirmed the values of
/// Version Control in its preview; no other section an import can write lowers security.
pub fn take_import(cx: &mut App) {
    if let Some(file) = ide_settings_file(cx)
        && let Ok(Some(saved)) = ferris_idea_core::read_ide_settings(&file)
    {
        let (_, held) = take(&saved, |next| next.vcs = saved.vcs.clone(), cx);
        // The import says itself what it changed.
        say(&[], &held, cx);
    }
}

/// Every [`SETTINGS_WATCH_INTERVAL`], for as long as the view lives: takes over a change of the
/// settings file, and has `tell` say what was taken over, held back or could not be read.
pub(crate) fn watch<V: 'static>(tell: fn(&mut V, String, &mut Context<V>), cx: &mut Context<V>) {
    cx.spawn(async move |this, cx| {
        let mut stamp: Option<(SystemTime, u64)> = None;
        let mut told = this
            .update(cx, |_, cx| {
                cx.try_global::<OutsideNote>().map_or(0, |n| n.0)
            })
            .unwrap_or(0);
        loop {
            cx.background_executor()
                .timer(SETTINGS_WATCH_INTERVAL)
                .await;
            let Ok((file, asked)) = this.update(cx, |_, cx| (ide_settings_file(cx), revision(cx)))
            else {
                break;
            };
            let seen = stamp;
            let read = cx
                .background_spawn(async move {
                    let file = file?;
                    let meta = std::fs::metadata(&file).ok()?;
                    let now = (meta.modified().ok()?, meta.len());
                    (Some(now) != seen).then(|| (now, ferris_idea_core::read_ide_settings(&file)))
                })
                .await;
            let looked = this.update(cx, |view, cx| {
                match read {
                    // Out of date: the stamp stays, so the next look reads the file again.
                    Some(_) if !still_current(asked, cx) => {}
                    Some((now, Ok(saved))) => {
                        stamp = Some(now);
                        match saved {
                            // Nobody has read the file here yet: what is in effect was set
                            // without it.
                            Some(s) if !cx.has_global::<FileSettings>() => file_holds(&s, cx),
                            Some(s) => take_saved(&s, cx),
                            None => {}
                        }
                    }
                    Some((now, Err(e))) => {
                        stamp = Some(now);
                        note(
                            protected!("settings-outside-unread", why = e.to_string()).to_string(),
                            cx,
                        );
                    }
                    None => {}
                }
                if cx.has_global::<Waiting>() {
                    let Waiting(text) = cx.remove_global();
                    note(text, cx);
                }
                if let Some(OutsideNote(number, text)) = cx.try_global::<OutsideNote>()
                    && *number > told
                {
                    told = *number;
                    let text = text.clone();
                    tell(view, text, cx);
                    cx.notify();
                }
            });
            if looked.is_err() {
                break;
            }
        }
    })
    .detach();
}

// The toolkit's test support is a macOS-only dev-dependency.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::appearance::{IdeSettingsFile, apply_saved_settings, set_ide_settings};

    /// `SPEC-0129` behaviour 13: the file is read in the background. A read asked for before the
    /// window's own change holds the old value and must not be taken over afterwards.
    #[gpui::test]
    fn a_read_from_before_the_windows_own_change_is_out_of_date(cx: &mut gpui::TestAppContext) {
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-settings-outside-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.toml");
        cx.update(|cx| {
            cx.set_global(IdeSettingsFile(file.clone()));
            apply_saved_settings(cx);

            // The watcher's look: asked now, the answer arrives after the change below.
            let asked = revision(cx);
            let old = ferris_idea_core::load_ide_settings(&file);
            let mut settings = ide_settings(cx);
            settings.appearance.dark_theme = "Dark".into();
            set_ide_settings(settings, cx).unwrap();
            if still_current(asked, cx) {
                take_saved(&old, cx);
            }
            assert_eq!(ide_settings(cx).appearance.dark_theme, "Dark");

            // A look asked after the change counts.
            assert!(still_current(revision(cx), cx));
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
