# SPEC-0395: Security limits of the web preview (M23.2)

- **Version:** 3 · **Date:** 2026-12-30 (v3: metadata addresses never, the limits of memory in numbers, what the engine refuses by itself is not in the log; behaviours 14, 20, 23, 24, AK-11. v2: on macOS the helper itself, not the page, may reach the system's download service; behaviours 3 and 4, AK-1, AK-4)
- **Sources:** GEN (own trial of 2026-12-30 with a hostile page, [ADR-0048](../adr/0048-embedded-web-view.md) section "Evidence"), STD (HTML, Fetch, URL,
  Content Security Policy Level 3, WebRTC, RFC 6761), OSS (`tauri-apps/wry` 0.58.2, Apache-2.0 or MIT: read for what its handlers cover),
  [SPEC-0278](SPEC-0278-project-trust-and-safe-mode.md) (trust), [SPEC-0347](SPEC-0347-agent-process-sandbox.md) (sandbox), [SPEC-0053](SPEC-0053-agent-permissions.md) (rights,
  files that hold secrets), [ADR-0025](../adr/0025-network-security-for-remote-connections.md). No observation of the reference.
- **Feature matrix rows:** M23.2, M23.3, M23.4 (no reference counterpart)

## Purpose

A person sees what a page of the project looks like and does, and its foreign JavaScript can neither read anything but the project's files nor send
anything anywhere. This specification holds only the limits; how the preview looks and is used comes with M23.3, its tools for agents with M23.4.

## Words

*Helper*: the process that holds the engine. *Page*: everything the engine runs, including frames, workers and what a page writes itself.
*Host*: scheme, name and port together. *Out*: a connection, a datagram or a name lookup that leaves the helper or the engine's processes.

## Behaviour

### Where it runs

1. **A process of its own.** The engine runs in a helper, never in the IDE's process. One helper serves one project; two projects never share one. [rule 12]
2. **No port.** Helper and IDE speak over the helper's standard input and output. Every message has a size limit and is checked by the IDE as
   foreign input. If the pipe ends, the helper ends. [ADR-0025]
3. **Sandbox of the system.** The helper starts through SPEC-0347 without any network and without reading or writing the project, the user's folder
   or the settings; it may read what the engine itself needs and write only to a temporary folder of its own. Where the sandbox cannot be applied, the
   preview does not start and says why. There is no switch. [rule 12]
   **v2: one named exception, on macOS only** (decided by the owner on 2026-12-30, [ADR-0048](../adr/0048-embedded-web-view.md) section "Decided by the owner"). The helper,
   and no other process of ours, may look up the system service `com.apple.nsurlsessiond`, because the engine ends its page process without it. That service
   downloads for programs in the background, so the helper itself has a way to the network through it, although it can open no connection of its own.
   **What this means for a person:** a page has not been able to use this way in any of our attempts (AK-16) and goes on having no network beyond the hosts a person allowed. But if a page, through a
   fault in the system's web engine, took over the program behind the preview, that program could send out what the page shows and every
   file of the project the preview would hand to a page (so none of behaviour 8, which hold secrets). It could still not read other files of the user. No other service is added under this exception; the list of services is fixed and
   a test compares it.
4. **Proven at every start.** Before the first page the helper loads a test page of ours that tries to reach a listener the IDE opened on
   127.0.0.1 for this moment, by HTTP, WebSocket and WebRTC. If one attempt arrives, or the test page does not report that it ran, no page is
   shown. Reason: that the sandbox covers the engine's own processes is behaviour of the system we measured, not a promise. [GEN]
   **v2:** the test page also tries a download, and the helper tries by itself to connect, to send a datagram, to look up a name, to read and to write a file of the user and to start a program. **Left out is exactly one
   attempt:** the helper's own request to the download service of behaviour 3, whose answer is known. Every other attempt that succeeds means that no page is shown.
5. **Untrusted projects:** no helper is started, neither by a person nor by an agent. The preview's place says so and offers the question of trust. [SPEC-0278]

### Files

6. **One way to files:** the address `ferris-preview://project/<path>`. The helper asks the IDE; the IDE reads. `file:` and every other scheme are refused.
7. **Decided on the real path.** The IDE resolves links and answers only if the result lies inside the project. The file that was checked is the
   file that is read: it is opened first and judged by the open file. Refused are paths with `..`, encoded separators or dots, backslashes, control
   characters, folders, devices, pipes and files with more than one hard link. [GEN]
8. **No secrets.** Files of the deny list of SPEC-0053 behaviour 10 (`.env`, keys, credentials) and hidden folders such as `.git` are refused, in every
   spelling and also through a link inside the project. No right lifts this for a page.
9. **The answer** says the type from a fixed list, with `nosniff`, `no-store` and the policy of behaviour 12. A refusal reads the same as a missing file; the reason is
   only in the preview's log.
10. **Read only.** No request of a page changes a file. A page gets no folder listing.

### Network

11. **Off by default.** Without permission nothing goes out: sub-resources, `fetch`, `XMLHttpRequest`, beacons, event streams, WebSocket, WebTransport, WebRTC,
    `preconnect`, `prefetch`, DNS prefetch, `ping`, frames, workers, forms, redirects, refreshes, links, downloads.
12. **Held twice.** Besides the sandbox, the engine gets: a content security policy with `default-src 'none'`, `form-action 'none'` and only our own address, `data:` and
    `blob:` where needed; a rule list that blocks every other address; and handlers that refuse. If the rule list does not compile, no page is shown.
13. **Permission by a person,** per project and exact host, shown with its full name before the first request; never by the page, never by an agent,
    never for all hosts, no pattern. It can be taken back at once and is kept with the project's trust, outside the project's files. [rule 12]
14. **The IDE fetches.** The helper stays without a network when a host is allowed. The IDE asks the host and hands the answer over. It sends no
    cookies, sessions or credentials of its own. It checks every redirect against the permission again. A name that leads to a private or a metadata address is
    refused unless exactly that host was allowed, checked on the address actually connected to.
    **v3:** a cloud's metadata address is refused even when it was allowed: it hands out credentials and is never a development server. [rule 12]
15. **A development server** of the project on this computer (`localhost`, `127.0.0.1`, `[::1]` with its port) is a host like any other and needs the permission too; the
    IDE offers it when a run configuration of the project opened the port.
16. **WebRTC and WebTransport stay off** even with allowed hosts, because no filter of the engine stops WebRTC.

### The page and the IDE

17. **No bridge.** The page gets no object, function or message channel to the IDE. What the IDE wants to know it asks from outside, in a script world of its own.
18. **Everything from a page is text of a stranger:** title, console, addresses, tree. It is shown as plain text and never run, followed or taken as an instruction.
19. **No windows, no dialogs:** new windows, downloads, printing, file dialogs, `alert`, addresses of other programs (`mailto:` and others) are refused and
    noted. A link to a page outside shows its address; only a person's click on that note opens the browser.
20. **Devices refused:** camera, microphone, screen, location, notifications, reading the clipboard, USB, Bluetooth, serial, MIDI, sensors, passkeys. Refused by a handler of
    ours, because the engine's binding grants camera and microphone without one. Writing to the clipboard needs a person's key press or click in the page.
    **v3:** some of these the engine refuses by itself on macOS and asks nobody. The page is told so, but the preview does not learn of it.
21. **Input goes to the page only while it has the focus,** and it is always visible that it has it. Key chords of the IDE come first; one fixed chord and a click
    outside always lead back. The person's approvals are never drawn inside the preview, and the preview's frame says that the content is the project's.

### Traces and resources

22. **Storage** (local storage, databases, cookies, caches) is separate for every preview and gone when it closes. Nothing of it is written to disk.
23. **Limits:** memory, processor time, size of an answer and rate of pictures and of messages are bounded. A page that hangs or dies ends alone: the
    IDE goes on, says so and offers to load again; it does not load again by itself more than once.
    **v3:** a helper over 1 GB of memory or a page's process over 2 GB ends the preview.
24. **Log.** Refusals are counted per preview and shown by kind and address, so a person understands why a page looks broken. Nothing is sent. [ADR-0007]
    **v3:** what the engine refuses by itself (devices of behaviour 20, a window a script opens with `window.open`) is not in the log; a link to a new window is.

### For agents (M23.4)

25. **A right of its own,** `preview`, off by default. It opens a preview, takes a picture, reads the tree and the console. **Input** into the page is a second right.
    Neither allows a host, lifts trust or reads secrets.
26. **Read outside the page's reach:** the tree is read in the isolated script world, so scripts of the page cannot forge the reading itself; what the page displays is still foreign text
    and is marked so. The console is kept by the IDE with a limit; the page can write anything into it, and it is marked the same way.
27. **An agent's input** is shown while it happens and ends with Stop.

## Acceptance criteria

Every criterion has a control: the same attempt succeeds with the limit removed in the test, so a passing test shows the limit and not a broken attempt.

- **AK-1** (1, 3) Given the helper, when it tries by itself to connect, to read a file in the user's folder and to write one, then the system refuses all three. Given a system without
  the sandbox, then no preview starts. **v2:** the services the helper may look up are exactly the fixed list; the download service is in it by the owner's decision and is the one way of the helper that is not refused.
- **AK-2** (11, 12) Given a hostile page with every way of behaviour 11, in the page, in frames (`srcdoc`, `data:`, `blob:`, empty), in workers and while leaving, then a listener on the same
  computer counts neither a connection nor a datagram.
- **AK-3** (12) Given only the sandbox, and given only the engine's limits, then the measured gaps are exactly the listed ones; a new gap fails the test. So a change
  in an engine is noticed.
- **AK-4** (4) Given a sandbox that lets one connection through, then the start test finds it and no page is shown. The same when the test page does not report.
  **v2:** a network, a readable file of the user, a writable one and a program that starts are each found for its own reason, with the other limits in place.
- **AK-16** (3, v2) Given the helper's own sandbox with the download service in it, when a page tries downloads (a link with `download`, an answer to be saved, a background fetch) and every way of AK-2, then nothing arrives;
  without the sandbox the same download arrives.
- **AK-5** (6 to 10) Given `..`, encoded and twice encoded paths, backslash, absolute paths, links to a file, a folder and a secret, a hard link, a link exchanged between
  check and reading, upper and lower case, `.env`, `.git/config`, a key and `file:`, then nothing is read and the page sees the same answer as for a missing file.
- **AK-6** (13, 14) Given one allowed host, then its answer arrives, and a redirect to another host, another port, a private or a metadata address does not; a name that changes its address
  between check and connection is refused. Permission of one project has no effect in another.
- **AK-7** (13, 25) No tool, setting in the project, page or agent can allow a host.
- **AK-8** (16) Given an allowed page that uses WebRTC, also from an empty frame, then no datagram and no connection goes out.
- **AK-9** (5) Given an untrusted project, then no helper process exists after a person and an agent asked for a preview; when trust is taken away, a running helper ends.
- **AK-10** (17) Given a page, a `srcdoc` frame and a `data:` frame, then none finds a message handler.
- **AK-11** (19, 20) Given a page that asks for each window, dialog and device, then none appears, the system asks nothing, and the log names each
  that the engine asks us about (v3: behaviour 24).
- **AK-12** (22) Given a page that writes to every storage, when the preview is opened again in the same and in a new process, then all are empty and no file of it is on disk.
- **AK-13** (23) Given an endless loop, a flood of messages, a page that takes memory without end and a killed engine, then the IDE's own frames keep their time and the preview says what happened.
- **AK-14** (21) By mouse alone and by keyboard alone a person enters the page and leaves it again.
- **AK-15** (25, 26) Without the rights no tool answers; a page that replaces its query functions cannot change the names and roles the tool reports.

## Known from the trial

| Behaviour | Tried on macOS | Still to show |
|---|---|---|
| 3, 11, 12 | yes: 0 of 44 attempts out, with the real helper 0 of 45 | Linux; a page's own name lookup and DNS prefetch (the helper's is refused, ADR-0048 "Open"); a page process that was taken over |
| 6 to 9 | yes, 17 ways | link exchanged between check and reading |
| 13 to 15 | redirects held by the rule list | the IDE as the one that fetches |
| 17, 26 | yes | |
| 19, 20 | windows, downloads, links; clipboard, notifications | file dialog: wry always opens it, so it must be replaced |
| 22 | yes, after a fault of the probe (ADR-0048) | the engine makes empty folders of its own when it may write |
| 23 | endless loop, killed process | memory, flood |

## Out of scope

Look and use of the preview, live update, screen sizes (M23.3); names and schemas of the tools (M23.4); previews of remote projects and in the web IDE
(SPEC-0387); previews without a web engine (M23.1).

## Known deviations from the reference

None recorded: the reference's own preview was not observed for this specification.
