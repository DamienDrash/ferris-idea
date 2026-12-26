# SPEC-0383: Web client — the desktop window as far as the rendering spike carries, browser shortcuts caught, joining project rooms (M18.3)

- **Version:** 7 · **Date:** 2026-12-25 (v7: the AI agents of a self-hosted server are used from the page: the
  key for their provider, starting one, speaking with it, its questions and its end, behaviour 39, with AK-20; v6.1: behaviour 2
  names the spike's two criteria that do not hold, accepted by the Project Owner); 2026-12-23 (v6: an isolated workspace is used from the page: sharing, state, start
  and stop, terminal, runs, the light theme and narrow windows, behaviours 11b to 11e, 13a, 26a and 28 to 38, with
  AK-12 to AK-18; behaviour 26 names both themes; v5: behaviour 11a, publishing and opening one's own previews,
  with AK-11); 2026-12-22 (v4: behaviour 9c, a signed-in person takes their place in the
  room with a link on the page, with AK-10; behaviours 13, 16 and 18 say what else goes at the end,
  how an edit is numbered and what an undo waits for; v3: behaviour 9b, signing in through an
  identity provider, with AK-9; v2: behaviour 9a, signing in with a passkey, registering one
  with an enrolment code, and signing out, with AK-8; behaviour 7 names the one cookie this uses; v1:
  ROADMAP M18.3)
- **Sources:** [ADR-0028](../adr/0028-web-client-rendering.md) (hybrid rendering, proposed),
  [M18_2_RENDERING_SPIKE.md](../research/M18_2_RENDERING_SPIKE.md) (stages 1 and 2, criteria
  K1–K11), [ADR-0027](../adr/0027-ui-driver-and-semantic-tree.md) (semantic tree),
  [ADR-0019](../adr/0019-accessibility-path-for-gpui.md) (gpui 0.3.0), [ADR-0025](../adr/0025-network-security-for-remote-connections.md),
  [ADR-0009](../adr/0009-look-and-feel.md), [SPEC-0325](SPEC-0325-wss-endpoint.md) v4 (endpoint,
  tickets, served assets), [SPEC-0323](SPEC-0323-project-room.md) (rooms, roles, links, undo per
  person), [SPEC-0386](SPEC-0386-operations.md) (`container.*`), SPEC-0318 (`term.*`, `run.*`), [SPEC-0364](SPEC-0364-several-workspaces-per-process.md) (choosing the workspace),
  [REMOTE_AND_MOBILE.md](../architecture/REMOTE_AND_MOBILE.md) section M18 step 3 (`GEN`).
  UI Events `KeyboardEvent` (`key`, `code`, `isComposing`), Keyboard Lock and Fullscreen API,
  WAI-ARIA 1.2 and the APG tree pattern, Content Security Policy 3, Trusted Types, Web Storage,
  `beforeunload` (`STD`). Which chords a browser keeps for itself: general knowledge of current
  Chromium, Firefox and Safari (`GEN`). No observation of the reference: the reference has no web
  client in scope.
- **Feature matrix rows:** M18 (no reference counterpart)
- **Reuses, does not replace:** the endpoint, ticket and asset rules of SPEC-0325; the session
  protocol of ADR-0026; rooms, roles, links and per-person undo of SPEC-0323.

## Purpose

A person opens `https://<server>/` in a browser, signs in with the server's credential or with a room
link, and works in the project: the files, the open documents, the people in the room. Keys that the
IDE uses are not lost to the browser, and keys the browser keeps for itself never cost work.

## Stages and what the spike carries

1. **Two stages.** ADR-0028's hybrid has two layers: GPUI drawing the window on a canvas, and a thin
   DOM layer for text input (IME), clipboard, the ARIA mirror and menus. The DOM layer is needed by
   the hybrid and by ADR-0028's fallback (a lean TypeScript client) alike, so it comes first.
   - **Stage 1 (this version):** the client shell and the DOM layer: page, sign-in, joining a room,
     project tree, open documents, the document surface, people, shortcut layer. The document surface
     is the DOM layer's own text area, visible, so input methods, screen readers and the clipboard
     work by construction (as the spike's stage 2 showed for its hidden text area).
   - **Stage 2:** the desktop window's views (`crates/workbench`, `crates/ui`) drawn by GPUI on a
     canvas above the same DOM layer; the text area then stays as the input and ARIA surface under the
     canvas, as in the spike.
2. **What stage 2 waits for** (none of it is in this crate's hands; until then the stage-1 surface
   is the client):
   - the Project Owner's decision on Rust 1.100, which gpui 0.3.0 needs (spike report, "Decision");
   - the move of `crates/ui` and `crates/workbench` to gpui 0.3.0 (ADR-0019), since the workspace's
     gpui 0.2.2 has no browser platform and does not build for `wasm32` (spike section 2);
   - the hand tests of the spike: K2/K3 in a visible window with a real keyboard, K6–K8 input
     methods for German, Japanese and Chinese, K9/K10 VoiceOver and NVDA, K11 clipboard. A K9/K10
     failure stops stage 2 and the stage-1 client grows instead (ADR-0028's fallback).
     **Deviation (v6.1), accepted by the Project Owner on 2026-12-25 for closing the spike:** K3 is not met in
     WebKit (median 16.5 to 19.1 ms, limit 16 ms; headless, not Safari), and K10 (NVDA) has not been tested by a
     person. Both limits stay; the test of K10 is still to come and still decides.
   Stage 2 adds `'wasm-unsafe-eval'` to the policy of SPEC-0325 behaviour 10 and nothing else.

## Behaviour

### Page

3. `GET /` serves the web client; the connection check of SPEC-0325 behaviour 16 moves to
   `GET /check`. Both follow SPEC-0325 v4: every script and style sheet is compiled into the binary,
   served under `/assets/<sha-256>/<name>` and named by the page with `integrity`; the policy of
   SPEC-0325 behaviour 10 is unchanged.
4. **No HTML from strings.** The client builds the page only with `createElement`, `textContent`,
   `value` and attributes; it never uses `innerHTML`, `outerHTML`, `insertAdjacentHTML`,
   `document.write`, `eval`, `Function` or string timers, so Trusted Types never has to allow a sink.
   File names, people's names and texts from the server are always text, never markup.
5. **Only `wss` on the page's own origin**, as SPEC-0325 v4 behaviour 3.

### Signing in

6. The sign-in form has one field: the server's owner credential or a room link
   (`ferris-idea://room/<id>#<secret>`, or its secret alone), plus an optional workspace field for a
   server that serves several (behaviour 9). The field is a password field without autocomplete.
7. **No secret is kept in the browser.** The credential lives only in a local variable from the
   submit to the answer of `POST /ticket` (a room link also until `room.join` has answered); the field
   is cleared at submit. Nothing is written to `localStorage`, `sessionStorage`, IndexedDB, cookies,
   the Cache API, the URL or the history, and nothing is logged to the console. There is no
   "remember me": a reload signs out. A link is never read from the address (fragment or query),
   since an address can stay in the browser's history and sync. (rule 12, ADR-0025) **v2:** a
   sign-in with a passkey (behaviour 9a) gives the browser the session cookie of SPEC-0385 behaviour
   19, which no script can read; an owner credential or a room link never does. An enrolment code is
   treated like the credential.
8. Ticket and upgrade as SPEC-0325 v4 behaviour 11. Every refusal of the credential shows one
   sentence, the same for every reason; the page tells nothing more than the endpoint does.
9. **Workspace.** `session.hello` names no project unless the person typed one; the server then
   picks the only workspace the credential may open (SPEC-0364). A guest never needs to know the
   server's folders. When the server serves several, its refusal is shown and the person names one.
9a. **v2: Passkeys** (SPEC-0385 behaviours 11 to 15, 19, 22, 23). The sign-in page also has the
   button "Sign in with a passkey" and the form "Register a passkey" with the enrolment code (a
   password field without autocomplete, cleared at submit) and a name for the passkey. The button
   runs the sign-in ceremony and buys the ticket with the session cookie alone. A dialog the person
   cancels, a server without passkeys, too many attempts and a server that cannot record the attempt
   are each said in one sentence; every other refusal is the one sentence of behaviour 8. A person
   signed in so has the button "Sign out" beside the project's name: it ends the session on the
   server, whose closing of the connection returns the page to the sign-in form (behaviour 13).
9b. **v3: Identity providers** (SPEC-0385 behaviours 5, 6 and 52). When it opens, the page asks
   `POST /auth/status`. Each provider gets a button "Sign in with <id>", which starts the sign-in and
   leaves for the address the server answers. The callback opens the page again; as after a reload,
   a live session then buys its ticket without another step. The page reads nothing from its address.
9c. **v4: A signed-in person without a place in the room.** The server lets them do nothing but
   `room.join` (SPEC-0323 behaviour 15, SPEC-0385 behaviour 29). Instead of the project the page
   then shows a form with one field for the room link (a password field without autocomplete, cleared
   at submit), "Join" and "Sign out", and nothing of the project, its name included. The link is used
   for one `room.join` on the open connection and forgotten, as in behaviour 7; the role is what the
   server answers. A link the server refuses ends the connection: the sign-in form returns with the
   one sentence of behaviour 8, whatever the reason. A person who has their place needs no link.

### Room

10. After the hello the client asks `room.status`. With a room link it calls `room.join` with the
    link, then forgets the link. The owner credential's session joins as a member on its first call
    (SPEC-0323 behaviour 15). Without a room the owner works on the project without one.
11. The page shows the room's name, the person's own role, and the people in the room with their
    roles, kept current from `room.joined`, `room.left` and `room.presence`. A guest sees what
    SPEC-0323 v2 allows a guest to see, nothing more.
11a. **(v5) Previews.** Beside the people the page lists the ports published from the running workspace
    (SPEC-0387 behaviour 43), only for a person who may run something and only while the server has
    previews; nobody else's page asks. A port is published by its number, for the person alone. Their own
    ports have "Open" and "Remove", those of others the publisher's name and "Remove". Open asks for a
    ticket and posts it to the preview's host in the body of a form, in a new tab that has no way back to
    this page; the ticket is in no address and leaves the page at once. Why a step failed is said beside
    the list, as is a workspace that does not run. The page starts none.
11b. **(v6) Share.** The bar has the button "Share" for everyone with a place in the room, and for the owner
    credential also before there is a room. It opens a dialog like the desktop's (SPEC-0323 behaviours 37 to 42
    and 97). Its button "Close" and Escape close it and the focus returns to "Share"; while it is open, joining,
    leaving and each of its own steps read the room again. A step that failed is said in the dialog with the
    server's reason and its hint, and changes nothing on the page. A guest has no such button.
    - *No room yet.* One sentence says what a room is for, and "Start Room" calls `room.create`. It is offered only
      to a session with every right; anybody else reads who can start one and which setting it needs.
    - *People.* Everyone in the room with their role, oneself first and marked "you"; for an admin also the members
      who are not here. Someone who is no admin reads that an admin makes links and gives roles.
11c. **(v6) Links**, for an admin only; nobody else's page asks for `room.links`. The role is Viewer (default) or
    Editor, the lifetime 1 hour, 1 day (default), 7 or 30 days; there is no choice without an end and none for
    guests. "Create Link" shows the new link once in a read-only field, with what it gives and that whoever gets it
    also needs an account on this server; only "Copy" puts it on the clipboard. The secret is in that field and in
    nothing else of the page: a second link replaces it, closing the dialog and the end of the session clear it. Links
    in force are listed newest first with role, time left and "Revoke". [SPEC-0323 b39, b40]
11d. **(v6) Roles**, for an admin only. At each other member who is in the room are the buttons Viewer, Editor and
    Runner, the one that counts marked as pressed. Viewer and Editor count with the click. Runner first asks: the
    person can then start the workspace and run any command in it; only "Make Runner" calls `room.set_role`.
    "Remove" asks in the same way. The page names no reason of its own why somebody cannot become a runner, since only
    the server knows (SPEC-0385 behaviour 24); its answer is shown. [SPEC-0323 b41, b97, b98]
11e. **(v6) Nothing here is a right.** Which controls the page shows follows from the role and the rights the server
    answered. The server checks each call by itself, and no control hides a refusal.
12. **The role decides what the page offers.** A viewer or commenter gets the document read-only
    (`readonly`, `aria-readonly`); editing needs `editor` or higher. The server checks every call
    anyway; the page only avoids offering what would be refused.
13. **Leaving the room.** When the connection ends (link revoked or expired, person removed,
    server stopped), the page removes everything of the project from the DOM, says why in one
    sentence and returns to the sign-in form. **v4:** "everything" includes what only a screen reader
    is told: the live region and the name of the document surface.
13a. **(v6) Back by itself.** A changed role ends the person's connection, not their sign-in, and `runner` belongs to
    that sign-in alone (SPEC-0323 behaviours 99 and 102): a new sign-in would lose it again. After a connection
    ended, the page therefore asks `POST /auth/status`; when the sign-in still lives, it buys a ticket with it as
    after a reload, at most once in 10 seconds, and says the role it has now. Everything of behaviour 13 was removed
    before. The owner credential and a room link are not kept, so for them the form returns.

### Files and documents

14. **Project tree.** `fs.list` of the root, shown as an ARIA tree (`role="tree"`, `treeitem`,
    `aria-level`, `aria-expanded` for folders, one tab stop, arrow keys per the APG tree pattern);
    a folder is listed when it is first expanded.
15. **Open documents.** Opening a file runs `doc.open` and adds the file to a tab list
    (`role="tablist"`); the selected tab's document is in the document surface, labelled
    "Editor, <path>".
16. **Editing.** Each `input` of the surface becomes one `doc.edit` with ranges in Unicode scalars
    (not UTF-16 units), `base` the last revision the client knows, `cseq` rising over the whole
    connection (v4: a document closed and opened again goes on counting, since the server takes a
    number it has seen for the same edit sent again). One
    edit is in flight per document; typing meanwhile is composed into one pending edit, sent when
    the first is acknowledged. Other people's changes (`doc.changed`) are transformed against the
    edit in flight and the pending one, applied to the surface, and the caret and selection move with
    the text. A hash that does not match after an acknowledged edit reloads the document with
    `doc.snapshot`; unsent typing is kept as a new pending edit on top, never dropped. **v4:** while a
    document is being opened or reloaded, nothing of it is sent, and other people's changes that
    arrive before the answer are applied after it when they are newer. **v6:** an edit refused as `not_granted`
    (Git's own files, for somebody who may not run a program, SPEC-0386 behaviour 63) is not sent again: the server's
    text comes back, the page says why, and the document only shows until it is opened again. [rule 12]
17. **Saving.** Save runs `doc.save` for the selected document.
18. **Undo in a room is per person.** In a room, Undo and Redo run `room.undo` and `room.redo`
    (SPEC-0323), never the browser's own undo of the text area, which would take back other people's
    changes. **v4:** the typing before them is sent first, so an undo right after typing takes
    back all of it. Outside a room the text area's own undo stays, and its result
    is sent like typing.
19. **Unsent work.** While an edit is in flight or pending, `beforeunload` asks the browser to
    confirm leaving the page.

### Shortcuts

20. **One table.** The client's chords come from one table in `crates/web` (action, chord on macOS,
    chord elsewhere), filled into the page at start as a JSON data block. Each chord has a class:
    - `caught`: the browser lets a page take it; a capture-phase `keydown` listener calls the
      action and prevents the browser's default (`Mod+S` saving the page, `Mod+F` the browser's find,
      `Mod+1` switching tabs, `Alt+Left` going back);
    - `browser`: the browser keeps it outside fullscreen (`Mod+W`, `Mod+T`, `Mod+N`, `Mod+Shift+N`,
      `Mod+Shift+T`, `Mod+Shift+W`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, `Ctrl+PageUp`, `Ctrl+PageDown`, and
      on macOS `Cmd+Shift+[`, `Cmd+Shift+]`, `Cmd+Alt+Left`, `Cmd+Alt+Right`); in fullscreen with the
      Keyboard Lock API, where the browser offers it, these are caught too;
    - `system`: the operating system keeps it (`Cmd+Q`, `Cmd+Tab`, `Cmd+H`, `Cmd+M`, `Cmd+Space`,
      `Alt+Tab`, `Alt+F4`, `Ctrl+Alt+Delete`); never caught.
21. **Every action stays reachable.** An action whose chord is `browser` or `system` on a platform
    has an alternative chord there that is `caught`, shown next to the action wherever its chord is
    shown. Alternatives avoid `Alt`/`Option` with a letter on macOS, which types characters there
    (`Option+Shift+W` is „ on a German layout).
22. **Fullscreen.** A command enters fullscreen and asks for Keyboard Lock; while it holds,
    `browser` chords go to the client. Leaving fullscreen (holding Escape, as the browser says)
    releases it. Without Keyboard Lock (Firefox, Safari) the alternatives of behaviour 21 apply.
23. **Text input is never taken.** A `keydown` during a composition (`isComposing`, or key code
    229), and any key without `Ctrl`, `Cmd` or `Alt` other than function keys, goes to the text area
    unchanged, so dead keys, AltGr characters and input methods work (spike K6–K8). On Windows and
    Linux `Ctrl+Alt` is AltGr and is never matched as a chord.
24. **Stage-1 actions.** Save, Undo, Redo, Go to File (focuses the file filter of the tree), Project
    (focuses the tree), Editor (focuses the document), Close Editor, Next Editor, Previous Editor,
    Fullscreen. Only actions the client performs are in the table.

### Accessibility and look

25. Landmarks for the tree, the editor and the people list; every control has a name; a polite live
    region announces joining, people coming and going, saving and errors; everything works with the
    keyboard alone, with a visible focus. (ADR-0019, K9/K10 for stage 2)
26. Colours, font and spacing follow the desktop's dark theme tokens (ADR-0009), served as a style
    sheet under its hash. **v6:** and those of its light theme when the browser asks for light
    (`prefers-color-scheme`). Text has a contrast of at least 4.5:1 in both.
26a. **(v6) Narrow windows.** Below 700 points the page is one column: bar, project, editor, tool
    windows, people. An open project fills the window exactly and the page does not scroll as a whole: project and people
    are low and scroll in themselves, the editor takes the rest. Nothing is wider than the window; a wide document or terminal scrolls in its own area.

### The workspace (v6)

28. **Where.** Behaviours 29 to 38 hold on a server that answers `container.status` (SPEC-0386 behaviour 52). On any
    other server the page shows none of it. A guest never sees it, and their page does not ask.
29. **State.** The bar says in words how the workspace is: "Workspace stopped", "starting: <step>", "running", "stopping"
    or "failed". A click on it opens the tool window "Workspace" with the rest: until when it runs and why it ends then;
    for a person with `run` also the reason of a stop or failure, image, runtime, size, who started it, what it may
    reach, what it used this month. All of it follows `container.changed` without a reload. Text of the server is
    shown as text.
30. **Why it cannot start.** Someone without `run` reads that starting needs the role Runner, which an admin of the room
    gives, and a sign-in with a passkey; there is no button. Whether a person may run something is what the room says
    (`commands` of `room.status`), not their role alone: an admin who has not allowed commands on this device
    (SPEC-0323 behaviour 104) reads that instead, and behaviours 31, 34 and 37 offer them nothing. For a person with `run` the page asks `container.plan`
    (SPEC-0386 behaviour 52a) while nothing runs and shows its reason in plain words, with the setting that changes it.
31. **Start and stop.** "Start" stands beside what differs from the last start, part by part ("The image changed",
    "The command postCreateCommand is new"), or that nothing does. It calls `container.start` once. "Stop" first says
    what ends: the programs, their output and what was installed outside the project; files and unsaved text stay
    (SPEC-0386 behaviour 69a). Only the second button "Stop Workspace" calls `container.stop`.
32. **Ends in plain words.** Each `notice` is a line in the tool window and, once, in the live region: that the
    workspace ends at a time because nobody used it or because its longest runtime is over, or that a budget is used to
    80 %. After an end by itself the line says what happened, what was kept and what helps: input for idle, room on the
    disk, the administrator's budget setting.
33. **The page starts nothing by itself.** While no workspace runs, terminal and run say so and lead to "Start". They call
    nothing that would start one, so a start is always the person's own click.

### Terminal (v6)

34. **Terminal.** For a person with `run` while a workspace runs: "New Terminal" opens `term.open` with the size of the
    area, each in a tab with a close button. The size follows the area (`term.resize`). Every tab ends with its
    program, the workspace or the session, and then says so.
35. **What a program writes is data.** The page keeps a screen of cells and draws it as text nodes; sequences change
    cells, colours, the cursor and the modes of input, nothing else. Links (OSC 8), titles, clipboard (OSC 52), images
    and requests to open anything are read and dropped; no address in the output becomes a link. The screen answers only
    reports of state and cursor. At most 1000 lines go back. The page gives credit as it draws, so a flood waits in the
    workspace (ADR-0026 §9). [rule 12]
36. **Keys.** The terminal takes keys like the desktop's; text of an input method and pasted text go in as UTF-8, a paste
    in brackets when the program asked for it. Tab belongs to the program. **Leaving by keyboard:** the caught chord
    of "Editor" for terminals (`Ctrl+Shift+E`), named beside the tabs; Escape goes to the program. A screen
    reader reads the lines of the screen in a region of its own and hears new output politely, at most once a second.
    Nobody is held there on the way through the page: Tab passes the field that takes the keys. A terminal is entered
    with its button in the tabs, with "Terminal" or "New Terminal", or with a click, and one that ended keeps no key.

### Runs (v6)

37. **Run.** For a person with `run` while a workspace runs, the tool window "Run" lists `run.configs` with their
    problems; "Run" starts one with `run.start`, "Stop" ends it, and one that ended can be run again. Output and error
    output are drawn like behaviour 35 without a screen: text and colours. The end says the exit code or the reason.
    At most 1 MiB of a run stays on the page, and the page says when the beginning is gone.

### Agents (v7)

39. **Agents.** For a person with `run` and `agents` on a server that starts workspaces, the tool window "Agents" says how AI
    is set there (off, own key, the organisation's key; `ai.status`). SPEC-0386 behaviours 67 to 68i hold in the server,
    whatever the page shows.
    - *Key.* With `own_key` each allowed provider has a field of the kind password, or says that the key is there with
      "Take Back" (`ai.key`). The field is emptied before the key is sent, and the page keeps it nowhere, also when the server
      refuses it.
    - *Start.* While the workspace runs, the window lists the agents the server's operator defined (`agent_host_list`). One click
      starts one (`agent_host_start`), and a second click before the answer starts none. Without a workspace it leads to "Start"
      as behaviour 33 says; a refusal is shown in the server's words.
    - *Speaking.* Each started agent has a tab with what it said and did, read once a second while one runs
      (`agent_host_read`). "Send" and `Ctrl+Enter` or `⌘Enter` send the message (`agent_host_prompt`); Enter alone is a new line.
      A message that did not go stays in the field. At most 2000 entries stay on the page, and the page says when the
      beginning is gone.
    - *Questions.* The oldest question is shown with its command and changes, "Allow Once" and "Refuse" (`agent.answer`,
      SPEC-0386 behaviour 67a). One that is not known in full can only be refused. An answer counts for the question that was
      shown; a new look takes the focus from no button.
    - *End.* "Stop" ends it, and so does closing its tab. The page says why an agent ended, in the server's words when the server
      ended it, and on which branch its work stays. The page has no list of agents that another page of the person started;
      they end with that page's session.
    - What an agent writes is text and never markup or a link (behaviour 35). [rule 12]

### Debugger (v6)

38. **Not in this version, and why.** The protocol carries the debugger's messages (`dap.plan`, `dap.start`), but no answer
    tells the page the project's folder in the workspace, which each breakpoint and frame names. SPEC-0386 behaviour
    52 (v3.17) adds it as `folder`. The page's debugger is a slice of its own with its own criteria; until then
    the page has no debug control and the guide says so.

### Tool

27. `web_endpoint_check` (SPEC-0325 behaviour 17) also reports the client the endpoint serves:
    whether `/` is the web client, the paths of its scripts and style sheets, whether each matches
    its `integrity` value, and the shortcut table with each chord's class, so an agent can tell a
    person which keys work in which browser mode (ADR-0008). It sends no credential.

## Acceptance criteria

- **AK-1** (3, 5, 26) `/` serves the client page whose script and style sheet are named under their
  SHA-256 with matching `integrity`; `/check` serves the check page; both scripts build only `wss://`
  URLs on the page's origin.
- **AK-2** (4, 7) The client's script contains no storage API (`localStorage`, `sessionStorage`,
  `indexedDB`, `document.cookie`, `caches`), no HTML sink and no `eval`/`Function`, no `console` call,
  and does not read `location.hash` or `location.search`.
- **AK-3** (20, 21, 23) The table: no chord twice on a platform, every `browser` and `system` chord
  classified as such, every action with a `caught` chord on each platform, no macOS alternative
  with `Alt` plus a letter, no chord with `Ctrl+Alt` on other platforms; the page's JSON block equals
  the table.
- **AK-4** (9, 10, 12) Over the real endpoint, as the page does it: a guest with a room link buys a
  ticket, says hello without a project, joins with the link, lists the tree and opens a file, and is
  refused `doc.edit`; the owner says hello without a project and edits.
- **AK-5** (16) The client's text operations (diff, transform, compose, applied in Unicode scalars)
  agree with the backend's on random documents including non-BMP characters.
- **AK-6** (27) `web_endpoint_check` against the real endpoint reports the client, its assets
  matching their integrity, and the table.
- **AK-7** (6–25, hand or agent run) In a real browser against `ferris-idea serve --wss`: sign in
  with a link, join, see the tree, open, type with another member's changes arriving, `Mod+S` saves
  without the browser's dialog, `Mod+Z` undoes only one's own change, a revoked link returns to
  sign-in with nothing of the project left.
- **AK-8** (v2: 7, 9a) The client's own script, run against a stand-in for the browser: registering
  sends the code once and clears its field, passes the options' bytes to the authenticator and its
  answer back in base64url; signing in with a passkey asks for the ticket with an empty body and the
  browser's own cookie; a server without passkeys is named as such.
- **AK-9** (v3: 9b) The script shows one button per provider, leaves for the address the server
  answers, says when the provider cannot be used, and enters at once with a live session.
- **AK-10** (v4: 9c, 13, 16, 18) The client's own script, run against a stand-in for the browser: a
  signed-in person without a place is asked for a link, which is sent once in `room.join` and leaves
  its field; a refused one ends the connection and returns to the sign-in form with the one sentence;
  the end of the session leaves no text of the project in the live region or the document's name; a
  document closed and opened again numbers its edits on; an undo is sent after the typing before it.
- **AK-11** (v5: 11a) The client's own script, run against a stand-in for the browser: an editor's page
  does not ask for previews; a published port is listed with its own buttons, "Open" sends the ticket once
  in a form's body to the preview's host in a new tab without an opener and keeps nothing of it, "Remove"
  takes a port back, a stopped workspace is named, and the end of the session leaves no port on the page.
- **AK-12** (v6: 26, 26a) Unit: every pair of text and ground in the style sheet reaches 4.5:1 in both themes. In a real
  browser at 390 points the page is no wider than the window.
- **AK-13** (v6: 11b to 11e) The client's own script, run against a stand-in for the browser: without every right there
  is no "Start Room"; an editor's page never asks for `room.links`; a link is shown once, is on the clipboard only after
  "Copy" and is gone after closing; Runner and Remove call nothing before the second button; a refusal shows the
  server's reason and hint. In a real browser and with the real server: the owner starts a room, makes a link, a person
  joins with it, the owner withdraws it and it admits nobody.
- **AK-14** (v6: 13a) In a real browser with the real server: a person signed in with a passkey is made a runner, comes
  back without a step of their own and is a runner; lowered to viewer they come back as a viewer; signed out, removed
  passkey: the form.
- **AK-15** (v6: 28 to 33) Stand-in: each state, notice and difference in words; a viewer's page has no start button and
  asks no plan; start and stop call once; a server without workspaces shows none of it. With the real server and the
  test engine: the state follows a start and a stop by another person.
- **AK-16** (v6: 34 to 36) Unit: the screen against recorded sequences (cursor, erasing, scroll region, alternate
  screen, colours, wide characters) and against hostile ones (OSC 8, 52, titles, a sequence without an end, cells far
  outside): the page holds text only and stays within its limits. In a real browser: type, resize, Tab, leave by
  keyboard, output with markup shown as text.
- **AK-17** (v6: 37) Stand-in: configurations, one start for one click, both outputs, stop, exit code, the limit of 1 MiB.
- **AK-18** (v6, live, with SPEC-0386 AK-31) On a real engine in a throwaway VM and a real browser, following
  `docs/SELF_HOSTING.md`: sign in with a passkey, room, link, runner, start, terminal, run, stop, once with the mouse
  alone and once with the keyboard alone.
- **AK-19** (v6: 11e, 16, 30, 33, 37) Stand-in: while a workspace runs, the page of an editor offers nothing that starts,
  stops, runs or commits and calls nothing of the kind; the page knows no method outside the families it is checked for.
  An edit refused as `not_granted` is sent once, and the document shows the server's text and takes no more typing.

- **AK-20** (v7: 39) Stand-in: a key is handed over once and leaves the page, one click starts one agent, its words are text,
  a message goes with the button and with the keys and stays when it is refused, a question is answered as it is shown and an
  incomplete one only refused, each end says why, and without the rights, a workspace or AI the page offers and calls
  nothing of the kind.

## Order of implementation (v6)

Each line is a pull request below 400 changed lines that lands alone.

1. This specification.
2. Light theme and narrow windows (AK-12).
3. Share: room, links, roles, and the way back after a changed role (AK-13, AK-14).
4. `serve`: `container.plan` and `folder` (SPEC-0386 AK-34).
5. State, start and stop on the page (AK-15).
6. Streams on the page's connection and the screen of the terminal, with its unit tests (AK-16).
7. The tool window "Terminal" (AK-16 in the browser).
8. The tool window "Run" (AK-17).
9. The live run and the guide (AK-18).
10. (v7) The tool window "Agents" (AK-20).
10. The debugger, after a version of this specification for it (behaviour 38).

## Out of scope

Stage 2 (behaviour 2); comments and history in the browser; links for guests from the browser; terminals and runs shared
with others and those of a server without workspaces; the debugger (behaviour 38); search across files; syntax highlighting
and diagnostics (from the backend, a later version); mobile browsers' on-screen keyboards beyond the
text area's own behaviour.

## Known deviations from the reference

None: the reference has no web client in scope. Compared with browser IDEs on the market: no
credential kept in the browser and no link read from the address (behaviour 7), and an alternative
chord for every key the browser keeps (behaviour 21) instead of losing the action.
