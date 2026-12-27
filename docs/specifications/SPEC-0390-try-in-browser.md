# SPEC-0390: Try it in the browser — the editor with a sample project as static files (M29.10)

- **Version:** 3 · **Date:** 2026-12-26 (v2: SQL console on a SQLite database in the page, behaviours 20 to 27; v3: ready to be
  public, behaviours 6, 18 and 28 to 30)
- **Sources:** [ADR-0007](../adr/0007-no-restrictions.md) (no telemetry), [ADR-0028](../adr/0028-web-client-rendering.md)
  (limits for the first frame and typing), [ADR-0039](../adr/0039-documentation-website.md) (site, policy),
  [SPEC-0383](SPEC-0383-web-client.md) (web client), [SPEC-0093](SPEC-0093-sql-console.md) (SQL console), [SPEC-0057](SPEC-0057-editor-commands.md) (editor commands),
  the approved redesign of 2026-12-26 (two side bars, words on buttons) (`GEN`); WebAssembly, Content Security
  Policy 3, Trusted Types, WAI-ARIA 1.2 and the APG tree, tabs, menu and combobox patterns (`STD`). No observation
  of the reference.
- **Feature matrix rows:** M29 (no reference counterpart)

## Purpose

A visitor gets a first real impression of Ferris IDEA without installing anything. The page is a set of static files.
What it shows is done by the desktop's own code, compiled for the browser; what that cannot do there is not imitated.

## Behaviour

### Page and honesty

1. The page is served under `/ferris-idea/try/` as static files. It needs no server of ours, account or cookie.
2. A strip, headed "Try it", says that this is a sample project in the browser's memory, that nothing typed leaves the
   page and that it is gone when the page is closed, with a link to the installation. It can be closed for as long as
   the page is open; the same text always stands in the guide. The page never speaks of a trial: nothing expires.
3. Nothing is written to cookies, web storage, databases or caches of the browser. The chosen theme lasts as long
   as the page. Keeping something would need the visitor's request and a new version of this specification.
4. The page asks only for its own files. Its Content-Security-Policy allows no other origin, no inline script or style,
   no `eval` except compiling WebAssembly, no base address and no form target, and requires Trusted Types. **v2:** the
   one Trusted Types policy it allows gives the address of the database's worker, whatever it is asked for.
5. Terminal, build, run, tests, debugger, language servers, Git, databases other than behaviour 20's and AI agents have no button that seems to
   work. The guide names them as part of the installed program, with a link. Nothing is announced that is not there; a later
   version that brings one of them for real takes it off this list.
6. Without JavaScript or WebAssembly, or when a file does not load, the page says so and still links to the installation.
   When the engine stops, the page says that it has stopped and why, and takes no further change. **v3:** a missing
   WebAssembly and a file that is missing or broken are told apart, the second with the advice to load the page again; when
   even the scripts do not come, a sentence of the page itself appears after ten seconds. Without workers the editor
   works, and Run and the Database panel say why the database does not, with a link to the installation.
6a. The engine asks the page for nothing and trusts no size and no address given to it: a request of no bytes, of more
   than 8 MiB, or of another length than was announced is answered with an error, and an address that is no block of
   its own is neither read nor freed. A place beyond the end of a text is its end. **v2:** names that only the C code
   of the database needs are not visible outside the module.
6b. The engine is built from the desktop's own files. Each file it takes over is named with its reason in
   `web-try/README.md`; one that is missing or has changed its shape ends the build with a sentence that names it.

### Project, tabs and editor

7. The sample project is invented, holds no real person's data and is loaded from one file of the page.
8. The tree shows folders first. A click opens a file and leaves the focus in the tree; Return opens it and puts the
   focus in the editor. Arrow keys, Home, End and typing a letter work as in SPEC-0383.
9. Each open file has a tab; one with unsaved text says "not saved". Save keeps the text in memory. Closing a tab
   with unsaved text says that the text is kept, and opening the file again shows it.
10. Editing commands, undo steps, bracket pairs and indentation come from `crates/editor`. The page offers: undo, redo,
    duplicate, delete line, move line, line comment, extend and shrink selection, indent and unindent.
11. Paste, drop, cut and input methods are taken over as one change with one undo step.
12. Colours and symbols come from `crates/languages` for Java, Python, JavaScript, JSON, XML, YAML and Markdown;
    SQL is coloured by the lexis of its dialect from `crates/database`.
13. Search (Shift twice, or its button) finds files and symbols by the desktop's name matching, lines that contain the
    text, unsaved text included, and commands. It says when it finds nothing and when it leaves something out.

### SQL console (v2)

20. The page has one database: SQLite itself, compiled into the engine, in the page's memory. It is filled from two files
    of the sample, the tables and their invented rows, as they were loaded. Rows, counts, times and errors shown are
    SQLite's own; nothing is prepared.
21. In an SQL file a bar above the text has "Run" and says what database it is. Run, its key (Ctrl+Enter, macOS ⌘Return)
    and its command take what SPEC-0093 behaviour 1 says, by the desktop's own code: the selected statements, else the one
    at the caret. Several run in order up to the first error; the last result is shown. Without a statement the page
    says so.
22. The result stands below the editor: the rows with their column names, or how many rows were changed, and the time.
    NULL is shown as `<null>`, a blob by its size. An error is shown in SQLite's words with its line and column, which a
    button goes to; its line is marked in the text until the text changes or something runs.
23. The database works in a worker of the page with an instance of the engine of its own: the editor stays usable while a
    statement runs. One runs at a time. "Cancel" (Ctrl+F2, macOS ⌘F2) ends the worker at once and starts another with the
    database as it was last committed; an open transaction, temporary tables and settings of the connection are gone.
    After 30 seconds the page does the same by itself. So it does after a fault of the database. It says each time what
    happened and that what was committed is still there.
24. Limits: 500 rows, 1 MB of text for one result, 300 characters for a value, 100 columns, 1 MB for a value inside the
    database, 8 MB for the database and 64 MB for SQLite's memory. Where rows or values are left out, the result
    says so; where the database refuses, it does so in its own words. A statement cannot raise the last two limits for the
    statements after it. No other database can be attached.
25. "Database" at the right (Alt+Shift+3, macOS ⌥⌘3) takes the place of the guide. It lists tables and views with
    their columns and the number of a table's rows, after every change anew. "Show Rows" of a table runs a
    query and shows its text with the result. "Start Over" fills the database anew from the sample.
26. The time of day and the randomness of the database come from the page with a statement or at the start; the engine
    still imports nothing. The conversion to local time is refused by the database, since the page gives it no time zone.
27. On a small screen the result takes the lower part of the editor's room.

### Look, keys and accessibility

14. Themes: Ferris IDEA Dark, Ferris IDEA Light, and like the system, which is the first choice.
15. Two side bars with words and keys, words on the buttons, a guide with six steps of the first minute (v2: one asks the database) at the right.
    Each step's button does what it says in the real page.
16. Everything is reachable by mouse alone and by keyboard alone. Tab indents in the editor; Ctrl+Alt+Page Down
    (macOS ⌥F6) leaves it for the next area, and the editor's description says so.
17. A key that browsers keep for themselves is not offered. Commands without a key are in the menu.
18. Usable from 760 px of width. Below that the strip also says that the view is reduced, there are no side bars, and
    one of tree, editor and guide has the room: opening a file folds the tree, "Project" in the header brings it back,
    and the guide opens from the menu and closes with "Hide" or by one of its steps. **v3:** sizes follow the text size set
    in the browser; at 200 % nothing is cut off, and where the window is too low for it the page scrolls.

### Size

19. All files of the first load together stay under 1.5 MB compressed (v2; 3 MB before). The first frame and typing keep the limits of
    ADR-0028.

### Publishing (v3)

28. A page of notices, linked from the guide and opened beside the page, names every third-party part of the download with
    its licence and its text: the packages of the engine's lock file that are compiled into the module, the C code
    inside them, the Rust standard library with its own parts, what the files taken from the desktop
    have from others, and the colours. It is made by the build from the lock file and the licence texts. The build ends with
    an error when a package has no text or something compiled for the module is not on the page.
29. Every file but the two pages, `index.html` and the notices, has a hash of its content in its name, and refers to others by
    these names. So a page never runs with files of another version. All addresses are relative: the page works in any folder.
30. The page keeps two workers loaded ahead, so that a cancel needs nothing from the network at that moment.

## Acceptance criteria

- **AK-1** (8, 9, 10, 13, 14, 16) In a real browser: open a file, change it, undo, save, find another file and change the
  theme, once with the mouse alone and once with the keyboard alone; the area key visits every area once.
- **AK-2** (10) A typed word is one undo step; brackets close; Return indents; a chain of edits undoes to the first text.
- **AK-3** (11) After umlauts, emoji, CJK text, a paste and a composition the drawn text equals the edited one.
- **AK-4** (12) One word of each language of the sample has its colour role; after edits the roles equal those of a
  document opened fresh with the same text.
- **AK-5** (13) Search finds a file, a symbol, unsaved text and a command, and says when nothing is there; a symbol
  opens at its place.
- **AK-6** (3, 4) After a visit every browser store is empty, every request went to the page's own folder, and a
  request to another origin is refused.
- **AK-7** (14, 16) Every control has a name; every text reaches 4.5:1 in both themes, on the caret's line too.
- **AK-8** (18) At 1440×900, 1280×720, 1024×768 and 390×800 no control is cut off; the sentence of behaviour 18
  shows only at the last, where an opened file has the room of the tree, and tree and guide can be brought back.
- **AK-9** (2, 5) No control names a part the page does not have except in the guide's list. A call of a method the
  page does not have is refused.
- **AK-10** (19) The build prints the compressed size of every file and fails above 1.5 MB together. Median of a key at
  most 16 ms.
- **AK-11** (2, 6) With the engine file missing, and after a fault of the engine, the page says so and links to the
  installation. After closing the strip its text is in the guide.
- **AK-12** (6a) No length and no address given to the engine harms it: none, too large, another than announced, no
  block of its own, freed twice; afterwards every language of the sample can still be edited.
- **AK-13** (6b) Every file taken over has its row in the README; without one of them the build names it.
- **AK-15** (20, 21, 22) In a real browser a statement of the sample's file shows its rows, once with the mouse alone and
  once with the keyboard alone; a changed row is seen by the next query.
- **AK-16** (22) A wrong statement shows SQLite's message, the line and column in the file, also after characters outside
  ASCII, and the button puts the caret there.
- **AK-17** (23) While an endless query runs, typing works; cancel by button and by key ends it, committed changes are
  there, uncommitted ones are not, and the next statement runs. The time limit does the same.
- **AK-18** (24) Each limit holds and is said; after a statement was refused for memory or size the next one runs.
- **AK-19** (25) The panel shows the tables, a new table after `CREATE TABLE`, the rows of a table, and the sample again
  after "Start Over".
- **AK-20** (6a, 23, 26) The module has no import and only the names of the page's seam and of the allocator; the database
  gives the current day and two different random numbers; an image that is no database is refused.
- **AK-21** (6) Without WebAssembly, with a missing or shortened engine or sample and with a missing script the page shows
  a sentence and the link to the installation, and no editor. Without workers it edits, and the console and the panel say
  what is missing, with the link.
- **AK-22** (18) At 200 % text size and at 200 % zoom every control can be reached and none is cut off; the text has room.
- **AK-23** (16) By touch: a file, a tab, Run and Cancel. Select all by the system's key, then typing, replaces the text as
  one change that undo takes back.
- **AK-24** (28) The build refuses a notices page on which any one entry is missing. The guide's link opens it.
- **AK-25** (29, 30) Every name holds the hash of its file; the page opens in another folder; after its files have gone from
  the server an open page still runs a query, cancels it and runs the next.
- **AK-14** (1 to 27) AK-1 to AK-8 and AK-15 to AK-19 also in Firefox and WebKit; VoiceOver reads the tree, the caret's line and the
  search (a person).

## Out of scope

Other databases, editing rows in the result, completion of table names, problems and structure, the visitor's own files, sharing, the window of the desktop drawn in
the browser (M31.1), translations of the page.
