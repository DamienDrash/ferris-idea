# SPEC-0278: Project trust and safe mode

- **Version:** 12 · **Date:** 2026-12-28 (v12: what safe mode holds back says so before the press, behaviour
  5e, AK-20; the wider trust comes after the narrower one, behaviour 2; a banner of two lines at most, behaviour 7 —
  redesign slice 13); 2026-12-27 (v11: every MCP tool that starts a program needs a trusted
  project, behaviour 5d, AK-18; `trust add` is not for hosted agents, behaviour 10a, AK-19);
  2026-12-27 (v10: the window has words of its own for the question, the banner
  and the refusals, which name the whole risk, in its languages; a name cannot change what they appear to say,
  behaviours 2, 3, 3a, 5 and 7, AK-17 — redesign slice 12); 2026-12-26 (v9: Trust Project… is an action, so a project in safe mode can
  be trusted later by keyboard, behaviour 7a, AK-16); 2026-12-22 (v8: one change of the trusted locations at a time across
  processes, behaviour 6a, AK-15); 2026-12-22 (v7: a language server starts in safe mode only when it is
  known to run nothing of the project, behaviours 9 to 9b, AK-13, AK-14; until v6 rust-analyzer,
  jdtls, the Vue and Svelte servers and basedpyright started and could run a program the project
  names); 2026-12-22 (v6: Git starts no program an untrusted repository names,
  behaviours 5a to 5c, AK-10 to AK-12; until v5 Git worked as in a trusted project); 2026-12-04 (v5: behaviour 1 names the one exception SPEC-0094 v10
  behaviour 14 made on 2026-11-18: a folder New Project has just made is trusted without the question;
  no change of behaviour); 2026-11-19 (v4: after *Don't Open* in the only project window the Welcome window comes, as after the last Close Project, behaviour 2, AK-9; OBS-0102 W1); 2026-11-14 (v3: Trusted Locations under Appearance & Behavior, SPEC-0337 behaviour 1, OBS-0048 S2; v1 2026-11-04; v2: in safe mode agents use no database connection of the project, and revoking trust through MCP needs the right `trust` — security review 2026-11-14, SPEC-0012 v3, SPEC-0053 v8)
- **Sources:** PO decision 2026-11-04 (PO-STATUS question 20: always ask, as the reference does);
  OBS-0003 (the reference asks on opening, also for a folder without build scripts; a safe-mode
  choice exists; the decision was lost after `SIGTERM`; the question was not reachable through the
  accessibility interface), OBS-0006 (question answered with trust before a Maven import); DOC
  (vendor help on project security: trusted locations listed and removable in the settings, an
  option to trust every project below a parent folder, a banner in safe mode with a way to trust
  the project); OSS (rust-analyzer configuration `cargo.buildScripts.enable`, `procMacro.enable`,
  `checkOnSave`; Eclipse JDT LS settings `java.import.gradle.enabled`, `java.import.maven.enabled`;
  typescript-language-server option `tsserver.path`); GEN (which build files run code: Cargo build
  scripts and procedural macros, Gradle and Maven builds, Swift package manifests, Bundler's
  Gemfile, `.Rprofile`, npm packages); SPEC-0042, SPEC-0053, SPEC-0087, SPEC-0090, SPEC-0094,
  SPEC-0105, SPEC-0149, SPEC-0262
- **Feature matrix rows:** F-001, F-077, F-084

## Purpose
Opening a project somebody else wrote must not run that project's code until the user says so.
Ferris IDEA asks once per project whether to trust it, explains what in the project would run, and
until then opens it in safe mode: files open and can be edited, nothing of the project runs.

## Behaviour

### The question
1. **Asked on opening.** When a project window opens on a folder that is not trusted (behaviour
   6), Ferris IDEA asks whether to trust it, as the reference does — also for a folder without build
   files. [PO 2026-11-04, OBS-0003] **v5:** the one exception is a folder New Project has just made,
   holding nothing but what `git init` wrote: it is trusted as a project at once and opens without
   the question (SPEC-0094 v10 behaviour 14, `project_popup_model::trust_new_project`); a clone still
   asks.
2. **Answers.** *Open in Safe Mode* (the default answer, Return; asked again from the banner *Stay in
   Safe Mode*; until v9 *Preview in Safe Mode*), *Trust Project*, *Trust Every Project in “<parent>”*
   (until v9 *Trust Projects in "<parent>"*; trusts the parent folder, so every project below it, behaviour 6) and
   *Don't Open* (Escape: closes the window; the project was not opened, so it does not move to
   the front of the recent projects). When it was the only project window, the Welcome window
   follows, as after Close Project of the last window (SPEC-0094 v10 behaviour 9, SPEC-0355
   behaviour 2); until v4 Ferris IDEA quit, which left the user without a window. [DOC, IMP-0006;
   v4: OBS-0102 W1] v12: the question shows the answers in this order; until v11 the one for every
   project, the wider right, stood before *Trust Project*. What is preselected does not change. [rule 12]
3. **Why it asks.** The question names what was found and what each would run, e.g. `Cargo.toml`
   (build scripts and procedural macros of the package and its dependencies), `build.rs`,
   `build.gradle.kts` (Gradle build logic on sync), `gradlew`/`mvnw` (downloads and runs a build
   tool), `pom.xml` (Maven plugins), `Package.swift` (the manifest is compiled and run),
   `Gemfile` (Ruby code run by Bundler), `.Rprofile`, `package.json` scripts, `node_modules`
   (ESLint, Prettier, TypeScript of the project), `.venv` (the project's Python interpreter),
   run configurations (`.ferris-idea/run.toml`, `.run/`, `.idea/runConfigurations`). With nothing
   found it says so. [GEN, IMP-0006]
   **v10:** the window's question has these parts, in its language (SPEC-0369): whether to trust the
   project, by its name; the full path of the folder on a line of its own; that programs from the folder may
   start, some by themselves and without asking again, that language servers restart with all their
   functions and build files may be run to read the project, and that all these can read, change and delete
   the person's files; what was found, each with what it starts, or that nothing was found yet and what is
   added later may run too; what safe mode allows, and that commands typed in the Terminal still run. The command
   line and MCP keep their words. [GEN: decision of the panel of 2026-12-26]
   **3a. (v10) Names are not trusted either.** In the question, its answers and what the window says after an
   answer, a control character, a mark that changes the writing direction or another invisible character of a
   folder's name is shown as its code (`<U+202E>`), so it neither starts a line nor turns text round nor
   hides; a part of a path written from right to left stays in its place. What is trusted is the folder itself,
   whatever is shown. [STD: Unicode UAX #9 and UTR #36; rule 12]
4. **Native and accessible.** The question is a native alert of the platform, so screen readers and
   automation can answer it (unlike drawn dialogs, IMP-0005). [GEN]

### Safe mode
5. **Nothing of the project runs** in an untrusted project:
   - language servers start only when they are known to run nothing of the project (behaviour 9);
   - no build-tool sync: Maven and Gradle dependency resolution (SPEC-0149) is refused;
   - no run configurations, tests, tasks, profiling or debugging (SPEC-0087), no ESLint or Prettier
     from the project's `node_modules`, no package installation into the project's environment;
   - opening, editing, searching, the terminal and the database tools work as in a trusted
     project for the person at the window. [PO 2026-11-04, DOC] v6: Git no longer does; it reads
     only (behaviours 5a to 5c).
   - v2: agents (MCP clients) use no database connection or store of the project: a connection
     file is a file of the project, and its host, database file, keychain entry, tunnel and
     startup script are whatever the repository says (SPEC-0012 v3 behaviour 12). [rule 12]
   A refused action says why and how to trust: `Safe mode: <root> is not trusted, so Ferris IDEA
   runs none of its code. Trust it with "Trust Project…" in the banner …`. [IMP-0006]
   v10: the window says it in its own words and language, in the status bar and in the Run tab — `Not started: this
   project is in safe mode …`, for Git `Not done: … Your files are as they were` — with *Trust Project…* as the
   button of the answer (SPEC-0061 behaviour 74), which only asks. The sentence above stays that of the
   command line and MCP.
   **5a. Git reads only (v6).** A repository's own configuration can name programs: content
   filters, a file system monitor, converters and programs for differences, merge drivers, hooks,
   helpers for credentials, the `ssh` command, the signing program. In an untrusted project the
   status, file colours, gutter, differences, annotations, the log, commits and the list of
   branches are read with the Git library and the describing part of the configuration only
   (SPEC-0318 v12 behaviour 49), so none of them starts. A file that goes through a content filter
   (Git LFS) may show as modified, and changes inside a submodule are not shown. What only the
   `git` executable answers is left out of a view that shows more than that: commits ahead and
   behind, upstreams, tags and recent branches. [STD, GEN, rule 12]
   **5b. Git changes nothing (v6).** Everything that starts the `git` executable or changes the
   repository is refused before anything is written, in the window, over MCP and on a host:
   commit, stage, roll back, switch, create and other branch actions, merge, rebase, cherry-pick,
   stash (also its list), tags, undo, fetch, pull, push, remotes, outgoing commits, patches, and
   agents' worktrees. The refusal says why and how to trust: `Safe mode: <root> is not trusted, so
   Ferris IDEA only reads its repository …`. The source of merge-conflict events reports nothing.
   Cloning and New Project are not affected: the new folder has no configuration of its own yet.
   [STD, rule 12]
   **5c. The default (v6).** Opening a repository asks for the project's trust itself, and starting
   `git` needs a repository opened with trust; a new caller gets the reading form without doing
   anything. A trusted project works as before. [rule 12]
   **5d. Programs an agent starts (v11).** What behaviour 5 leaves open for the person at the window,
   the terminal above all, is not open for agents. In an untrusted project every MCP tool that
   starts a program, a shell or a command, here, in a container, in a cluster or on a remote host,
   is refused with the words of behaviour 5, after its right was checked and before anything
   starts. That is `run_command`, `terminal_command`, the run, build, test, profiling and package
   tools, `run_plugin_configuration`, `model_server_start`, `docker_compose`, `docker_container`,
   `docker_exec`, `devcontainer_up`, `kubernetes_exec`, `kubernetes_debug`, `kubernetes_workload`,
   `kubernetes_port_forward`, `remote_exec`, and starting or attaching a debugger, here and on a
   host. `set_ide_settings` does not change `shell` there, because that program starts later. The
   UI driver takes the rights `run` and `debug` as missing there, so a client neither types into a
   running terminal nor starts anything through the window, and gets the same words. Dry runs and
   reading stay free, and so does what only ends or removes something. Tools whose program is fixed
   and that need no trust are listed with the reason beside the effects table; a new tool with
   `run`, `debug` or an effect on processes fails the tests until it checks the trust or has its
   reason there. [rule 12, SPEC-0053]
   **5e. Said before the press (v12).** In a project in safe mode, on this machine or on a host, the buttons
   that behaviours 5 and 5b hold back show it before they are pressed: Run and Debug in the header, Commit,
   Commit and Push… and Rollback in the Commit window (SPEC-0063 behaviour 26).
   - **The mark** is one shield, the same on all of them and in the banner, on the icon or before the word;
     a marked button is not filled with the accent colour. It takes no room in the header.
   - **The words** *Held back: this project is in safe mode* and what does not happen stand in the button's
     tooltip, below Run and Debug while they have the keyboard focus after a key, and in the button's
     description for screen readers.
   - **The press** by mouse or key starts, saves and asks nothing. It gives the refusal of behaviour 5 at
     once, with *Trust Project…* as the button of the answer, which only asks; the refused action is not
     repeated after an answer. Rollback refuses before its list and its question, by every way to it. A marked
     button is never grey: also without a file to run or to commit the press says why.
   - In a trusted project the buttons look and work as without this behaviour, from the moment of the trust.
   [GEN: decision of the panel of 2026-12-26, rule 12]
6. **Remembered per path.** Trusted locations are kept in `trusted-projects.toml` in the user's
   settings folder (SPEC-0053), never in the project, written atomically when they change
   (SPEC-0262). Each entry is a path and whether it was trusted as a project or as a folder; a
   path is trusted when it equals an entry or lies below one (paths compared after resolving
   links). A trust file inside the checked project is ignored. [DOC, IMP-0004, IMP-0028]
6a. **(v8) One change at a time.** Adding and removing an entry reads the file afresh, changes it
   and writes it under one lock between processes (`trusted-projects.toml.lock`, with the rules of
   SPEC-0348 behaviours 68 and 68a), so a trust taken away in one process is not written back by
   another. Without the lock within 2 seconds nothing is changed and the reason is shown.
   [GEN, CLAUDE.md rule 12]
7. **Banner.** A window in safe mode shows a banner above the editors: that the project is in safe
   mode, what works and what does not until it is trusted (v10; until v9 what it would run, which the
   question names) and a *Trust Project…* button, which asks behaviour 2's
   question again without *Don't Open*. Trusting removes the banner at once and restarts the
   project's language servers with full options. [DOC] v12: it is two lines high at most. Where the room is
   short, first the note on the key (behaviour 7a) goes, then a shorter sentence stands; screen
   readers always have the whole one. The banner of a project on another machine is the same. [GEN: pictures of v10,
   five lines at a window of 1100 px]
7a. **(v9) By keyboard.** *Trust Project…* is also an action (`TrustProject`) in the File menu and in
   Find Action; the banner names Find Action's key in the keymap in use, in the window's
   language, with the action's title as Find Action lists it. It asks the banner's
   question, for a project on another machine that one's; nothing is trusted before the person
   answers. In a trusted project it only says so. Its effect is `trust`, so no client of the UI
   driver can run it (SPEC-0319 behaviour 49). [GEN, rule 12]
8. **Managing trust.** Settings › Appearance & Behavior › Trusted Locations (v3; until v2 under
   Build, Execution, Deployment) lists the
   entries (path, project or folder) and whether the current project is trusted and through which
   entry; Delete, or the button Remove on its row (SPEC-0126 v3 behaviour 3), removes an entry. Windows check their trust again when they become
   active, so a removed entry puts its projects back into safe mode. [DOC]
9. **Language servers in safe mode (v7)** (SPEC-0042). A server starts in an untrusted project only
   when it is known to run no program, script or module of the project; a server nobody has checked
   does not start, so one added later stays off until it is in the list below. [rule 12]
   - **Started, with these limits:**
     - typescript-language-server: the TypeScript installed with the server (`tsserver.path`), never
       the project's; from version 3 on, because older ones do not take that setting; no automatic
       download of type packages. TypeScript loads plugins of a `tsconfig.json` only from its own
       installation. vtsls (its own TypeScript) and TypeScript 7's `tsc --lsp` (which has no
       plugins): the same without the download;
     - pyright: the first Python on the search path of behaviour 9a, never the project's; an
       environment named in the project's configuration is read, not started;
     - gopls: the Go command starts no compiler, version control, other Go version, download or
       package driver (`CGO_ENABLED=0`, `GOVCS=*:off`, `-buildvcs=false`, `GOTOOLCHAIN=local`,
       `GOPROXY=off`, `GOPACKAGESDRIVER=off`); packages that are not on the machine stay unknown;
     - bash-language-server: ShellCheck and shfmt only by the full path found under behaviour 9a.
   - **Started as usual**, because they only read files: clangd (starts a project's compiler only
     when told with `--query-driver`, which Ferris IDEA never does, and leaves compiler plugins
     out), intelephense, the HTML, CSS, JSON, YAML and Dockerfile servers, lemminx, marksman, taplo.
   - **Not started**, with the reason in the message:
     - rust-analyzer: runs Cargo and rustup, whose settings in the project can name the compiler, a
       wrapper or a toolchain folder; its own settings file in the project can name programs too;
     - jdtls: runs annotation processors named in the project's Eclipse settings;
     - vue-language-server and svelteserver: load plugins and configuration scripts of the project;
     - Angular language server: older versions run the project's Angular compiler; templates go to
       the HTML server instead;
     - basedpyright: starts the interpreter of a `.venv` it finds in the project (pyright is used
       when it is installed);
     - pylsp, phpactor, solargraph: their configuration in the project names plugins or programs;
     - groovy-language-server: its compiler runs code that annotations in the sources name;
     - kotlin-language-server (Gradle or Maven), metals (sbt), sourcekit-lsp (`Package.swift`),
       lua-language-server (workspace plugins), the R language server (`.Rprofile`), ruby-lsp
       (Bundler), as before.
   Highlighting, folding, structure and search of Ferris IDEA itself work without a server.
   A server not started says so in the status bar when a file of its language opens, in the answer
   of what was asked, and over MCP and on a host: `<program> is not started in safe mode: <reason>
   (trust the project to use it)`; the button is in the banner (behaviour 7). The MCP tool
   `language_servers` reports `safe_mode` per server, and `selected` is the one that would start in
   this project. [OSS, DOC, GEN; own checks 2026-12-22 with programs that only leave a mark]
   **9a. Where a server looks (v7).** In safe mode the search path for a server, and the one the
   server gets, has no relative folder and none inside the project, and the server's working folder
   is the root of the file system (Windows: the system folder), not the project: programs, modules
   and version files a tool looks up in its working folder are not the project's. The project is
   given to the server as its workspace. [GEN, rule 12]
   **9b. Commands of a server (v7).** A code action that has the server carry out a command is
   refused in safe mode unless the server is one of TypeScript, Python or clangd, whose commands
   only change text: gopls offers to run tests and generators this way. [OSS, rule 12]

### Without a window
10. **Non-interactive trust.** Headless and test runs never ask:
    - `FERRIS_IDEA_TRUST_PROJECTS=all` trusts every project for the process; a list of paths
      (separated as in `PATH`) trusts those paths and everything below;
    - `ferris-idea ui <folder> --trust` and `ferris-idea mcp <folder> --trust` trust that folder for the
      process without remembering it;
    - `ferris-idea trust status <folder>`, `ferris-idea trust add <folder> [--folder]`,
      `ferris-idea trust list`, `ferris-idea trust remove <path>` read and change the remembered entries;
    - the window self-test trusts its own fixture folders for the process. [PO 2026-11-04]
    **10a. Not for hosted agents (v11).** `ferris-idea trust add` changes nothing and says why when a
    hosted agent of Ferris IDEA (SPEC-0348) started it, or when it cannot tell because the list of
    hosted agents cannot be read. It looks at the parent chain, as SPEC-0349 behaviour 3a does.
    `trust status`, `list` and `remove` stay free, scripts of the user work as before, and nothing
    is asked at the terminal. This guards against accidents and is **not a boundary**: a process
    with the user's whole shell can write the trust file itself. The boundaries are the agent's
    sandbox (SPEC-0347), which does not let it write there, and behaviour 5d. [GEN, rule 12]
11. **Headless MCP is gated too.** `ferris-idea mcp` applies safe mode to untrusted projects like the
    window; the library used by tests applies it only when the program switches it on, so unit
    tests see trusted projects. [GEN]

### MCP (ADR-0008)
12. **`project_trust`** (read): whether the workspace (or a given path) is trusted and through what
    (entry, environment, flag), whether safe mode is enforced in this process, what was found
    (behaviour 3), what safe mode blocks, the remembered entries and the file. [ADR-0008]
13. **`trust_project`** is a guarded action: `dry_run` defaults to true and only reports what would
    be trusted and what would then run; really trusting needs the agent right `trust` for the
    workspace in the user's grant file (SPEC-0053), which only the user can add. Without it the
    refusal names the exact entry to add. Every trust change through MCP is logged in
    `.ferris-idea/agent-log.jsonl`. `scope` is `project` (default) or `folder` (the parent folder of
    the path). After trusting, the project's language servers are restarted. [IMP-0028]
14. **`revoke_project_trust`** removes the entry for a path and says when the path stays trusted
    through a parent folder entry. v2: it needs the right `trust` like `trust_project`, because it
    changes the user's trust file (SPEC-0053 v8 behaviour 13; v1 asked for no right). [GEN, rule 12]

## Acceptance criteria
- **AK-1** Store: adding a project, adding a folder, a path below a folder entry is trusted, a
  sibling is not, removing an entry, a trust file inside the project is ignored, links resolved
  (`trust::tests`).
- **AK-2** Process overrides: `FERRIS_IDEA_TRUST_PROJECTS=all`, a path list, `--trust`; not enforced →
  everything trusted (`trust::tests`).
- **AK-3** Findings list the build files of behaviour 3 with what they run; an empty folder has
  none (`trust::tests`).
- **AK-4** Safe mode refuses run configurations, streamed runs and Maven/Gradle resolution with the
  safe-mode message; trusted projects run (`crates/core/tests/trust.rs`).
- **AK-5** Language servers in safe mode (v7): which start, with which limits, and which do not, with
  the reason; every server of the table is named, an unknown one does not start; Angular templates
  go to the HTML server; Ruby without `bundle exec` (`servers::safe_mode_tests`).
- **AK-6** MCP: `project_trust` reports state and findings; `trust_project` dry run without right,
  refusal without `trust` right, trust with it (entry written, log line); `revoke_project_trust`;
  `run_configuration` refused in an untrusted workspace with enforcement on
  (`crates/mcp/tests/it/protocol.rs`).
- **AK-7** Settings page model: Trusted Locations page in its group (v3: Appearance & Behavior), found by search
  (`settings_model::tests`); question text and answers (`trust_model::tests`).
- **AK-8** Hand test (round 5, no. 197): question with findings on first open, safe mode with
  banner and refused run, trust from the banner, entry in Settings, removal, second open asks no
  more.
- **AK-9 (v4, behaviour 2)** Unit test `trust_model::tests::dont_open_in_the_only_window_shows_the_welcome_window`:
  Don't Open in the only project window shows the Welcome window, with others open only that
  window goes, without a Welcome window (harness) the app quits. In the window (macOS, window
  check): start with an untrusted project, Don't Open or Escape: the Welcome window appears.
- **AK-10 (v6, behaviours 5a to 5c)** Over MCP, with a repository whose configuration names a
  program wherever Git takes one: no Git tool starts one in safe mode, the reading tools answer,
  the others refuse and name `trust_project`, the working file stays as it is; trusted, the
  filters run and nothing is refused for its trust (`crates/mcp/tests/it/safe_mode_git.rs`).
- **AK-11 (v6, behaviours 5a and 5b)** The same in the window: opening, gutter, annotations, a
  difference, the log, the history, the branches, the push dialog and the branch widget start
  nothing, and rolling back is refused (`crates/workbench/tests/safe_mode_git.rs`).
- **AK-12 (v6, behaviour 5b)** What Git carries out with the journal of SPEC-0389 (reset, merge,
  rebase, cherry-pick, revert, stash, pull), undo and redo are refused in safe mode, start no
  program the repository names and write nothing, the journal and Git's own folder included
  (`crates/vcs/tests/it/safe_mode.rs`).
- **AK-13 (v7, behaviours 9 and 9a)** With projects that name a program or module wherever a server
  takes one, no installed server runs one in safe mode, and no compiler starts
  (`crates/languages/tests/safe_mode_servers.rs`).
- **AK-14 (v7, behaviours 9 to 9b)** Over MCP and on a host in safe mode none of the servers of
  behaviour 9 that are not started runs, the answer names the reason, `selected` leaves them out,
  and trusting the project starts them (`crates/mcp/tests/it/safe_mode_servers.rs`; the search path,
  working folder and refused commands in `servers::safe_mode_tests`).
- **AK-15 (v8, behaviour 6a)** While one side adds 60 locations and another removes 60, no removed
  one is back and no added one is missing
  (`trust::tests::a_removal_beside_other_changes_holds`).
- **AK-16 (v9, behaviour 7a)** In a window in safe mode the action asks the question and trusts nothing
  on its own; it is in the File menu and in Find Action's list, and `invoke` refuses it
  (`crates/workbench/tests/local_window_safe_mode.rs`).
- **AK-17 (v10, behaviours 2, 3, 3a and 5)** In all four languages the question has the full path, every
  kind of finding with what it starts, the sentence on language servers and build files, and *Don’t Open*;
  a name with a line break, direction marks or Hebrew letters neither adds a line nor turns text round; both
  refusals are in the window's words with *Trust Project…* as the button, the sentence of the command line and MCP
  is the one of v9 (`trust_model::tests`, `crates/workbench/tests/safe_mode_git.rs`).
- **AK-18 (v11, behaviour 5d)** Over MCP with every right, in an untrusted project, the tools that start
  programs are refused with the words of behaviour 5 and nothing starts, the shell setting stays,
  and the UI driver does not take a control with the effect `run`; trusted, a command runs
  (`crates/mcp/tests/it/safe_mode_programs.rs`). Every row of the effects table with `run`, `debug`
  or processes checks the trust or is listed with its reason (`crates/mcp/tests/it/effects.rs`).
- **AK-19 (v11, behaviour 10a)** Below a hosted agent, and with a list that cannot be read, adding a
  trusted location is refused with the reason; without a hosted agent among the parents it is not
  (`agent_host::nested::tests`).
- **AK-20 (v12, behaviours 2, 5e and 7)** In safe mode Run, Debug, Commit, Commit and Push… and Rollback have the
  words in their description and tooltip, Run and Debug also below them with the keyboard focus; each press, by
  mouse and by key, gives the refusal with *Trust Project…*, asks nothing, saves nothing and trusts nothing;
  trusted, no mark and no words are left. The answers have the order of behaviour 2. In all four languages the
  banner has two lines at most at a width of 480 px (`crates/workbench/tests/safe_mode_shown.rs`,
  `trust_model::tests`, `held_back::tests`).

## Out of scope
v6: Git hooks (SPEC-0230) run in trusted projects only; until v5 they ran in untrusted ones too,
because a clone brings none, but a project can also come as an archive or a copied folder with its
`.git`. Plugins are trusted by the user, not by the project
(SPEC-0126). The terminal is the user's own typing. Adding a trusted location by hand in Settings
(use the banner or `ferris-idea trust add`). Projects created by Ferris IDEA being trusted automatically
(Ferris IDEA has no project wizard yet).

## Known deviations from the reference
- The question explains concretely what would run (behaviour 3) instead of a generic warning, and
  its default answer is safe mode, so pressing Return out of habit runs nothing (IMP-0006).
- The question is a native, accessible alert (IMP-0005).
- Trust survives any exit, because the trust file is written when it changes (IMP-0004).
- Agents can query trust, but trusting through MCP needs a right only the user can grant, and is
  logged (IMP-0028).
