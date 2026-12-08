# SPEC-0369: Localised user interface — languages, message files, language setting, right-to-left

- **Version:** 1 · **Date:** 2026-12-06 (v1: the Project Owner's decisions of 2026-12-04: UI
  localisation with German, Bulgarian and Simplified Chinese first, then Italian, Spanish,
  Russian, French, Turkish and Arabic; community translations through pull requests)
- **Sources:** `GEN` (localisation practice of desktop software: message ids instead of English
  keys, whole sentences with placeholders, plural categories of the Unicode CLDR, fallback per
  message, pseudo-localisation for length and missed strings, bidirectional isolation of embedded
  values, mirrored layouts for right-to-left scripts); `STD` (BCP 47 language tags, Unicode CLDR
  plural rules, Unicode Bidirectional Algorithm UAX #9 isolates U+2068/U+2069, Project Fluent
  syntax 1.0); `DOC` (the reference's language packs: its interface language is changed in the
  settings and takes effect after a restart of the IDE); ADR-0042 (library and format), ADR-0007
  (no telemetry), ADR-0035 (shared lists). No observation of the reference's internals.
- **Feature matrix rows:** none (Project Owner request of 2026-12-04, wave 2 of M10–M20).

## Purpose
A person uses Ferris IDEA in their own language. The window follows the system's language by
default, and a different language can be chosen in Settings › Appearance; the window switches at
once, without a restart. Anyone can add or improve a language by editing plain text files in one
folder and opening a pull request; checks in CI keep a translation from breaking the window.

## Behaviour

### What is translated
1. **Translated:** every text the desktop window shows a person: window and dialog titles, menus
   (the native menu bar and the menus inside the window), buttons, labels, tooltips, placeholders,
   notes and status lines, empty states, settings pages, the welcome window, and the names the
   semantic tree gives screen readers for those elements (they follow the label). [GEN]
2. **Never translated:** the product name `Ferris IDEA`; how shortcuts are shown (key names
   already follow the keyboard layout); code, file names, paths, identifiers and command lines;
   the command line's own output and help, log files, crash reports; everything of MCP (tool
   names, descriptions, arguments, results, errors) and of the UI driver (element ids, roles):
   agents and scripts get the same stable English in every language; setting keys and file
   formats; theme and colour scheme names; text from other programs (operating system errors,
   compilers, language servers, databases), which is shown as it comes, inside a translated
   sentence. [GEN, ADR-0008]
3. **Message ids:** lower case, words joined by `-`, `<area>-<element>[-<detail>]`, the area being
   the file the message lives in (`welcome-new-project`, `settings-appearance-language`). Parts of
   one element are attributes of its message (`.tooltip`, `.placeholder`, `.description`).
   Variables are named by meaning in `snake_case` (`$name`, `$count`, `$path`, `$error`). An id
   keeps one meaning for good: when the English meaning changes, the message gets a new id, so
   every translation of the old meaning shows as stale (behaviour 19) instead of silently
   wrong. [GEN]
4. **Message format:** Fluent (ADR-0042). A message is a whole sentence with placeables for the
   values the code passes; the code never joins translated fragments, so word order is the
   translator's. A count chooses its plural form with a selector over the CLDR categories of the
   language (`zero`, `one`, `two`, `few`, `many`, `other`; a default variant is required).
   Messages hold no markup and no code; an argument is inserted as plain text. [STD, GEN]

### Message files
5. **One folder:** `crates/i18n/locales/<language tag>/<area>.ftl`, one folder per language
   (BCP 47 tag: `de`, `bg`, `zh-CN`), one file per area of the window, so parallel pull requests
   rarely touch the same file (ADR-0035). Every file is embedded into the program at build time; a
   new language is a new folder and needs no code. Nothing is read from disk at run time, so a
   damaged or planted file in the person's folders cannot change what the window says. [GEN]
6. Every language has the message `language-name`, its own name in its own words (`Deutsch`,
   `Български`, `简体中文`), in `meta.ftl`, and defines the terms its messages use (`-product`).
   [GEN]
7. **English is the source.** A pull request that adds or changes a text of the window adds or
   changes its English message in the same change; other languages may follow later. A file of a
   translation drafted by a machine or a non-native speaker carries the line
   `### needs native review` until a native speaker has read it; the language list shows it.
   [GEN]

### Choosing the language
8. **Setting:** `appearance.language` in the IDE settings, `system` (the default) or a language
   tag. Settings › Appearance › Language offers `System (<name of the language it resolves to>)`
   first, then each shipped language by its own name with the share of English messages it
   translates and, when marked, "needs review". Choosing saves the setting. [GEN]
9. **Following the system:** the system's preferred languages are tried in order; the first that
   a shipped language serves wins: the same tag; else the tag of its language alone (`de-AT` →
   `de`); Chinese in simplified script (`zh`, `zh-Hans…`, `zh-CN`, `zh-SG`) → `zh-CN`, traditional
   script (`zh-Hant…`, `zh-TW`, `zh-HK`, `zh-MO`) only by a language of its own tag. POSIX forms
   (`de_DE.UTF-8`) count as tags; `C` and `POSIX` are skipped. When none matches: English. A saved
   tag that this build does not ship (a language removed or renamed) follows the system; the
   setting is kept. [STD, GEN]
10. **Override for one process:** the environment variable `FERRIS_IDEA_LANG` (a tag, `system`
    or the pseudo-locale) beats the setting and is never saved; Settings › Appearance › Language
    says that it is in effect. Translators use it to try a language without changing their
    settings. [GEN]
11. **Without restart:** choosing a language makes it current at once; every open window draws in
    it at its next frame, the native menu bar included. Texts already written to notifications,
    logs or the run consoles stay as they were; text fields keep their content. [GEN, DOC
    deviation, IMP-0609]
12. **Fallback per message:** a message the language lacks is shown in English; the rest of the
    view stays in the chosen language. A message missing in English shows its id (a bug the
    checks of behaviour 19 prevent). [GEN]
13. **Processes that choose nothing speak English:** the language is chosen only by the window
    application at start-up (and by Settings). Tests, `ferris-idea serve`, MCP and the command
    line never resolve the system's language, so a test that reads a label does not depend on the
    machine it runs on, and the UI driver finds elements by id in every language. [GEN]
14. **Pseudo-locale `en-XA`** (through behaviour 10 only, not offered in the settings): English
    with accented letters, each text a third longer and the whole message in `⟦ ⟧`. A cut-off end
    bracket shows a label too narrow for longer languages; a text without brackets bypasses the
    catalogue. Values (names, paths, numbers) stay unchanged. [GEN]
15. **Numbers and dates** inside messages are written plainly (no digit grouping); dates and
    times keep their present format. Formats per language come in a later version. [GEN]

### Right-to-left
16. **Direction** comes from the language subtag: Arabic, Hebrew, Persian, Urdu, Pashto, Yiddish,
    Sorani, Dhivehi, Sindhi and Uyghur are right-to-left, all others left-to-right. In a
    right-to-left language every placeable is wrapped in the Unicode isolates FSI … PDI, so an
    embedded path or English name keeps its own order; left-to-right languages get no invisible
    characters. [STD]
17. **Mirrored layout before Arabic ships.** A right-to-left language is offered in the settings
    only once the window mirrors for it; until then `FERRIS_IDEA_LANG` still selects it for
    testing. Mirroring means: rows of the window run from the right (toolbars, the title bar's
    widgets, tabs, status bar), tool window stripes and their panels swap sides, trees indent from
    the right, labels and messages align to the right, icons that point a direction (back,
    forward, expand) are mirrored, and dialogs place their buttons mirrored. Not mirrored: the
    editor, the diff and merge views, the terminal and the run consoles (code and program output
    stay left-to-right), charts' time axes, and shortcuts. Arabic text itself is shaped and
    ordered by the platform's text system (Core Text on macOS, the bidirectional layout of the
    Linux text stack); a window test with Arabic labels checks it before the language is offered.
    [GEN, STD]
18. **Glyphs:** Cyrillic, Chinese and Arabic letters come from the system's fallback fonts where
    the interface font lacks them; a window test in `zh-CN` shows no missing-glyph boxes. [GEN]

### Checks and contributors
19. **Checks:** the crate's tests reject syntax errors, an id defined twice in one language, a
    language without `language-name`, a translated id English does not have (stale), a
    translation that uses a variable its English message does not pass (broken placeholder), and a
    message that does not format with its English variables (a missing term). `scripts/
    check-locales.py`, run by `scripts/check-docs.sh` in every check, repeats the stale and
    placeholder checks without a build and adds: every id the code asks for exists in English,
    and every English id is asked for by the code (unused messages are removed with their last
    use). A message a translation lacks is not an error; `scripts/check-locales.py status` prints
    the share per language as a Markdown table for the translation guide. [GEN]
20. **Scaffold:** `scripts/new-locale.sh <tag>` creates the folder of a new language with
    `meta.ftl` and one file per English area in which every English message is present as a
    comment to translate; uncommented messages count as translated. [GEN]
21. **Security:** messages are data: no markup, no code, no file or network access while
    formatting; nothing of a message is ever executed or interpreted beyond Fluent's placeables
    and selectors. The language choice and the override are not sent anywhere (ADR-0007). [GEN]

### Order of the work
22. Strings move to message ids area by area; an area not yet moved shows English in every
    language. Order: the welcome window and Settings › Appearance (with the language setting)
    first, then the menus, the remaining settings pages, the tool windows, dialogs and notes.
    German, Bulgarian and Simplified Chinese are translated as each area moves; Italian, Spanish,
    Russian, French and Turkish follow as drafts marked for review, Arabic after behaviour 17.
    [GEN]

## Acceptance criteria
- **AK-1** Given the shipped files, when the crate's tests run, then there is no syntax error,
  duplicate id, stale id, broken placeholder or unformattable message, and every language has
  `language-name` (behaviours 6, 19).
- **AK-2** Given this build, when the languages are listed, then English comes first and German
  (`Deutsch`), Bulgarian (`Български`) and Simplified Chinese (`简体中文`) follow with their share
  of translated messages; Bulgarian and Chinese are marked for review until a native speaker has
  read them (behaviours 6–8).
- **AK-3** Given the system languages `de-AT`, `zh-Hans-CN`, `zh-TW, de`, `bg_BG.UTF-8` or
  `ja-JP`, when the setting is `system`, then the window speaks German, Simplified Chinese,
  German, Bulgarian or English; a chosen language beats the system; `FERRIS_IDEA_LANG` beats both;
  an unknown saved tag follows the system (behaviours 8–10).
- **AK-4** Given a language that lacks a message, when a view shows it, then that message is
  English and the others are in the language (behaviour 12).
- **AK-5** Given counts 1 and 5 in Bulgarian, 21, 3 and 11 in Russian, 0 and 2 in Arabic and 1 in
  Chinese, when a message with a plural selector is formatted, then each takes its language's
  form, and a placeable shows the value the code passed (behaviour 4).
- **AK-6** Given the welcome window in English, when German is chosen in Settings › Appearance ›
  Language, then the welcome window and the settings show German texts at the next frame in the
  same process, and choosing `System` again returns to the system's language (behaviour 11).
- **AK-7** Given `appearance.language = "bg"` saved, when the application starts, then it speaks
  Bulgarian; with `FERRIS_IDEA_LANG=de` it speaks German and the saved value is unchanged
  (behaviours 8, 10).
- **AK-8** Given `en-XA`, when a message is formatted, then its letters are accented, it is a third
  longer, it is in `⟦ ⟧`, and its values are unchanged (behaviour 14).
- **AK-9** Given a right-to-left language, when a message with a placeable is formatted, then the
  value is wrapped in FSI … PDI; in a left-to-right language it is not (behaviour 16).
- **AK-10** Given a source file that asks for an id English lacks, an English id no code asks for,
  a translated id English lacks, or a translation using an unknown variable, when
  `scripts/check-locales.py` runs, then it fails and names the file and id (behaviour 19).
- **AK-11** Given `scripts/new-locale.sh it`, then `locales/it/` exists with `meta.ftl` and the
  English areas as comments, the crate's tests pass, and the status table lists Italian at 0 %
  (behaviour 20).
- **AK-12** Given `zh-CN` and `bg`, when the welcome window is drawn on the Mac, then its texts
  show in the language with no missing-glyph boxes (window test, behaviour 18).
- **AK-13** Given Arabic before the mirrored layout, then it is not offered in the settings; after
  behaviour 17 is built, a window test in Arabic shows the mirrored rows and right-aligned,
  correctly shaped labels (behaviour 17).
- **AK-14** Given any process that did not choose a language (tests, `serve`, MCP, command line),
  then its texts are English whatever the system's language (behaviour 13).

## Out of scope
- Translating the documentation, the README or the website (their own track and check,
  `docs/TRANSLATIONS.md`).
- Translating MCP, the command line, logs and crash reports (behaviour 2).
- Number, date and time formats per language (behaviour 15; a later version).
- Loading message files from the person's disk at run time, and machine translation inside the
  product.
- Spell-checking dictionaries per language (SPEC-0159, SPEC-0163).

## Known deviations from the reference
- The reference changes its interface language after a restart (DOC); Ferris IDEA switches at
  once in every open window (behaviour 11, IMP-0609).
- The reference's languages come as separate plugins; Ferris IDEA ships its languages in the
  program and takes new ones as plain-text pull requests with checks (behaviours 5, 19, 20).
