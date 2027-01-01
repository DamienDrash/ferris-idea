# SPEC-0315: Inspection settings and the project's inspection profile

- **Version:** 3 · **Date:** 2026-12-31 (v2: the level "No highlighting, only fix" — defect F032-2; v3:
  names and descriptions in the window's language, one line per row)
- **Sources:** OBS-0019 item 7 (the reference has a settings page with every inspection, its on/off
  state and severity, and stores the project's deviations in its project folder), OSS
  (`JetBrains/intellij-community`: the directory-based project format's
  `.idea/inspectionProfiles/Project_Default.xml` — component `InspectionProjectProfileManager`, a
  `profile` with option `myName` and one `inspection_tool` per deviation with the attributes `class`,
  `enabled`, `level`, `enabled_by_default`; levels `ERROR`, `WARNING`, `WEAK WARNING`), SPEC-0098 v3,
  SPEC-0125 v2, SPEC-0129 (settings pages), ADR-0008; v2: OSS (`intellij-community`: the display
  level "do not show" is stored as `level="INFORMATION"`), SPEC-0125 v3
- **Feature matrix rows:** F-032

## Purpose
Turn single inspections off or change how serious they are, per project, in the same file the
reference uses, so a project shared between both IDEs behaves alike.

## Behaviour
1. **Profile file:** the project's profile is `<project>/.idea/inspectionProfiles/Project_Default.xml`.
   Ferris IDEA reads it when the project opens and whenever it changes on disk. Each `inspection_tool`
   whose `class` is the short name of one of Ferris IDEA's inspections (SPEC-0125 v2 behaviour 7) or its
   Ferris IDEA id sets that inspection's on/off state (`enabled`) and severity (`level`: `ERROR` → error,
   `WARNING` → warning, `WEAK WARNING`, `INFO`, `INFORMATION`, `TYPO` and others → weak warning).
   A missing file or a missing entry means the default. A file that cannot be read as XML is ignored
   and the status bar says so once. [OSS]
2. **Writing:** a change writes the same file. Only deviations from the default are written; entries
   whose `class` Ferris IDEA does not know are kept unchanged and in their order; the `myName` option is
   `Project Default`. The `.idea` folder is created when missing. With no deviation left the file
   keeps its unknown entries, or is removed when it has none. Writing is atomic (temporary file and
   rename). [OSS, GEN]
3. **Effect:** the profile applies to the editor's own problems, Inspect Code and the MCP tools
   (SPEC-0098 v3 behaviour 9); a change applies at once to the open editors. [OBS-0019]
4. **Settings page:** Settings › Editor › **Inspections** lists Ferris IDEA's inspections sorted by
   language (Java, Kotlin, JavaScript and TypeScript, Python, Properties, Natural language, General)
   and name, each row with a checkbox, the name, the language and the severity (since v3 as behaviour 9
   says); changed rows are drawn in the accent colour. The header names the profile ("Project Default · stored in project").
   The dialog's search text (SPEC-0129) narrows the rows by name, id, short name or language (every
   word must match) and finds the page by an inspection's name as well as by "inspection",
   "profile", "severity" and "suppress". The right part shows the selected inspection's description
   (SPEC-0098 v3 behaviour 6), its severity (Error, Warning, Weak Warning) and a **Reset** link back
   to the default. Space or a click on the checkbox turns it on or off; Enter or a click on the
   severity cycles it; Delete resets it. [OBS-0019]
5. **From the editor:** "Disable inspection" in a finding's submenu (SPEC-0125 v2 behaviour 8) turns it
   off in the profile; "Edit inspection settings" opens this page with the inspection selected.
6. **MCP:** `inspection_profile` lists every inspection with id, short name, name, language, default
   level, current state and level, and description; with `id` and `enabled` and/or `severity`
   (`error`, `warning`, `weak`) it changes the profile and writes the file; `reset=true` with an `id`
   returns it to the default. [ADR-0008]
7. **No highlighting, only fix (v2):** a fourth level besides error, warning and weak warning. The
   profile reads and writes it as `level="INFORMATION"` (replacing the mapping of `INFORMATION` to
   weak warning in behaviour 1; `INFO`, `TYPO` and other levels stay weak warnings). Findings of an
   inspection at this level are not drawn, counted or listed in the editor and the Problems tool
   window's File tab, but their quick fix and submenu stay in ⌥↩ (SPEC-0125 v3); Inspect Code and
   `inspect_code` still list them, with the level `info`. The settings page cycles Error → Warning →
   Weak Warning → No highlighting, only fix; `inspection_profile` takes and returns `info`. [OSS]

8. **Language (v3):** the settings pages, the Problems tool window, the context actions and Search
   Everywhere show the names, descriptions and language groups of the inspections in the window's
   language (SPEC-0369); the examples of a description stay code. Ids, short names, the profile file,
   suppression comments and what MCP tools take and return stay English. Settings and Search
   Everywhere find an inspection by its shown and by its English name; choosing it in Search
   Everywhere opens the Inspections page with it selected. Where two inspections share a name, the
   Search Everywhere entry also names the language. [GEN]
9. **Layout of the page (v3):** the language is the heading of its group, not a column. Every row is one
   line: checkbox, name, then the severity as a sign and a short word (Error, Warning, Weak, Fix only);
   a changed row also has a dot, so no fact is told by colour alone. A name too long for the row ends in
   "…"; the row's tip and what a screen reader hears have the full name, the language, the full severity
   and whether it is changed. The list takes three fifths of the page beside the details. In a page
   narrower than 660 points whose dialog is at least 380 points high, the details stand below the list,
   each with half the height, and the line with the profile's name is left out: the page's header names
   its file. A description longer than its area rolls by the wheel, by its scroll bar and by Page Up
   and Page Down, and starts at its first line for each inspection; the severity and Reset stay in
   view and wrap within the dialog. A description's example stands below its own line ("Reported:",
   "After the quick fix:"). [GEN]

## Acceptance criteria
- **AK-1** Reading the reference's file format (known and unknown classes, all levels), writing only
  deviations, keeping unknown entries, removing an empty file, atomic write (unit tests
  `inspection_profile::tests`).
- **AK-2** A disabled inspection is not reported and a raised severity is reported as an error (unit
  test in `inspections::tests`).
- **AK-3** MCP: `inspection_profile` lists, disables, sets a severity and resets
  (`crates/mcp/tests/it/protocol.rs`).
- **AK-4** Window self-test: the settings page lists the Java inspections; turning off
  `java.string-equality` removes the finding from the open editor and writes the profile file.
- **AK-5** Side by side in OBS-0019 (re-check): a profile written by Ferris IDEA is read by the
  reference and the other way round.
- **AK-6 (v2)** `INFORMATION` read as and written for the fix-only level (unit test
  `inspection_profile::tests::reads_the_reference_format`); `inspection_profile` with severity `info`
  (`crates/mcp/tests/it/protocol.rs`: `inspection_profile_tool`).

- **AK-8 (v3)** Every inspection has a name and a description in English, German, simplified Chinese
  and Bulgarian, and the English messages are the words MCP gives
  (`inspection_words::tests::{every_inspection_has_its_texts_in_every_language,
  the_english_messages_are_the_crates_words,
  the_examples_are_code_or_known_sentences}`).
- **AK-9 (v3)** In German the Inspections page names them in German, and Settings and Search
  Everywhere find one by its German and its English name (`crates/workbench/tests/language_switch.rs`:
  `the_inspections_are_named_and_found_in_the_windows_language`).
- **AK-10 (v3)** In English, German, simplified Chinese and Bulgarian, at 100 % and 150 % and in windows
  of 1440 x 900 and 1100 x 760 points, no two texts of the list overlap, and the selected row, its
  severity and Reset are wholly in view inside the dialog (`crates/workbench/tests/language_switch.rs`:
  `the_inspections_page_keeps_one_line_per_row_in_every_language`).
- **AK-11 (v3)** The same test rolls a long description to its last line by Page Down and back by the
  wheel, and turns an inspection off, changes its severity and resets it with keys alone and with the
  mouse alone. The examples' order: `doc_model::tests::popup_description_has_text_and_code`.

## Out of scope
Several named profiles and an IDE-level profile, scopes per inspection, the options of single
inspections, "Highlighting in editor" separate from the severity, custom severities, the settings
of the reference's own inspections.

## Known deviations from the reference
The reference offers an IDE-wide profile and named profiles besides the project's; Ferris IDEA has the
project's profile only. Improvement: agents read and change the profile through MCP, and the file is
the reference's, so both IDEs share one profile (IMP-0308).
