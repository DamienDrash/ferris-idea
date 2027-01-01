//! Tests of SPEC-0369 behaviours 5–19 that need no window.

use super::*;

/// The language is one of the whole process and tests run side by side: whoever sets it or reads a
/// text in it holds this.
static LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn language_alone() -> std::sync::MutexGuard<'static, ()> {
    LANGUAGE.lock().unwrap_or_else(|e| e.into_inner())
}

fn sys(tags: &[&str]) -> Vec<String> {
    tags.iter().map(|t| (*t).to_owned()).collect()
}

/// AK-1: the shipped files have no syntax error, no duplicate, no stale id and no broken
/// placeholder, and every language names itself.
#[test]
fn shipped_files_have_no_problems() {
    let problems = syntax::problems();
    assert!(problems.is_empty(), "{problems:#?}");
}

/// AK-1: every message of every language formats without an error when its English variables
/// are passed, so a term or message it refers to exists in that language.
#[test]
fn every_message_formats_without_errors() {
    let source = syntax::messages(SOURCE);
    let tags: BTreeSet<&str> = FILES.iter().map(|(t, _, _)| *t).collect();
    for tag in tags {
        let b = bundle(tag, false, false);
        for (id, _) in syntax::messages(tag) {
            let vars = source.get(&id).cloned().unwrap_or_default();
            let mut args = FluentArgs::new();
            for v in &vars {
                args.set(v.clone(), FluentValue::from(2));
            }
            let (m, attr) = id
                .split_once('.')
                .map_or((id.as_str(), None), |(m, a)| (m, Some(a)));
            let msg = b.get_message(m).expect("message");
            let pattern = match attr {
                Some(a) => msg.get_attribute(a).expect("attribute").value(),
                None => msg.value().expect("value"),
            };
            let mut errors = Vec::new();
            let _ = b.format_pattern(pattern, Some(&args), &mut errors);
            assert!(errors.is_empty(), "{tag} {id}: {errors:?}");
        }
    }
}

/// AK-2: the first languages ship and name themselves; English comes first.
#[test]
fn first_languages_ship_with_their_own_names() {
    let langs = languages();
    let names: Vec<(&str, &str)> = langs
        .iter()
        .map(|l| (l.tag.as_str(), l.name.as_str()))
        .collect();
    assert_eq!(names[0], ("en", "English"));
    for want in [
        ("de", "Deutsch"),
        ("bg", "Български"),
        ("zh-CN", "简体中文"),
    ] {
        assert!(names.contains(&want), "{want:?} in {names:?}");
    }
    let en = &langs[0];
    assert_eq!(en.translated, en.total);
    assert!(!en.needs_review);
}

/// AK-3: the setting follows the system: same tag, language alone, simplified Chinese.
#[test]
fn system_languages_are_matched() {
    let av = ["bg", "de", "en", "zh-CN"];
    let m = |s: &[&str]| match_system(&sys(s), &av);
    assert_eq!(m(&["de-AT", "en-US"]).as_deref(), Some("de"));
    assert_eq!(m(&["bg-BG"]).as_deref(), Some("bg"));
    assert_eq!(m(&["de_DE.UTF-8"]).as_deref(), Some("de"));
    assert_eq!(m(&["zh-Hans-CN"]).as_deref(), Some("zh-CN"));
    assert_eq!(m(&["zh-CN"]).as_deref(), Some("zh-CN"));
    assert_eq!(m(&["zh"]).as_deref(), Some("zh-CN"));
    assert_eq!(m(&["zh-SG"]).as_deref(), Some("zh-CN"));
    // Traditional Chinese is not simplified Chinese: the next preference wins.
    assert_eq!(m(&["zh-Hant-TW", "de"]).as_deref(), Some("de"));
    assert_eq!(m(&["zh-TW"]), None);
    assert_eq!(m(&["zh-HK"]), None);
    assert_eq!(m(&["C", "POSIX"]), None);
    assert_eq!(m(&["fr-FR", "bg"]).as_deref(), Some("bg"));
    assert_eq!(m(&["pt-BR"]), None);
    assert_eq!(m(&[]), None);
}

/// AK-3, AK-4: a chosen language beats the system, the override beats both, an unknown or
/// removed language follows the system, and nothing matching gives English.
#[test]
fn choice_override_and_fallback() {
    assert_eq!(resolve("system", None, &sys(&["de-DE"])), "de");
    assert_eq!(resolve("", None, &sys(&["bg"])), "bg");
    assert_eq!(resolve("bg", None, &sys(&["de-DE"])), "bg");
    assert_eq!(resolve("zh_cn", None, &sys(&["de-DE"])), "zh-CN");
    assert_eq!(resolve("bg", Some("de"), &sys(&["zh"])), "de");
    assert_eq!(resolve("bg", Some(" "), &sys(&["zh"])), "bg");
    assert_eq!(resolve("system", Some("system"), &sys(&["bg"])), "bg");
    assert_eq!(resolve("xx", None, &sys(&["de"])), "de");
    assert_eq!(resolve("system", None, &sys(&["ja-JP"])), "en");
    assert_eq!(resolve("system", Some(PSEUDO), &sys(&["de"])), PSEUDO);
}

const EN: &str = "
-product = Ferris IDEA
welcome-open = Open
welcome-removed = Removed { $name } from the list.
files-count = { $count ->
    [one] { $count } file
   *[other] { $count } files
}
only-english = Only in English
button-save = Save
    .tooltip = Save the file
";

/// AK-4: a message the language lacks falls back to English per message; an id nobody has
/// shows as the id.
#[test]
fn missing_messages_fall_back_to_english() {
    let de = Catalog::from_sources(
        "de",
        &["-product = Ferris IDEA\nwelcome-open = Öffnen\n"],
        &[EN],
    );
    assert_eq!(de.format("welcome-open", &[]), "Öffnen");
    assert_eq!(de.format("only-english", &[]), "Only in English");
    assert_eq!(de.format("no-such-id", &[]), "no-such-id");
    assert_eq!(de.format("button-save.tooltip", &[]), "Save the file");
}

/// AK-5: placeholders and plural forms per language: Bulgarian and German two, Russian three,
/// Arabic six, Chinese one.
#[test]
fn placeholders_and_plurals_follow_each_language() {
    let bg = Catalog::from_sources(
        "bg",
        &[
            "files-count = { $count ->\n    [one] { $count } файл\n   *[other] { $count } файла\n}\n\
           welcome-removed = { $name } е премахнат от списъка.\n",
        ],
        &[EN],
    );
    assert_eq!(bg.format("files-count", &[("count", 1.into())]), "1 файл");
    assert_eq!(bg.format("files-count", &[("count", 5.into())]), "5 файла");
    assert_eq!(
        bg.format("welcome-removed", &[("name", "demo".into())]),
        "demo е премахнат от списъка."
    );
    let ru = Catalog::from_sources(
        "ru",
        &[
            "files-count = { $count ->\n    [one] { $count } файл\n    [few] { $count } файла\n   *[many] { $count } файлов\n}\n",
        ],
        &[EN],
    );
    assert_eq!(ru.format("files-count", &[("count", 21.into())]), "21 файл");
    assert_eq!(ru.format("files-count", &[("count", 3.into())]), "3 файла");
    assert_eq!(
        ru.format("files-count", &[("count", 11.into())]),
        "11 файлов"
    );
    let ar = Catalog::from_sources(
        "ar",
        &[
            "files-count = { $count ->\n    [zero] لا ملفات\n    [one] ملف واحد\n    [two] ملفان\n    [few] { $count } ملفات\n    [many] { $count } ملفًا\n   *[other] { $count } ملف\n}\n",
        ],
        &[EN],
    );
    assert_eq!(ar.format("files-count", &[("count", 0.into())]), "لا ملفات");
    assert_eq!(ar.format("files-count", &[("count", 2.into())]), "ملفان");
    assert!(
        ar.format("files-count", &[("count", 3.into())])
            .contains("ملفات")
    );
    assert!(
        ar.format("files-count", &[("count", 11.into())])
            .contains("ملفًا")
    );
    let zh = Catalog::from_sources(
        "zh-CN",
        &["files-count = { $count ->\n   *[other] { $count } 个文件\n}\n"],
        &[EN],
    );
    assert_eq!(zh.format("files-count", &[("count", 1.into())]), "1 个文件");
}

/// AK-9: right-to-left languages wrap placeables in isolation marks; left-to-right ones do not.
#[test]
fn isolation_marks_only_in_right_to_left_languages() {
    let ar = Catalog::from_sources("ar", &["welcome-removed = أزيل { $name }\n"], &[EN]);
    assert_eq!(ar.direction(), Direction::Rtl);
    assert_eq!(
        ar.format("welcome-removed", &[("name", "/tmp/a".into())]),
        "أزيل \u{2068}/tmp/a\u{2069}"
    );
    let de = Catalog::from_sources("de", &["welcome-removed = { $name } entfernt\n"], &[EN]);
    assert_eq!(
        de.format("welcome-removed", &[("name", "/tmp/a".into())]),
        "/tmp/a entfernt"
    );
    assert_eq!(direction_of("ar-EG"), Direction::Rtl);
    assert_eq!(direction_of("he"), Direction::Rtl);
    assert_eq!(direction_of("zh-CN"), Direction::Ltr);
    assert_eq!(direction_of("tr"), Direction::Ltr);
}

/// AK-8: the pseudo-locale accents, lengthens and brackets English, and leaves values alone.
#[test]
fn pseudo_locale_shows_length_and_bypassed_strings() {
    let p = Catalog::new(PSEUDO);
    assert_eq!(p.tag(), PSEUDO);
    let name = p.format("language-name", &[]);
    assert_eq!(name, "⟦Éñĝļîšĥ···⟧");
    assert_eq!(pseudo::transform("Open /x"), "Öþéñ /ẋ··");
    assert_eq!(pseudo::transform("123"), "123");
}

/// AK-6: switching the language changes what the next read returns, in this process, and the
/// default of a process that chose nothing is English.
#[test]
fn switching_takes_effect_at_once() {
    let _alone = language_alone();
    assert_eq!(current_language(), "en");
    assert_eq!(message("language-name"), "English");
    assert_eq!(set_language("de"), "de");
    assert_eq!(t!("language-name"), "Deutsch");
    assert_eq!(set_language("zh-CN"), "zh-CN");
    assert_eq!(message("language-name"), "简体中文");
    assert_eq!(set_language("xx-YY"), "en");
    assert_eq!(message("language-name"), "English");
    assert_eq!(set_language("en"), "en");
    assert_eq!(direction(), Direction::Ltr);
}

/// The macro passes named arguments of any common type.
#[test]
fn macro_passes_arguments() {
    let c = Catalog::from_sources("de", &[], &[EN]);
    let n: usize = 1;
    assert_eq!(
        c.format("files-count", &[("count", Arg::from(n))]),
        "1 file"
    );
    let owned = String::from("demo");
    assert_eq!(
        c.format("welcome-removed", &[("name", Arg::from(&owned))]),
        "Removed demo from the list."
    );
    // The macro itself reads the process catalogue, English here.
    assert_eq!(t!("no-such-id", count = 3, name = "x"), "no-such-id");
}

/// The review mark is read from a file's resource comments.
#[test]
fn review_mark_is_found() {
    assert!(syntax::needs_review(
        "### x\n### needs native review\nlanguage-name = X\n"
    ));
    assert!(!syntax::needs_review("## needs native review\n"));
    let bg = languages().into_iter().find(|l| l.tag == "bg").expect("bg");
    assert!(bg.needs_review);
}

/// SPEC-0323 v30 behaviour 111: the mark of a shared project counts its guests, none included.
#[test]
fn the_mark_of_a_shared_project_counts_its_guests() {
    let say =
        |tag: &str, n: usize| Catalog::new(tag).format("share-status", &[("guests", n.into())]);
    assert_eq!(say("en", 0), "Shared: nobody is here yet");
    assert_eq!(say("en", 1), "Shared: 1 guest");
    assert_eq!(say("en", 5), "Shared: 5 guests");
    assert_eq!(say("de", 0), "Geteilt: noch niemand hier");
    assert_eq!(say("bg", 0), "Споделен: още няма никого");
    assert_eq!(say("zh-CN", 0), "已共享：还没有人");
    assert_eq!(say("zh-CN", 1), "已共享：1 位访客");
}

/// SPEC-0369 behaviour 34: the files marked as protected, and the type that carries their texts.
#[test]
fn protected_texts_have_a_type_of_their_own() {
    let _alone = language_alone();
    let marked: Vec<&str> = (FILES.iter())
        .filter(|(tag, _, src)| *tag == SOURCE && src.lines().any(|l| l.trim() == MARK))
        .map(|(_, file, _)| *file)
        .collect();
    assert_eq!(
        marked,
        [
            "a2-kept-asks.ftl",
            "ai-chat-asks.ftl",
            "ai-sessions-asks.ftl",
            "b2-agents-asks.ftl",
            "b2-dock.ftl",
            "b2-history-asks.ftl",
            "c2-plugin-asks.ftl",
            "c2-refactor-asks.ftl",
            "close-asks.ftl",
            "connection-asks.ftl",
            "containers-asks.ftl",
            "context-menu-asks.ftl",
            "d2-http-asks.ftl",
            "d2-pairing-asks.ftl",
            "d2-rooms-asks.ftl",
            "d2-ssh-asks.ftl",
            "d2-welcome-asks.ftl",
            "delete-asks.ftl",
            "diff-asks.ftl",
            "e2-devices-asks.ftl",
            "e2-layouts-asks.ftl",
            "e2-report-asks.ftl",
            "e2-tabs-asks.ftl",
            "e3-exchange-asks.ftl",
            "e3-file-asks.ftl",
            "e3-plugin-asks.ftl",
            "e3-undo-asks.ftl",
            "e4-undo-asks.ftl",
            "e4-window-asks.ftl",
            "f-closing-asks.ftl",
            "f-warnings-asks.ftl",
            "git-asks.ftl",
            "git-safe.ftl",
            "overview-ask.ftl",
            "own-languages-asks.ftl",
            "person-keys.ftl",
            "preview-asks.ftl",
            "release-ask.ftl",
            "remote-asks.ftl",
            "rights.ftl",
            "run-config-asks.ftl",
            "services-asks.ftl",
            "settings-guarded.ftl",
            "share.ftl",
            "sql-asks.ftl",
            "ssh-refusal-asks.ftl",
            "store-asks.ftl",
            "terminal-asks.ftl",
            "trust.ftl",
            "w-change-sets-asks.ftl",
            "w-knowledge-asks.ftl",
            "w-memory-asks.ftl",
        ]
    );
    let role = crate::protected!("share-role-viewer");
    let text = crate::protected!("share-let-in", name = "Mia", role = &role);
    assert_eq!(text.as_str(), "“Mia” can open this project now, as Viewer.");
    assert_eq!(String::from(text.clone()), text.to_string());
}
