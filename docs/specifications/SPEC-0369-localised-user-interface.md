# SPEC-0369: Localised user interface — languages, message files, language setting, right-to-left, own languages

- **Version:** 2.3 · **Date:** 2027-01-01 (v2.3: the line under the Language row after the
  translation of the window, behaviour 8) · 2027-01-01 (v2.2: limits of behaviour 32 made exact while they were
  built: brackets of calls, the default form, messages with more than 10 forms in English) ·
  2026-12-29 (v2.1: the Language row says what is translated,
  behaviour 8, AK-2) · 2026-12-26 (v2: the Project Owner's order of 2026-12-26: the whole
  interface becomes multilingual with the redesign, and a person can import languages of their own
  or change existing ones: behaviours 23 to 45, AK-15 to AK-32; behaviours 5, 8, 10, 19, 21 and 22
  changed) · 2026-12-06 (v1: the Project Owner's decisions of 2026-12-04: UI
  localisation with German, Bulgarian and Simplified Chinese first, then Italian, Spanish,
  Russian, French, Turkish and Arabic; community translations through pull requests)
- **Sources:** `GEN` (localisation practice of desktop software: message ids instead of English
  keys, whole sentences with placeholders, plural categories of the Unicode CLDR, fallback per
  message, pseudo-localisation for length and missed strings, bidirectional isolation of embedded
  values, mirrored layouts for right-to-left scripts); `STD` (BCP 47 language tags, Unicode CLDR
  plural rules, Unicode Bidirectional Algorithm UAX #9 isolates U+2068/U+2069, Project Fluent
  syntax 1.0); `DOC` (the reference's language packs: its interface language is changed in the
  settings and takes effect after a restart of the IDE); ADR-0042 (library and format; amendment of
  2026-12-26: own languages), ADR-0007 (no telemetry), ADR-0008 (MCP), ADR-0021 (file formats),
  ADR-0031 (project files never grant anything), ADR-0035
  (shared lists). No observation of the reference's internals.
- **Feature matrix rows:** none (Project Owner request of 2026-12-04, wave 2 of M10–M20).

## Purpose
A person uses Ferris IDEA in their own language. The window follows the system's language by
default, and a different language can be chosen in Settings › Appearance; the window switches at
once, without a restart. Anyone can add or improve a language by editing plain text files in one
folder and opening a pull request; checks in CI keep a translation from breaking the window.
**v2:** Without a pull request, a person can also import a language of their own from a file or
change single texts of a bundled one, on their own computer. Texts that ask for a decision about
security always stay Ferris IDEA's own.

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
   new language is a new folder and needs no code. These bundled languages are never read from disk
   at run time. **v2:** the only message files read at run time are the person's own languages,
   within the limits of behaviours 23 to 45; a damaged or planted file cannot change a protected
   text (behaviour 33), and a file the person did not confirm changes nothing (behaviour 30). [GEN]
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
   translates and, when marked, "needs review". Choosing saves the setting. **v2:** the person's own
   languages follow after the bundled ones, each marked as the person's (behaviour 36); the setting
   names one as `own:<file name without .ftl>`. `system` never chooses one of them. [GEN]
   **v2.1:** the share counts the texts in the message files alone, so it is named as the share of
   the texts prepared for translation, never as the share of the program. A line under the row
   says (v2.3) that the window is translated and that some texts are still in English, and names
   examples of them; it goes when nothing in English is left. [GEN]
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
    settings. **v2:** it selects bundled languages only, never one of the person's own. [GEN]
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
    the share per language as a Markdown table for the translation guide. **v2:** it also counts the
    English texts still fixed in the views, per source file, and compares them with the ceilings in
    `scripts/fixed-texts.txt`: more than the ceiling fails and names the texts; fewer fails too until
    the ceiling is lowered, so the number only falls. A text that is no interface text (an id, a log
    line) is excepted by a comment with its reason beside it. The checks of protected texts are in
    behaviour 34. [GEN]
20. **Scaffold:** `scripts/new-locale.sh <tag>` creates the folder of a new language with
    `meta.ftl` and one file per English area in which every English message is present as a
    comment to translate; uncommented messages count as translated. [GEN]
21. **Security:** messages are data: no markup, no code, no file or network access while
    formatting; nothing of a message is ever executed or interpreted beyond Fluent's placeables
    and selectors. The language choice and the override are not sent anywhere (ADR-0007). **v2:** an
    own language leaves the computer only through an export the person makes; it is not sent to a
    host, a guest, a paired device or an agent, and is not part of a settings export. [GEN]

### Order of the work
22. Strings move to message ids area by area; an area not yet moved shows English in every
    language. Order: the welcome window and Settings › Appearance (with the language setting)
    first, then the menus, the remaining settings pages, the tool windows, dialogs and notes.
    German, Bulgarian and Simplified Chinese are translated as each area moves; Italian, Spanish,
    Russian, French and Turkish follow as drafts marked for review, Arabic after behaviour 17.
    **v2:** with the redesign every new or changed text is a message from the start; the other
    texts of a view move in the same block of work, so no view is opened twice. The interface counts
    as multilingual when the ceilings of behaviour 19 are zero. Details that Ferris IDEA's lower
    crates share with the command line and MCP (`$error`, `$reason`) stay English inside a translated
    sentence until the crate hands the window a kind instead of a text; the window's own sentence
    says the result first. [GEN]

### Own languages: what they are (v2)
23. **One own language is one file** that holds only the person's texts: a whole language of their
    own (Italian), or their changes to a bundled one (three words of the German). It names the
    bundled language it is **based on** (English when none is named). A text is looked up per
    message: the own language, then the bundled language it is based on, then English. An own text
    that cannot be formatted counts as missing. [GEN]
24. **File form:** plain Fluent (`.ftl`, UTF-8), all areas in one file, the form of the bundled files,
    so the usual Fluent tools and any text editor work and no Rust is needed. It starts with a head
    of comment lines, and each message may carry the English text it was written for:

    ```ftl
    ### ferris-idea: language
    ### format: 1
    ### tag: it
    ### name: Italiano
    ### based-on: en
    ### made-with: 1.17.0

    # en: Open
    welcome-open = Apri
    ```

    `format`, `tag` and `name` are required. `tag` (BCP 47) gives the plural rules and the direction.
    A higher `format` than the program knows is refused with that reason. It is not an exchange file
    of ADR-0021 and has no document type: opening it by double click, dropping it on the window,
    `ferris-idea open` and MCP `import_file` do not import it and answer where importing is
    (ADR-0042, amendment). [GEN]
25. **Where they live:** `languages/<file name>.ftl` in the person's settings folder, folder and files
    readable and writable by their owner only (0700/0600, on Windows the owner's access list), written
    whole or not at all. File names are made by the program from tag and name (`a-z`, `0-9`, `-`, at
    most 40). At most 20 own languages. A link in place of the folder or a file, a file of
    another owner or with wider rights is not read; the bundled language is shown and Settings names
    the reason. [GEN, ADR-0036]

### Own languages: working with them (v2)
26. **Place:** Settings › Appearance › Language holds the list of languages and, for the chosen one,
    **Import…**, **Export…**, **Change Texts…**, and for an own one **Remove…**. Everything works
    with the mouse alone and with the keyboard alone (Tab to each control, arrows in lists, Enter and
    Space press, Escape goes back one step and is never the only way out). [GEN]
27. **Import** opens the system's file chooser, checks the file away from the window's thread and
    then shows, before anything is stored: the name with its mark, the tag, the language it is based
    on, how many texts it changes, how many are missing, not known to this version or not used, and
    every problem with its line. **Import and Use**, **Import** and **Cancel** answer; Cancel has the
    focus. When an own language has the same tag and name, the question says that it is replaced and
    how many texts differ; its last version is kept once as `<file name>.ftl.bak`. The program works
    on its own copy; the chosen file is not touched and not watched. [GEN]
28. **Export** writes any language, bundled or own, as one file of behaviour 24 to a place the person
    chooses: each message with its English text as `# en:` lines, missing ones as comments to
    translate, protected ones left out with a line that says why. An export imports again without a
    problem. **v2.2:** A bundled text that an own language may not have (a name with a soft hyphen, a
    translation that leaves a value of the English text out) is left out the same way, so the
    language behind it shows it unchanged. [GEN]
29. **Changing single texts** is part of the first version as a plain list: a search field (it finds
    id, English and own text), the filter All / Changed / To check, and per message the English text,
    the text in use and a field for the own text; Enter stores it, **Use the Bundled Text** takes one
    back, and **Use All Bundled Texts** all of them after a question. A text that breaks a rule of
    behaviours 31 and 32 is not stored and the reason stands beside it. Changing a text of a bundled
    language makes an own language based on it (`Deutsch`, marked as the person's) and uses it at
    once. Counts and plural forms are edited as Fluent text in the same field. There is no live reload
    of a file edited elsewhere: such a file is imported again, two clicks with the counts of
    behaviour 27. Reason: in the list only the person can type, a watched file could be written by
    any program, and a list is what somebody needs who wants to change one word. [GEN]
30. **Only what was confirmed is used:** import and list store the file's SHA-256 in
    `languages/index.json` (owner only). A file whose digest differs (another program or a
    synchronised folder wrote it) is not used: the language it is based on is shown, and Settings says
    "changed outside Ferris IDEA" with **Check and Use…**, which leads to the view of behaviour 27.
    This catches an agent's shell or a mistake; it is no protection against a program that runs with
    the person's rights and rewrites the index too. Behaviours 31 to 35 hold against that one as
    well. [GEN]
31. **After a new program version** nothing is imported again; the file is compared with the new
    English when it is read, per message:
    - **missing** (new in English, or never translated): fallback of behaviour 23;
    - **stale** (the `# en:` lines differ from today's English text): used as long as it passes
      behaviour 32, and listed under To check; without `# en:` lines the text counts as current;
    - **unknown** (English no longer has the id): not used, kept in the file until the person removes
      it with **Remove Unused Texts**;
    - **not used** (breaks a rule of behaviour 32, for instance because English passes other
      values): fallback, listed with the reason.
    One notice after the first start of the new version gives the numbers and leads to the list; none
    when nothing changed. [GEN]
32. **Limits.** They are checked before use, at every reading:
    - *The whole file is refused* when it is no regular file, larger than 2 MiB, not valid UTF-8, has
      more than 10,000 messages, an id twice, a syntax error, braces nested deeper than 4 (counted
      before the parser runs, because the parser is recursive; **v2.2:** the brackets of calls within
      one placeable count the same way, because it recurses for them too), no valid head, or takes
      longer than 2 s to check; and when it holds, anywhere, comments included, a character of the refused set:
      control characters except line feed, carriage return before it and tab; every format character
      (Unicode category Cf: bidirectional marks, embeddings, overrides and isolates, zero-width
      characters, soft hyphen, tags); line and paragraph separators; private use, surrogates and
      unassigned; variation selectors, Hangul fillers, the combining grapheme joiner, the blank Braille
      pattern. Allowed spaces are U+0020, U+00A0, U+202F and U+3000. One byte order mark at the start is
      skipped. The same set holds for the value of a string literal after its escapes (`{ "\u202E" }`)
      and for the name in the head (at most 60 characters).
    - *A single text is not used* when it is longer than 2,000 characters or than four times its
      English text plus 100, has more lines than its English text, or more than 10 variants in one
      selector (**v2.2:** or than English has in one, as for the months of a date; length and lines are
      those of the longest form, and a form has at most 50 placeables); when it is protected
      (behaviour 33); or when its **placeables do not match the English message exactly**: the same variables, none more and none fewer, and a variable that English
      shows in every form is shown in every form of the own text, so no plural form can hide a name, a
      path or a number. **v2.2:** A variable English shows in its default form is shown in the default
      form of the own text. Besides variables an own text may use a selector over one of these variables,
      `{ -product }` of the bundled files and string literals; functions, references to other messages
      and terms of its own are refused, and so are attributes English does not have. [GEN, STD]

### Own languages: what never changes (v2)
33. **Protected messages** always come from the bundled files: the bundled language the own one is
    based on, else English. Protected is the whole question, with title, text, values that are texts
    themselves, every button, tooltip, field label and screen reader name, of:
    - trusting a project or a folder, the safe mode bar, refusals with "Trust Project…", the trusted
      locations;
    - an agent's or a program's request, signing in, and the settings of agent rights, approval by
      keyboard, MCP, UI automation and database permissions;
    - comparing digits, pairing, host keys, letting guests in, their roles and how far a share
      reaches;
    - rights of plugins and connectors, installing them, commands a plugin or a script suggests;
    - deleting or overwriting what cannot be brought back (files on a host, tables, rows, branches,
      a forced push, a hard reset, rolling back);
    - passwords, tokens, keys, the keychain and the vault;
    - Settings › Appearance › Language itself with import, list and problems, the mark and every way
      back (behaviours 35 and 36).
    When in doubt a message is protected: the cost is a text the person cannot change. [GEN, rule 12]
34. **Marking, and proof that none is missing.** An English file whose head has the line
    `### protected: bundled texts only` protects every message in it; a view takes its ordinary texts
    from another file. Three nets:
    - *Type:* a protected message is asked for with a macro of its own and gives a type of its own;
      the functions that draw the questions of behaviour 33 take only that type, so a fixed text
      passed through the ordinary macro does not compile.
    - *Script:* `scripts/check-locales.py` fails for a protected id asked for by the ordinary macro,
      for an ordinary id asked for by the protected one, and for a source file that declares a
      decision of the person (`Effect::Trust`, or reserved as decision, trust, settings, keychain or
      secret, SPEC-0319 behaviour 35) and is not in the table of questions below.
    - *Window test:* with an own language in which every message reads `OWN`, each question of one
      table is opened, and no node of it, and no node in any window that is a decision of the person
      as in the script's rule, has `OWN` in its name, value or tooltip.
    A question whose texts have not moved to messages yet is fixed English and therefore protected
    already. [GEN]
35. **What the person sees there:** the question in the bundled language, with that language's
    direction, and under its text, while an own language is in use, one line: "This question is always
    shown in Ferris IDEA's own words." The list of behaviour 29 shows protected messages with a lock
    and the same reason, without a field. [GEN]
36. **Visible mark:** an own language is shown as `<name> · yours` everywhere its name stands, so a
    file that calls itself `Deutsch` is not taken for the bundled one. While one is in use the View menu
    ends with "Your language “<name>” is in use: change to <bundled language>". [GEN]
37. **The way back works when every label is wrong.** Each of these changes to the bundled language the
    own one is based on, and its texts are protected:
    - the fixed shortcut **Ctrl+Alt+Shift+0** (macOS **⌃⌥⇧0**), matched by the digit key, in every
      window, the Welcome window and open dialogs included; it cannot be bound to anything else or
      removed, answers no question and closes none;
    - that last entry of the View menu, for the mouse;
    - the row in Settings › Appearance › Language;
    - the start option `ferris-idea ui --bundled-language`, for one start and without changing the
      setting; no file of `languages/` is read then.
    The shortcut and the menu entry save the change; the own language is kept, and an answer names the
    place where it is chosen again. They lead only to bundled texts, so the UI driver may use them
    too. Searching commands and settings also finds the bundled and the
    English text of every entry. [GEN]
38. **A broken own language never stops the window.** Own languages are read before the first window
    is drawn, for at most 200 ms; a slower one is switched to when it is ready. A file that is
    refused leads to the bundled language and one notice. [GEN]

### Own languages: who may change them (v2)
39. **Only the person in the window** imports, changes, chooses, checks or removes an own language.
    The controls carry `Effect::Trust`: the UI driver and agents cannot press or type there; the
    person's click, or Return and Space of the real keyboard on the focused control, do (SPEC-0363
    behaviour 29, SPEC-0319 v13). [rule 12]
40. **Nothing else is a source:** no file of a project or a workspace, also a trusted one; no setting
    stored in a project; no plugin (the plugin interface has no function for it); no host, guest or
    paired device; no download by address. An exchange file (ADR-0021) with `appearance.language` sets
    `system` or a bundled language only; `own:…` is left out and reported, and the settings export
    leaves it out. [ADR-0031, ADR-0025]
41. **Agents, command line and MCP keep their English** (behaviours 2 and 13) whatever language is in
    use. Element ids and roles do not change; element names follow the window, so an answer of the UI
    driver that holds texts of an own language is marked as text from outside (SPEC-0006 behaviour
    25). [GEN]
42. **MCP: one tool that reads, `interface_languages`** (ADR-0008): the language in use and why
    (setting, system, override, start option); per language tag, kind (`bundled` or `own`), the
    language it is based on, direction, share translated, review mark, and for own ones the numbers of
    missing, stale, unknown and unused texts, with `details` their ids and reasons, at most 200. It
    returns no own text; the own name is marked as text from outside. It needs no right. There is no
    tool to import, change or choose an own language, not even with a right: what the window says is
    what the person relies on when judging an agent, so an agent must not write it. An agent that
    is asked to translate writes a file in the workspace, and the person imports it. [ADR-0008,
    ADR-0031]

### Own languages: direction and length (v2)
43. **Right-to-left:** an own language with a right-to-left tag can be imported and chosen before the
    window mirrors (behaviour 17); the import says that texts run from the right and the layout does
    not yet. Isolates around values are added by the program for each text by the direction of the
    language it comes from, which is why the file needs none and none is accepted. The zero-width
    non-joiner of Persian is refused with the others for now; it is allowed, between letters of
    scripts that join, in the version that ships behaviour 17. [STD]
44. **Length:** a view cuts a label that does not fit with "…" and shows it whole in its tooltip and to
    screen readers; a longer text never moves another control out of the window or covers one.
    Protected questions wrap and grow instead. Texts one third longer fit uncut (behaviour 14). [GEN]
45. **What stays out of the first version:** live reload, a second pane with a preview, suggestions by
    a machine, sharing own languages through a catalogue, and several files per language. [GEN]

## Acceptance criteria
- **AK-1** Given the shipped files, when the crate's tests run, then there is no syntax error,
  duplicate id, stale id, broken placeholder or unformattable message, and every language has
  `language-name` (behaviours 6, 19).
- **AK-2** Given this build, when the languages are listed, then English comes first and German
  (`Deutsch`), Bulgarian (`Български`) and Simplified Chinese (`简体中文`) follow with their share
  of translated messages; Bulgarian and Chinese are marked for review until a native speaker has
  read them (behaviours 6–8). (v2.1) The Language row names the share as that of the prepared
  texts and the line under it names the parts, in each language.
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
- **AK-15** (v2) Given an own Italian file with 3 texts based on German, when it is in use, then those
  3 are Italian, every other message is German, and one that German lacks is English; an own text
  whose formatting fails shows the German one (behaviour 23).
- **AK-16** Given the export of each bundled language, when it is imported, then there is no problem
  and no text changes; the export holds no protected message (behaviours 24, 28).
- **AK-17** Given an import, then `languages/` and its files are readable by their owner only on
  macOS, Linux and Windows; a link, a file with wider rights and a 21st language are refused with
  the reason (behaviour 25).
- **AK-18** Given Settings › Appearance › Language, when a language is imported, exported, changed,
  chosen and removed with the mouse alone and again with the keyboard alone, then each step succeeds;
  Return right after the import view opens stores nothing (behaviours 26 to 29).
- **AK-19** Given bundled German in use, when "Open" is changed in the list, then the text shows at the
  next frame without a restart, the language is `Deutsch · yours`, and Use the Bundled Text brings
  the German one back (behaviours 11, 29).
- **AK-20** Given an own file changed by another program, when the program starts, then none of its
  texts is shown and Settings offers Check and Use…; after that they are shown (behaviour 30).
- **AK-21** Given an own file with a missing, a stale, an unknown id and a text whose variable
  English no longer has, when it is read, then the texts shown are the bundled one, the own one,
  none and the bundled one, the four are counted separately, and the unknown one is still in the
  file (behaviour 31).
- **AK-22** Given one file per rule of the whole-file limits (2 MiB and one byte, 10,001 messages,
  5 nested braces, 100,000 opening braces, invalid UTF-8, an id twice, each class of refused
  characters raw, in a comment, in the name and as `\u` escape, a check past its time limit), then
  each is refused with its reason and line, nothing is stored and nothing crashes (behaviour 32).
- **AK-23** Given own texts with one variable too many, one too few, a variable missing in one plural
  form, a function, a reference, an own term, an unknown attribute, 11 variants, too long or with an
  extra line, then each is left out with its reason and the others are used; Russian plural forms
  over a count English shows are accepted (behaviour 32).
- **AK-24** Given an own language in which every message reads `OWN`, when each question of the table
  opens, then no node of it and no other node that is a decision of the person has `OWN` in name,
  value or tooltip, and each question has the line of behaviour 35 (behaviours 33 to 35).
- **AK-25** Given a protected id behind the ordinary macro, an ordinary id behind the protected one, or
  a source file with a decision of the person that the table of questions does not name, when
  `scripts/check-locales.py` runs, then it fails and names file and id (behaviour 34).
- **AK-26** Given that `OWN` language, when Ctrl+Alt+Shift+0 (macOS ⌃⌥⇧0) is pressed in the project
  window, the Welcome window, a dialog and the terminal, then the window speaks the bundled
  language at the next frame, an open question stays open and unanswered, and the own language is
  still listed; the keymap refuses to bind the key. The View menu's entry does the same by mouse
  (behaviours 36, 37).
- **AK-27** Given the `OWN` language saved, when the program starts with `--bundled-language`, then it
  speaks the bundled language, opened no file of `languages/`, and the setting is unchanged
  (behaviour 37).
- **AK-28** Given a UI driver client with every right, when it clicks, types or sends keys to the
  controls of behaviours 26 to 30, then it gets `reserved` and nothing changes (behaviour 39).
- **AK-29** Given a trusted project with a `languages/` folder, message files and a setting
  `appearance.language = "own:x"` in its settings, an exchange file with the same setting, and
  `import_file` with an `.ftl` file, then the window's language does not change and the exchange
  import reports the value it left out (behaviours 24, 40).
- **AK-30** Given MCP `interface_languages` with an own language in use, then it gives the kinds and
  counts, no own text, the name marked as text from outside; no tool of the list changes a language,
  and all tool texts are English (behaviours 41, 42).
- **AK-31** Given an own Arabic language, when a German fallback text and an Arabic one each show a
  path, then only the Arabic one has isolates; the import named the missing mirroring (behaviour 43).
- **AK-32** Given a fixed text added to a view, or one moved without lowering the ceiling, when
  `scripts/check-locales.py` runs, then it fails and names the file and the text (behaviour 19).

## Out of scope
- Translating the documentation, the README or the website (their own track and check,
  `docs/TRANSLATIONS.md`).
- Translating MCP, the command line, logs and crash reports (behaviour 2).
- Number, date and time formats per language (behaviour 15; a later version).
- Loading message files from the disk at run time other than the person's own languages (behaviours
  23 to 45), and machine translation inside the product.
- Own languages in the mobile apps and the web page.
- Spell-checking dictionaries per language (SPEC-0159, SPEC-0163).

## Known deviations from the reference
- The reference changes its interface language after a restart (DOC); Ferris IDEA switches at
  once in every open window (behaviour 11, IMP-0609).
- The reference's languages come as separate plugins; Ferris IDEA ships its languages in the
  program and takes new ones as plain-text pull requests with checks (behaviours 5, 19, 20).
- A person changes single texts of a language, or brings one of their own as a plain text file,
  without writing a plugin; texts about security stay the program's (behaviours 23 to 45). [GEN]
