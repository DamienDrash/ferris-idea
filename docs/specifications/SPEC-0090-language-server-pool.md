# SPEC-0090: Language server pool

- **Version:** 5 · **Date:** 2026-12-27 (v5: problems come back when a text is changed and put back
  before its server heard of it, behaviour 4a; v4: a project's servers end when its last window is
  closed, with every process they started; v3: only read-only requests are asked again, bounded ones
  too, and a `RequestCancelled` the client did not send counts as well; v2: a request the server
  rejects because the document changed meanwhile is asked again)
- **Sources:** GEN (IDEs keep their code analysis running for an open project: errors appear while
  typing, completion and navigation answer at once; F-031, F-032), STD (LSP 3.17 document
  synchronisation: `didOpen`, `didChange` with full text, `didClose`, `publishDiagnostics` pushed by the
  server; `shutdown`/`exit`), SPEC-0023 (LSP client), SPEC-0042 (server readiness quirks), SPEC-0070
  (editor diagnostics), ROADMAP M8.3 (pulled forward)
- **Feature matrix rows:** F-031, F-032

## Purpose
Ask a language server about code without starting it each time, and see its errors while typing, not
only after saving.

## Behaviour
1. **One server per workspace and program:** with the pool on, the first question about a file starts
   its language server in the workspace, initialises it and waits until it reports readiness where it
   does so (SPEC-0042 v2); later questions of any kind (hover, completion, definition, rename, format,
   code actions, symbols, call hierarchy, diagnostics) reuse it. A server that stopped is started again on
   the next question. Without the pool (library use, tests) every question starts and stops a server as
   before. [STD]
2. **Documents stay open:** a file is opened on the server once (`didOpen`, version 1) and kept open;
   when a question or the editor brings a different text, the whole new text is sent as `didChange` with
   the next version. The same text sends nothing. The server's quirks apply once per document: the resent
   text after opening, the probe until loading has finished and the wait for the first diagnostics
   (SPEC-0042 v3, v4). [STD]
3. **Diagnostics are pushed:** every `publishDiagnostics` of a pooled server is kept per file with an
   increasing update number; `diagnostics_since(n)` returns the files updated after `n` with their
   current diagnostics. A question for diagnostics on a text the server already has answers with what it
   published for it. [STD]
4. **Editor:** the IDE window switches the pool on. Every 300 ms it sends the text of each editor whose
   content changed since the last sending to the file's server, closes documents of closed tabs
   (`didClose`) and shows the diagnostics published for the text the server has; diagnostics that arrive
   while the editor has newer text are skipped, the newer text's diagnostics follow. Opening and saving
   still ask for diagnostics as in SPEC-0070. [GEN]
   a. **Changed and put back (v5):** the editor drops a problem at once when the text it stands on is
      replaced (SPEC-0070 behaviour 2). When the editor's text is brought to a server that has exactly
      this text already, nothing is sent (behaviour 2) and the server has no reason to publish again.
      Then the problems known for this text count as an update of their own (behaviour 3), so the
      editor shows them again. This holds only when the server has published or answered since it got
      this text; otherwise its answer is still to come and brings them. A question that brings the same
      text (hover, completion) is no such update. Before v5 a word replaced and typed again, or an edit
      undone, within 300 ms left the editor and the Problems window without the file's problems until
      the next edit. The same holds on the host of a remote project (SPEC-0318 behaviour 8). [GEN]
5. **MCP:** `ferris-idea mcp` switches the pool on too, so agents asking several questions about a project
   reuse its servers. [ADR-0008]
6. **Lifetime:** quitting the IDE or ending the MCP session sends `shutdown` and `exit` to every pooled
   server and kills those that have not exited after 2 s; a server also sees its input closed when the
   IDE process ends. Servers run on the pool's own thread, so a question's short-lived runtime may end
   without taking the server's connection with it. [STD]
7. **Changed meanwhile (v2):** a server may reject a request with the LSP errors `ContentModified`
   (−32801) or `ServerCancelled` (−32802) when the document changed or its analysis restarted while the
   request was pending — rust-analyzer does so while it is still loading a project. The client asks the
   same request again up to four more times, waiting 100, 200, 400 and 800 ms, against the current state
   of the document; only when the last attempt is rejected too does the caller see the error. Other
   errors and timeouts are not repeated. [STD: LSP 3.17 error codes; found in CI, PR #327]
   **v3:** this holds only for requests that just read the server's state (hover, definition,
   references, symbols, completion, code actions, hierarchies, their `resolve` and the like); a
   command, an edit or an unknown method is never sent twice and its rejection reaches the caller at
   once. A request bounded by a wait (Find Usages, navigation) is asked again the same way while its
   wait lasts, and `RequestCancelled` (−32800) the client did not ask for is treated like
   `ServerCancelled`. [STD: LSP 3.17 §ContentModified; found in CI on main, 2026-12-09]
8. **End with the project (v4):** a project is in use while a window has it open or a session of the
   host functions (SPEC-0318) serves it. When the last user of a project goes — its window is closed, by
   the close button, Close Project, Close All or a switch to another project — its servers are stopped:
   `shutdown`, at most 5 s for the answer, `exit`, at most 2 s for the end, then kill. A server leads a
   process group of its own, and what it started (a compiler run, a `java` behind a script) is ended with
   it; on Windows only the server's own process is. A server that is still starting is ended at once and
   the question that started it fails as closed. Closing never waits for any of this. While another
   window or session uses the same project, or a folder around it, nothing is stopped. A question that
   comes after the close (one a window left behind, or an agent's) is answered by a server started again,
   which ends when nothing has asked it for 30 s. A project that nobody ever had open in the process
   (`ferris-idea mcp` without a window) keeps its servers until the end of the session (behaviour 6).
   Until v3 the servers of every project opened since the start ran until Ferris IDEA quit, about 1 GB
   each for jdtls. [GEN: found on 2026-12-22 in the window tests; STD: LSP 3.17 `shutdown`/`exit`]

## Acceptance criteria
- **AK-v2** Unit test with a fake server: a request answered twice with −32801 and then with a result
  returns the result; one answered five times with −32801 returns the error after five attempts; a
  −32000 error is returned at once.
- **AK-v3** Unit tests with a fake server: a bounded `textDocument/references` answered with −32801,
  then −32800, then a result returns the result; `workspace/executeCommand` answered with −32801 returns
  the error and is not sent again, bounded or not.
- **AK-1** With `clangd`: two hovers start one server and the second is faster; an unsaved text with an
  undeclared identifier yields its error through `diagnostics_since` without saving, and the fixed text
  clears it; completion on the unsaved text uses the same server; after `shutdown` none runs
  (`tests/pool.rs`).
- **AK-2** All language tests keep passing without the pool (`tests/servers.rs`, `tests/clangd.rs`,
  `tests/rust_analyzer.rs`).
- **AK-3** In a real window (`ferris-idea ui --selftest`, with `clangd`): the self-test's diagnostics steps
  pass with the pool on.
- **AK-4** By hand: typing an error in a C++ file underlines it within about a second without saving;
  fixing it removes the underline.
- **AK-5 (v4)** With a script as server: of two users of a project one goes and nothing ends; the last
  goes and the server gets `shutdown` and ends within 5 s together with its child process; one that
  answers nothing and ignores SIGTERM is killed with its child; the servers of another open project and of
  one nobody ever opened stay; opened again, the project gets a new server; dropping does not wait.
- **AK-6 (v4)** A server that never answers `initialize` ends when its project closes, and the question
  fails as closed within 5 s.
- **AK-7 (v4)** A question after the close is answered; the server ends 30 s after the last question.
- **AK-8 (v4)** Window test: closing a project window leaves no process of its servers within 8 s, with
  a script as server and with clangd.
- **AK-9 (v4)** Window test: two windows on one project; closing one keeps the server, which answers the
  other; closing that one ends it.
- **AK-10 (v5, behaviour 4a)** With a script as server: the text the server has, brought again by the
  editor, gives its published and its handed out problems as a new update without a message to the
  server; nothing is given while the server has not spoken about this text. In a window, a marked word
  replaced and typed again at once has its problems again, in the editor and in the Problems window.

## Out of scope
Incremental `didChange` ranges (whole text is sent; fine for files of normal size), pull diagnostics
(`textDocument/diagnostic`), several workspace folders per server, a status widget listing running
servers, memory limits for idle servers.

## Known deviations from the reference
The reference analyses with its own engine; Ferris IDEA relies on the language servers. Diagnostics follow
typing with up to 300 ms plus the server's own delay.
