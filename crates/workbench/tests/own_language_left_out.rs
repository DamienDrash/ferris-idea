//! `ferris-idea ui --bundled-language` (`SPEC-0369` AK-27): a bundled language shows, no file of
//! `languages/` is opened and the setting stays. The option holds for the whole process, so this
//! test has a program of its own; the user's settings are never read or written.

#![cfg(target_os = "macos")]

use std::time::{Duration, SystemTime};

use ferris_idea_core::own_languages::Store;
use ferris_idea_i18n as i18n;
use ferris_idea_workbench::appearance::{IdeSettingsFile, apply_saved_settings, ide_settings};
use ferris_idea_workbench::language;
use gpui::TestAppContext;

const MINE: &str = "### ferris-idea: language\n### format: 1\n### tag: de\n### name: Mine\n\
                    ### based-on: de\n\nwelcome-open = OWN\n";

#[gpui::test]
fn the_start_option_opens_no_own_language(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("ferris-own-left-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::in_settings(&dir);
    store.save("de-mine", MINE.as_bytes(), false).unwrap();
    let settings = "[appearance]\nlanguage = \"own:de-mine\"\n";
    std::fs::write(dir.join("settings.toml"), settings).unwrap();
    let file = dir.join("languages/de-mine.ftl");
    let opened = || std::fs::metadata(&file).unwrap().accessed().unwrap();
    // The file system notes a read where the last one is older than the last change.
    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let times = std::fs::FileTimes::new().set_accessed(long_ago);
    std::fs::File::open(&file)
        .unwrap()
        .set_times(times)
        .unwrap();
    assert_eq!(opened(), long_ago);

    language::only_bundled();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(language::Override(None));
        apply_saved_settings(cx);
        language::start(Duration::from_secs(10), cx);
    });
    cx.run_until_parked();
    assert!(i18n::own_in_use().is_none());
    let system = i18n::resolve(i18n::SYSTEM, None, &i18n::system_languages());
    assert_eq!(i18n::current_language(), system);
    assert_ne!(i18n::message("welcome-open"), "OWN");
    assert_eq!(opened(), long_ago, "nobody read the file");
    let setting = cx.update(|cx| ide_settings(cx)).appearance.language;
    assert_eq!(setting, "own:de-mine");
    let saved = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
    assert_eq!(saved, settings);

    // The proof holds: a read would have been noted.
    store.read("de-mine").unwrap();
    assert_ne!(opened(), long_ago);
    i18n::set_language("en");
    let _ = std::fs::remove_dir_all(&dir);
}
