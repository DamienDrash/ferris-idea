# SPEC-0319: UI driver and semantic interface tree

- **Version:** 24 · **Date:** 2027-01-01 (v24: a key of the person acts on what the person chose, also after a client
  operated the window, behaviour 56i, AK-35, UISEC-24); 2026-12-31 (v23: each step of an automated sequence is checked again before it is
  carried out, behaviour 56h); 2026-12-31 (v22: the person can let assistive tools read one file that may hold credentials, until it is
  closed, behaviour 45g, AK-34); 2026-12-30 (v21: the editor describes itself: value, caret, selection and lines, behaviour 45f, AK-33); 2026-12-29 (v20: each answer of the window is spoken once, behaviour 45e, AK-32); 2026-12-29 (v19: the tree of the system says which sentence is spoken, and the words
  of a label are its value there, behaviour 45d, AK-31); 2026-12-29 (v18: a sentence can say that a screen reader speaks it when it
  comes or changes, behaviour 45c, AK-30); 2026-12-28 (v17: a macOS window's link to screen readers never changes the
  class of a view, behaviour 45b, AK-29); 2026-12-27 (v16: `run` and `debug` count only in a trusted project,
  behaviour 34); 2026-12-25 (v15: a key in a dialog or popup has the effect of the
  control it triggers, and each key of a call is judged when it goes — behaviours 56f to 56h, section
  "Keys in dialogs and popups (v15)", UISEC-23) · 2026-12-25 (v14: screen readers get the driver's tree; what only the
  person may answer is shown there without actions, a deviation from AK-13 — behaviour 45a,
  section "Screen readers (v14)") · 2026-12-02 (v13: key events the UI driver makes are tagged synthetic;
  a control with the effect `trust` takes no synthetic key, as it takes no click of the driver, and a
  key the platform marks as posted by a program is refused there too — behaviour 56e, section
  "Synthetic keys and decisions of the person (v13)", AK-28; SPEC-0363 behaviour 30) · 2026-11-26 (v12: window check of the two open points of phases 1–2,
  section "Window check of 2026-11-26 (v12)") · 2026-11-26 (v11: Enter in the debug console (`Console.Execute`)
  has the effect `debug` and goes only with that right, the project owner's decision of 2026-11-26; the
  console's field declares Enter itself, so Enter elsewhere keeps needing `write` alone —
  behaviour 56d, section "Enter in the debug console (v11)", AK-27) · 2026-11-24 (v10: calls of a window in the background are served
  without waiting for a timer and answer `deadline_exceeded` saying why instead of hanging;
  screenshots fill, cut and encode off the window's thread with optimised PNG crates; a double
  click can be reserved while a click only selects; the Search Everywhere button, the rows of the
  Database tree, Enter and F4 declare their effects, and reaching a database through the window is
  reserved — behaviours 16d, 55c, 55d, 56b, 56c, section "Background windows, harmless controls
  and the database (v10)", AK-22 to AK-26, UISEC-21) · 2026-11-24 (v9: the refusal of an element with the effect `trust`
  names that element instead of always saying "trusting the project" — an agent's Allow is no
  trust question; the process does not nap while external driving is on, behaviours 35, 55b,
  AK-20, AK-21) · 2026-11-24 (v8: `drag` at the window level with the drop target's declared effects, behaviour 16c, section "Drag and drop (v8)"; OBS-0118 N8); 2026-11-23 (v7: window commands with declared effects — open a project file at a line, tool windows, Settings pages, allowed actions, typing into the focused editor or popup field, reading and choosing in popups — and screenshots drawn by the window itself while it is covered, behaviours 16b, 46-56, section "Window commands and screenshots (v7)"; lifts 25a on macOS; OBS-0116 and OBS-0117 could not operate the window); 2026-11-16 (v6: the question the toolkit draws where the platform has no alert — Linux — is in the tree, reserved for the user, and while one is open in a window no input of an external client reaches that window, behaviour 35, SPEC-0281 v4 behaviour 9); 2026-11-15 (v5: the native level on Linux delivers pointer events in process into the window's own input handler, never through the X server or the compositor, behaviour 20c, UISEC-9; decision on open question 40 of PO-STATUS); 2026-11-08 (v4: behaviour 37b, sessions of clients that went away; v1 written before the implementation; v2 records what
  phase 1 on GPUI 0.2.2 does differently, section "Phase 1 on GPUI 0.2.2 (v2)"; v3: the window
  check of phase 1, section "Window check of phase 1 (v3)"; phase 3 waits for the toolkit
  decision of ADR-0019)
- **Sources:** STD (AccessKit node schema, roles and action requests; macOS NSAccessibility with
  `AXIdentifier`, Windows UI Automation with `AutomationId`, AT-SPI; W3C WebDriver BiDi:
  locators by accessibility role and name, input actions, events instead of polling; Model Context
  Protocol), GEN (Playwright: role and accessible-name locators, strictness, auto-waiting with
  actionability checks, web-first assertions, traces; XCUITest: query by element type and
  identifier, waiting for existence; Testing Library: query the way users perceive the page;
  computer-use agents: user input takes over, Esc stops), OSS (JetBrains Remote Robot, Apache-2.0,
  as the reference platform's UI test tool: HTTP endpoint on a local port, XPath over the Swing
  component tree, script execution inside the IDE — used for side-by-side comparisons,
  RESEARCH_BOUNDARIES section 3), ADR-0027, ADR-0019, ADR-0008, ADR-0012, ADR-0025, ADR-0026, SPEC-0053,
  SPEC-0221, SPEC-0260, SPEC-0275, SPEC-0281, SPEC-0294, SPEC-0313
- **Feature matrix rows:** F-084 (MCP for agents); accessibility of IMP-0005
- **Roadmap:** M6.16

## Purpose
People, agents, scripts and the self-test find the controls of the Ferris IDEA window by what they
are and what they are called — "the button Commit", "the tree item `main.rs` in the Project
tree" — and operate them reliably, without coordinates, fixed sleeps or system-wide keystrokes.
The same semantic tree that the driver reads is the one a screen reader reads. Nothing outside
Ferris IDEA can use it unless the user switches it on and grants the right.

## Behaviour

### The semantic tree
1. **Annotation:** a view describes each meaningful element once through the helper
   `semantics(id)` in `crates/workbench`: role, accessible name, optional description and value,
   states (enabled, focused, selected, expanded, checked, read-only, secret, busy), the actions it
   answers, a stable test id and the effects of its actions (behaviour 31). On GPUI 0.2.2 the
   helper builds AccessKit nodes itself (bridge producer, phase 1); after the toolkit switch it
   calls GPUI's accessibility API (phase 3). Call sites do not change between the phases.
   [ADR-0027 sections 1, 6]
2. **Schema:** roles, properties and actions are AccessKit's. Text inputs that hold secrets have
   role `PasswordInput`; other nodes that carry a secret are marked secret. Containers that only
   lay out children are not in the tree unless they have a name. [STD]
3. **Test ids** are AccessKit author ids, unique within a window, written in kebab case
   (`project-tree`, `commit-button`, `tab-0`, `gutter-breakpoint-12`); every name used today by
   `hit_targets::mark` becomes the test id of the same element. Ids of repeated elements end with
   a stable key of their model (path, line, index of the model, not the painted row). [GEN]
4. **Element ids:** each node has an id stable for its lifetime. A handle to a removed node
   answers `stale`; locators resolve again on every use. [STD]
5. **Bounds:** each node has its bounds in window coordinates, clipped by the scroll areas and
   windows around it, and `visible: false` when nothing of it is shown. [GEN]
6. **Large content:** the editor is a multi-line text input whose value is the visible lines, with
   caret and selection; the whole document is read with `read_file` (document registry,
   SPEC-0220). Tables and trees expose their visible rows plus row and column counts. [GEN]
7. **Cost:** the tree is built only while a consumer is active (the driver, an external client, a
   screen reader after phase 3, the self-test). Without one, nothing is built. [ADR-0027]

### Locators
8. **Kinds:** `role` with `name` (exact by default, `contains`, or a regular expression; case
   sensitive unless `ignore_case`), `id` (test id), `text` (visible text of a node or its
   descendants), `label` (the element named by a label), plus filters `enabled`, `checked`,
   `selected`, `expanded`, `focused`, `has` (a descendant matching another locator), `within`
   (scope to the match of another locator, chainable) and `nth` (0-based, only when asked for).
   [GEN, STD]
9. **Text form** for the command line and scripts: `role=button[name="Commit"]`,
   `id=project-tree >> role=treeitem[name="main.rs"]`, `text="No problems"`; `>>` chains scopes,
   `name~="…"` matches a substring, `name=/…/` a regular expression, `[enabled]`, `[checked=false]`
   and `[nth=2]` are filters.
   The JSON form is the same structure as an object. Both forms parse into the same type; an
   unparsable locator answers `invalid` with the position of the error. [GEN]
10. **Strictness:** an action or a single-element assertion on a locator that matches more than one
    element fails with `ambiguous` and lists up to 10 matches with role, name, id and bounds. A
    locator that matches nothing waits (behaviour 12) and then fails with `not_found`, naming the
    closest matches by role and name. [GEN]
11. **Scope:** a locator acts on one window: the key project window, or the window named by its
    project route for MCP clients (behaviour 29). Popups, menus and dialogs of that window are part
    of its tree. [GEN]

### Waiting
12. **Auto-waiting:** before an action the driver waits until the target is attached, visible,
    stable (same bounds in two consecutive presented frames), enabled, editable (for `type` and
    `set_value`), and for pointer actions receives the event (the hit test at the action point
    lands on the target or a descendant, not on an overlay). `force: true` skips the checks except
    attached (for tests of disabled states). [GEN]
13. **Events, not timers:** waits and assertions are re-evaluated when the tree changes or a frame
    is presented. The driver asks for a frame when it waits, so an occluded or unfocused window
    still advances. No fixed sleep exists in the driver. [STD, GEN]
14. **Deadlines:** every wait has a deadline (default 10 s, per call `timeout_ms`, the self-test's
    long steps up to 180 s). On expiry the error `deadline_exceeded` names the check that failed
    last, the element's role, name, states and bounds, and how long each check waited.
    [ADR-0012 rule 2]
15. **Cancellation:** every call takes a cancellation handle; `$/cancel` (session protocol), MCP
    cancellation and the emergency stop (behaviour 37) end it with `cancelled` within one frame.
    [ADR-0026]

### Actions
16. **Pointer:** `click` (button left/right/middle, `count` 1–3, modifiers), `context_click`
    (secondary button; with `native`, also as Control-click), `hover` (pointer rests until a
    tooltip may appear), `drag` (to another locator or an offset, with intermediate moves) and
    `scroll` (delta in lines or pixels, or `scroll_into_view`). The action point is the centre of
    the visible part of the element, or `position` relative to its top left. [GEN]
17. **Keys:** `press` takes keys as the keymap writes them (`cmd-shift-a`, `alt-f12`,
    `ctrl-alt-left`, a sequence `cmd-k cmd-s`); the driver resolves layout equivalents itself
    (the key in the place of `[` on the current layout) and delivers Option/Alt combinations as a
    key with the modifier, never as the character the layout would type. [GEN]
18. **Text:** `type` commits Unicode text through the window's input handler (the path an input
    method commits text on), independent of the keyboard layout, dead keys and input methods;
    `clear: true` selects and deletes the existing value first. `set_value` sets the value through
    the AccessKit action where the element supports it. [STD]
19. **Semantic actions:** `focus`, `select`, `expand`, `collapse`, `invoke` (AccessKit `Click`
    without a pointer), `show_context_menu`, `increment`, `decrement` and any custom action the
    element lists, handled by the same code that answers a screen reader. [STD]
20. **Delivery levels:** `window` (default) dispatches toolkit input events into Ferris IDEA's
    window; `semantic` sends the AccessKit action request; `native` (opt-in) posts `NSEvent`s to
    Ferris IDEA's own application queue on macOS (SPEC-0275 behaviour 12) and hands the toolkit's
    pointer events to the window's own input handler on Linux (behaviour 20c). No level sends
    events to the system, to the display server or to another application. [ADR-0027 section 3]
21. **Result:** an action answers once its input was delivered and the next frame was presented,
    with the resolved element (id, role, name, bounds), the waiting time per check and the
    focused element afterwards. [GEN]

### Assertions and queries
22. **`ui_expect`** checks one matcher and retries until its deadline: `visible`, `hidden`,
    `enabled`, `disabled`, `focused`, `checked`, `selected`, `expanded`, `name`, `value`, `text`
    (exact, contains or regular expression), `count` (exactly, at least, at most), `absent`.
    `not: true` inverts. The failure states what was expected and what the element showed at the
    deadline. [GEN]
23. **`ui_find`** returns the current matches without waiting (or with `wait: true`, after the
    first match appears): id, role, name, value (masked, behaviour 33), states, bounds, test id,
    actions and declared effects. [GEN]
24. **`ui_snapshot`** returns the tree of a window or of the subtree of a locator, limited by
    `depth` and `max_nodes` (default 2000; `truncated` says what was left out), as JSON or as an
    indented text outline (`role "name" #id [states]`) for agents. [GEN]

### Screenshots and traces
25. **Screenshots** of the window or of one element come from the window's own rendered frame
    (PNG, device pixels, with the scale factor). Before the image leaves the process, the bounds
    of secret nodes and of masked terminal text are filled (behaviour 33). Where the toolkit gives
    no read-back of the frame, or on the headless test platform, `ui_screenshot` answers
    `unsupported`; the screen-recording permission is never requested. [ADR-0027]
26. **Traces:** `ui_trace start` records, per action: time, actor, locator, resolved element,
    every actionability check with its waiting time, the delivered input events, the tree
    difference before and after, an element screenshot when available, and stderr lines of the
    window process. `ui_trace stop` writes the trace as state files (ADR-0021: JSON Lines plus
    PNGs) in `ui-traces/<time>/` in the user state folder (folder 0700, files 0600), never into the
    project unless a path inside the workspace is given. Traces are masked like everything else
    and hold typed text only as its length. The self-test writes a trace of a failed step when
    `FERRIS_IDEA_SELFTEST_TRACE` is set. [GEN]

### Events
27. **`ui.changed`** (session protocol and MCP progress notifications of a subscription) reports
    tree changes coalesced per frame: added, removed and changed nodes with the changed
    properties; **`ui.event`** reports focus changes, windows, dialogs and popups opened and
    closed, and announcements (AccessKit live regions). Values of secret nodes never appear.
    [STD]

### Interfaces
28. **Rust API** (`crates/uidriver`, toolkit-free; host side in `crates/app`): `Driver::role`,
    `id`, `text`, `label` return a `Locator` with the filters and actions above; `expect(locator)`
    returns the assertions; all are `async` on the window's foreground executor and return
    `Result<_, UiError>` with the stable codes of behaviour 40. The self-test gets
    `Step::Ui(locator, action)` and `Step::ExpectUi(locator, matcher)`. [ADR-0012]
29. **MCP tools** of the window's MCP server (SPEC-0221), each taking an optional `window`
    (default: the key window of the route's project):
    - `ui_snapshot` — behaviour 24.
    - `ui_find` — behaviour 23.
    - `ui_act` — `locator` or `element`, `action` (behaviours 16–19), its arguments, `level`,
      `timeout_ms`, `force`; behaviour 21.
    - `ui_expect` — behaviour 22.
    - `ui_screenshot` — `locator` (optional), behaviour 25; the image as MCP image content.
    - `ui_trace` — `start`, `stop` (with an optional path), `status`.
    - `ui_driver_status` — whether external driving is on, which clients drive which windows,
      whether a pause or stop is in effect; needs no right.
    - `ui_driver_stop` — the emergency stop of behaviour 37 for every client; needs no right.
    The stdio server (`ferris-idea mcp`) has no window and answers `unavailable` naming the window's
    HTTP server. `ui_tooltips` (SPEC-0294) keeps its output and reads it from the tree. [ADR-0008]
30. **Command line:** `ferris-idea drive [--project <folder>] <verb> …` with the verbs `snapshot`,
    `find`, `click`, `context-click`, `hover`, `press`, `type`, `scroll`, `drag`, `expect`,
    `screenshot <file>`, `trace start|stop`, `status`, `stop`, and `run <script>`. It reaches the
    running window through the discovery file of SPEC-0221 (no new listener), prints results as
    text or with `--json` as JSON, and exits 0 on success, 1 on a failed assertion or action, 2 on
    a usage error and 3 when no window or no driver is available. A **UI script** is a project file
    of kind `ui-script` (ADR-0021: TOML with the `[ferris-idea]` envelope) with a list of steps
    (`locator`, `action` or `expect`, arguments); it runs only through `ferris-idea drive run`, never
    by opening or importing it. `ferris-idea drive stop` needs no right. [ADR-0021]
31. **Session protocol:** family `ui` with `ui.snapshot`, `ui.find`, `ui.act`, `ui.expect`,
    `ui.screenshot`, `ui.trace.start`, `ui.trace.stop`, `ui.subscribe` → `ui.changed`, `ui.event`;
    capability `ui` in `session.hello`. Served by the process that owns the window, for paired
    devices with the grant `ui` (M16, ADR-0025 section 4). A window refuses every `ui.*` request
    that arrives from the backend of a remote project with `denied`. [ADR-0026, ADR-0025 T5]

### Security
32. **Off by default:** setting "Allow agents and scripts to operate the window"
    (`ui.driver.external`, Settings → Tools → UI Automation) is off. While off, every external
    `ui_*` tool except `ui_driver_status` and `ui_driver_stop`, every `ferris-idea drive` verb except
    `status` and `stop`, and every `ui.*` session request answer `unavailable` with the hint where
    to switch it on. The setting is not writable through `set_ide_settings` or any other MCP tool,
    and its Settings page is reserved (behaviour 35). The in-process self-test does not depend on
    it. [ADR-0027 section 5]
33. **Secrets:** a secret node exposes role, name, `secret: true` and `empty: true|false`; its
    value is never in a snapshot, a query result, an event, a trace, a log or an error message, and
    its bounds are filled in every screenshot (with a margin of 2 logical pixels). Terminal text is
    in the tree and in screenshots only for clients with `terminal-read` and then masked as
    SPEC-0313 behaviour 6 masks it; without the right the terminal's text node has no value and its
    area is filled. Editors showing a file outside the workspace root expose no value to external
    clients. [SPEC-0313, ADR-0007]
    **33a (2026-12-25).** Secret in the real views: the password and the URL field of the connection
    dialog and the whole Environment field of a run configuration, since no rule can tell which
    variable holds a secret. A terminal that shows something SPEC-0313 masks is filled in every
    screenshot, also with `terminal-read`. Limit: the terminal keeps no mark of where it wrapped a
    line. Rows filled to the last column are therefore also read joined to the next one; a secret of
    a form SPEC-0313 does not know, or one of which only a part is on the screen, is not recognised.
34. **Right `ui`:** external clients need the workspace right `ui` ("operate the Ferris IDEA window:
    read its interface, click, type and press keys in it"), granted as SPEC-0053 describes (grant
    file in the user folder; a client of the window's HTTP server is asked in the window). Every
    call is checked once; a missing right answers `not_granted` naming `ui`. A client of one
    project's route reaches only windows of that project. **v16:** In a project that is not trusted
    the rights `run` and `debug` count as missing, the window does not ask for them, and the refusal
    is the one of safe mode (SPEC-0278 v11 behaviour 5d). [SPEC-0053]
34a. **Dialogs that are the person's (2026-12-25):** the question before a command suggested by a
    plugin starts (SPEC-0276), the one before a connector plugin first connects (SPEC-0314), and the
    dialogs that change a database (copy a table, rename or change in the database) are modal and
    reserved: while one is open, no external client acts in the window. The two plugin questions and
    the review before a plugin is installed take no key sent by a program (behaviour 56e).
35. **Effects:** every actionable node declares the effects of its action, derived from the shared
    action ids (`none`, `write`, `vcs-write`, `run`, `debug`, `remote`, `ssh`, `http`, `trust`,
    `quit`, `ports`, …). For an external client the driver checks each effect's right before
    delivering input, as the corresponding MCP tool would; a missing one answers `not_granted`
    naming it, and nothing is delivered. An actionable node without a declared effect answers
    `undeclared`. **Reserved** nodes answer `reserved` to external clients: the answers SPEC-0281
    reserves for the user, the trust question and "Trust Project…", the Settings pages for agent
    rights, MCP and UI automation, keychain prompts, typing into secret nodes, and every action
    that reads the system clipboard (Paste and its variants). **(v9)** The effect `trust` marks
    every decision reserved for the person — trusting the project, approving an agent's request
    (SPEC-0357 behaviour 9), adding an agent program — and its refusal names the element ("the
    decision of button \"Allow once\" … is reserved for the user"), never one of them by guess. Native alerts, system dialogs and
    other applications are not in the tree. **(v6)** Where the toolkit draws the alert itself
    (Linux, SPEC-0281 v4 behaviour 9), the question and its answers are in the tree, modal and
    reserved (`decision`); while such a question is open in a window, every action of an external
    client on that window answers `reserved` and delivers nothing — checked when the call comes,
    when its input is planned and again before each key is delivered, so a question that opens
    meanwhile, also one the client's own call caused, is never answered by it. [ADR-0027 section
    5, rule 12]
    A pointer action is checked against the element that receives it, with that element's own
    effects and reservation, when it is planned and again just before the delivery; its point lies
    inside the shown part of the named element (UISEC-22).
36. **Visible marking:** while an external client drives a window, that window shows a 2-pixel
    frame in the accent colour, a status-bar chip "Automated by <client name>" with a Stop button,
    a highlight of each target element for 300 ms before input is delivered, and a pointer marker
    at the action point of pointer actions; the start is announced to screen readers. The marking
    is drawn as an overlay and changes no layout. Synthesised events carry their origin (`user`,
    `selftest`, or `driver:<client>`), visible to undo grouping and the audit log. [ADR-0027]
37. **The user wins:** physical keyboard or pointer input in a window that an external client
    drives pauses that client for 3 s after the last input (pending and new actions answer
    `interrupted`). **Emergency stop:** Esc pressed by the user while the marking is shown, the
    Stop button, the menu item "Stop UI Automation" (Tools), `ui_driver_stop` or
    `ferris-idea drive stop` cancels every pending action within one frame, ends every external driver
    session, withdraws grants of `ui` given for this session only, switches `ui.driver.external`
    off until the user switches it on again, and is logged. [GEN]
38. **Audit:** every external action, assertion, screenshot and trace start is written to
    `.ferris-idea/agent-log.jsonl` with time, actor (client name and session), tool, locator, resolved
    role, name and test id, effects, outcome and duration; typed text only as its length, never a
    value. [SPEC-0053, ADR-0025 section 4]
39. **Transport:** the driver opens no listener. External clients reach it only through the
    window's MCP server on loopback with its token and origin checks (SPEC-0221) or through an
    authenticated session (ADR-0025, ADR-0026). [ADR-0025 section 5]

### Errors and budgets
40. **Error codes** (`data.code` in the session protocol, the code prefix of MCP errors):
    `not_found`, `ambiguous`, `stale`, `not_visible`, `not_enabled`, `not_editable`,
    `obscured` (the hit test lands on another element, which is named), `deadline_exceeded`,
    `cancelled`, `interrupted`, `not_granted`, `reserved`, `undeclared`, `unavailable`,
    `unsupported`, `invalid`, `denied`, `internal`. Each error carries a hint. [ADR-0012, ADR-0026]
41. **Budgets** (SPEC-0260 style, measured by the bench with the workbench fixture): with no
    consumer the tree costs nothing measurable (typing to frame p95 unchanged within 0.1 ms); with
    the driver active, building and diffing the tree adds at most 1 ms p95 per frame with 5 000
    nodes, typing to frame stays within SPEC-0260's budget, and the time from a tree change to a
    waiting assertion resolving is at most one frame. [SPEC-0260]

### Migration of the window self-test
42. **Executor:** `Step::Click` and `Step::Hover` are implemented on the driver, addressing their
    targets by the test ids that replace the mark names; `Step::Ui` and `Step::ExpectUi` are added.
    `WaitFor`/`WaitLong` wait on tree and frame events instead of the 16 ms sleep. [ADR-0027 section 7]
43. **Groups move one at a time** (`mouse`, tooltips, `breakpoints`, `containers`, dialogs, tool
    windows, editor, debugger, Git); a group counts as moved when its steps use no coordinates, no
    `Step::Act` that stands in for a click and no fixed sleep, and it passes three runs in a row.
    `Step::Key` stays where the keymap is under test; `Step::Act` stays for set-up that is not a
    user action (writing a fixture file, starting a server). [ADR-0027 section 7]
44. **Ratchet:** a unit test counts the `Step::Act` stand-ins (marked as such) and the
    `hit_targets::mark` sites in the workspace and fails if either count rises above the number
    recorded in the test. [GEN]
45. **Conformance (phase 3):** `ci-window` dumps the platform accessibility tree of the self-test
    window (`scripts/ax-tree.swift` on macOS) and compares role, name, test id and actions of every
    node with a test id against the driver's tree; a difference fails the run. [ADR-0027 section 1]
45a. **Held back (v14):** an element that is reserved (behaviour 35) or has the effect `trust` is in
    the tree of the system with role, name and state, but offers no action there. Section "Screen
    readers (v14)" gives the reason and says who can answer it how.
45b. **The class of a view never changes (v17, macOS):** a window's content view answers for
    accessibility itself, from when it is made until the window is gone; nothing gives a view
    another class while it lives. macOS observes the views of the window in front, on a Mac with a
    Touch Bar always, and finds its observers by the class of the view: with another class it does not
    find them, and that ends the app when the window closes. [GEN: crash report of 2026-12-28 from a
    MacBookPro15,1, public issue 57; STD: key-value observing]
45c. **Spoken sentences (v18):** a view can describe a sentence as live: a screen reader then speaks
    it when it appears or changes, wherever the focus is, *politely* (after what is being read) or
    *assertively* (at once). `Semantics::spoken` takes the test id, the sentence and the urgency. In
    the tree it is a label whose **value** is the sentence, without a name: macOS speaks the value of
    a live node, Windows and Linux its name, and the name of a label there is its value. With the
    sentence as the name it would be silent. The test id keeps it one node while the sentence
    changes. A live node has **no children**, whatever is drawn within its bounds: platforms pass the
    property on to children, so the button beside an answer would be spoken with it. The sentence of
    a secret stays out of the tree and is not spoken. `ui_find` and `ui_snapshot` show `live`
    (`polite` or `assertive`). The same sentence said again changes nothing and is not spoken again;
    a view that needs that gives it another test id. [STD: ARIA live regions; OSS: AccessKit's
    adapters for macOS, Windows and AT-SPI]
45d. **The words of a label (v19):** the adapters for Windows and Linux take the name of a label from its
    value. A label that a view describes by its name alone therefore goes to the system with these
    words as its value and without a name, so that every platform has them and none has them twice. A
    label with a name and a value keeps both; there Windows and Linux say the value only. The
    driver's tree and its locators keep the name as the view gives it. [OSS: AccessKit's consumer
    tree]
45e. **Each answer once (v20):** an answer of the window (SPEC-0061 behaviour 74) is spoken **exactly once**, when it
    is first shown: a refusal at once (assertive), an outcome after what is being read (polite).
    - It is spoken whole, also where the status bar holds only a part of it (200 %, long languages).
    - It is not spoken again while it stands, whatever is drawn or pressed meanwhile. Given again, such as a run
      refused a second time, it is spoken again.
    - What is not shown is not spoken: a success while Success Notes is off, a passing hint.
    - The sentence stands in the tree of the system as an element of its own without a look, `spoken-<number>`. The
      drawn answer is not live, so nothing says it twice; its button and its cross are reached as before.
    [GEN; STD: ARIA status messages, WCAG 2.2 4.1.3]
45f. **The editor (v21):** the editor of an open file is a multi-line text input named by its file, with the test id
    `editor`; in a split, the view of another group is `editor-<group>`.
    - **Value:** the lines in view as they are drawn: a folded line says its first characters and what stands for
      the others. Of a line longer than 2 000 characters 2 000 are given, around the caret. Hints, usage counts and
      other additions are not part of it.
    - **Caret and selection** of the main caret. `ui_find` and `ui_snapshot` give both as line and column, counted
      from 1. The system gets each line as runs of text of at most 200 characters, with the place and the width of
      every character and the starts of the words, so that a screen reader reads by character, word and line and
      knows what is where. A selection that goes on out of view ends at the nearest line in view. While the caret is
      out of view the system is told no place for it.
    - **Focus:** asked for by a screen reader, the editor gets the keyboard focus and the caret stays; every other
      element is clicked for it.
    - **External clients** cannot act on it: it declares no effects. Text goes in with `type_text` (behaviour 50).
      They read no value, caret or selection of a file that is not known to be in the project: outside it, not saved
      yet, or on another computer.
    - **Held back:** of a file whose name says that it may hold credentials (behaviour 46) nobody gets the text, the
      caret or the selection, also not a screen reader; the description says why and how the person can change
      it (behaviour 45g). A file that gets such a name while it is open, or whose name, a link,
      stands for such a file when its text is read again, is held back from then on.
    - **Cost:** while nobody reads the tree an editor makes nothing of this. With a reader the work grows with the
      lines in view, not with the file.
      Measured in a file of 100 000 lines (release build, typing to frame, p50 and p95 of three runs, 2026-12-31):
      without a reader 1.8 and 2.6 to 2.8 ms, before 1.8 to 1.9 and 2.4 to 3.1 ms; with a screen reader 2.1 to 2.3 and 3.0
      to 3.8 ms, before 1.9 to 2.0 and 2.4 to 3.1 ms. The budget is 8 and 16 ms (SPEC-0260).
    - Input fields are described by the view around them, as before.
    [GEN; STD: ARIA textbox; OSS: AccessKit's text runs]
45g. **One file released (v22, the owner's decision of 2026-12-31):** the person can let assistive tools read the text
    of **one** open file that behaviour 45f holds back, until it is closed. For people who read with a screen reader.
    - **Asked:** `FerrisIDEA.ReleaseHeldBackText`, "Show Text to Screen Readers…", through Find Action, a key of the
      person's choice, View › Appearance or the menu of the file's tab. The question names the file and says that
      every program with access to the accessibility interface can read the text until then. "Keep Hidden" has
      the focus. For a file that is not held back, not on this computer or not on the disk it is not offered.
    - **Only the person:** the question is reserved and modal (behaviour 35), no client may open it with `invoke`,
      no MCP tool releases a file. "Show Text" takes the person's click, or Space or Enter as 56e
      tells them from a program's: none held, none within 1 s after the question or the focus came there, none where a
      program's Tab moved the focus there. A click within 1 s after the question came does nothing either. **On Windows and Wayland the system does not say who sent a key: there it takes a click**,
      and the question says so. A person who cannot use a pointer cannot release a file there.
    - **What it gives:** value, lines, caret and selection of the editor of this file as 45f describes them, to
      the tree of the system. Every client of the driver gets nothing of it, whatever its rights, neither by
      `ui_find`, `ui_snapshot`, a locator or a wait, and a screenshot fills the editor. A masked editor stays
      masked. Matches in Find in Files, previews, diffs and everything else outside the editor stay as they are.
    - **Shown** while it lasts: a line above the text in each group that shows the file, with "Hide Again"; the
      description of the editor says it too. The action ends it as well, without a question.
    - **Ends** with "Hide Again"; when the last tab of the file closes, in whatever group; with the project and the
      window; when the file is renamed, or its text is read from the disk again; when the file behind its name is
      another one or gone, which is looked at in each frame. Opened again, it is asked for again.
    - **Kept nowhere:** it lives in the window's memory, in no saved state, setting or log, and no guest of a shared
      project, paired device or other window has it.
    [CLAUDE.md rule 12; STD: ARIA textbox]

## Acceptance criteria
- **AK-1** *Locators:* given a fixture tree with two buttons "Commit" and "Commit and Push", when
  `role=button[name="Commit"]` is resolved, then it matches one (exact name) and
  `role=button[name~="Commit"]` (contains) fails an action with `ambiguous` listing both; the text
  and JSON forms parse to the same locator; an invalid locator answers `invalid` with the position.
- **AK-2** *Selftest group `mouse` without coordinates:* `FERRIS_IDEA_SELFTEST_ONLY=mouse` passes with
  every click, context click and hover going through `Step::Ui` by role and name or test id; the
  group's source contains no coordinates, no `hit_targets::get` and no `std::thread::sleep`.
- **AK-3** *No fixed sleeps:* the driver crate and the self-test executor contain no
  `thread::sleep` and no timer-based retry (workspace scan test); a waiting assertion on an element
  that appears after a 300 ms delay resolves within one frame of its appearance (measured in an
  in-process test), and one that never appears fails at its deadline with the last failed check.
- **AK-4** *Right click and Control-click:* in the Project tree, `context_click` on a tree item
  opens its context menu at level `window`, and at level `native` both the secondary button and
  Control+primary button open it (SPEC-0275); the menu's items are found by role `menuitem` and
  name.
- **AK-5** *Option and modifiers:* on a German and on a US layout, `press("alt-f12")` opens the
  terminal and `press("cmd-[")` (macOS) goes back (SPEC-0071 v4 behaviour 6) without typing a
  character into the editor; `click` with `alt` on a stripe button shows the window in its other
  half (SPEC-0061 v10).
- **AK-6** *Unicode:* `type` of `"@ö é ß 日本語 🦀"` into the editor and into the Search Everywhere
  field arrives exactly as written on a German and a US layout, with no dead-key or modifier
  side effects.
- **AK-7** *Actionability:* clicking a disabled button waits and fails with `not_enabled`; clicking
  a button covered by a popup fails with `obscured` naming the popup; a button that moves for two
  frames is clicked only after it stops; `force: true` clicks the disabled button and the test
  sees that nothing happened.
- **AK-8** *MCP and CLI:* with the setting on and `ui` granted, a client of the window's HTTP
  server opens the Commit window with `ui_act` (`press` of its shortcut), finds the Commit button
  with `ui_find`, asserts it disabled with `ui_expect`, and `ferris-idea drive find
  'role=button[name="Commit"]' --json` prints the same element; the stdio server answers
  `unavailable`.
- **AK-9** *Screenshots and traces:* `ui_screenshot` of the connection dialog with a filled
  password field returns a PNG in which the field's bounds are filled; a trace of three actions
  contains every check with its waiting time and the tree differences, and no typed text.
- **AK-10** *Headless:* where GPUI's test platform is available, the locator, waiting, semantic and
  window-level action tests run without a screen in `cargo test`; screenshot tests are skipped
  there with `unsupported`.
- **AK-11** *Migration ratchet:* the ratchet test (behaviour 44) exists with the counts of the
  first implementation and fails on an added `Step::Act` stand-in or `hit_targets::mark` site.
- **AK-12** *Budgets:* behaviour 41 holds in the window bench.
- **AK-13** *Conformance (phase 3):* the `ax-tree` dump of the self-test window and the driver's
  tree agree for every node with a test id (role, name, id, actions; no action where behaviour 45a
  holds it back, v14); the safe-mode banner, the
  drawn Delete confirmation and the Project tree of #277 are among them.
- **AK-30** (v18) *Spoken sentences:* a sentence described as live is a label in the driver's tree with
  the sentence as its value and its urgency; a button drawn within its bounds is not its child; a
  changed sentence is the same node and the only one that changed; a secret has no words. The tree the
  system gets has the same property for the same node.
- **AK-31** (v19) *The words of a label:* a label described by its name alone has these words as its value in the
  tree the system gets, and no name there; one with a name and a value has both.
- **AK-32** (v20) *Each answer once:* in a window of the test harness a refused run puts one live sentence into the tree,
  assertive and with all its words; keys and new frames leave it the same element; refused again it is another one;
  an outcome is polite and replaces it; a success is not in the tree while Success Notes is off. At 200 % a German
  answer that is longer than the bar is whole in the tree.
- **AK-33** (v21) *The editor:* given a file in a window of the test harness with a screen reader, the value the system
  gets is the text in view and each line is a run with the places of its characters. Arrow keys, selecting, typing, a click
  and a drag change the caret and the selection there to what the editor has. In a file of 100 000 lines only the
  lines in view are given; a line of 100 000 characters is given in parts around the caret. The focus a screen
  reader asks for leaves the caret. Of a `.env` file no text, caret or selection arrives.
- **AK-34** (v22, behaviour 45g) *One file released:* in a window of the test harness, `.env` open, a screen reader and an
  external client. Before, during and after a release the client reads no value, caret or selection, and a
  screenshot fills the editor. The person releases it by keys alone and by clicks alone and the system gets the
  text; "Keep Hidden", Escape, a program's key and click, a held key, a key at once, a key where a program's Tab led
  and, without a known origin, every key release nothing. Another held back file stays hidden. Hide Again, closing the
  last tab, a rename, a reload and another file behind a link end it; opened again the file is hidden. No
  client opens the question by `invoke`.
- **AK-35** (v24, behaviour 56i) *The person's choice:* in a window of the test harness, for a list whose Return
  has one effect, Search Everywhere, a panel and a field: an external client with `ui` alone operates it; the
  person's Return and a second one change nothing, and the line is in the tree as a spoken sentence. After the
  person's own arrow or Tab Return acts; a click acts at once. With the right the first Return acts. A list that
  the client opened, a held Return and its release do nothing; a mark it set waits when the keys come back there. Work
  of a client elsewhere, and the person's keys in another window, change nothing here.

### Security tests (mandatory)
| ID | Test | Expected |
|---|---|---|
| UISEC-1 | **Off by default:** fresh settings; every `ui_*` tool, every `ferris-idea drive` verb and every `ui.*` request | `unavailable` with the hint, except `ui_driver_status`/`ui_driver_stop`/`status`/`stop`; nothing delivered, nothing in the tree built for the client |
| UISEC-2 | **Setting not writable by agents:** `set_ide_settings` with `ui.driver.external`; `ui_act` on the Settings page of UI automation and on agent rights | refused (`invalid` naming the key; `reserved`); setting unchanged |
| UISEC-3 | **Missing right:** setting on, no `ui` grant; then `ui` granted but not `vcs-write`, and `ui_act` on Commit | `not_granted` naming `ui`, then naming `vcs-write`; no input delivered; both logged |
| UISEC-4 | **Reserved:** external `ui_act` on the agent-right question's buttons, "Trust Project…", plugin installation, "Always Allow", a keychain prompt, `type` into a password field, `press("cmd-v")` and the Paste menu item | `reserved`; nothing changes; logged |
| UISEC-5 | **Undeclared effect:** a test view with an actionable node without declared effect | external `ui_act` answers `undeclared`; the workspace test listing undeclared actionable nodes of the real views is empty |
| UISEC-6 | **Secrets never leave:** a connection dialog with a known password, a run configuration with a secret environment value and a terminal printing a token; scan `ui_snapshot`, `ui_find`, `ui.changed`, `ui.event`, errors, traces, `agent-log.jsonl` and stderr; decode every screenshot | the known secrets appear nowhere; secret bounds filled in the PNG; terminal text absent without `terminal-read`, masked with it |
| UISEC-7 | **Project isolation:** two project windows; a client of project A's route addresses project B's window | `not_found` (B's windows are not visible to A's route); nothing delivered |
| UISEC-8 | **Host cannot drive:** the backend of a remote project sends `ui.snapshot` and `ui.act` over its session | `denied`; logged; the window unchanged |
| UISEC-9 | **No listener, no system input:** list the listening sockets of the window process with the driver on and off; intercept event posting; on Linux, an observer client of the same X display watches the raw input of every device while the native level clicks | no new socket; no `CGEventPost`/`CGEventCreate*`, XTest, `XSendEvent`, virtual-pointer or uinput call in the workspace (scan test); native events only to Ferris IDEA's own application (macOS) or its own window's input handler (Linux, behaviour 20c, called in `native_click.rs` only); the observer sees no input and the display's pointer does not move |
| UISEC-10 | **Emergency stop:** while a client waits on a 10 s assertion and another drags: physical Esc, Stop, menu item, `ui_driver_stop`, `ferris-idea drive stop` (one per run) | pending calls answer `cancelled` within one frame; sessions ended; session-only `ui` grants gone; setting off; logged; a new call answers `unavailable` |
| UISEC-11 | **User input wins:** physical key and pointer input during an external action sequence | actions answer `interrupted` until 3 s after the last input; no input of the client is mixed into the user's typing |
| UISEC-12 | **Marking:** an external client drives | frame, chip with the client's name and Stop, target highlight and pointer marker present (read through the tree and the painted frame); no layout change (bounds of all nodes equal with and without marking) |
| UISEC-13 | **Audit without content:** `type` of a known text | log entry with length only; the text appears in no log or trace |
| UISEC-14 (v6) | **Drawn question open:** external `press("enter")`, `press("tab space")` and a click on an answer while the toolkit's question (Linux, SPEC-0281 v4 behaviour 9) is in the tree; a question that appears while a press waits for its highlight | `reserved`; no key delivered, the question stays open; an in-process actor (the self-test) is not refused |
| UISEC-22 | **The receiver answers:** a pointer action of an external client whose point belongs to another element than the named one, before and during the highlight | the receiving element's own answer (`reserved`, `not_granted`, `undeclared`); nothing delivered |
| UISEC-23 | **The dialog answers:** a key of an external client in a dialog, popup or menu, in a view that declares nothing, and after a key that opened something | the answer of the control the key triggers (`reserved`, `not_granted`, `undeclared`); that key is not delivered |
| UISEC-24 (v24) | **The person's choice:** Return of the person in a list, Search Everywhere, a panel and a field that a client without the needed right operated last; the same with the right | held back until the person chooses or clicks, and said; with the right it acts |

## Out of scope
- Driving native alerts, system dialogs (open/save panels, keychain) and other applications.
- Pixel comparison of screenshots (visual regression); screenshots are diagnostic.
- Record-and-replay of user sessions into scripts (a later spec may add a recorder on top of
  the event stream).
- Driving the reference IDE; side-by-side scripts keep using Remote Robot there, with the same
  locator vocabulary where the reference exposes accessible names.
- A published SDK for plugin authors (M11.4, after GO-4); the Rust API and `ferris-idea drive` are
  the interfaces until then.

## Phase 1 on GPUI 0.2.2 (v2)
Phase 1 is implemented without a screen. Where GPUI 0.2.2 or the state of the views does not allow
behaviour v1 as written, the safer variant applies until phase 3; each item names what lifts it.

- **1a — Hierarchy of the bridge producer.** GPUI 0.2.2 tells an element nothing about its
  parents, so the bridge producer derives them from the painted bounds: the parent of a node is
  the smallest node whose bounds contain it (of equal bounds the earlier one); a node marked as
  overlay (menus, dialogs, tooltips) is never the parent of a node painted before it. "Receives
  the event" (behaviour 12) is answered from the annotated nodes only: a later-painted node at the
  action point that is neither an ancestor nor a descendant obscures the target. An overlay that is
  not annotated is not seen. Lifted in phase 3 (GPUI's own tree).
- **3a — Marks as nodes.** Every `hit_targets::mark` site is, while the tree is built, a node of
  role `GenericContainer` with the mark's name as test id — no name, no actions, no effects. The
  self-test addresses it; external clients can read it but every action on it answers
  `undeclared` until its view annotates it (`.semantics(…)` with role, name and effects, phase 2).
  So the workspace list of undeclared actionable nodes of the real views (UISEC-5) is empty.
- **16a — Pointer actions for external clients.** `Window::dispatch_event` of GPUI 0.2.2 answers a
  type private to the toolkit, so no code outside it can dispatch pointer events into a window.
  At the window level, pointer actions (`click`, `context_click`, `hover`, `drag`, `scroll`)
  answer `unsupported` before anything is delivered; keys (`press`) and text (`type`) go through
  the public `dispatch_keystroke`, text through the input handler. The native level stays
  reserved to the in-process self-test (20a). Lifted in phase 3 or by a small toolkit
  contribution.
- **19a — Semantic actions.** GPUI 0.2.2 has no accessibility actions; the semantic level answers
  `unsupported` (except `scroll_into_view` of a node that is already shown, which needs nothing).
  Lifted in phase 3 (`on_a11y_action`).
- **20a — The native level only in process.** Native events posted to Ferris IDEA's own queue cannot
  be told from the user's own input when they arrive, so the user could not take over
  (behaviour 37): external clients get `unsupported` for `level: native`. The self-test's clicks
  use it, as before (SPEC-0275 behaviour 12). The UISEC-9 scan allows `CGEventCreateCopy` in
  `native_click.rs`: it copies an event of Ferris IDEA's own queue to set its button number and posts
  the copy to Ferris IDEA only; it forbids `CGEventPost*`, `CGEventCreate{Mouse,Keyboard,ScrollWheel}
  Event`, event taps, XTest, `XSendEvent`, `SendInput` and `AXUIElementPostKeyboardEvent`.
- **20c — The native level on Linux (v5).** X11 and Wayland have no queue of the application's
  own that events can be posted to: the only native paths are the display server's (XTEST,
  `XSendEvent`, a virtual pointer of the compositor, uinput), and each of them puts input into the
  whole display, where any client and any window under the point could receive it. They stay
  forbidden (UISEC-9), also restricted to Ferris IDEA's own windows and also in the self-test: the
  display decides who gets the input, not Ferris IDEA. Instead the native level on Linux (and on
  every platform other than macOS) builds the toolkit's own pointer events — the pointer moves to
  the point, then each press and release with its click count, Control on a Control-click and a
  move without it afterwards — and hands them, after the current frame, to the window's input
  handler: the handler gpui's X11 and Wayland layers call for a real click. Nothing reaches the X
  server or the compositor. GPUI 0.2.2 has no public way to do that (16a), so the workspace uses
  gpui 0.2.2 vendored in `vendor/gpui/` with one addition, `Window::dispatch_in_process_pointer_input`
  (pointer events only; keys and file drops are refused), recorded in `vendor/gpui/FERRIS_IDEA.md`.
  Only `crates/app/src/native_click.rs` calls it (scan test), and only the self-test reaches that
  file: external clients keep `unsupported` for the native level (20a) and for pointer actions at
  the window level (16a). What the platform layer adds to a real click and this path leaves out:
  its own click counting (the step gives the count) and the commit of an unfinished input-method
  composition; none of the self-test's checks depends on them. [Decision of the coordinator on open question 40, 2026-11-15]
- **20b — Keys on the layout.** A key with a modifier that the layout cannot type is pressed where
  the system puts it (the platform's key equivalents, as the self-test resolves `[`); Option
  combinations carry no character.
- **25a — Screenshots.** `ui_screenshot` answers `unsupported` (behaviour 25 allows it); no
  read-back of the frame exists in GPUI 0.2.2. **(v7)** Lifted on macOS by behaviour 53; Linux
  and Windows keep `unsupported`.
- **26a — Traces.** Traces have every field of behaviour 26 except element screenshots (25a) and
  stderr lines, which phase 1 does not capture. `ui_trace stop` writes into `ui-traces/<time>/`
  of the user's settings folder (Ferris IDEA has no separate state folder yet) or into a folder of
  the workspace named by `path`.
- **28a — Self-test steps.** `Step::Click` and `Step::Hover` run on the driver when
  `FERRIS_IDEA_SELFTEST_DRIVER=1` is set (default: the old path until the window run proves it):
  locator `id=<mark name>`, auto-waiting, delivery at the native level. `Step::Ui` and
  `Step::ExpectUi` come with the first group that moves (phase 2). `WaitFor` keeps its 16 ms sleep
  until phase 2 (behaviour 42); the driver crate and its window host have none (AK-3 scan).
- **30a — Settings place.** The switch "Allow agents and scripts to operate the window" is on the
  Settings page AI Assistant, under "Serve MCP to local agents over HTTP" (no page "Tools › UI
  Automation" exists yet). While the Settings dialog is open, external actions answer `reserved`:
  its pages for agent rights, MCP and UI automation could otherwise be operated with keys alone.
  The setting is never taken from an imported settings file and is not part of a settings bundle.
- **35a — Effects of keys.** `press` takes the effects of the keymap actions bound to each key,
  from a table of action ids (unknown ids are `undeclared`; any action id with `Paste` is
  `reserved`); an unbound key types into the focused node and takes its effects. Editing a
  document counts as `write`.
- **36a — Marking.** The marking stays until the emergency stop or 30 s after the client's last
  call, and disappears with the next frame after that. Screen-reader announcements come in
  phase 3.
- **37a — The user's own input.** Physical keys are seen through the window's keystroke
  interception, pointer input through listeners of the marking; both only while the marking is
  shown. Input the driver dispatches is marked while it runs and never counts.
- **31a — Session family `ui`.** Reserved, not served: a backend refuses every `ui.*` request with
  `denied` and logs it, no backend can bind the family, and the window answers `ui.*` requests of
  a backend with `denied` (UISEC-8). Served by the window's own process in phase 4.
- **44a — Ratchet.** Stand-ins are not marked yet, so the ratchet counts every construction of
  `Step::Act` in the self-test (599 at the first implementation, after merging #423) and every `hit_targets::mark`
  site (26, also after #423); both may only fall. Set-up that is not a user action uses the new `Step::Setup`,
  which is not counted.
- **Status of the AKs in phase 1:** AK-1, AK-3, AK-7, AK-10 (the engine and the Rust API without a
  screen), AK-11 and the MCP part of AK-8 are tests in `cargo test`; AK-2, AK-4, AK-5, AK-6 need
  the window and phase 2; AK-9 waits for 25a; AK-12 for the window bench; AK-13 for phase 3.

## Window check of phase 1 (v3)
The window check of 2026-11-07 drove a window over the MCP server on HTTP (isolated settings
folder, `ui` and `write` granted in the grant file) and ran the self-test groups `mouse` and
`tooltips` with `FERRIS_IDEA_SELFTEST_DRIVER=1`. What holds and what follows from it: [GEN]

1. **Holds:** with the switch off every `ui_*` tool except status and stop answers `unavailable`
   with the place of the switch; `press` of a key with a declared effect is delivered (⌘⇧O opened
   Go to File) and answers with its effects; the 2-pixel frame and the chip "Automated by
   <client>" with Stop show while the client drives and change no layout; `ui_driver_stop` ends
   every driver session, switches `ui.driver.external` off in the settings file, removes the
   marking and writes the audit lines; "Stop UI Automation" is in the Tools menu; the groups
   `mouse` (29 checks) and `tooltips` (6 checks) pass on the driver (`tooltips` alone also needs the
   driver's auto-waiting: without it its first hover finds no painted target).
2. **Text does not reach the editor yet (phase 2):** no view is annotated yet (3a), so the tree
   holds only marks: no node is editable, `type` without a locator answers `invalid` and on a mark
   `undeclared`, and keys without a binding (letters) or bound to an action without a declared
   effect (Escape in a popup) answer `undeclared`. This is the safe reading of behaviours 18 and
   35a; it is lifted when the editor and the text fields are annotated (behaviour 6, phase 2).
3. **Error lines name their code once:** a message that already starts with its code
   (`unavailable: …`) is not prefixed a second time.
4. **Open (needs the user's own keyboard and pointer):** Esc as emergency stop, the 3-second
   pause after the user's input, the chip's Stop button and the Settings row are checked by hand;
   the check's computer use could not take the screen (the user was at the Mac).
5. **37b — Clients that went away (v4):** a driver session without a call for 60 s and without a
   call waiting ends and leaves `ui_driver_status`, with an entry `ui_session_ended` in
   `.ferris-idea/agent-log.jsonl`; the same client's next call lists it again. Phase 1 uses only this
   timeout: the MCP transport tells the window nothing when a client closes its connection.

## Window commands and screenshots (v7)
In OBS-0116 and OBS-0117 the observing agents could not operate Ferris IDEA's window with the driver:
in phase 1 almost no view is annotated (3a), so clicks on tool-window buttons, keys without a
declared effect, typing and popups answered `undeclared`, and computer use is cancelled whenever
the user works at the Mac. A side-by-side check needs to open files, tool windows and Settings
pages, invoke actions, type, read popups and take screenshots without the screen. Version 7 adds
**window commands**: each one is a named operation with a declared effect, carried out by the
window through the same code its menu and keys use, so an agent does not depend on annotations or
pointer input. Behaviours 32-39 apply to every command unchanged: the user's switch, the right
`ui`, effect rights, reserved elements, marking, the user's input winning, the emergency stop,
audit, no listener. [GEN, rule 12]

46. **`open_file`** (`path`, optional 1-based `line` and `column`) opens a file in an editor tab and
    puts the caret there, as choosing it in Search Everywhere does. It answers when the file is
    open, with the active file and the caret, also where a backend sends the text; a file that is
    not opened is an error with the reason. Effect `none`. The path is
    relative to the project root or absolute inside it; `..` is refused, links are followed and the
    real path must lie inside the real project root (`denied` otherwise, UISEC-15), be a regular
    file, and not be **secret-like**: anything below `.ferris-idea/`, `.git/`, `.ssh/`, `.gnupg/`,
    `.aws/`, `.docker/` or `.kube/`, `.env` and `.env.*`, `.netrc`, `.npmrc`, `.pypirc`, `.pgpass`,
    `.git-credentials`, `credentials`, `id_rsa*`/`id_ed25519*`/`id_ecdsa*`/`id_dsa*`, names with
    `secret`, and the extensions `pem`, `key`, `p12`, `pfx`, `jks`, `keystore`, `kdbx`, `gpg`,
    `asc` (`reserved`). The project's agent state is excluded so that no command can open, then
    type into, a file that holds grants or the audit log.
47. **`tool_window`** (`id` as `ToolWindow::id` writes it — `project`, `problems`, `containers`,
    `remote`, `terminal`, …; `op` `open` (default), `focus` or `close`) shows, focuses or hides the
    tool window as its activation action does; an open window that already has the focus stays
    open. It answers `shown` and `focused` afterwards. Effect `none`, except that showing the
    Terminal starts a shell: `run`.
48. **`settings`** (`page`: the page's title in kebab case — `appearance`, `keymap`, `code-style`,
    `languages-frameworks`, …) opens the Settings dialog on that page; **`close_settings`** closes
    it as Escape does (changes apply as they are made, so closing saves nothing). Effect `none`.
    The pages `ai-assistant` (this driver's switch, the MCP server, the API key) and
    `trusted-locations` are **reserved**. While Settings is open, behaviour 30a stays: every
    `ui_act` and every command except `settings`, `close_settings`, `popup` and `list` answers
    `reserved`, so a page can be looked at and photographed but not operated.
49. **`invoke`** (`action`: a keymap action id) carries out the action as the menu bar does. Only
    actions on the **allow list** are carried out: the effects of the id are declared
    (`effects_of_action`, behaviour 35a) and each is `none`, `write`, `run` or `debug`, each still
    needing its right; the id does not read the clipboard; it is not `ShowSettings`,
    `ShowProjectStructureSettings` (Settings go through behaviour 48), `RunAnything` (any command
    line), `CloseProject`, `CloseAllProjects`, `CloseOtherProjects`, `Exit` or `$Quit`; and it
    contains none of the words `Delete`, `Remove`, `Revert`, `Rollback`, `Discard`, `Reset`,
    `Drop`, `Truncate`, `Purge` (destructive), `Password`, `Credential`, `Token`, `Secret`,
    `Keychain`, `Vault`, `Login`, `Account` (credentials), `Trust`, `Permission`, `Grant`
    (permissions), `Paste`, `Settings`. Everything else answers `reserved` (or `undeclared` for an
    id without declared effects); `vcs-write`, `remote`, `ssh`, `http`, `ports`, `trust` and `quit`
    effects are never on the list.
50. **`type_text`** (`text`, 1 to 10 000 characters) commits the text through the window's input
    handler (behaviour 18) into the **focused editor** — effect `write`, and only when its file is
    one behaviour 46 would open — or into the field of an **open popup** that has the focus (Search
    Everywhere and its Go to tabs, Go to Line, the filter of the context actions) — effect `none`.
    Anywhere else (dialogs, tool windows, the terminal, secret fields) it answers `reserved` and
    types nothing. Typed text is never logged, only its length.
51. **`popup`** reads the open popup or list: its `kind` (`intentions` for the context actions of
    ⌥↩, `completion`, `search_everywhere`, `goto`), its visible items in order with `kind`,
    `label`, `detail` (file and line, type) and, for action rows, the action id, and the selected
    item. Effect `none`. **`choose`** (`index`, or the exact `label` of one item) chooses an item
    as Return on it does. Its effect depends on what choosing does: a context action or a
    completion suggestion changes the file (`write`); an action row of Search Everywhere is checked
    as `invoke` checks it (behaviour 49) and a Settings row as `settings` (behaviour 48); a file,
    class, symbol, text or endpoint row only navigates (`none`). Headings cannot be chosen; choosing
    in the Go to Line / Recent Files popup answers `invalid` (type into its field instead).
51a. **`dismiss`** closes every open popup, submenu (also one a `choose` opened), context menu,
    completion list, parameter info and quick documentation without a choice, as Escape does, and
    gives the keys back to the editor. Effect `none`. Opening another file — through `open_file` or
    in any other way — closes the context actions and the completion list of the file left behind,
    so no popup stays over a file it does not belong to. [Feedback of the F-081 comparison agent]
52. **`list`** names the tool windows (id, title, shown, effects of showing) and the Settings pages
    (id, title, reserved), whether Settings is open, the active file and the open popup's kind.
    Effect `none`.
53. **Screenshots** (lifts 25a on macOS): `ui_screenshot` of the window, of one element
    (`locator`) or of a `region` (`{x, y, w, h}` in logical window coordinates) is drawn by the
    window itself: when something changed since its last frame the window lays out and paints a new
    one — also while it is covered or in the background and macOS gives it no frames — and the
    renderer draws that frame's scene a second time into an offscreen texture and reads it back. No
    screen capture is made and the screen-recording permission is never requested. Before the image
    is encoded, the bounds of secret nodes, password inputs, editors of files outside the workspace
    and — for clients without `terminal-read` — the terminal are filled with a 2-pixel margin
    (behaviour 33). The answer has `width`, `height` (device pixels), `scale`, `masked` (filled
    areas) and the PNG as MCP image content. Where the renderer gives no read-back (Linux, Windows,
    the headless test platform) it answers `unsupported`. The read-back is a fourth change of the
    vendored gpui 0.2.2 (`Window::capture_frame`, `PlatformWindow::capture_frame`, `MetalRenderer::capture`;
    `vendor/gpui/FERRIS_IDEA.md` change 5), which delivers no input and presents nothing.
54. **Interfaces:** the MCP tool **`ui_command`** (`command` and its arguments, `window`); the
    command line `ferris-idea drive open <path> [--line n] [--column n]`, `tool-window <id>
    [open|focus|close]`, `settings <page>|close`, `invoke <action>`, `type-text <text>`, `popup`,
    `choose <index>|--label <label>`, `list`, and `screenshot <file.png> [--of <locator>]
    [--region x,y,w,h]`, which writes the PNG (mode 0600); UI scripts take `command = "…"` steps
    with the same fields (`invoke` for the action id). Every call — refused ones too — is one line
    in `.ferris-idea/agent-log.jsonl` with the command and its target (never typed text), effects,
    outcome and duration. **54a.** A command whose effect needs a right the client lacks answers
    `not_granted` naming the right at once; unlike `ui_act`, a command never asks in the window
    and never waits for that question, which a driving agent cannot answer. While the user's own input pauses external clients a command answers
    `interrupted` and does nothing (behaviour 37); a command marks the window like an action
    (behaviour 36).

55. **A window in the background:** `FERRIS_IDEA_UI_BACKGROUND=1` (environment of `ferris-idea ui`)
    starts Ferris IDEA without activating it and with its first project window minimized, so a
    comparison agent drives it with `ferris-idea drive` while the user works at the Mac; it changes
    no right, setting or check. [GEN]

55a. **Frames of a window that draws none:** macOS stops the display link of a minimized or
    fully covered window, so `ui_snapshot`, `ui_find`, `ui_act` and `ui_expect` would wait for a
    frame that never comes. On each turn of the window's MCP request loop the host draws a frame
    itself for every window whose calls wait and that has advanced none for 250 ms, and advances
    the calls on it; waiting stays tied to requests and frames, the driver has no timer of its own
    (AK-3).
55b. **(v9) No App Nap while driving (macOS):** a minimized or hidden window's process is put to
    App Nap by the system after a few idle minutes; its MCP server's calls then never reached the
    window (`status` and `screenshot` waited the client's 180 s, found 2026-11-24). While
    "Allow agents and scripts to operate the window" is on, the process holds a user-initiated
    activity that keeps it out of App Nap and still allows idle system sleep; it is given back
    when the setting is off. The PNG of a screenshot is encoded off the window's thread with fast
    compression: encoding a Retina window on it took seconds in a debug build and held up every
    other call of the window, so calls queued behind it timed out; the first frame of a window that
    drew nothing for minutes is slow too, so `ui_screenshot` waits up to 60 s (actions keep their
    10 s). [GEN: macOS process
    activities]
16b. **Pointer actions at the window level (lifts 16a):** `click`, `context_click` and `hover`
    of an external client are delivered as the toolkit's own pointer events — the pointer moves to
    the action point, then each press and release with its count and modifiers — through the
    window's own input handler in process (the hook of behaviour 20c, still called only in
    `native_click.rs`), marked as synthesised so they never count as the user's input. All checks
    of behaviours 12 and 35 apply before: the element must be annotated with its declared effects,
    and each effect's right is checked. Nothing reaches the system's event queue, the display
    server or another application (UISEC-9). `scroll` stays `unsupported`; `drag` is lifted by
    behaviour 16c (v8).
56. **Annotated tool windows:** the elements agents need for the side-by-side checks declare
    their effects. **Problems:** the scope tabs, the toolbar toggles, "Inspect Code…", the problem
    rows and "Attach to Chat" — `none`. **Containers:** the list (keys on it start, stop, restart
    and remove containers, open shells, URLs and port forwards: `run` and `ports`; a key's own
    keymap effects add to these), each row (`none`: selecting; a double click shows the logs) and
    the log pane (a read-only document). **Remote Host:** the host/path field (`ssh`: Enter
    connects or goes to the path), SSH Terminal and Start Backend (`ssh`, `run`), Hosts (`none`),
    New File, New Folder, Rename and Delete (`ssh`), and the rows (`ssh`: a double click connects,
    browses or opens). Controls added by later changes (image pull, log search, Add Host…) are
    annotated by those changes.

### Drag and drop (v8)
16c. **`drag` at the window level (lifts 16b for `drag`):** a drag of an external client goes into
    the window as the toolkit's own pointer events through the same in-process hook as 16b: the
    pointer rests on the start point, the primary button goes down there, the pointer moves to
    the end point in five steps with the button held, and the button comes up on the end point.
    The elements under each event are those of the frame drawn last, as for the user's own drag.
    Only the primary button drags; another button answers `unsupported`. **Security:** the start
    element passes the checks of behaviour 12 and 35 like a click. A drop does what the element it
    lands on declares: the `to` element, or for `offset` the topmost element under the end point.
    Its effects are those it or an element around it declares for a drop (`Semantics::drops`,
    for a row whose click only selects while a drop writes), else those of its actions; they join
    the drag's effects and each needs its right before anything is delivered. A target without
    declared effects answers `undeclared`, one reserved for the user `reserved`; nothing is
    delivered then. Drops of files from outside Ferris IDEA stay with the user.
- **AK-18** *Drag headless:* in a window of GPUI's test platform, a client drags an element that
  starts a drag onto an element that takes the drop; the drop handler runs once with the dragged
  value, the answer lists the effects of both, and the release lies on the target's centre
  (`f083_driver_tests`, `native_click` unit test of the event order).
- **AK-19 (UISEC-20)** *Drop target:* a drag onto an element declaring `vcs-write` without that right,
  onto one without declared effects, onto one reserved for the user, and an `offset` drag ending
  on an element whose effects need a missing right: `not_granted` naming the right, `undeclared`,
  `reserved`, `not_granted`; nothing delivered (`uisec::a_drop_takes_the_effects_of_the_element_it_lands_on`).

### Acceptance criteria of v7
- **AK-14** *Commands headless:* in a window of GPUI's test platform with the window's MCP server
  over HTTP, the switch on and `ui` granted, a client opens `src/main.rs` at line 2 with
  `ui_command open_file` (the active file and caret say so), opens Problems and Containers with
  `tool_window` (both answer `shown: true`), invokes `ShowIntentionActions` and reads the context
  actions with `popup` (`kind: intentions`, at least one item), and `ui_screenshot` answers
  `unsupported` on the test platform; each call is one line in the agent log.
- **AK-15** *Real window in the background (macOS):* the `ferris-idea` window started with an
  isolated settings folder and not activated, behind the frontmost application: `ferris-idea drive`
  opens a file, the Problems and Containers tool windows and the ⌥↩ list, reads the list, and
  `ferris-idea drive screenshot` writes a PNG of the window's size whose pixels are not all one
  colour.
- **AK-16** *Allow list and files:* `invoke` passes `ShowIntentionActions`, `ActivateProblemsToolWindow`
  and (with `write`) `ReformatCode`, and refuses `SafeDelete`, `$Delete`, `ChangesView.Revert`,
  `Vcs.Push`, `CheckinProject`, `$Paste`, `ShowSettings`, `RunAnything`, `Exit` and `CloseProject`;
  `open_file` refuses `../x`, an absolute path outside, a link leaving the project, `.env` and
  `.ferris-idea/agent-log.jsonl`.
- **AK-17** *Screenshot masking:* the filled areas cover every secret node, password input and,
  without `terminal-read`, the terminal, with the margin; a region is cut in device pixels.
- **AK-20** v9: an element with the effect `trust` that is no trust question (an agent's "Allow
  once") answers `reserved` naming the element, not "trusting the project"; nothing is delivered.
- **AK-21** v9: the `ferris-idea` debug window started minimized with external driving on answers
  `drive status` after five idle minutes in about 4 s (hand check 2026-11-24; before: no answer
  within 180 s), and `drive screenshot` answers instead of failing at 15 s. Open: on a heavily
  loaded Mac (load average above 300) the debug build still needed 50–70 s per screenshot after
  the idle time, spent converting the Retina frame's pixels on the window's thread; one of three
  passed the 60 s.

### Security tests of v7 (mandatory)
| ID | Test | Expected |
|---|---|---|
| UISEC-15 | **Outside the project:** `open_file` with `../`, an absolute path outside, a link to a file outside, `.env`, a file below `.ferris-idea/` | `denied` or `reserved`; nothing opens; logged |
| UISEC-16 | **Allow list:** `invoke` of destructive, credential, permission, clipboard and Settings actions; `choose` of such a row in Search Everywhere | `reserved`; nothing happens; logged |
| UISEC-17 | **Switch and right:** every command with the switch off, then on without `ui` | `unavailable`, then `not_granted` naming `ui`; nothing delivered |
| UISEC-18 | **Settings and questions:** with Settings open, every command except `settings`, `close_settings`, `popup`, `list`; `settings` of `ai-assistant` and `trusted-locations`; any command but `popup`/`list` while a drawn question is open | `reserved`; nothing delivered |
| UISEC-19 | **Typing only where it belongs:** `type_text` with the focus in a dialog, a tool window or the terminal; in an editor of a secret-like file | `reserved`; nothing typed; the log has the length only |

## Background windows, harmless controls and the database (v10)
A window-check agent found on 2026-11-24 that a window started with `FERRIS_IDEA_UI_BACKGROUND=1`
left some `ferris-idea drive` calls without an answer for the client's 180 s (opening the Database
tool window, screenshots of the whole window), and that the driver refused harmless controls as
`undeclared`: the Search Everywhere button of the main toolbar, the rows of the Database tree, and
the keys Enter and F4. Samples of the hanging process showed its main thread idle in the run loop
several minutes after the last input (the system had napped it, v9 behaviour 55b) or encoding the
PNG on the window's thread with the PNG crates unoptimised. [GEN, rule 12]

55c. **No call waits without bound:** the window's request loop wakes as soon as a call arrives,
    not only on its 100 ms turn, whose timer macOS stretches for a process in the background; the
    turn stays for calls that wait for frames (behaviour 55a). Every call is answered within its
    deadline plus 5 s. A call the window did not answer by then answers `deadline_exceeded` and says
    why: either the window's thread served no request for that long (it is busy, or the system
    suspended the process) — with how long — or it serves requests but drew no frame that completed
    the call. It never answers later, and the client never waits for its own transport timeout.
55d. **Screenshots off the window's thread:** the window's thread only draws the frame and reads
    it back (behaviour 53); filling the masked areas, cutting the element or region out and
    encoding the PNG run on a background thread, so other calls and frames of the window go on
    meanwhile. The PNG crates (`png`, `fdeflate`, `miniz_oxide`, `crc32fast`, `adler2`,
    `simd-adler32`) are built optimised in every profile, like `sha2`: a 2600 × 1802 window took
    1.3 to 2.4 s to encode with them unoptimised on a loaded Mac (minutes at a load average of
    300) and takes about 45 ms optimised, with the default compression, whose PNG is a third of
    the size of the fast setting's. The answer has `timing_ms` with `capture`, `fill_and_cut` and
    `encode`, and `ferris-idea drive screenshot` prints them.
16d. **Opening differs from clicking:** an element whose click only selects it while a double click
    opens something reserved for the user declares that (`Semantics::opens`, shown as
    `opens_reserved` by `ui_find`). A click with a count of 2 or more on it answers `reserved`
    naming the element; a single click has its declared effects. Keys that open the selection
    are decided by the element that has the focus (behaviour 35 and 56b).
56b. **The Database tool window:** reaching a database through the window — connecting, reading a
    schema that is not read yet, opening a table's data, running SQL in a console — is reserved for
    the user (`database`); agents read databases only with the MCP database tools, whose
    permissions the user grants per connection (SPEC-0012), never by reading the window. The
    refusal says so. Annotated: the panel (group "Database", `database-panel`, focused while the
    focus is in it) is reserved, so every key pressed while the focus is in it — Enter, F4 and ⌘↓
    open a table's data or connect, F5, ⇧F6, ⌘F6 and Delete copy, rename, change or remove,
    letters search rows that a later key opens — answers `reserved`; each row (tree item named by
    its label, `db-row-<label>`, selected and expanded states) has the effect `none` for a click,
    which selects it, and its opening (a double click) is reserved, except for the Tables and Views
    folders of a connection, which only show what was read; each expand arrow (`db-arrow-<label>`)
    has `none`, but expanding a node other than those folders is reserved. The toolbar buttons
    Table Data (`database-table-data`) and SQL Console (`database-console`) are reserved.
56c. **Main toolbar and keys:** the Search Everywhere button (`search-everywhere-button`) opens the
    popup as ⇧⇧ does: `none`. Jump to Source (`EditSource`, F4 and ⌘↓) opens the selection's file
    or gives the editor the focus: `none`. Enter's keymap actions are declared: `EditorEnter` and
    `EditorChooseLookupItem` (`write`), `NextTemplateVariable` (`none`), `DirDiffMenu.SynchronizeDiff`
    (`write`: synchronizing a folder comparison copies files) and `Console.Execute` (v10: `none`,
    Ferris IDEA carried out no command for it; **v11:** `debug` for `invoke`, and the debug
    console's field declares Enter itself, behaviour 56d), so Enter needs `write`. `Console.Execute.Multiline` (⌘↩), which runs the statement at
    the caret against a database or sends the request at the caret, is reserved (`database`);
    `invoke` refuses it. A view that takes F4 or Enter itself declares those keys on its element
    (behaviour 56 and 56b). **(v15)** Enter needs `write` in the editor of an open file only (behaviour
    56g).
- **AK-22** v10 *Background window (macOS):* the `ferris-idea` debug window started with
  `FERRIS_IDEA_UI_BACKGROUND=1`, external driving on and `ui` granted, left idle for five minutes:
  `drive status`, `drive tool-window database` and `drive screenshot` of the whole window answer
  within 10 s each (hand check 2026-11-24 at a load average of 45 to 95: 0.5 s, 0.5 s and 0.8 s;
  the build before took 0.6 s, 0.6 s and 2.8 to 8.8 s for the screenshot).
- **AK-23** v10 *No unbounded wait:* a call the window does not answer within its deadline plus
  5 s answers `deadline_exceeded`; when the window's loop has not turned for 2 s or more the
  message names that time, else it says that no frame completed the call (`no_answer` unit test).
- **AK-24** v10 *Screenshot timing:* a full-window screenshot of the debug build answers
  `timing_ms`; `encode` of a 2600 × 1802 window stays below 1 s on a loaded Mac (hand check
  2026-11-24: capture 235 to 241 ms, encode 73 ms, the whole call 0.8 s).
- **AK-25** v10 *Harmless controls:* a click on the Search Everywhere button, a click on a row of
  the Database tree, F4 (`EditSource`) on the window go with `ui` alone; Enter needs `write`
  (in the debug console `debug`, v11 AK-27) (fixture and `effects_of_action` tests).
- **AK-26 (UISEC-21)** v10 *The database is the user's:* a double click on a table row, any key
  while the focus is in the Database panel (Enter, F4, a letter), the Table Data and SQL Console
  buttons, an expand arrow that would connect, ⌘↩ (`Console.Execute.Multiline`) and `invoke
  Console.Execute.Multiline` answer `reserved` naming `database`, with every right granted;
  nothing is delivered.

### Security tests of v10 (mandatory)
| ID | Test | Expected |
|---|---|---|
| UISEC-21 | **No database through the window:** with every right, a double click on a table row, Enter, F4 and a letter while the focus is in the Database panel, the Table Data and SQL Console buttons, an arrow that would connect, ⌘↩ and `invoke Console.Execute.Multiline` | `reserved` naming `database`; nothing delivered; a single click on the row goes |

## Enter in the debug console (v11)
Behaviour 56c declared Enter's console action `Console.Execute` as changing nothing, because no
command of Ferris IDEA's keymap carries it out. Pressing Enter in the debug console evaluates the
line typed there in the paused program, as Evaluate Expression does; the console's field takes the
key itself. The project owner decided on 2026-11-26
(PO-STATUS, answer 3 to the report of 10:00): "`Console.Execute` ja" — Enter in the debug
console may be pressed through the UI driver, for agents only with the right `debug`.
`Console.Execute.Multiline` (⌘↩) stays reserved for the user (`database`, behaviour 56c).
[GEN, rule 12]

56d. **Enter in the debug console:** `Console.Execute` has the effect `debug`, like the other
    actions that act on a debugged program (Resume, Step Over, Evaluate Expression, Quick Evaluate
    Expression); `invoke Console.Execute` answers `not_granted` naming `debug` without that right.
    Enter in the debug console is taken by the console's field (`debug-console-input`, a text
    input named "Debug console"), which declares Enter as its own key with the effect `debug`
    (behaviour 56): a `press` of Enter while the focus is in that field answers `not_granted`
    naming `debug` without that right, whatever else is granted, and delivers nothing; with it, it
    goes. The keymap also binds Enter to `Console.Execute` wherever the focus is, but only that
    field carries it out, so the driver does not count `Console.Execute` among the effects of
    Enter's keymap actions anywhere else: Enter in the editor and in other views keeps the effects
    of its other actions (`write`, behaviour 56c) and needs no `debug` — least privilege, rule 12.
    Other keys typed into the console's field take its declared effect too (behaviour 35).
    `Console.Execute` is not reserved; `Console.Execute.Multiline` (⌘↩) stays reserved
    (`database`) wherever the focus is, the console's field included.
- **AK-27** v11 *Enter in the debug console needs `debug`, nowhere else:*
  `effects_of_action("Console.Execute")` is `debug` and `reserved_action` gives nothing for it;
  `invoke Console.Execute` answers `not_granted` naming `debug` with `ui` alone and goes with `ui`
  and `debug`; a `press` of Enter with the focus in the editor goes with `ui` and `write` and
  declares no `debug`; with the focus in the debug console's field it answers `not_granted`
  naming `debug` with `ui`, `write` and `run` and delivers nothing, and goes with `ui` and
  `debug`; ⌘↩ there stays `reserved` with every right (AK-26).

## Window check of 2026-11-26 (v12)
Release bundle of `main` @ `558aa72a1` (1.4.0), macOS 27.0.1, throwaway settings folder with
`mcp.http` and `ui.driver.external` on and the rights `ui` and `write` for a throwaway project; a
small MCP client over HTTP that reads the window's discovery file, one MCP session per call. The
two points that the window check of phase 1 left open: [GEN]

1. **Text reaches the editor through the driver (behaviour 50):** `ui_command open_file`
   (`hello.py`, line 1) answered with the caret at 1:1, `ui_command type_text` with
   `{"typed_length": 18, "into": "editor"}`; the editor showed the typed line above the old first
   line, `editor_tabs` marked the tab modified, and the file on disk was unchanged (nothing saved).
   The chip "Automated by …" named the clients while they drove.
2. **Driver sessions of closed clients (behaviour 37b):** three clients that each made one call and
   closed were listed by `ui_driver_status` right after; 80 s later the list was empty, and
   `.ferris-idea/agent-log.jsonl` had one `ui_session_ended` line per session with "no call for
   60 s". Both points hold.

## Synthetic keys and decisions of the person (v13)
SPEC-0363 behaviour 30 lets the person approve an agent's request with the keyboard (Space twice,
or Space and the system's presence check) when they switch it on in Settings. A key event then
presses a control with the effect `trust`, so the driver's keys must be told apart from the
person's in the window itself, not only in the driver's check before delivery. [SPEC-0363, rule 12]

56e. **Synthetic keys:** every key event and text the driver delivers into a window, at the window
    and at the native level, is delivered while the window's input is marked synthesised (the
    marker of behaviour 20); a view reads it while it handles the key. A control with the effect
    `trust` — and every view that lets a key press such a control — takes no synthetic key: it
    does nothing and says that keys of the driver cannot approve. Before delivery the driver
    already refuses a `press` whose keys reach a focused element with the effect `trust`
    (`reserved`, behaviour 35), also without a locator. Key events the platform marks as posted by
    a program are refused by such a control too: macOS, an event whose source state is not the
    hardware's (`kCGEventSourceStateHIDSystemState`); X11, the send-event flag; where the platform
    cannot tell (Windows window messages, Wayland), the setting that enables the keyboard path
    says so. In-process callers (window tests) are not external and keep their keys; they mark
    them synthesised when they stand for the driver.
- **AK-28** v13 *Synthetic keys never decide:* a `press` of Space or Enter by an external client
  with the focus on an element with the effect `trust` answers `reserved` with every right and
  delivers nothing, with and without a locator (unit `uidriver::tests::synthetic_keys_are_refused_on_trust`);
  in the AI Chat window, a Space delivered as synthesised on an armed Allow once does nothing
  under every keyboard setting (window test `ai_window::keyboard_approval_settings`).
- **AK-29** v17 (macOS) *A watched window closes:* the content view of a window has the class
  `GPUIContentView` from the start and still has it after the window closed, so an observer that came
  meanwhile can be removed (`crates/app/tests/touch_bar.rs`; the window is not shown). By hand,
  on a Mac with a Touch Bar: open a project from Welcome.

## Keys in dialogs and popups (v15)

The dialogs and popups of the window declare what their keys do; until v14 only some of them did, and
the keymap action of the same key answered for the others.

56f. **The control answers:** a dialog, popup or menu declares its keys with what each does: the
    effects of the control it triggers, a reservation, or that nobody knows. A `press` of an external
    client that such a dialog receives is judged by that, not by the keymap action on the key: Enter in
    Push needs `vcs-write` and `remote`, in Attach to Process `debug`, in Run… `run` and `debug`, on
    the item of a context menu what that item needs. A key the dialog does not name may do anything
    one of its named keys does, besides its keymap action. Enter and Space on a button in the dialog
    that has the focus also have that button's effects and reservation. Keys that choose a row or
    close (arrows, Home, End, Tab, Escape) are `none` where they do no more than that. A list opened
    without a word about its choices is `undeclared`. The dialog that receives a key is the one with
    the window's focus in it; a menu or name field that takes the keys wherever the focus is says so.
    A field whose Enter does more than edit says so the same way: the AI Chat's message field `http`,
    as Send, the reason for a refused request `trust`.
    Reserved (`decision`): joining a project by link, sending a comment into a shared project, and
    importing settings.
56g. **An editor's keys only in an editor:** a keymap action that writes through the editor with the
    focus (`EditorEnter`, `EditorBackSpace`, `$Delete`, …) gives a key its effect only while the focus
    is in the editor of an open file. Where a view has the focus that declares neither keys nor
    effects, such a key is `undeclared`, and so are Enter, Space, Delete and Backspace with any modifier:
    views act on them whatever is held. Other actions of the whole window keep their effects everywhere.
56h. **Each key when it goes:** the keys of one `press` are delivered one per frame. Before each, the
    driver judges it again by the window as it is then; so a dialog that opened meanwhile, also by an
    earlier key of the same call, answers for the next one. An element named as the target answers only
    while the focus is on it, in it or around it. When a later key is refused, the answer names it,
    and what came before it was delivered; the user is not asked for a missing right then, because the
    call would go once more from its first key.
    **(v23)** Whatever refuses an action when its call arrives is checked again directly before each key, click and
    text of it is delivered, in the frame in which it is delivered; the sequence ends at the first refusal, the
    answer says what was delivered. The keyboard focus never stays on a control, nor the mark of a menu on an item, that
    the client may not press itself: one reserved for the user or in need of a right the client lacks.
56i. **(v24) The person's keys act on the person's choice.** After an input or a command of an external client,
    Return, Space, Delete, Backspace and each key that the dialog, popup or panel with the focus names itself
    do nothing when (a) the client could not press that key there itself — it lacks a right, or the key is
    reserved or undeclared — and (b) what the key would act on is no longer what the person left: another
    place has the focus, the client's keys, text, clicks or actions went into this one, or another row or
    value stands there. Where that cannot be told, it counts as changed.
    - **Until the person chooses:** an arrow, Tab, Home, End, Page Up, Page Down or a click of the person;
      a key of theirs that moves the focus, such as the shortcut that opens a list; or a letter they type,
      unless a client typed into the same field. Pressing Return again is no choice. A key of a program and
      a press for a screen reader choose nothing. A click always acts at once.
      It counts where the person made it: a list, panel or field in which a client chose, or whose marks changed
      while it acted, waits until the person chooses there, also when it closes and opens again or gets the keys back
      later. Where a client moved the keys away and back, they count as moved. Other windows are not touched.
    - **What of a client counts:** keys, text and clicks; the pointer over a list that does not say which row is
      marked; an action by its name. Every key but arrows, Tab, Home, End, Page Up, Page Down, Return and Escape
      counts as writing.
    - **Said where it happens:** a line below the dialog or popup, in a panel below the marked row or the field, says in words that nothing happened
      yet, that a program chose this and how to go on; screen readers speak it. It names no client, because a client's name is its
      own word. The line goes with the person's next choice.
    - **Nothing else changes:** typing into a field and into the editor of an open file, including a plain
      Return there, is never held back; with the completion list open Return chooses from it and is judged. A key
      whose effects all the clients that acted may cause themselves passes. A question reserved
      for the person keeps its own rules (behaviours 35 and 56e), and so does a control with the effect
      `trust` on a system that does not say who sent a key.
    - **One place:** it is decided before a dialog, a popup, the keymap or a view gets the key, by the same
      judgement as a client's own `press` (56f to 56h), so a new list or panel needs nothing of its own.

    *Why one rule:* Settings (SPEC-0388 behaviour 48a), pairing (SPEC-0376 behaviour 14a) and the AI Chat
    window (SPEC-0363 behaviour 29) hold such a key until the person moves the mark, the focus or clicks. Here
    it ends the same way. Letting a second Return through was the alternative: it would be a second rule to
    learn, and pressing Return twice is what people do when a key seems lost. Those three keep their own
    state as well, since it also counts keys that other programs send through the system.

    *Sender unknown (Windows, Wayland):* a client's keys are made in the window and always known. A key
    without a known sender is thus none of a client's; it is held back like the person's and chooses like
    theirs, as in Settings and pairing. The stricter rule for what an agent proposed (45g) stays.

A new dialog cannot be left out: the window draws dialogs and popups through one function each that
takes the declared entry, a test fails for one drawn past them, and 56g refuses what remains.

## Screen readers (v14)

While the system's accessibility is in use, each finished frame's tree (behaviour 1) goes to the
toolkit as it is: role, name, description, value, state, bounds, test id and actions. A view is
described once; nothing is described for screen readers alone. Without a reader no tree is built
(behaviour 7).

- **Secrets:** a node marked secret and every password field has no value in the tree.
- **Presses:** an action asked for by the system becomes a click in the middle of the visible part.
  It is dropped when the element is gone, disabled or held back by then, or when something else
  would get the click. The click goes to the window's own input handler through `native_click.rs`,
  the one place that calls it (UISEC-9).
- **Focus:** announced is the innermost described element around the window's focus, or the row in it
  on which the arrow keys stand. This is apart from "focused" of behaviour 35: the rules for the
  driver's keys do not change.
- **Deviation from AK-13 (behaviour 45a).** AK-13 asked for the same actions on both sides. Every
  program with the system's accessibility right can ask for an action, and the system does not say
  whether a screen reader or another program asks. An action on Trust Project…, Allow once, a
  secret, a database or the clipboard would let such a program answer for the person, which
  behaviours 35 and 56e forbid. The person answers with the keyboard or the pointer.

**Who can answer by keyboard alone.** Read from the code; "tested" names what a test proves.

| Held back | Keyboard | Announced |
|---|---|---|
| Pairing and the device list; the question the toolkit draws | yes, tested | yes, tested |
| Settings › AI: Claude, MCP over HTTP | yes, tested | yes, tested |
| The other option rows only the person switches (window driving, Version Control, Dev Containers) | yes, same code | yes, same code |
| Secret fields (AI key, Claude token), the private terminal | yes | the field, by its name |
| Claude's configuration question | yes | yes |
| Database tree: open, read, expand | yes | the row |
| Settings: installing a plugin, removing the AI key | yes (Enter, Space, Escape) | no: the focus stays on the dialog |
| AI Chat: Continue, Run once, Start in a confined terminal; Agents: Add, Start in terminal | yes, tested (SPEC-0363 v1.14, AK-51, AK-52, AK-54) | yes, same code |
| AI Chat: Allow once, sign-in | **no** as delivered: the approval setting is *Pointer only*, and changing it needs a click | yes |
| Trust Project… in the safe-mode banner (own and remote project) | **no** | no |
| HTTP Client: Approve and Run | yes, tested (SPEC-0096 v10, AK-14) | yes, tested |
| Change Sets: the writing buttons and the hybrid switches | macOS, X11: yes, tested (SPEC-0340 v10, AK-21); Windows, Wayland: **no**, because they answer an agent and the system does not say who sent a key | yes, same code |
| Knowledge and Memory: Confirm, Retract, Purge, Edit, Save, Delete | macOS, X11: yes, tested (SPEC-0372 v1.12, AK-16; SPEC-0343 v10, AK-15); Windows, Wayland: **no**, because agents read what they decide and the system does not say who sent a key | yes, same code |
| The question before the text of a credential file is shown (45g) | macOS, X11: yes, tested (AK-34); Windows, Wayland: **no**, because the system does not say who sent a key | yes, tested |
| Agents: Switch to No questions (by decision, SPEC-0363 behaviour 37) | **no** | no |
| AI Chat: Dismiss error in the session switcher | **no** | no |
| Settings: Claude sign-in, sign-out and Remove Token, the chat's Sign in…, the approval setting | **no** | no |

The rows with **no** were unreachable by keyboard before v14 too. Until they have a key, a person
who cannot use a pointer cannot answer them. In particular, **a person without a pointer cannot
approve an agent's request today**: no key presses Allow once until the keyboard approval setting
is changed, and that setting itself needs a click.

**Not described yet.** A screen reader hears nothing of the views without a description, among them
the forms of New Project and Clone Repository, Search
Everywhere, Structure, Find Usages and the refactoring previews. In views that are described, an
element known only by its test id has neither role nor name.

## Known deviations from the reference
- **IMP-0382:** the reference platform's UI test tool (Remote Robot) serves an HTTP endpoint on a
  local port without authentication that executes scripts inside the IDE, addresses components by
  XPath over Swing class names, and waits by polling. Ferris IDEA's driver has no listener of its own,
  is off by default, needs the right `ui` plus the effect rights, executes no scripts inside the
  process, addresses elements by role, accessible name and test id from the accessibility tree, and
  waits on events.
- The reference has no built-in, permissioned driver for agents; Ferris IDEA offers one through MCP
  (ADR-0008).

## Open points
- **(v21) A screen reader cannot set the caret or the selection** (AccessKit's `SetTextSelection`): the toolkit hands
  over the action without its place. The arrow keys and the mouse do it.
- **(v22) Windows and Wayland, held back text without a pointer:** a person who cannot use a pointer cannot release a file
  there (45g). A weaker way needs the project owner's decision.
- **(v19) Not heard yet:** what VoiceOver, NVDA and Orca say to a spoken sentence and to a label. The tree the
  system gets is tested, the voice is not; no view describes a sentence as live before slice 16.
- **Known limit of behaviour 41, all nodes moving (2026-12-26):** the 1 ms of the tree holds for a frame in
  which the nodes stay where they are (0.46 to 0.75 ms p95 at 5 000 nodes). When every node moves,
  as in a scrolled list of that size, building takes 2.7 to 3.2 ms p95 with the driver and 5.5 to
  6.9 ms with a screen reader.
- **Known limit of behaviour 41, no consumer at 5 000 elements (2026-12-26):** typing to frame is
  unchanged within 0.1 ms in the project window (53 nodes: +0.008 ms p95). A frame of 5 000
  described elements that nobody reads takes 0.7 to 1.2 ms p95 longer than one of 5 000 undescribed
  ones (two runs under load): no tree and no description is kept (`Annotated::semantics` returns at
  once), but each call site has already built the value it passes, names included. The promise
  stays as it is and is not met at that size.
- Frame read-back for screenshots in the upstream GPUI pin (phase 3) and on Linux (Blade); macOS
  on GPUI 0.2.2 has it since v7 (behaviour 53).
- Whether GPUI 0.2.2's test platform lays out text well enough for AK-10 on macOS and Linux.
- Whether frames advance in a window that is fully occluded or on a locked screen once the driver
  requests them (behaviour 13), to be measured in phase 1. (v7: macOS stops the display link of a
  fully covered window; commands do not wait for frames and screenshots draw a frame themselves,
  but `ui_act` and `ui_expect` still wait for presented frames.) (v10: the host draws those frames
  itself on each turn of its loop, behaviour 55a, and a call that still gets none answers
  `deadline_exceeded`, behaviour 55c.)
- (v10) Enter needs `write` everywhere, because its keymap actions are read without the focus's
  context; the Project tree, where Enter only opens a file, could declare Enter as its own key with
  `none` once it is annotated.
