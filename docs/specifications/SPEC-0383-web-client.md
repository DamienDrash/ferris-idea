# SPEC-0383: Web client — the desktop window as far as the rendering spike carries, browser shortcuts caught, joining project rooms (M18.3)

- **Version:** 3 · **Date:** 2026-12-21 (v3: behaviour 9b, signing in through an identity provider, with
  AK-9; v2: behaviour 9a, signing in with a passkey, registering one
  with an enrolment code, and signing out, with AK-8; behaviour 7 names the one cookie this uses; v1:
  ROADMAP M18.3)
- **Sources:** [ADR-0028](../adr/0028-web-client-rendering.md) (hybrid rendering, proposed),
  [M18_2_RENDERING_SPIKE.md](../research/M18_2_RENDERING_SPIKE.md) (stages 1 and 2, criteria
  K1–K11), [ADR-0027](../adr/0027-ui-driver-and-semantic-tree.md) (semantic tree),
  [ADR-0019](../adr/0019-accessibility-path-for-gpui.md) (gpui 0.3.0), [ADR-0025](../adr/0025-network-security-for-remote-connections.md),
  [ADR-0009](../adr/0009-look-and-feel.md), [SPEC-0325](SPEC-0325-wss-endpoint.md) v4 (endpoint,
  tickets, served assets), [SPEC-0323](SPEC-0323-project-room.md) (rooms, roles, links, undo per
  person), [SPEC-0364](SPEC-0364-several-workspaces-per-process.md) (choosing the workspace),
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

### Room

10. After the hello the client asks `room.status`. With a room link it calls `room.join` with the
    link, then forgets the link. The owner credential's session joins as a member on its first call
    (SPEC-0323 behaviour 15). Without a room the owner works on the project without one.
11. The page shows the room's name, the person's own role, and the people in the room with their
    roles, kept current from `room.joined`, `room.left` and `room.presence`. A guest sees what
    SPEC-0323 v2 allows a guest to see, nothing more.
12. **The role decides what the page offers.** A viewer or commenter gets the document read-only
    (`readonly`, `aria-readonly`); editing needs `editor` or higher. The server checks every call
    anyway; the page only avoids offering what would be refused.
13. **Leaving the room.** When the connection ends (link revoked or expired, person removed,
    server stopped), the page removes everything of the project from the DOM, says why in one
    sentence and returns to the sign-in form.

### Files and documents

14. **Project tree.** `fs.list` of the root, shown as an ARIA tree (`role="tree"`, `treeitem`,
    `aria-level`, `aria-expanded` for folders, one tab stop, arrow keys per the APG tree pattern);
    a folder is listed when it is first expanded.
15. **Open documents.** Opening a file runs `doc.open` and adds the file to a tab list
    (`role="tablist"`); the selected tab's document is in the document surface, labelled
    "Editor, <path>".
16. **Editing.** Each `input` of the surface becomes one `doc.edit` with ranges in Unicode scalars
    (not UTF-16 units), `base` the last revision the client knows, `cseq` rising per document. One
    edit is in flight per document; typing meanwhile is composed into one pending edit, sent when
    the first is acknowledged. Other people's changes (`doc.changed`) are transformed against the
    edit in flight and the pending one, applied to the surface, and the caret and selection move with
    the text. A hash that does not match after an acknowledged edit reloads the document with
    `doc.snapshot`; unsent typing is kept as a new pending edit on top, never dropped.
17. **Saving.** Save runs `doc.save` for the selected document.
18. **Undo in a room is per person.** In a room, Undo and Redo run `room.undo` and `room.redo`
    (SPEC-0323), never the browser's own undo of the text area, which would take back other people's
    changes. Outside a room the text area's own undo stays, and its result is sent like typing.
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
    sheet under its hash.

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

## Out of scope

Stage 2 (behaviour 2); sharing, roles and links from the browser (the desktop's Share dialog does
it); comments, history, runs and terminals in the browser; search across files; syntax highlighting
and diagnostics (from the backend, a later version); `organisation` links of
signed-in people (SPEC-0385 behaviour 26), which still need the owner credential in a browser; mobile browsers' on-screen keyboards beyond the
text area's own behaviour.

## Known deviations from the reference

None: the reference has no web client in scope. Compared with browser IDEs on the market: no
credential kept in the browser and no link read from the address (behaviour 7), and an alternative
chord for every key the browser keeps (behaviour 21) instead of losing the action.
