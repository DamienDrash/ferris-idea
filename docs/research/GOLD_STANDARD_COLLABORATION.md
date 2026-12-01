# Gold standard: working together in one project (F-089)

**As of:** 2026-11-25 · **Feature matrix row:** F-089 · **Specification:** [SPEC-0323](../specifications/SPEC-0323-project-room.md) · **Plan:** [REMOTE_AND_MOBILE.md](../architecture/REMOTE_AND_MOBILE.md)

## Why this document exists

The parity stages measure Ferris IDEA against the reference IDE. Stage 4 means "checked against the
reference: equal or better". For F-089 that check is not possible: the reference no longer offers its
collaboration feature. Code With Me is no longer bundled, and the vendor names 2026.1 as the last IDE
version it supports ([IntelliJ IDEA help: Code With Me](https://www.jetbrains.com/help/idea/code-with-me.html);
OBS-0099 part 3). Visual Studio Live Share is in maintenance mode, with "no new features planned"
([Live Share maintenance mode](https://learn.microsoft.com/en-us/visualstudio/liveshare/maintenance-mode)).

The decision for F-089 is therefore: **it stays at stage 3, marked "not comparable: the reference
2026.2 no longer has Code With Me".** We do not rate a row higher without evidence. Instead of the
reference, this document is the measure. It lists what a best-in-class shared session in an IDE does,
taken from public documentation of the products that set the bar and from published research. Each
row says what we have, with evidence, or names the gap. The gaps are ordered by value at the end.

Sources are public pages only, read on 2026-11-25. Facts are in our own words; quotes are short and
marked. Where a page did not say something, the row says so.

## The products and papers used

| Short name | What it is | Main source |
|---|---|---|
| Code With Me | the reference's collaboration plugin, last documented for 2025.3 | [Code With Me help 2025.3](https://www.jetbrains.com/help/idea/2025.3/code-with-me.html), [security FAQ](https://www.jetbrains.com/help/idea/2025.3/faq-about-code-with-me-security.html) |
| Live Share | Microsoft's shared session for VS Code and Visual Studio | [Security](https://learn.microsoft.com/en-us/visualstudio/liveshare/reference/security), [Co-edit, follow, focus](https://learn.microsoft.com/en-us/visualstudio/liveshare/use/coedit-follow-focus-visual-studio-code), [Accessibility](https://learn.microsoft.com/en-us/visualstudio/liveshare/use/enable-accessibility-features-visual-studio-code) |
| Zed | an editor built for collaboration | [Collaboration overview](https://zed.dev/docs/collaboration/overview), [Channels](https://zed.dev/docs/collaboration/channels), [How CRDTs work in Zed](https://zed.dev/blog/crdts), [FAQ](https://zed.dev/faq) |
| Google Docs | centralised operational transformation | [What's different about the new Google Docs](https://drive.googleblog.com/2010/09/whats-different-about-new-google-docs_22.html) |
| Figma | server-authoritative multiplayer | [How Figma's multiplayer technology works](https://www.figma.com/blog/how-figmas-multiplayer-technology-works/) |
| Research | OT, CRDTs, local-first, latency | [Jupiter, UIST 1995](https://uist.acm.org/uist1995/abstracts/Nichols.html), [Interleaving anomalies](https://martin.kleppmann.com/2019/03/25/papoc-interleaving-anomalies.html), [Fugue](https://arxiv.org/abs/2305.00583), [Local-first software](https://www.inkandswitch.com/essay/local-first/), [Slow software](https://www.inkandswitch.com/slow-software/), [Response time limits](https://www.nngroup.com/articles/response-times-3-important-limits/) |

## The capabilities

Each row has three parts:

- **Best in class:** what the best product does;
- **Ferris IDEA:** what we have, with evidence;
- **State:** `done`, `partly` or `gap`.

"Window test" means a test that drives a real project window (`crates/workbench/tests/it/`).

### 1. Presence

- **Best in class:** every participant's cursor and selection in their colour, a name flag on activity
  (Live Share), avatars in a panel (Zed).
- **Ferris IDEA:** avatars with initials, colour, role and an away mark in the main toolbar; others'
  carets and selections in the editor with a fading name. Presence updates have a fixed shape and a
  rate limit, and a guest sees no identifying names (SPEC-0323 behaviours 21, 21a, 30–36). Evidence:
  window test `room_window`, AK-15 to AK-20.
- **State:** done.

### 2. Following

- **Best in class:** click an avatar to follow, and your own movement or edit ends it (Zed: "simply
  move your mouse or make an edit"). "Make everyone follow you" exists in Code With Me and as
  "focus participants" in Live Share. Zed cannot follow into terminals.
- **Ferris IDEA:** click an avatar to follow, and your own move ends it; MCP `room_follow`. Evidence:
  AK-19, window test `room_window`. We have no "everyone follow me", and no following into a run or
  terminal tab.
- **State:** partly. Gaps G3 and G9.

### 3. Editing together without conflicts

- **Best in class:** one ordering authority with transformation (Google Docs, after Jupiter) or
  CRDTs (Zed). Your own edits apply at once, and concurrent inserts never interleave character by
  character (Fugue). Figma rejected OT as too complex for its case and uses a server-authoritative,
  CRDT-inspired model.
- **Ferris IDEA:** one ordering authority on the server for typing, refactorings, file operations,
  agents and changes from disk, with no conflict dialog. An edit made against an older revision is
  transformed past newer ones (behaviours 1–7, 67). Evidence: AK-1 to AK-4, window test
  `room_coedit_window` (two people typing in one file).
- **State:** done.

### 4. Undo per person

- **Best in class:** each person undoes only their own operations (Zed: "we currently only allow
  users to undo their own operations"). Undo then redo leaves the document unchanged (Figma). Yjs
  tracks only local changes by default.
- **Ferris IDEA:** room undo and redo per person, with the inverse transformed over later work
  (behaviours 8–9). In the window, ⌘Z takes back only one's own typing. Evidence: AK-5, AK-41,
  `room_coedit_window`.
- **State:** done.

### 5. Shared terminal

- **Best in class:** only the host shares a terminal, and chooses read-only or read/write. Live Share
  advises read/write only when needed, and VS Code shares read-only by default. In Code With Me,
  "Any permissions other than Full access will disable the terminal for a guest".
- **Ferris IDEA:** the host terminal belongs to the person who opened it. SPEC-0323 v11 (in review)
  adds sharing by its owner only, off by default:
  - members watch read-only;
  - typing needs the owner's `write` mode and the `runner` role, checked at every chunk;
  - `off` closes every watcher at once;
  - guests see nothing;
  - a slow watcher never slows the owner.

  Evidence: AK-43, AK-44, `crates/host/tests/it/room_share.rs`.
- **State:** partly: the backend is done, the window part is open. Gap G1.

### 6. Shared run, debug and servers

- **Best in class:** the host's debug session is shared (Live Share co-debugging, where read-only
  guests may inspect but not step), and so are servers and ports. Code With Me needs full access for
  run and debug.
- **Ferris IDEA:** runs, debug adapters and forwarded ports exist per session (SPEC-0318). SPEC-0323
  v11 (in review) adds:
  - every room member sees the others' runs and watches their output read-only;
  - stopping someone else's run needs `runner` and is audited;
  - members hear `room.run` and `room.term`;
  - MCP `room_runs`.

  Evidence: AK-42, AK-45. A shared debug session and others' forwarded ports are still missing.
- **State:** partly. Gaps G1 and G6.

### 7. Voice, video and chat

- **Best in class:** Code With Me has chat, voice, video and screen sharing, and keeps no recordings
  after the session. Zed has channel voice, muted on join if chosen, and shared channel notes.
- **Ferris IDEA:** comments on a document position with threads, replies and resolve (behaviours
  53–60, `room_comments_window`). There is no chat and no audio or video. Audio and video stay out of
  scope (SPEC-0323 "Out of scope"): the user's own call tool does that better, and we avoid a
  vendor relay.
- **State:** gap for chat (G7); not planned for audio and video.

### 8. Permissions and roles

- **Best in class:** Code With Me has read-only (the default), edit, full and custom levels, which the
  host changes per guest at any time. Live Share can hide or exclude files, and guests run no
  commands unless allowed. Zed guests are read-only until the host grants write.
- **Ferris IDEA:**
  - five roles (viewer, commenter, editor, runner, admin), each mapped to fixed session rights and
    enforced on the server;
  - a role never exceeds the channel's rights;
  - removal and a role change act within one second;
  - the last admin cannot be removed (behaviours 12–16).

  Evidence: AK-7, AK-8, AK-22 to AK-24. Hiding files from a room is missing.
- **State:** done for roles; gap G8 for hidden files.

### 9. Invitation links: expiry and revocation

- **Best in class:** a link works for one session only and ends with it (Live Share: "only valid for
  the duration of a single collaboration session"; Code With Me likewise). Neither documents an
  expiry time.
- **Ferris IDEA:**
  - a 256-bit secret, stored only as a hash;
  - links from the Share dialog always expire (at most 30 days);
  - anonymous links are read-only and expire (24 hours by default, 7 days at most);
  - revocation acts within one second;
  - a link carries the host key's fingerprint and is checked against `known_hosts` before connecting.

  Evidence: AK-9, AK-23, AK-26 to AK-30; IMP-0507, IMP-0509.
- **State:** done; better than the products above.

### 10. Honest encryption

- **Best in class:** Live Share runs everything over SSH, end to end even through its relay. Code With
  Me claims end-to-end TLS but is "secure only when" both sides compare a security code, and sends
  some metadata unencrypted. Zed makes no end-to-end claim and proxies traffic through its servers.
  Local-first ideal 6 asks for end-to-end encryption by default.
- **Ferris IDEA:**
  - the room lives on the user's own server;
  - every path is encrypted and authenticated (SSH with post-quantum key exchange, or the paired
    Noise channel with ML-KEM);
  - there is no vendor relay;
  - the product says plainly that the server sees plain text, so the room is not end to end against
    the server (behaviour 27; IMP-0391).

  Encryption at rest with the customer's key is open (M18.6).
- **State:** done for honesty and transport; gap G10 for encryption at rest.

### 11. Offline and reconnect

- **Best in class:** Figma reapplies offline edits on reconnect. Local-first says "The network is
  optional". Zed rejoins a call within 30 s.
- **Ferris IDEA:**
  - pending edits survive a dropped connection and are sent after resuming, with no dialog;
  - a participant is shown as away for up to 60 s;
  - `room.since` catches up on what was missed (behaviours 10–11);
  - terminals and runs keep 1 MiB of output for reattaching (SPEC-0318).

  Evidence: AK-6. Long offline work (hours, on a train) depends on the window keeping its replica and
  is not tested.
- **State:** done for short breaks; gap G5 for long offline work.

### 12. Latency

- **Best in class:** local edits apply at once, and others' edits arrive fast enough to feel shared. As
  guidance, 0.1 s feels instantaneous (Nielsen), and typing latency is likely noticeable "below
  ~100ms for many users" (Ink & Switch). Code With Me limits active typing to five people at once.
- **Ferris IDEA:** one's own typing is local first (SPEC-0317). There is no measured budget for how
  fast another person's keystroke appears.
- **State:** gap G2.

### 13. Audit

- **Best in class:** Code With Me keeps local logs only. Live Share stores no session content. Neither
  documents an audit of who did what.
- **Ferris IDEA:**
  - every call that changes or runs something is written to an owner-only audit log with the person
    and its outcome, never content;
  - the room's journal is a shared history with author and time for 30 days, with diff and restore
    (behaviours 24–28, 61–66);
  - stopping another person's run is audited (v11).

  Evidence: AK-11, AK-36 to AK-40, AK-42.
- **State:** done; better than the products above.

### 14. Agents as participants

- **Best in class:** Zed lets you follow its agent and review each change hunk. No product documents
  an agent as a member of a shared session with its own name and role.
- **Ferris IDEA:**
  - an agent joins under its own name, for the person it acts for;
  - its role is capped below that person's, and never admin;
  - a named version is recorded before it joins;
  - its edits carry its name (behaviour 23);
  - MCP tools `room_*` work through the project's session with exactly its role.

  Evidence: AK-10, AK-13, AK-21, AK-35, AK-40, AK-45.
- **State:** done; better than the products above.

### 15. Accessibility

- **Best in class:** Live Share announces joins and leaves. It plays sounds and spoken notes for
  edits on or near your line, with volume by distance, gives cues while following, and tethers the
  cursor for screen readers.
- **Ferris IDEA:** the window has an accessibility tree (M6.16, SPEC-0281). Nothing in the room is
  announced: joins, leaves, others' edits near the caret, and following are silent for a screen
  reader user.
- **State:** gap G4.

### 16. Joining without friction

- **Best in class:**
  - Live Share and Zed join from a link or a channel within the editor;
  - Code With Me asks the host to approve each guest;
  - Live Share notifies the host and can require approval.
- **Ferris IDEA:**
  - joining by link from the window over SSH, with a host key check (AK-29);
  - no present host and no approval click (IMP-0390);
  - joining over the paired channel from M16 (a link naming a paired host) is missing;
  - so is joining from a browser (M18).
- **State:** partly. Gaps G3 and G11.

## Gaps, ordered by value

Value means how much the gap blocks working together, weighed against its risk and size.

| # | Gap | Why it matters | Size | Planned |
|---|---|---|---|---|
| G1 | Runs and shared terminals in the window: a Room panel lists them, a click opens a read-only console, and the owner's terminal tab has Share › Off / Read / Write | the backend part is done in v11; without the window, people still describe output by voice | medium | next window slice |
| G2 | A measured latency budget for another person's keystroke (target: 100 ms at the 95th percentile, excluding the network) | without a number, regressions stay unnoticed | small | test with SPEC-0323 v12 |
| G3 | Follow someone into their run or terminal, and "everyone follow me" | the most common pairing move after following in the editor | small, after G1 | with G1 |
| G4 | Screen reader announcements: joins, leaves, others' edits near the caret, follow start and stop | a blind developer cannot tell that someone else is typing in their function | small to medium | after G1 |
| G5 | Long offline work with a later merge, tested | a train or flight; transformation already handles it, but it is unproven | medium | later |
| G6 | A shared debug session (watch for members; stepping only with `runner`) and others' forwarded ports | Live Share's strongest feature | large | after G1 |
| G7 | Chat in the room (text, kept in the journal like comments) | quick questions without a separate tool | medium | later |
| G8 | Files hidden from a room (as Live Share's exclude list) | secrets in the project tree | small | later |
| G9 | Follow by scroll position, not only by caret | presenting a long file | small | later |
| G10 | Encryption at rest with the customer's key | a server that is not the user's own | large | M18.6 |
| G11 | Join over the paired channel (M16), and from a browser with an account (M18) | phones, tablets and guests without SSH | large | M16, M18 |

## How this document is kept

- A new version of SPEC-0323 that closes a gap updates its row here, with its acceptance criteria as
  evidence.
- The parity row F-089 stays at stage 3, marked "not comparable", while this document is its measure.
- If a reference version offers collaboration again, the side-by-side comparison of OBS-0099 part 2
  is done, and the row may then reach stage 4.
