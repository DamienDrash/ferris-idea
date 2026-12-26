# SPEC-0382: Mobile IDE for remote work — Ferris IDEA's look and layout on the phone, editor, then terminal, code intelligence, Git and agents (M17.2)

- **Version:** 5 · **Date:** 2026-12-24 (v5: from 700 wide one row at the lower edge instead of
  strip and status bar: behaviours 18, 20 and 23, AK-7; whose runs the state cell counts and who may stop them:
  behaviour 20, AK-8); (2026-12-22, v4: the turned phone, class `short`, laid out anew:
  behaviours 50 and 51, AK-32 to AK-36; two rails and one top row instead of one row at the bottom, code
  to the lower edge; what the platform hands to the core; the base size of code on hand-held devices; behaviours
  3, 17–21, 23–25 and 30, AK-7, AK-8 and slices 1 to 4 and 14 changed to match); (v3: the Project Owner's chosen design of the phone and tablet
  apps, behaviours 16–49 and AK-7 to AK-31: what is read stays at the top, what acts sits at the
  thumb; size classes, the strip, the command bar, receipts, keyboard, wrapping, Agents "Now",
  review of what was on screen, from the phone alone to a computer; behaviours 1, 5, 10 and 13
  changed; what stays, changes and goes; what the host lacks; the slices); (v1, 2026-12-16: the
  plan of phases P0 to P8, and phases P0 (foundation: tokens, fonts, icons, the shell with header, tool-window bar and status bar) and P1
  (editor: tabs, gutter, highlighting, find and replace, key bar, problem marks) in full; iOS first;
  2026-12-20 v2: the shell as built on iOS — tool windows docked at the bottom and kept alive,
  editor tabs already in P0, the caret's position with P1, icons copied at build time)
- **Decisions behind v3** (`GEN`): the Project Owner on 2026-12-22, after comparing three clickable
  drafts: one design mixed from them; a complete interface that follows the desktop app, for phone
  and tablet, as Full (paired) and Lite (alone); a device's database right is its own and off by
  default; unsaved text of the host stays on the device only encrypted and can be wiped from the
  computer. The mixed prototype was driven by scripts with real events (267 checks).
- **Decisions behind v4** (`GEN`): the Project Owner on 2026-12-22: too much empty space on the turned
  phone in v3's draft; its third draft approved the same day. On Android the status bar is hidden in the
  class `short`. The numbers of behaviour 51 were measured in that draft by a script, both turns.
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
| P2 Terminal | (v3: the host already sets `TERM=xterm-256color`, `crates/host/src/term.rs`) full VT emulation with SwiftTerm (MIT) on iOS and Termux terminal-view (Apache-2.0) on Android, each pinned to an exact release from its official source and added in a pull request of its own; the host gives paired mobile terminals `TERM=xterm-256color` instead of `dumb`; sessions persist on the host and are listed and attached again (`term.list`, `term.attach`); tabs, key bar |
| P3 Code intelligence | completion, hover, go to, usages, actions, rename, formatting through the host's `lsp.*` methods; Search Everywhere |
| P4 Git | changes, diff, partial commit, log, branch widget |
| P5 Agent cockpit | agent sessions, orders by text or voice, change sets in the hybrid mode, permission questions with Face ID, notices, push notifications while the app is closed ([ADR-0043](../adr/0043-push-notifications-to-mobile-apps.md): content-free wake-ups through a self-hostable push relay; APNs on iOS; on Android UnifiedPush with a self-hosted ntfy, no FCM for now) |
| P6 Run and debug | run widget, test tree with jump, breakpoints in the gutter, execution line, variables, evaluate |
| P7 Preview and database | live preview through `port.forward`, the host's SQL console |
| P8 Tablets | the desktop arrangement with tool windows, keymap and split editor, iPad and Android |

**v3:** the phases say what belongs together, the [slices](#slices-v3) say in which order it is
built. Android no longer follows a phase later: once a slice's core part has landed, SwiftUI and
Compose are built side by side from it.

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
   **(v3)** Line numbers are text that is read and move to the pairs at 4.5 : 1. The desktop's colour
   (`#7B88A1`: 3.5 dark, 3.1 light) falls short, so the generator moves `lineNumber` towards
   `editorText` in the smallest step that reaches 4.5 : 1 on `editorBackground`. The value stays
   derived and is never typed by hand; the desktop's schemes do not change (SPEC-0060). [WCAG 2.2]
2. **Light and dark.** The app follows the phone's appearance: `Ferris IDEA Dark` when it is dark,
   `Ferris IDEA Light` when it is light. *Deviation:* the desktop starts dark whatever the system
   says; a phone's appearance is set once for every app and may switch at night. [GEN]
3. **Type.** Code, the terminal, paths and results are in JetBrains Mono, the desktop's bundled
   copy (Regular and Bold) with its OFL licence, copied into the app by
   `scripts/build-mobile.sh` (no second copy in Git, nothing downloaded); the rest is in the
   system font, as on the desktop. Both scale with Dynamic Type (Android: font scale).
   *Deviation:* base sizes are the platform's body sizes (17 pt, 16 sp), not the desktop's 13 px,
   because the phone is read at arm's length. [GEN]
   **(v4)** That holds for the interface. Code and the terminal start at 14 with rows of 1.5 times the
   size (21) in the hand-held classes, as in the approved draft; the person's setting and the system's
   text size scale both. All line counts in this document are at that default. [GEN]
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
5. **The shell.** *(v3: this describes the shell as built. In the classes `compact` and `short` the
   run widget and the status bar go and behaviours 16 to 24 hold; in all classes behaviour 17 says
   where tool windows dock.)* A project screen is laid out like the New UI, top to bottom:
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
    **(v3)** The gutter is at least 44 pt / 48 dp wide to the touch: a tap sets or removes a breakpoint;
    a line that also has a problem asks which of the two in a small menu. [GEN]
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
    **(v3)** Replaced by behaviour 25: one row that starts with the hide key; ⌥⏎ is a chip of the strip.
14. **Problem marks.** A problem's range is underlined with a wavy line in `error` or `warning`
    (the desktop's `ERRORS_ATTRIBUTES` and `WARNING_ATTRIBUTES`), from the host's problems
    (SPEC-0326 behaviour 63), refreshed after a save and every few seconds while the file is
    open. [GEN]
15. **Large files.** Highlighting and marks are computed for the visible lines first; a file over
    1 MB opens without highlighting and marks, with a note saying so. [GEN]

## Behaviour of v3: the chosen design

Points are iOS points, on Android dp. "Finger size" is 44 pt / 48 dp. *Core* is `crates/mobile`: it
decides, SwiftUI and Compose draw what it says, so both apps behave alike.

### Frame, size classes and bars

16. **One rule.** What is read stays at the top, what acts sits at the bottom, and every control has
    one place in every state. A control never changes its meaning or moves while a finger is down;
    a change that arrives meanwhile is drawn after the finger lifts.
    A control whose action the app does not have yet is not offered. [GEN]
17. **Size classes** (the first row that fits) come from the window's size inside the safe areas, not counting the keyboard, never
    from the device's name; a split view, a foldable and a rotation are only other sizes. A change
    of class keeps files, carets, tool windows, typed text and focus.

    | Class | When | Tool windows | Command bar |
    |---|---|---|---|
    | `short` (phone turned) | height under 480 and width from 560 (v4: a narrow, low split window is `compact`) | one, beside the code | its keys stand in the right rail |
    | `compact` (phone, foldable closed, narrow split) | width under 560 | one, at the bottom: one line, half or full | yes |
    | `medium` (foldable open, half a tablet, tablet upright) | width under 900 | left or right, and bottom | under 700 wide, one row with the strip |
    | `expanded` (tablet across) | wider | left, right and bottom | no: header and menu |

    The hand-held classes are `compact`, `short` and `medium` under 700 wide. With a tool window open in `medium` or `expanded` the editor keeps more than half of the width
    of an open foldable and never less than 320. [GEN]
18. **Bars, and which gives way.** Never more than these, never a fourth; "bars" are the rows that lie across
    the screen below the code (`short` has rails instead, behaviour 51):

    | State | `compact` | `short` | `medium`, `expanded` |
    |---|---|---|---|
    | Reading | strip, command bar, tool-window bar | none; the strip as one row while it offers something | from 700 wide one row (v5): with a finger the strip, with a pointer the status bar; under 700 the strip (finger only, in one row with the command bar) over the status bar; tool windows at the sides |
    | Typing in code or a field | strip, key row | none; the strip stands upright beside the code, code keys under it | strip, key row |
    | Typing in the terminal | as typing; the tool window takes the place of code and tabs | as typing; the tool window takes the whole middle | as typing |

    Command bar and tool-window bar give way to the keyboard and come back with the hide key. A tool
    window with its own input uses the strip and adds no second row. There is no status bar in
    `compact` and `short`: in `compact` the strip at rest is it, in `short` the top row. In `medium` and
    `expanded` it is one finger size high for touch, because its parts are tapped, and `statusHeight` for a pointer.
    (v5) **One row from 700 wide.** With a finger the strip is the status bar too, one finger size high:
    from the left the path (or the chips), in the right half the connection, the state cell and
    line:column, up to the edge. The three stand at the same distance from the edge while reading and while typing;
    chips take the connection's place, never that of the state cell or of line:column. Under 700 the
    row has no room for them beside the command bar, so the status bar stays there. [GEN]
19. **Header** in `compact` and in `medium` under 700: project, branch and **More**, one
    finger size high (in `short`: behaviour 51); names are cut only with a sign and are whole in the spoken label. No Run and
    no Search there. `expanded`, and `medium` from 700 on, keep the desktop's header with run
    configuration, Run, Debug, Stop and Search. [GEN]
20. **What runs is always visible.** The strip's right end (in `short` while reading, the top row's) is the **state cell**: errors and warnings,
    and the number of things that run (runs, tests, a debug session, a program in a terminal, agents
    at work) with a moving mark and, for reduced motion, a still one with the word. Its place and
    width are reserved, so nothing shifts when something starts; it never gives way, not to the
    keyboard, the code keys, a rename or a full-height tool window. In `short` while typing it is one finger
    size wide at the right end of the lowest row of chips and shows the more urgent count. A tap always opens the same sheet: what runs, each with
    where, since when, **Stop** and the way to it; then the problems. Stop in the command bar and the
    icon of the tool window concerned are marked too. In `medium` and `expanded` without a strip the
    status bar holds the cell; (v5) in the one row of behaviour 18 only line:column stands to its right.
    (v5) **Whose, and who may stop it.** The cell counts what this device's own session runs and what the
    project's room shares with it (SPEC-0323 behaviours 68 to 71 and 87: the members' runs, the terminals and debug
    sessions they share), nothing of another paired device: a device never learns that another one runs
    something. A guest of the room sees only its own. What is not its own names who started it. `run.list`,
    `term.list` and `dap.list` say for each entry how long it has run (`seconds`; not for a program in a
    terminal, whose start the host does not know), `program` (a terminal's foreground is not its shell), `child` (a
    further connection of a debug session, not counted) and `stop`, whether this caller may end it by the
    rules that already hold: a run of oneself or the room with the right `run`, one's own terminal with
    `run`, one's own debug session with `debug`. The sheet offers Stop only where the host says `stop`, and the host checks
    the same again when it is asked; a host that does not say it gets no Stop offered. Ending a
    terminal's program from the sheet closes that terminal, and the key says so (**Close**). The Stop key of the bars acts at
    once, so it is only for this device's own runs and debug sessions; terminals and the work of others end from the sheet. [GEN, ADR-0025 §4]
21. **Command bar**, left to right: **Run**, **configuration**, **Stop**, the **field**, **Undo**. In `short`
    the same commands stand in the right rail, the field as the key **Search**; configurations and
    **Debug** are the first entries of its **More**.
    - Run starts the chosen configuration and stays Run while it runs. Stop has its own slot, disabled
      when nothing of behaviour 20 that this device may stop runs; with several it asks which.
    - Outside `short` the configuration key is a visible control beside Run: it lists the configurations with the
      chosen one marked, and **Debug**. Holding Run opens the same list; a hold is never the only way
      to anything in the apps.
    - A control the device lacks the right for carries a lock and says on a tap which right, and that
      it is given on the computer. [GEN]
22. **The field** opens a sheet above the keyboard with files, symbols, actions and text in the
    desktop's order, the first hit marked; Return takes it. The last row is "Give this to an agent"
    with the text as typed or dictated. Only a tap on that row sends a task: never Return, never a
    pause. The actions are the table of behaviour 47. [GEN]
23. **Strip**: one row for the place of the caret or the focused tool window, in this order of
    precedence: rename; terminal; completion; debug step keys; review; selection; quick fix; symbol
    (Definition, Usages, Rename, more); at rest the connection with its latency and line:column. (v4: where a
    status bar, or since v5 the strip's own right half, shows these, the strip at rest shows path and scope; in `short` while reading it is not there at rest.)
    A message (the problem, the signature) stands in one line above it, in `short` while reading in the same row. Chips are whole or not shown:
    what does not fit waits behind one **more** chip that turns the row, shows how many wait and names what comes. Chips
    come from the text at once, and the server's answer fills them without reordering. An answer for
    an older caret or text is dropped. [GEN]
24. **Receipts** ("Committed", "Renamed in 3 files", "Undone") have a place of their own above the
    bars, over the code, never over the caret's row. One with an action (Undo, Show) stays until it is
    used, closed or replaced by a newer one, and acts on its own action even when another came later.
    A plain one leaves after 4 s and has no control, so nothing ever expires into another button.
    Push is offered in Commit only, not in a receipt. [WCAG 2.2.1; GEN]

### The glass and the turned phone (v4)

50. **What the platform hands to the core.** The core never knows a device's name. At every change of
    size, turn, bars or keyboard the app hands over, in points of its window:

    | Value | iOS | Android |
    |---|---|---|
    | size of the window; the four safe-area insets without the keyboard | `bounds`, `safeAreaInsets` | window metrics; system bars and cut-out |
    | **cut-out**: its rectangle, and by it the side; none if there is none | side from the interface orientation; rectangle from the app's table, see below | `DisplayCutout.boundingRects`; layout mode `always`, so that the window runs under it |
    | **corner radius** of the glass; 0 for a window that does not reach the corners | the app's table | `RoundedCorner.radius`, the largest of the four |
    | **indicator**: rectangle of the home indicator or the gesture handle, also while it hides itself | centred at the lower edge, inside the lower inset | centred at the lower edge, inside the navigation inset |
    | height the soft keyboard covers, from the lower edge; 0 with a hardware keyboard | keyboard frame | `ime` inset |
    | touch or pointer; text scale | input, Dynamic Type | input, font scale |

    - iOS has no public interface for the rectangle and the radius, and no private one is used. One table in
      the app, in one place, gives them from the depth of the side inset (public): an island 37 × 125, or
      the wide, older notch with a rectangle no smaller than the real one. An unknown depth takes the wide
      rectangle, as deep as the inset, and the largest radius of the table. The slice that adds the
      table checks each row on a device or its simulator.
    - A cut-out that is not at the left or right edge of a `short` window moves the whole layout below it.
    - In `short` the app hides the status bar (Android: immersive, a swipe from the edge shows it for a
      moment and moves nothing) and lets the home indicator hide itself (`prefersHomeIndicatorAutoHidden`). [DOC; GEN]
51. **The turned phone** (`short`). Height is scarce and width plentiful, so nothing lies across the
    screen but one top row, and the safe area is not a margin: the window runs to the glass on all sides.
    - **Kept clear.** Under the cut-out and the indicator lies no text, icon or touch target; backgrounds,
      the code's surface and scrolling lists may. In a round corner lies no text and no icon: a control there
      draws its icon as far inward as the glass needs, and at least two thirds of its finger size are
      on the glass. (Six finger sizes and the island fill the whole height of a small phone, so a target
      cannot also leave the corner.) A list can always be scrolled clear of the indicator, and the caret is never
      revealed into its rows.
    - **Rails.** Left, from above: Project, Commit, Agents; Terminal, Run (Debug while a session stands; Run is then
      under the last), more tool windows. In Lite: Project, Commit, Run; Database, Find, more. Right: More, Keyboard, Undo;
      Search, Run, Stop. Three stand above and three below the middle. A rail is one finger size wide and
      beside the cut-out as wide as that needs (island in the draft: 52). Where the cut-out leaves no room for three above or
      below it (the wide notch), the controls stand beside it, inward. In the middle of the free rail stand
      time and battery, because the system shows neither here.
    - **Top row**, from the left: project, branch, tabs, connection, line:column, state cell. It has no menu key of its own (v4: two
      "more" keys stood close together): the open file's actions are in the menu of its tab, by a tap on
      the selected tab, and in More as its section "This file". No two keys with a "more" sign are
      nearer than two finger sizes. Beside an open tool window and at larger text the names give way to their icons,
      then line:column goes, then the connection (its mark stays on the project's icon, both stay in More).
    - **Code** runs from the top row to the lower edge. One pinned scope line at most, none when fewer than ten
      rows are left. A view that has to move stops at a whole row.
    - **Strip, reading:** a row under the code between the rails, above the indicator, only while it offers
      something (a tapped symbol, a selection, a debug session, a review in front, a focused tool window with chips). Neither rail moves when it comes.
    - **Typing.** The keyboard is the system's, over the full width. Top row and rails give way. At the **left, in both
      turns** (v4: they changed side with the island), one above the other: Hide, Undo, Redo; in the terminal Hide, Esc, Tab;
      in a field Hide, ←, →. Then the code. At the right the strip, upright and four finger
      sizes wide: rows of chips above (two; three from 440 of height; one where there is less room), eight code keys in two rows below. Nothing swaps.
      The right edge keeps 24 for the corners, or what the cut-out needs when it is there.
    - **Tool window** between left rail and code: 42 % of the middle, at least 264, at most 340. Dragging its title row
      sideways sets another width, from 264 up to what leaves the code 240; the size key gives it
      the whole middle and back; the width is kept per project. A middle under 504 always gives it whole. The state cell
      keeps its place at the right end of the title row then. While one types in it, it takes the whole
      middle beside the left keys, so no icon of its title row meets a corner; the terminal then loses its title row.
    - **Sheets** keep the same distance on both sides, at least 40 and at least the cut-out's; while typing they leave the
      left keys, with Hide, in sight.
    - Turning the phone by 180° changes no control's side and no control's order. [GEN; WCAG 2.5.7]

### Typing and text

25. **Key row**, one row over the keyboard (in `short`: keys beside the code, behaviour 51): hide key first, always; undo (hold: redo), indent, `( )`,
    `" "`, `:`, extend selection, actions; more keys from 600 wide. Further signs are a fan on hold
    or slide up, and each is also on the keyboard. In the terminal: hide, Esc, Tab, Ctrl (sticky for
    one key), arrows. Sliding along the row moves the caret. Hiding is one visible tap in every state,
    a rename and a turned phone included. With a hardware keyboard there is no key row and no soft
    keyboard. [GEN]
26. **Completion** shows as chips of the strip while typing, with a hardware keyboard as a list at the
    caret (Return or Tab takes, Escape closes). It never takes a key the person meant for the text. [GEN]
27. **Wrapping.** On by default in the hand-held classes at the full width, off on tablets; switchable
    per file and in Settings; prose and diffs always wrap. A row breaks after a space, operator, comma
    or opening bracket or before a dot, inside a name only when the row has no other place. A
    continued row hangs at the line's indent plus two (at most a third of the width) and has no
    number. Reading and typing wrap at the same column. Unwrapped, the cut edge carries a sign. [GEN]
28. **Rename** happens in the strip: the name in a field, the count of places and files in the line
    above, Cancel, Rename. Nothing changes before Rename; Cancel, hiding the keyboard and a lost
    connection change nothing, however often. The result is one receipt with one Undo. [GEN]
29. **Undo of the last action.** The command bar's Undo names what it takes back: typing in the open
    file, a rename, an accepted change, a commit of this device not yet pushed. It takes back all of
    it or, when a file changed since, nothing, and names the file. It never touches what another
    person or agent did. [GEN]
30. **Connection.** While the connection is lost, slow or coming back, one ribbon above the bars (in `short`:
    above the code) says so with the counts of edits kept and sent and **Try now**; while typing it is one line of text
    without a control. What needs the host is disabled with that reason; typing goes on. Text is saved
    by itself 2 s after the last key and on leaving, never over a file that changed (SPEC-0326
    behaviour 17: the question comes instead). [GEN]
31. **Journal of unsent text.** What the host has not confirmed is written at every pause in typing,
    and before the app goes to the background, to a journal per host and project: path, the text it
    is based on, the text now, the count of edits.
    - It is encrypted with an AEAD under a random 256-bit key per host that lies only in
      `SecretVault`, readable only while the device is unlocked, never in a backup. Paths are inside
      the encrypted part. Without the vault nothing is stored, and the app says so.
    - After a new session each file is compared: the host has the kept text already: done; it has the
      base text: the text is sent once; anything else: the conflict question of SPEC-0326
      behaviour 17. So an edit whose confirmation was lost is never applied twice.
    - An entry goes when the host confirmed it or the person discards it; nothing ages out silently.
    [ADR-0025 §3; SPEC-0326 behaviour 15; GEN]
32. **Wipe.** The owner orders on the computer "Wipe and revoke" or "Wipe" for a device. "Wipe and
    revoke" ends its sessions and takes every right at once; its key may then only connect to receive
    the order. At its next authenticated connection, before anything else is exchanged, the device
    deletes the journal's key and files and confirms; then the key is revoked for good. The computer shows "waits for the device" until then
    and says that a device that never connects again cannot be wiped, only revoked. [GEN]

### Tool windows

33. **Run and tests.** A start saves the open files first; one that cannot be saved stops the start
    (SPEC-0087). A tap on a failed test opens the file at the failed line and folds the window to one
    line ("1 failed, 11 passed") that opens it again. [GEN]
34. **Debug.** Breakpoints of every open and closed project file count, tests included. A line without
    code takes none: the adapter's answer decides, and a moved one is shown where it lands. Resume,
    Over, Into and Out stand in the strip while the session is stopped and go with it. Debug on a
    finished session starts it again. [GEN]
35. **Terminal** is a real terminal line, not a field that sends lines (P2). While typing on an upright
    phone at normal text size at least eight lines of output stand above the bars, the last one
    visible. While a program runs the strip's first chip is "Ctrl-C stops *program*"; else it offers
    recent commands, which a tap puts on the line without running them. [GEN]
36. **Commit.** Files and, in the diff tab, single lines have a tick; the message and Commit stand at
    the lower edge. Push names branch, remote and number of commits and asks for the device owner
    (face, finger or device code). A device without a lock cannot push or approve (behaviour 41). [GEN]
37. **Database.** Connections, tables, and a console as editor tabs, for a device with the right
    `database` only (see "What the host lacks"). Read only; results are held in memory, not in the
    journal, and masked columns stay masked. [GEN]

### Agents

38. **Now** is the first page of Agents: *Waits for you* (requests, questions, finished and not looked
    at), *Runs* (as behaviour 20), *Go on* (the last place in the code, the last failed test), text
    recovered from the journal with files and counts, then *Earlier*, folded. Every row says what it
    is in words. In the hand-held classes "Give a task" opens the field of behaviour 22; with a
    header of its own the window has a task field. [SPEC-0326 behaviours 70, 73]
39. **When the app opens on Now.** After the system ended the app, or after 30 minutes away, and only
    if something waits or was recovered; decided before the first drawing, never later. Else the
    person is back at the code they left. [GEN]
40. **An order** is sent once, shows its state, and an unclear outcome is said (SPEC-0326 behaviour
    73). The typed text is kept until the order is confirmed. [GEN]
41. **Permission card.** The whole command or edit, wrapped, in the code font; **In**: folder and host;
    the agent's own words marked "The agent says"; **Reaches**: only what the host itself knows
    (sandbox, network), and no row when it knows nothing. **Refuse** and **Approve this once**, no
    standing approval, none from a list or a notice.
    - Approve is enabled after the end of the request was on screen; it asks for the device owner,
      then answers with the mark of exactly the request shown (SPEC-0324 behaviour 9c).
    - When the request changes or is replaced, the card closes its buttons and says so; the new one
      needs a look of its own. A tap that began on the old card approves nothing. [SEC-4; GEN]
42. **Review of a proposed change set** (SPEC-0340) is an editor tab; opening it closes the Agents
    window in the hand-held classes. Each change shows path, line, reason and a wrapped diff, with
    Refuse and Accept below it.
    - A change is **seen** when its first and its last row have both been inside the visible part,
      not under a bar or sheet. The mark belongs to the change's content: a changed one is unseen.
    - The strip offers "Accept the *n* you have seen" and "*m* not seen yet", which goes to the next.
      Accepting takes only seen, open changes, computed when the finger goes down; there is no
      "accept all". What was not seen stays open.
    - An accepted change is in the file at once and can be decided again while the file has not
      changed there. [GEN]
43. **What a turn already wrote** (`agent.changes`) is not a proposal: the page says "These changes are
    in your files", offers no Accept, and Undo takes back the whole turn. [SPEC-0348; GEN]

### Lite and Full

44. **Full** works on a paired computer, **Lite** on the device alone; the header shows which. Lite is
    whole in what it does (SPEC-0326 behaviours 41–69). What needs a computer is shown, says why in
    one sentence and offers the move; it never fails after a tap that looked possible. Every Run in
    Lite says where it runs; iOS executes no code of the person (ADR-0029). [GEN]
45. **From Lite to Full.** Choose computer and folder, compare by SHA-256, then send. Equal files are
    not sent; for each that differs the person chooses **Keep both** (default), **Mine** or **Theirs**.
    - Each file is written only if the target still has the hash compared, and confirmed by hash. A
      break resumes after the last confirmed file; a file is never half written.
    - The project on the device stays until the person removes it, offered only after every hash
      matched. Local history and commits go along or are named as staying. Nothing on the computer is
      deleted. [GEN]

### Tablets, hardware keys, access

46. **Tablet.** Left, right and bottom docks with the desktop's icons at the sides, editor, terminal and
    agents visible at once, the editor split in two with tabs of their own, a menu bar (iPadOS: the
    system's). With a hardware keyboard the strip gives way to cards at the caret. [GEN]
47. **Hardware keys** follow the desktop keymap from one table (`crates/ui/keymaps`), from which menus,
    the field's actions and the list of shortcuts are made too, so a shown shortcut works. iPadOS uses
    the macOS keymap, Android the default one; keys the system keeps are left out of the list. A key
    goes to the field in focus, else to the tool window opened or touched last, else to the editor.
    Closing it, or a state change, gives the focus back to where it was. [GEN]
48. **Text size, direction, readers.** From 100 to 160 % (and the largest system size) code, header,
    strip and sheets reflow: fewer chips, not smaller ones; nothing overlaps. Right-to-left strings
    are isolated and invisible direction marks shown; code stays left to right. Each control has name,
    role and state; the state cell and receipts announce politely, once; the strip is one group with
    its place in the reading order after the code. A 5,000-line file draws only its visible rows. [WCAG 2.2]
49. **Reduced motion and focus.** With reduced motion nothing slides or turns; the state is said in a
    word. An update from the host never moves focus, scroll or caret, and never closes the
    keyboard. [WCAG 2.2]

## What the present apps keep, change and lose (v3)

| Part | Now | v3 |
|---|---|---|
| `Shell.swift`, `Shell.kt` (open files, kept tool windows, leaving) | both | stay; which bars show and the dock height come from the core |
| `ShellHeader` | project, branch, run widget | changes: the run widget goes to the command bar in the hand-held classes |
| `ToolBar` | Project, Search, Run, Commit, Terminal, Debug | changes: Search goes (the field), Agents and More come |
| `StatusBar` | both, always | goes in `compact` and `short`; its connection page stays, opened from the strip or the top row |
| `EditorBar` (path, Undo, Redo, Save) | both | goes: undo is in the key row and command bar, saving follows a pause, conflicts keep their question |
| `KeyBar.swift` | two rows, Esc first; Android has none | changes to one row, hide first; Android gets it |
| `CodeEditor.swift`; `CodeEditor.kt` (ship `m17-3-android-highlight`) | wrap by the system | stay; hanging indent, break rule, cut sign added; Android gets gutter, problem marks and find |
| `FindBar.swift`, `ProblemMarks.swift`, tokens, icons, fonts | iOS; tokens, icons, fonts both | stay |
| `TerminalView.swift`, `Terminal.kt`, core `PlainText` | plain text and an input line | go when the libraries of P2 are in |
| `DebugView`, `Debug.kt` | breakpoints typed as lines in the window | list of breakpoints goes to the gutter; stack and variables stay |
| `RunView`, `RunScreen`, `TestReportView` | both | stay; fold and jump added |
| `GitView`, `GitScreen` | files, commit, branches | stay; diff tab and line ticks added |
| Agents views (ships `m17-2-phone-agents-ios`, `-android`) | list, page, request card, changes | stay; the list becomes Now, New task moves to the field |
| Local mode, SQLite | both | stay; take the same frame |

## What the host lacks (v3)

Checked against the methods on main. Each is specified with its slice in the specification named; every
one is refused by default, logged (SPEC-0324 behaviour 10), and takes a `once` key when it changes something.

| Missing | Proposal | Right of the device |
|---|---|---|
| One undo of a rename or fix over files (`undo_refactoring` forgets between a device's calls) | applying answers an undo id; `edit.undo {id}`, whole or refused, for that device only | `edit` |
| Staging and committing chosen lines (`git_stage` is an agents' tool; `git.commit` takes whole files) | `git.lines`, `git.stage` with the version read; `git.commit` keeps the index of a partly staged file (SPEC-0389, M28.3) | `vcs-write` |
| Undo of the device's own unpushed commit | `git.undo` over the journal of SPEC-0389, own newest entry only | `vcs-write` |
| Deciding single blocks from a device (the change-set tools know blocks; no mark of what was shown, and hybrid mode keeps accepting for the window) | `review.list`, `review.diff`, `review.decide {set, block, seen, accept}` | `agents`; accepting also `edit` |
| Undo of an agent's turn from a device | `agent.undo {id, turn}`, whole or refused | `agents` and `edit` |
| What a request can reach | the host's own facts (sandbox, network) in the request | `agents` |
| The program running in a terminal | (v5: that one runs is in `term.list`) its name in `term.list` | as `term.list`; the name only with `run` |
| Database | `db.connections`, `db.tables`, `db.query`: one read-only statement in a read-only transaction, row and time limits, only connections the owner opened to devices | new right `database`: off by default, never ticked at pairing, implied by none; no device may write |
| Wipe of a device | an order kept per device, delivered first at the next connection | none: only the owner at the host |
| A folder for a moved project | `project.create {name}` below one folder the owner chose; a taken name is refused | new right `projects`, off by default; without it the owner makes the folder |
| Writing only over what was compared | `fs.write` takes the expected SHA-256 or "absent", and answers the new one | `edit` |

Not missing any more: answering a permission request (SPEC-0324 behaviours 9c, 9d), `lsp.*`, `search.*`,
`git.diff`, `run.list`, `term.list`, `dap.list` and `TERM` exist; the core does not call them all yet.

## Slices (v3)

One cell is one pull request of fewer than 400 changed lines with tests; the number is the estimate. In
order of use. Core before the views; **SwiftUI and Compose side by side**, host work beside core work;
two core slices never side by side (one crate, one agent). Waits: **a** `device-agent-owner`,
**b** `m17-2-phone-agents-ios`, **c** `m17-2-phone-agents-android`, **d** `m17-3-android-highlight`.
Every SwiftUI slice waits for b, every Compose slice for c and d, because those change the shell and the
editor; core and host slices wait for nothing but what is named.

| # | Slice (behaviours) | Core or host | SwiftUI | Compose |
|---|---|---|---|---|
| 1 | Frame by class with rails, values of the platform, state cell, command bar, strip at rest (16–21, 50, 51) | core `frame`: 1000 and its tests, alone (v4); then what runs from `run.list`, `term.list`, `dap.list`: 350 | 380 | 380 |
| 2 | Wrapping and line-number colour (27, 1) | core rows, generator: 280 | 300 | 300 |
| 3 | Strip at the caret, turned as a row with its message inside: definition, usages, quick fix (23, 51) | core `lsp.locations`, `lsp.code_actions`, `lsp.hover`: 380 | 250 | 250 |
| 4 | Key row, hide key; turned: upright strip, code keys, whole-row moves, pinned line; completion as chips (25, 26, 51) | core key table, `lsp.complete`: 320 | 300 | 350 |
| 5 | Android's missing P1: gutter with problem marks; find bar (10, 12, 14) | there already | there already | 330 and 250 |
| 6 | Receipts, Undo, rename in the strip (24, 28, 29) | host `edit.undo`: 300; core: 300 | 330 | 330 |
| 7 | The field: files, symbols, actions, text (22, 47 table) | core action table and search: 380 | 300 | 300 |
| 8 | Ribbon; journal and recovered text; wipe (30–32) | cipher dependency alone: 20; core journal: 380; host wipe: 350 | 280 | 280 |
| 9 | Save by itself and before a run (30, 33), without `EditorBar`; fold, jump to the failed line | core place of a failure from the report: 200 | 250 | 250 |
| 10 | Diff tab and commit; then lines; push with the owner check (36) | core `git.diff`: 250; host lines after M28.3: 350 | 350 and 200 | 350 and 200 |
| 11 | Now, start on Now, task from the field (38–40); waits for a | core work items: 250 | 300 | 300 |
| 12 | Permission card: owner check, "The agent says", Reaches (41); waits for a | host facts: 150 | 180 | 180 |
| 13 | Review tab, turn undo (42, 43); waits for a | host `review.*`: 380; core seen marks: 300 | 370 | 370 |
| 14 | Terminal, turned without title row while typing (35, 51) | library alone, per platform; core bytes and attach: 280 | 350 | 350 |
| 15 | Debugger in gutter and strip (34) | core breakpoints per project, restart: 250 | 350 | 350 |
| 16 | Database (37) | host right and `db.*`: 390; core grid: 250 | 350 | 350 |
| 17 | Tablet: docks and split (46); menu, keymap and focus (47) | core slots: 200; keymap: 350 | 380 and 300 | 380 and 300 |
| 18 | Lite: Markdown preview; Git over HTTPS (44, SPEC-0326 behaviour 48) | core 350; core Git: several, split there | 250 | 250 |
| 19 | Lite to Full (45) | host `fs.write` hash, `project.create`: 350; core plan and resume: 380 | 350 | 350 |
| 20 | Sizes to 160 %, right-to-left, readers: the check over all screens (48, 49) | core text direction: 150 | 250 | 250 |

Each view slice already meets behaviours 48 and 49 for what it adds; slice 20 closes what the check
finds. Slices 1 to 4 make reading and typing right, 5 to 10 the daily loop, 11 to 13 agents. Changes of
`Cargo.lock` are pull requests of their own (AGENTS.md rule 14). A slice that adds a right first
changes SPEC-0324. Deviations found while building go into a new version of this document.

## Out of scope

What P2 to P8 name beyond behaviours 16 to 49 (each gets its version); writing to a database, approving
from a notice, a standing approval and running code on iOS (not planned from a device); push notifications while the app is closed
(approved 2026-12-16, part of P5 under ADR-0043: content-free wake-ups through a self-hostable push
relay, UnifiedPush and ntfy on Android).

## Acceptance criteria

- **AK-1** `cargo test -p ferris-idea-ui --test mobile_tokens` passes: the generated tokens match
  the desktop themes and every pair of behaviour 1 meets its contrast in both themes.
- **AK-2** No colour in `mobile/ios` other than the generated tokens: no `.red`, `.secondary`,
  `Color(red:…)` or system background in a view.
- **AK-3** `scripts/build-mobile.sh ios` copies every icon the app names and writes the
  file-type table without an error, and every copied icon has its PROVENANCE entry (v2: the
  copies are made at build time, so there is no `--check`).
- **AK-4** A project screen on an iPhone shows the header with project, branch and run widgets,
  the tool-window bar with the desktop's icons, the status bar (v3: until slice 1, then AK-7 to
  AK-9), and a docked tool window (v2),
  light and dark; screenshots beside the desktop window go with the pull request.
- **AK-5** The editor shows tabs, the gutter with line numbers and problem icons, the desktop
  scheme's colours for Python, Rust, Java, JavaScript and TypeScript, wavy problem marks, find and
  replace and the key bar; typing in a 5000-line file stays smooth (no frame over 50 ms in
  Instruments' hitches on an iPhone).
- **AK-6** With the largest Dynamic Type size, every screen of P0 and P1 stays usable: nothing
  cut off, every control reachable and at least 44 pt high.

**v3.** Where each is tested: *core* = `crates/mobile/tests` (against a real paired host in the process
where the host takes part) or the host crate named; *SwiftUI* = `FerrisIDEATests` and
`FerrisIDEAUITests` in a simulator; *Compose* = JVM tests of the app, and what needs a screen as a
recorded emulator run until the app has instrumented tests. Views are checked upright and turned, at
390 × 844 and 360 × 780, a 673 × 841 foldable and an 834 × 1194 tablet, light and dark.

- **AK-7** (17, 18; for `short` AK-32 to AK-35) *Core:* a table of sizes, keyboard states and tool windows gives the class and bars of
  behaviours 17 and 18 at each limit and one below it, never more than three bars reading or two
  typing; (v5) with a finger one row at the lower edge from 700 wide, where path, connection, state cell and
  line:column share it without overlap, also with large text, and typing moves none of them sideways. *Both views:* turning and splitting keep file, caret, typed text and focus.
- **AK-8** (16, 20) *Core:* the state cell counts a run, a test, a debug session, a terminal's program and
  a working agent, and only those. *Core and both views:* it is on screen in reading, typing, renaming,
  turned, and beside a full-height tool window; starting and ending a run moves no
  control by more than a point; a run can be stopped from its sheet. (v5) *Host:* a member with `run`
  sees another member's run with `stop` and ends it; one without gets `stop: false` and `not_granted`; another member's debug
  session and terminal say `stop: false`; another paired device sees neither run nor terminal and
  gets `not_found`. *Both views:* what says `stop: false` stands in the sheet without Stop.
- **AK-9** (19, 21) *Both views:* Run stands once and is Run during and after a run; the configuration is
  chosen and Debug started by taps alone, without any hold; Stop and Undo keep their places; without
  `run` a tap on Run names the right.
- **AK-10** (22) *Core:* order of hits as on the desktop. *Both views:* Return and a pause never send a
  task; a tap on the agent row sends exactly one order.
- **AK-11** (23) *Core:* the precedence of behaviour 23, and an answer for an older caret or text is dropped.
  *Both views:* at 100, 130 and 160 % no chip is cut and **more** reaches every chip.
- **AK-12** (24) *Both views:* a receipt with an action is there after 60 s; Undo of a rename's receipt
  takes back the rename after something was typed elsewhere; where a plain receipt was, a tap hits
  no control that was not there before.
- **AK-13** (25) *Both views:* the keyboard is gone after one tap on a visible key, upright, turned, in a
  field, the terminal and a rename; with a hardware keyboard neither key row nor soft keyboard shows.
- **AK-14** (26, 47) *Both views:* with completion open, Space, Escape and further letters reach the text.
- **AK-15** (27, 1) *Core:* the break and indent rules over a 5,000-line file, long names, tabs and wide
  characters. *Both views:* the same column reading and typing; the cut sign unwrapped.
  `mobile_tokens` holds `lineNumber` at 4.5 : 1 in both themes.
- **AK-16** (28, 29) *Host and core:* a rename over three files is one undo; it is refused whole, naming the
  file, when one changed; another device cannot take it back. Three cancelled renames leave texts,
  versions and undo steps unchanged.
- **AK-17** (30, 31) *Core:* the process ends after sending and before the confirmation: the edit is in the
  file once; it ends before sending: once; the host's file changed: the question, nothing written. No
  file on the device holds a marker from text or path in the clear; without the vault nothing is stored.
- **AK-18** (32) *Pairing and core:* from the order "Wipe and revoke" on, every other request of the device
  is refused, before it was delivered too; the device deletes key and journal before anything else is
  exchanged and is then refused; an order from an unpinned key does nothing.
- **AK-19** (33) *Core:* a failure's place is found for Python, Rust and Java and only inside the project; a
  start with a file that cannot be saved does not run. *Both views:* one tap from the failed test to
  its line, the window folded.
- **AK-20** (34) *Core:* a breakpoint in a test file stops; Debug after the end stops again; a line without
  code shows the adapter's answer. *Both views:* step chips only while stopped.
- **AK-21** (35) *Both views:* eight lines at 390 × 844 with the keyboard; Ctrl-C ends a running `sleep`, and
  a chip's command waits for Return.
- **AK-22** (36) *Host and core:* two of five changed lines are committed, the other three stay changed. *Both
  views:* a push without the owner check sends nothing.
- **AK-23** (37) *Host:* every `db.*` is refused without `database`, also with all other rights; pairing never
  grants it; a writing statement is refused, also inside a function call or a second statement; a
  connection not opened to devices is not listed.
- **AK-24** (38, 39) *Core:* sorting and counts of Now. *Both views:* it opens after 30 minutes with something
  waiting, not after 29, not with nothing waiting, never after the first drawing.
- **AK-25** (41) *Core:* an exchanged request is not approved with the old mark. *Both views:* Approve is off
  until the end was on screen and without the owner check; a finger down on the old card while the
  request changes approves nothing; an unknown reach has no row.
- **AK-26** (42) *Host and core:* accepting names blocks with their marks; a block whose content changed is
  refused; without `edit` accepting is refused, refusing works. *Both views:* of four changes with two
  seen, two are accepted and two stay open and are shown on request; diffs are wrapped before
  Accept can be tapped.
- **AK-27** (43) *Both views:* a turn's changes have no Accept; Undo restores all files or none.
- **AK-28** (45) *Host and core:* a break after file two of five resumes with file three; a file changed after
  the comparison is not overwritten; with nothing chosen both versions exist; every hash matches at
  the end and the project on the device is still there.
- **AK-29** (46, 47) *Core:* every shortcut shown comes from the table and has an action. *Both views on a
  tablet:* ⌘K, ⇧⌘F, ⌘1 and ⌥F12 (Android: the default keymap's) do what the desktop does; keys typed
  after opening the terminal reach it; two files side by side.
- **AK-30** (48) *Both views:* at 160 % and the largest system size every control of a slice is reachable, whole
  and at least finger size; an Arabic string keeps the order of the code around it; hand test with
  VoiceOver and TalkBack: open, edit, rename, run, approve without sight.
- **AK-31** (49) *Both views:* with reduced motion the state cell has no animation; a host update during typing
  changes neither focus, caret, scroll place nor keyboard.

**v4.** The turned phone at 844 × 390 with a 37 × 125 island, 780 × 360 with a camera hole (Android), 956 × 440 with the
island, each with the cut-out left and right; and 844 × 390 with a wide notch.

- **AK-32** (51) *Core and both views:* the code has these areas and full lines (rows of 21), in both turns
  unless said otherwise:

  | | 844 × 390 | 780 × 360 | 956 × 440 |
  |---|---|---|---|
  | code, reading | 748 × 346, 78.6 % | 684 × 312, 76.0 % | 860 × 396, 81.0 % |
  | full lines, reading (clear of the indicator) | 16 (15) | 14 (14) | 18 (18) |
  | width of the code, typing; cut-out left, right | 592, 572 | 516, 510 | 704, 684 |
  | full lines above a keyboard of 171, 166, 171, a pinned one included | 10 | 9 | 12 |

  With the wide notch the code has at least 75 %. In each case the first completion is in sight while typing.
- **AK-33** (50, 51) *Core:* over a grid of sizes, cut-outs (left, right, none; island, hole, notch, at a corner), radii up to 62, no rounder than phones of that height are,
  reading, typing, tool window beside and whole: every touch target has the finger size and meets neither cut-out nor
  indicator nor another target; each icon lies wholly on the glass and two thirds of its target too. The check fails on a
  frame with one control moved into each forbidden area. *Both views:* the same from the rectangles really drawn, text included.
- **AK-34** (51) *Core:* with the cut-out moved from left to right, every bar has the same controls in the same order
  on the same side, reading, typing and with a tool window; a control the app has not wired is in no bar.
- **AK-35** (51) *Both views:* a screenshot of each state has no empty area of 44 × 44 outside code, lists, tabs, keyboard, sheets and
  cut-out; the strip's coming moves no rail; dragging and the size key both change the tool window's width, and it is
  there again after a turn.
- **AK-36** (50, 51) *By hand, on a real iPhone and a real Android phone, both turns, whenever one is at hand (it does not hold
  back a milestone; the evidence says so until then, M29.5):* each control beside the cut-out and in a corner
  answers 10 of 10 taps with the thumb and starts no system gesture; Android shows no status bar and a swipe shows it without
  moving anything.
