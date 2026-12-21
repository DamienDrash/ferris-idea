# SPEC-0382: Mobile IDE for remote work — Ferris IDEA's look and layout on the phone, editor, then terminal, code intelligence, Git and agents (M17.2)

- **Version:** 2 · **Date:** 2026-12-20 (v1, 2026-12-16: the plan of phases P0 to P8, and phases P0
  (foundation: tokens, fonts, icons, the shell with header, tool-window bar and status bar) and P1
  (editor: tabs, gutter, highlighting, find and replace, key bar, problem marks) in full; iOS first;
  2026-12-20 v2: the shell as built on iOS — tool windows docked at the bottom and kept alive,
  editor tabs already in P0, the caret's position with P1, icons copied at build time)
- **Sources:** the Project Owner's decisions of 2026-12-16 (for P2: „Bibliothek nehmen", SwiftTerm and Termux terminal-view): „UI&UX und Design Sprache der App
  sollten schon der Vorlage von Ferris IDEA entsprechen", and the direction of the same day that
  the app looks and works like a full coding IDE, recognisably Ferris IDEA's desktop, mainly for
  remote work, with local interpreters as a side feature (`GEN`).
  [SPEC-0326](SPEC-0326-mobile-core-and-ios-client.md) (the apps and their remote and local
  modes), [SPEC-0060](SPEC-0060-themes-and-colour-schemes.md) (the themes `Ferris IDEA Dark` and
  `Ferris IDEA Light`), [`ADR-0009`](../adr/0009-look-and-feel.md),
  [`ADR-0018`](../adr/0018-brand-palette-and-icon-in-the-app.md),
  [`ADR-0029`](../adr/0029-mobile-rust-core-native-ui.md),
  [`ADR-0025`](../adr/0025-network-security-for-remote-connections.md), SPEC-0324 (the device's
  rights). The New UI icons of `JetBrains/intellij-community` (Apache-2.0, `OSS`), JetBrains Mono
  (OFL-1.1, `OSS`). WCAG 2.2 (`STD`). Apple Human Interface Guidelines and Material guidance on
  touch targets and text sizes (`DOC`, facts only). No observation of the reference is needed:
  the mobile apps are Ferris IDEA's own scope; the desktop they follow is Ferris IDEA itself.
- **Feature matrix rows:** M17 (no reference counterpart)

## Purpose

**The phone is the window; the host computes.** Language servers, builds, tests, the debugger,
Git and agents run on the paired computer or server; the phone shows them and edits through the
encrypted channel of ADR-0025, with the rights the host grants the device (SPEC-0324). Someone who
knows Ferris IDEA on the desktop finds their way at once: the same colours, editor scheme, font,
tool-window icons and New UI arrangement (project, branch and run at the top, the status line at
the bottom). Neither stock SwiftUI nor Material is the look.

## Phases

Each phase is its own version of this specification and lands as pull requests of fewer than 400
lines, iOS first; Android follows in the same order. A phase ends with a hand test on a real
iPhone.

| Phase | Content |
|---|---|
| P0 Foundation | tokens from the desktop themes, JetBrains Mono, the desktop's icons, the shell (header, tool-window bar, status bar, tool windows as sheets), light and dark, WCAG AA (behaviours 1–8) |
| P1 Editor | tabs, gutter, highlighting from the desktop scheme, find and replace, key bar, problem marks (behaviours 9–15) |
| P2 Terminal | full VT emulation with SwiftTerm (MIT) on iOS and Termux terminal-view (Apache-2.0) on Android, each pinned to an exact release from its official source and added in a pull request of its own; the host gives paired mobile terminals `TERM=xterm-256color` instead of `dumb`; sessions persist on the host and are listed and attached again (`term.list`, `term.attach`); tabs, key bar |
| P3 Code intelligence | completion, hover, go to, usages, actions, rename, formatting through the host's `lsp.*` methods; Search Everywhere |
| P4 Git | changes, diff, partial commit, log, branch widget |
| P5 Agent cockpit | agent sessions, orders by text or voice, change sets in the hybrid mode, permission questions with Face ID, notices, push notifications while the app is closed ([ADR-0043](../adr/0043-push-notifications-to-mobile-apps.md): content-free wake-ups through a self-hostable push relay; APNs on iOS; on Android UnifiedPush with a self-hosted ntfy, no FCM for now) |
| P6 Run and debug | run widget, test tree with jump, breakpoints in the gutter, execution line, variables, evaluate |
| P7 Preview and database | live preview through `port.forward`, the host's SQL console |
| P8 iPad | the desktop arrangement with tool windows, keymap and split editor |

## Behaviour

### P0: Foundation

1. **One token source.** The colours and sizes of the apps come from the desktop, never typed by
   hand: `crates/ui/tests/mobile_tokens.rs` reads `crates/ui/themes/FerrisIDEADark.theme.json`,
   `FerrisIDEALight.theme.json` and their editor schemes (`FerrisIDEADarkScheme.xml`,
   `FerrisIDEALightScheme.xml`) through the desktop's own theme loader, so a colour the Ferris
   themes inherit from `Islands` resolves as on the desktop, and writes
   `mobile/ios/FerrisIDEA/Tokens.generated.swift` (and, with the Android phase, its Kotlin twin).
   The test fails when a theme changes and the file was not written again
   (`FERRIS_IDEA_BLESS=1 cargo test -p ferris-idea-ui --test mobile_tokens` writes it), and when
   a pair below falls short of WCAG AA in either theme.

   | Token | Desktop source | Used for |
   |---|---|---|
   | `window`, `island`, `popup`, `border` | `MainWindow.background`, `ToolWindow.background`, `Popup.background`, `Borders.color` | behind the bars, panels and the editor area, sheets and menus, separators |
   | `text`, `textMuted`, `link` | `*.foreground`, `StatusBar.Widget.foreground`, `Link.activeForeground` | text, secondary text and the status bar, links |
   | `accent`, `onAccent` | `Button.default.startBackground`, `Button.default.foreground` | primary buttons, the selected tool window's icon, tint |
   | `selection`, `selectionInactive` | `Tree.selectionBackground`, `Tree.selectionInactiveBackground` | a chosen row |
   | `tabSelected`, `tabUnderline` | `EditorTabs.underlinedTabBackground`, `EditorTabs.underlineColor` | the selected editor tab |
   | `error`, `warning`, `success` | the themes' `text-error`, `text-warning`, `text-success` | problems, test results, notices |
   | `editorBackground`, `editorText`, `caretRow`, `editorSelection`, `lineNumber` | scheme `TEXT`, `CARET_ROW_COLOR`, `SELECTION_BACKGROUND`, `LINE_NUMBERS_COLOR` | the editor and the terminal |
   | `keyword`, `string`, `number`, `comment`, `function`, `type`, `metadata`, `escape` | scheme `DEFAULT_*` | highlighting (behaviour 11) |
   | `radiusPopup` 8, `radiusControl` 6, `radiusSelection` 4, `tabUnderlineHeight` 3, `treeIndent` 19, `headerHeight` 41, `statusHeight` 26 | `crates/ui/src/metrics.rs` (Jewel) | corners, the tab underline, tree indent, header, status bar |

   Text pairs at 4.5 : 1: text, muted text and links on the island, window and popup; text on the
   accent, the selections and the selected tab; error, warning and success on the island; editor
   text on the editor background, the caret row and the selection; every highlighting colour on
   the editor background. Marks at 3 : 1: line numbers (as on the desktop, SPEC-0060), the tab
   underline and the accent on the island. [GEN]
2. **Light and dark.** The app follows the phone's appearance: `Ferris IDEA Dark` when it is dark,
   `Ferris IDEA Light` when it is light. *Deviation:* the desktop starts dark whatever the system
   says; a phone's appearance is set once for every app and may switch at night. [GEN]
3. **Type.** Code, the terminal, paths and results are in JetBrains Mono, the desktop's bundled
   copy (Regular and Bold) with its OFL licence, copied into the app by
   `scripts/build-mobile.sh` (no second copy in Git, nothing downloaded); the rest is in the
   system font, as on the desktop. Both scale with Dynamic Type (Android: font scale).
   *Deviation:* base sizes are the platform's body sizes (17 pt, 16 sp), not the desktop's 13 px,
   because the phone is read at arm's length. [GEN]
4. **Icons.** The apps show the desktop's New UI icons from `crates/ui/icons` (Apache-2.0,
   recorded in `docs/legal/PROVENANCE.md` per `APACHE_PORTING.md`), light and dark: tool windows
   (Project, Search, Run, Debug, Commit, Terminal, Problems), actions (add, delete, search,
   refresh, settings, more), run and debug (run, debug, stop, step over, into, out, resume), test
   results, problems, folders and file types. `scripts/mobile-icons.py` copies them into the iOS
   asset catalogue (and, with the Android phase, writes vector drawables). **v2:** it copies them
   at build time, so the catalogue is not kept in Git and cannot drift from its source; it also
   writes the file-type table from the desktop's `file_icon` in `crates/ui/src/icons.rs`, so a
   file has the same icon as on the desktop, and fails when a source icon is missing or the
   table's form changes. No SF Symbol or Material icon stands where the desktop has one;
   an action the desktop has no icon for keeps a text label. [GEN]
5. **The shell.** A project screen is laid out like the New UI, top to bottom:
   - **Header** (`window` background, `headerHeight`): the project widget (avatar, name,
     host; a tap lists the host's projects and other hosts), the branch widget (a tap lists the
     branches, as `git.branches`), and at the right the run widget: the selected run
     configuration, **Run** and **Debug** (the run starts as `run.start` does today).
   - **The editor area** on the `island` (P1). **v2:** its tabs come with P0: a tap on a file in
     Project or Search opens it in a tab (or selects its tab); a tab shows the file's icon, a dot
     while modified, and a cross that asks first about unsaved changes. Every open file keeps its
     editor, with its text, undo steps and place.
   - **Tool-window bar** at the bottom: Project, Search, Run, Commit, Terminal (and Debug while a
     session runs), the desktop's tool-window icons with a label under each; the open one is
     marked with `accent` and `selection`.
   - **Tool windows docked at the bottom** (v2; v1 said sheets): a tap on the bar opens the tool
     window over the lower part of the editor area, half or full height, as a bottom-docked
     desktop tool window; its header shows the name, its actions as icons, and buttons for full
     or half height and to hide it. A second tap on the bar hides it. *Deviation from v1:* not a
     modal sheet, because a sheet is dismissed and rebuilt, and a tool window must keep its state
     while hidden (a shell in Terminal, a run's output); a window stays alive once opened. Opening
     a file lowers a full-height window to give the editor room; typing hides it, and the bars
     give way to the keyboard. The run widget's **Debug** opens the Debug tool window until P6
     brings breakpoints in the gutter.
   - **Status bar** (`statusHeight`, `textMuted`): a lock and the host's name (or "On this
     phone"), the latency of the last call, the branch, the count of problems, the caret's line
     and column and the encoding; a tap on the host part shows the connection's details (host,
     key fingerprint, state, rights, Reconnect). **v2:** the caret's line and column come with
     P1's editor, which knows the caret; until then the place is left out.

   *Kept from the platform:* safe areas and the home indicator, the back gesture, the keyboard's
   own behaviour; on iOS 26 and later the system draws the bars' glass, which the app colours but
   does not replace, because only the system's bars keep VoiceOver's order and the large-content
   viewer. [GEN]
6. **Panels and lists.** Lists are panels, not inset-grouped cards: rows on the `island` with
   `border` separators, a chosen row in `selection` with `radiusSelection` corners, folders and
   files with their icons, details in `textMuted`. *Deviation:* a row is at least 44 pt (iOS) or
   48 dp high, not the desktop's 24 px: the platforms' smallest touch targets. [GEN]
7. **Dialogs.** Sheets and menus use `popup`, `border` and `radiusPopup`; the primary button is
   `accent` on `onAccent`, a destructive one `error`. iOS alerts and confirmation dialogs stay the
   system's, tinted with `accent`, because only they keep VoiceOver's focus, the hardware keyboard's
   Return and Escape and iOS's dismissal rules (a drawn copy got the dismissal wrong once:
   SPEC-0326's fix of 2026-12-16). [GEN]
8. **Accessibility.** Every icon-only control has a spoken label; nothing depends on colour alone
   (a problem has its icon, a changed file its status letter); the largest text size keeps every
   screen usable. [GEN]

### P1: Editor

9. **Tabs.** Open files are tabs above the editor, swiped sideways, each with its file-type icon
   and name; the selected one has `tabSelected` and a `tabUnderline` line of
   `tabUnderlineHeight`; a modified file shows a dot; closing a modified tab asks first. The tabs
   survive the app being suspended (SPEC-0326 behaviour 15). [GEN]
10. **Gutter.** Line numbers in `lineNumber`, the caret's in `editorText` on the `caretRow`; a
    problem's line carries its icon (error, warning) in the gutter; a tap on the icon shows the
    message. The gutter keeps room for P6's breakpoints. [GEN]
11. **Highlighting.** The text is coloured with the desktop scheme's colours (behaviour 1): the
    mobile core highlights the open file with the same tree-sitter highlighter as the desktop
    (`ferris-idea-languages`), which works offline and in the local mode; in the remote mode the
    host's semantic tokens (`lsp.semantic`), when a language server runs, refine it as on the
    desktop. A file of an unknown language stays plain `editorText`. Highlighting follows each
    edit without blocking typing. [GEN]
12. **Find and replace** in the open file, with match case, whole words and a regular expression,
    the matches marked and counted, replace one or all as one undo step (as SPEC-0326 behaviour 50
    does in the local mode). [GEN]
13. **Key bar** above the keyboard: Esc, Tab, Ctrl (sticky for one key), the four arrows, `{}`,
    `()`, `[]`, `;`, `/`, `"` and ⌥⏎ (the actions of P3; disabled until then); a swipe along the
    bar moves the caret. On a hardware keyboard the bar hides. [GEN]
14. **Problem marks.** A problem's range is underlined with a wavy line in `error` or `warning`
    (the desktop's `ERRORS_ATTRIBUTES` and `WARNING_ATTRIBUTES`), from the host's problems
    (SPEC-0326 behaviour 63), refreshed after a save and every few seconds while the file is
    open. [GEN]
15. **Large files.** Highlighting and marks are computed for the visible lines first; a file over
    1 MB opens without highlighting and marks, with a note saying so. [GEN]

## Out of scope in v1

P2 to P8 beyond the table above (each gets its version); push notifications while the app is closed
(approved 2026-12-16, part of P5 under ADR-0043: content-free wake-ups through a self-hostable push
relay, UnifiedPush and ntfy on Android); Android's
screens, which follow iOS phase by phase.

## Acceptance criteria

- **AK-1** `cargo test -p ferris-idea-ui --test mobile_tokens` passes: the generated tokens match
  the desktop themes and every pair of behaviour 1 meets its contrast in both themes.
- **AK-2** No colour in `mobile/ios` other than the generated tokens: no `.red`, `.secondary`,
  `Color(red:…)` or system background in a view.
- **AK-3** `scripts/build-mobile.sh ios` copies every icon the app names and writes the
  file-type table without an error, and every copied icon has its PROVENANCE entry (v2: the
  copies are made at build time, so there is no `--check`).
- **AK-4** A project screen on an iPhone shows the header with project, branch and run widgets,
  the tool-window bar with the desktop's icons, the status bar, and a docked tool window (v2),
  light and dark; screenshots beside the desktop window go with the pull request.
- **AK-5** The editor shows tabs, the gutter with line numbers and problem icons, the desktop
  scheme's colours for Python, Rust, Java, JavaScript and TypeScript, wavy problem marks, find and
  replace and the key bar; typing in a 5000-line file stays smooth (no frame over 50 ms in
  Instruments' hitches on an iPhone).
- **AK-6** With the largest Dynamic Type size, every screen of P0 and P1 stays usable: nothing
  cut off, every control reachable and at least 44 pt high.
