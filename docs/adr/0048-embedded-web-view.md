# ADR-0048: Web pages are previewed in a process of their own, without a network

- **Status:** accepted; the condition on the pictures was met on 2026-12-30 (section "Pictures from a window nobody sees");
  decision 2 has one named exception on macOS, decided by the owner the same day (section "Decided by the owner", point 3) · **Version:** 3 · **Date:** 2026-12-30 · ROADMAP M23.2
- **Related:** [SPEC-0395](../specifications/SPEC-0395-web-preview-security-limits.md) (the limits as requirements),
  [ADR-0003](0003-ui-toolkit.md) (toolkit), [ADR-0025](0025-network-security-for-remote-connections.md) (secured remote paths),
  [ADR-0036](0036-windows-support.md) (where `unsafe` code may stand), SPEC-0347 (sandbox), SPEC-0278 (trust)

## Context

M23.3 shows HTML, CSS and JavaScript beside the code, and the page of a running development server. M23.4 lets agents use the same
preview. JavaScript of a project is foreign code: it may read and send whatever the engine lets it. The candidate was
`tauri-apps/wry` (Apache-2.0), which drives the engine of the system: WKWebView, WebKitGTK, WebView2.

The question was answered with a throwaway program, not from documents: a hostile page tried 44 ways to reach the network, and a
listener on the same computer decided what got out, never the page itself. The control run without limits had to succeed.

## Decision

1. **A process of its own.** The page runs in a helper program that the IDE starts per project and preview. It speaks with the IDE only
   over its standard input and output; it opens no port.
2. **The helper has no network and no access to the user's files, enforced by the operating system** with the sandbox agents already use
   (SPEC-0347). This stays so when a person allows a host: then **the IDE** fetches from exactly that host, checks every redirect
   again, and hands the answer over. The helper never gets a network.
3. **Files only through a protocol of our own**, answered by the IDE from the real path inside the project.
4. **Every limit is held twice** where the engine allows it: by the sandbox, and in the engine by a content security policy, a compiled
   rule list and the refusing handlers. No single one was enough (table below).
5. **The IDE shows pictures and forwards input.** The helper draws the page and hands over pictures; the IDE draws them like any
   other content, so menus and popups lie above them on every system.
6. **wry 0.58.2 is the base, inside the helper only.** Its defaults are not used: see "What wry does not do".
7. **Where the sandbox cannot be applied, there is no web preview.** On Windows our sandbox does not exist yet, so M23.3 starts on macOS
   and Linux; the files of M23.1 can still be previewed everywhere.
8. **Never in an untrusted project**, and no switch for it.

## Evidence

Measured on macOS 27.0.1 with wry 0.58.2. "Out" counts the attempts that reached the listener, of 44.

| Limits | Out | What got out |
|---|---|---|
| none (control) | 40 | everything but prefetch, icon, `window.open`; name lookups could not be watched |
| wry's handlers all refusing | 31 | images, scripts, `fetch`, WebSocket, WebRTC, workers: the handlers see only navigation |
| and a content security policy | 7 | WebRTC (3 ways), `preconnect`, and three clicks on links: refused, but the engine had already connected |
| handlers and a rule list | 7 | WebRTC (3), WebTransport, the three clicks |
| handlers, policy and rule list | 6 | WebRTC (3), the three clicks |
| handlers, policy, WebRTC removed by a script | 5 | a page gets WebRTC back from an empty frame |
| handlers, policy, public lockdown mode | 4 | `preconnect`, the three clicks |
| **only** the system's sandbox without a network | 1 | WebTransport (UDP) |
| **sandbox, handlers, policy, rule list** | **0** | nothing |

- The same 0 holds with a sandbox that also refuses everything under `/Users`: the engine still starts and shows the page.
- **The sandbox is all or nothing.** With a rule for one port, the engine could not reach that port either. With outgoing connections
  allowed, an image and a `fetch` redirected from the allowed server to another one got there; only the rule list stopped it, and the rule list does
  not stop WebRTC. This is why the IDE fetches (decision 2).
- **Files:** 17 ways to a file outside the project or to a secret were refused (`..`, encoded, twice encoded, backslash, absolute path, links
  to a file, a folder and a secret, a hard link, upper case, `.env`, `.git`, a key, a folder, another host), and `file://` as `fetch`, `XMLHttpRequest` and script. The control file was read.
- **Devices:** the test page had no camera, microphone or screen recording to ask for; clipboard reading, notifications and service workers
  were refused.
- **A page cannot hang or crash the IDE:** with an endless loop in the page our own loop went on; after the engine's process was
  killed the program was told, lived on and loaded a page again. A first view took 0.3 to 0.6 s on a busy computer.
- **Size:** the probe with wry is 1.2 MB as a release build; the engine itself belongs to the system.
- **Memory:** 72 MB for our process in a debug build, 24 MB for the page's process, 19 MB for the engine's graphics process, for a small page.
- **What an agent reads can be forged** in the page's own script world (a button "Delete everything" was read as "Harmless"), and not in an
  isolated world.
- **Licences:** with the dependencies of all three systems `cargo deny` passes under our policy (licences, advisories, bans, sources). New to
  our lock file by name: 7 crates on macOS, 6 on Windows, 36 on Linux (the GTK 3 and WebKitGTK bindings).

### Pictures from a window nobody sees

The condition was at least 20 pictures a second at 900 by 700 points from a window nobody sees. Measured on macOS 27.0.1 on 2026-12-30, on a very busy computer
(load average 160 to 195), each picture copied out whole with 1800 by 1400 pixels, 10 MB. "Different" counts pictures in which the page had drawn a new frame.

| Window | Different pictures a second | The page |
|---|---|---|
| never put on the screen | 0 | paused, no picture after loading |
| put outside every screen | 0 | paused, the same |
| **never put on the screen, but answers that it is shown** | **52 to 53** | goes on, 53 frames a second |
| the same, in the sandbox without a network and without the user's files | 53 to 57 | goes on |

The third way is the chosen one: a window class of ours answers the system's public questions `isVisible` and `occlusionState` with "shown". The window is never
ordered onto the screen, so there is nothing to see, to click or to lose the focus to. An input method's composition reached the page in every case (start, update, end). The
page's own dialogs are refused by a handler of ours (SPEC-0395 behaviour 19). That an engine asks these two questions and no others is behaviour we measured; a test
counts the pictures, so that a change is noticed.

## What wry does not do

- Without a permission handler its macOS code **grants** camera and microphone. A refusing handler is mandatory.
- `with_incognito(true)` is **ignored without a word** when a configuration of one's own is given. The page's data was then found on disk by
  the next process. The throw-away store has to be set on that configuration.
- A page's file field always opens the system's file dialog; there is no handler for it.
- No access to rule lists, lockdown mode, pictures or isolated script worlds. These need `objc2-web-kit` directly.
- Its message bridge, once installed, can be reached from every embedded frame. It is not installed.
- A rule list that does not compile is only an error value. It has to mean "no page".

## Alternatives

- **The view inside our window.** Our version of gpui can place a native view on macOS under its own content, so popups lie above it; on Linux and
  Windows it has no such place, and wry itself embeds on Linux only under X11. The view would live in the IDE's process, which needs
  the network and the user's files, so the sandbox, the only limit that stopped nearly everything, could not be applied. It would also
  need `unsafe` code in the IDE's own process. Rejected for security.
- **A helper with a window of its own.** The same limits, but not beside the code, and a second window to manage. The way back if pictures
  are too slow.
- **The person's own browser with a local address.** No code of ours in the way, but the browser has the network, the person's sessions and
  WebRTC; a policy is the only limit left, and it let 7 ways out in the test. It also needs an open port. It stays a button for the page
  of a development server that the person starts anyway.
- **An engine of our own (Chromium through `cef`).** Several hundred megabytes, and security updates of a browser would become our task.
  Not tried.

## Open

- **The helper has a way to the network: the system's download service** (accepted, see "Decided by the owner", point 3). Measured on 2026-12-30 with the real helper in a sandbox that denies everything but five named services: the
  engine ends its page process when the name `com.apple.nsurlsessiond` is not allowed. Once it is allowed, a background download that the helper itself asks for reaches a listener on this
  computer (6 to 8 requests in every run), because the service connects and not the helper. **No way of a page to it was found:** the hostile pages got nothing out in the same sandbox, and without the
  sandbox only the known gaps were open. **Correction:** the first run named 43 ways but tried 33; the script for the ten that leave the page (location, refresh, two forms, link, new tab, `window.open`,
  download, frame to the top, leaving) was empty. The run was repeated on the same day with the real helper and that service allowed: all 43 and two more (a background fetch, a download of an own file) were
  tried, 45 in all, and **none arrived**. A page with no limit but the sandbox, which may begin a real download from its own server, got nothing out either; without the sandbox the same download arrived. The test now fails
  when a way on its list was not tried. So it takes a page that has first taken over a process through a fault in the engine: the helper, or
  possibly the engine's own page process, for which we have not shown that the service is out of reach. The trial of M23.2 missed this, since it tried pages only. A filter on the
  messages to that one service would close it, but the system refuses such a profile to programs that are not its own ("Operation not permitted"). The start test of SPEC-0395 behaviour 4 found the
  way; since version 2 of that specification it leaves out this one attempt and keeps every other.
- **The native view inside our window** was built with our gpui but, for the same reason, not started. Position, clipping, popups, focus and keys are
  known from the toolkit's source and description only. The decision against it rests on the sandbox, not on these points.
- **Not run:** Linux (no WebKitGTK at hand; under X11 and Wayland the helper's window, its pictures and the network namespace around
  WebKitGTK are to be shown first in M23.3) and Windows (WebView2). What is said about them is read from the open source of wry and gpui.
- **Names, shown in part** (2026-12-30, macOS). `ferris-preview.localhost` stands for this computer, but only the system's service for lookups knows that, so an attempt never has to leave the computer. In the final sandbox
  the helper cannot look it up; with a network it can, and a page's request for the name then arrives too. With a network but without that service nothing of a page arrives, not even a request for a plain
  address: the engine depends on the service, and the final sandbox lets nobody ask it. **Not shown:** the lookup of a page itself being refused in the final sandbox, since a page's request arrives there in no case, whatever its
  name; a DNS prefetch, which leaves no trace a page or a listener could see, is judged by this conclusion only.
- **Not shown:** what the engine's own page process could do once it is taken over through a fault in the engine, in particular whether it could use the download service without the helper.
- **Not tried:** a real screen reader. The plan is to hand the page's tree to the IDE, which describes it like its own content.

## Decided by the owner

All on 2026-12-30: yes.

1. **`unsafe` code in the helper.** Rule lists, pictures and the isolated world exist only as calls marked `unsafe`. They stand in one small crate
   for the helper with a list of its files, as ADR-0036 did for Windows; the IDE's process gets none.
2. **WebKitGTK as a system package on Linux** for the helper only (not for the IDE): the preview says what to install where it is missing.
3. **The download service of macOS for the helper** (question 61, "Ja, zulassen"). On macOS the helper's sandbox allows the service name `com.apple.nsurlsessiond`, for this process only, because the engine does
   not start without it. The helper itself thereby keeps a way to the network; for a page none was found.
   The question named 43 ways a page had tried in vain; ten of them had not been tried then, and were the same day, with the same result (section "Open"). The alternative was no web preview on macOS. Nothing else is loosened: no network of the helper's own, no files outside the project,
   no preview without the sandbox or in an untrusted project, and the start test keeps every other attempt. If a page is ever found to use this way, the decision no longer covers it and the preview is
   stopped until there is a new one.
