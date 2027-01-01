# Changelog

All notable changes to Ferris IDEA. Format: [docs/design/CONTENT_STYLE_GUIDE.md](docs/design/CONTENT_STYLE_GUIDE.md) §7.

Ferris IDEA follows [Semantic Versioning](https://semver.org/); versions before 1.0.0 were `0.x`. Each
working day with merged user-visible changes gets a minor version; the date is the merge date on
`main` (Europe/Berlin). Versions are annotated Git tags (`vX.Y.Z`); from 1.0.0 on, released versions
also have a GitHub release with a signed macOS download. Versions up to v0.7.0 were cut
retroactively on 2026-11-06. The stage line follows the project maturity criteria in CONTENT_STYLE_GUIDE §5. Numbers in parentheses
are pull requests; a short hash marks a commit made without one.

## Unreleased

## Ferris IDEA v1.21.0 — 2027-01-02

Stage: stable

**Ferris IDEA in your language**, a preview beside your code, and agents that can keep working after you close the window.

- **Translation:** the window speaks German, Simplified Chinese and Bulgarian, chosen under Settings, Appearance, Language.
  The translations were made by AI and no native speaker has proofread them. What other programs say (Git, compilers,
  databases, language servers, agents) stays as they wrote it.
- **Preview beside the code** for Markdown, JSON, CSV and SVG, and pictures in a tab. One button in the top bar switches
  between code, split and preview. You can switch previews off. Agents read the same through the new MCP tool `preview_file`.
- **Agents go on without a window:** closing a project window now asks whether agents at work keep running or stop. Running
  agents stay visible, can be stopped, and tell you when they wait, fail or finish.
- **Settings › Tools › Permissions & Access** shows what agents may do in every project and takes rights back, with Undo.
- **Settings that lower security** say so and ask before they are switched on.
- **Lowers security:** a filter in Settings lists everything that is open, and what agents may do.
- **Two switches moved:** "Serve MCP to local agents over HTTP" and "Allow agents and scripts to operate the window" are
  now under Permissions & Access.

**What changes for you**

- **Closing a window:** the close button asks about agents and running programs, as Close Project does. Before, it ended them
  without a question.
- **After an agent or script operated the window,** Return waits until you have chosen yourself, with an arrow key, Tab, the
  mouse or by typing.
- **Security:** decisions by keyboard are checked more strictly, so that a key sent by another program counts for less.
  Please update.
- **By keyboard:** Change Sets, Knowledge, Memory, Approve and Run of the HTTP client, Find in Files and the Git log.
- **Stopping an agent or quitting** on a very busy computer now also ends the programs the agent started. From 1.19.0 to
  1.20.1 one of them could go on running unnoticed; under very heavy load this can still happen in rare cases.
- **Tests:** the reason of a failed test stands behind its line in the editor.
- **Screen readers** get more: the editor's lines and selection, the Welcome window, Git and Find in Files. The text of files
  that may hold credentials stays hidden unless you show it for one file.
- **Python:** completion, usages and problems work again with older versions of basedpyright.
- **Coloured icons** have their own colours (already in 1.20.1; red and blue were swapped from 1.16.0 to 1.20.0).

**Still limited**

- **Translation:** some rarer messages are still English, for example about the Java set-up, some database and connection
  errors and change sets. Logs, exported files and the answers to agents are English on purpose. In Bulgarian at a large zoom
  a few hints are cut. The phone apps are in English.
- **Agents without a window** run on this computer. Agents on a computer reached over SSH end with its window; you are asked
  first. The overview does not show the agents of paired computers yet.
- **Windows** stays an unsigned preview without an installer, tried only in virtual machines, not on a Windows 11 PC. Agents
  that Ferris IDEA hosts, the link to Claude Code, most debuggers and a local Docker engine do not work there yet.
  [The full list](https://github.com/DamienDrash/ferris-idea/blob/v1.21.0/docs/PACKAGING.md#windows-preview).
- **Intel Macs:** the download is Experimental. A contributor tested a test build of 1.19.0; it is not tested on our own
  hardware.
- **Linux:** the packages are unsigned, and the window was not checked on a real desktop, only on virtual ones. Agents need
  user namespaces ([how](https://github.com/DamienDrash/ferris-idea/blob/v1.21.0/packaging/linux/README.md#ai-agents-and-apparmor)).
- **Screen readers** still get only parts of the window.
- **Phones:** the apps were tested on a simulator, an emulator and, as development builds, on one iPhone. The iPhone app is
  not offered in France.

### Added
- Settings has a filter **Lowers security** under the search. It lists everything that lowers security with its state and what it exposes, and the rights agents hold in each project; an entry leads to its row (#2596)
- MCP tool `agent_rights`: which rights agents hold in this project, in plain words, and whether the two switches that let agents in from outside are on; with the right `recent-projects` also for your other projects. It reads only: no tool grants a right (#2595)
- Settings, Permissions & Access: lists the paired devices, such as a phone, with their rights in plain words; "Devices…" opens the list where you take them back. Showing the page never asks for your keychain (#2590)
- What a database tunnel, Git over SSH and a disconnected remote project say about their SSH connection is shown in German, simplified Chinese and Bulgarian (#2584)
- Why an SSH connection or pairing is refused (unknown or changed host key, no post-quantum key exchange) is shown in German, simplified Chinese and Bulgarian (#2583)
- The headings of the Search Everywhere list and why a JDK was chosen (Settings > Build Tools) are shown in German, simplified Chinese and Bulgarian (#2583)
- Why a cockpit tile has not enough data, why an entry of the Memory or Knowledge file is left out and why a change set refuses are shown in German, simplified Chinese and Bulgarian (#2582)
- Why a container, a dev container, Kubernetes, a remote host or a database cannot be used is shown in German, simplified Chinese and Bulgarian; what the program or server said stays as it is (#2581)
- What Ferris IDEA's own inspections find and the titles of their quick fixes are shown in German, simplified Chinese and Bulgarian: Problems window, tip at the caret, error stripe and context actions (#2580)
- The names and descriptions of the inspections are shown in German, simplified Chinese and Bulgarian (Settings, Problems, context actions); Search Everywhere now finds an inspection, by its translated or English name (#2577)
- **Editor**: the marks left of the text (run, breakpoint, folding, bookmark) have names for screen readers and are announced as the arrow keys go through them; the run mark is 24 px to hit (SPEC-0058) (#2555)
- **Tests**: after a run, the reason of a failed test stands behind its line in the editor and its mark in the gutter shows ✖, until the test passes (pytest, Jest, Vitest, JUnit) (SPEC-0088) (#2555)
- One button in the top bar shows a Markdown, JSON, CSV or SVG file as code, split or as its preview, chosen from a menu and remembered for each kind of file; the row of file tabs stays free (#2551)
- Previews can be switched off in that menu, with Undo, or with the setting Preview beside the code: the button, its keys and its menu entries are then gone (#2551)
- PNG, JPEG, GIF and WebP pictures open in a tab, and SVG files can be shown as a drawing beside their text: whole, in their own size, larger, smaller and dragged; nothing in an SVG runs and nothing is loaded (#2550)
- JSON files can be shown as a tree or a table and CSV files as a table beside their text; a missing comma in JSON is named with its line and can be put in with one click (#2539)
- Pictures of the project (PNG, JPEG, GIF, WebP, SVG) are drawn inside the Markdown preview; pictures from the web are never loaded and say so, and in safe mode **Show Pictures** asks first (#2537)
- Markdown files can be shown as Code, Split or Preview, from the View menu or with ⌥⌘4, ⌥⌘5 and ⌥⌘6 (Linux and Windows: Alt+Shift+4, Alt+Shift+5 and Alt+Shift+P); the line you write in and its place in the document are marked together (#2536)
- **Screen readers and credential files**: the text of a file such as `.env` stays hidden from screen readers; you can now show the text of one such file until it is closed: **Show Text to Screen Readers…** in Find Action, in View › Appearance or in the menu of its tab. Only you can answer the question; on Windows and Wayland it needs a click. Agents never read the file through the window (SPEC-0319) (#2534)
- The first time you keep agents running without a window, a box offers to stop each agent after 4 hours of running time; nothing is ticked for you, and a limit of your own in `agent-host.toml` stays (#2505)
- Each agent in the overview has a Stop button at its row, also when its project has no window (#2505)
- A system notification says when an agent without a window waits for an answer, fails or finishes: agent and project, never what it asks for (#2505)
- "Do this from now on" in the question about agents at work when a project window closes, and the setting behind it: Settings, System Settings, "When a window with working agents closes" (#2505)
- Closing a project window asks what becomes of agents at work: keep them running, stop them, or cancel (#2502)
- Agents that run without a window are always visible: at the Overview button of every other window, in the Welcome window, and on macOS on the icon in the Dock, whose menu shows and stops them; elsewhere the Welcome window stays in the task bar (#2502)
- Settings, Permissions & Access: says in how many projects agents may push, and lists the rights agents have on database connections in every project, in plain words, each with Remove and Undo (#2500)
- **Editor**: screen readers get the lines in view, the caret and the selection; the text of files that may hold credentials is held back (SPEC-0319) (#2499)
- Settings, Tools: the page "Permissions & Access" shows what agents may do in every project, in plain words, and takes rights back: one with a click or Space, or all of a project with "Withdraw All…"; both with Undo. No program can change anything there (#2498)
- Settings: every row that lowers security carries the badge "Lowers security" and says what becomes reachable; allowing force push and the classical SSH key exchange also say why they are on by default (#2487)
- Settings, Dev Containers: Undo for the switches Debugger and sudo (#2487)
- **AI Chat**: screen readers say once when an agent needs you, a turn or an answer is finished, or Allow once becomes active, also with the window closed (SPEC-0363) (#2484)
- **MCP tool `preview_file`** — what a Markdown, JSON, CSV, picture or SVG file shows, as data in pages: blocks with their links, the entries of a JSON value, rows of a table, kind and size of a picture. It reads the text in the editor, saved or not, runs nothing and fetches nothing (SPEC-0394) (#2481)

### Changed
- The question before an agent gets a right "always" names the page where you take it back, Settings › Tools › Permissions & Access (#2595)
- Settings: "Serve MCP to local agents over HTTP" and "Allow agents and scripts to operate the window" moved from AI Assistant to Permissions & Access, beside the rights of agents. Each still asks first and now names the file it is kept in (#2595)
- The other rows of the Agent Inbox, the install hints of language servers, the first changelist "Changes" and the terminal tab "Local" speak the language of the interface; agents over MCP keep the English (SPEC-0369) (#2587)
- Chinese says 智能体 for an AI agent everywhere; 代理 stays for the SSH agent and proxies (SPEC-0369) (#2587)
- Ctrl+Alt+Shift+0 (macOS ⌃⌥⇧0) is reserved and can no longer be given to an action (SPEC-0369 behaviour 37) (#2586)
- The headings of the Agent Inbox, the refusals of a remote host, a screen reader's names of two controls of Search Everywhere and the note where a database connector was tested speak the language of the interface (SPEC-0369) (#2585)
- After an agent or script operated the window, choose with an arrow key, Tab, the mouse or by typing before Return acts; a line on screen says so where it is needed (SPEC-0319) (#2579)
- Settings › Editor › Inspections: every inspection stands in one line below its language, with much more room for its name; the severity is a sign and a short word, the full name is in the tip. In a small or enlarged window the description stands below the list. Page Up and Page Down scroll a long description (#2578)
- A table of CSV or JSON that does not fit beside its code stands below it, and one that is too wide even there has a bar to roll it sideways (#2573)
- Why a language server is missing, how the Python interpreter was chosen, and the notes above Knowledge and Memory are shown in German, Chinese and Bulgarian (SPEC-0369) (#2572)
- Command warnings, names of Undo steps, the Build Project and Sync tabs, why notifications do not arrive and the queue announcement follow the language of the interface (SPEC-0369) (#2572)
- Refused window layout actions and the title of the Go to Declaration chooser speak the window's language (SPEC-0369) (#2572)
- The keymap page and Find Action show the names of actions in German, Chinese and Bulgarian; the search finds an action by the shown and by the English name (SPEC-0369) (#2571)
- The planning boards of the Tickets window (Scrum, Gantt, Eisenhower) speak the language of the interface (SPEC-0369) (#2570)
- The Change Sets, Knowledge and Memory windows speak the language of the interface; what they say about a decision follows a change of language (SPEC-0369) (#2569)
- Intentions, rename preview, the resource bundle editor, the change bar, the toolbar menus, the window buttons, Go to Declaration and what a delete keeps speak the language of the window (SPEC-0369) (#2568)
- The lines Ferris IDEA itself writes into the debug console, and the status line after a change of a tool window’s view mode, speak the language of the window; agents still read English (SPEC-0369) (#2568)
- Find in Files and Replace in Files, their counts and what a replacement leaves unchanged speak the language of the window (SPEC-0369) (#2568)
- Undo of file operations with its question and reasons, why an encoding is refused, and the test results tree speak the language of the window (SPEC-0369) (#2566)
- The project cockpit and the session history speak the language of the window (SPEC-0369) (#2565)
- The agents of the AI Chat window, the sign-in token of the Claude Agent and the emergency stop speak the language of the window (SPEC-0369) (#2564)
- The requests of an agent below the AI Chat conversation (approval, question, sign-in) speak the language of the window (SPEC-0369) (#2563)
- The build tool windows, Spring and the hierarchy speak the language of the interface (SPEC-0369) (#2563)
- Renaming in a database, schema comparison and the ER diagram speak the language of the interface (SPEC-0369) (#2562)
- The profiler, the debugger, running programs and run configurations speak the language of the interface (SPEC-0369) (#2561)
- The project popup, the inbox, Local History, TODO, line authors, window layouts, Go to File, file types, bookmarks, refactorings in JavaScript and TypeScript and further small views speak the language of the window (SPEC-0369) (#2560)
- Attaching to the AI chat from the editor, tabs and splits, notes of the editor, paired devices, Search Everywhere, build sync, the diff viewer’s actions, Find Usages, the terminal and the problem report speak the language of the window (SPEC-0369) (#2556)
- Room history and comments, pairing a device, the SSH section of the Welcome window and HTTP requests speak the language of the window (SPEC-0369) (#2554)
- The questions and notices about closing a window and quitting speak German, Chinese and Bulgarian; the preselected answer is the same, and the MCP tools keep answering in English (SPEC-0369, SPEC-0261) (#2553)
- The preview shows a small picture in the line of its text, code within a line on a surface of its own, how much a JSON object or array holds in words, and a sign for whether it shows the present text; its buttons also fit in a small window with large text (#2551)
- Project rooms speak the language of the window: links, roles, people, shared terminals and debug sessions (SPEC-0369) (#2545)
- What the queue of messages and Tickets refuse speaks the language of the window (SPEC-0369) (#2544)
- What containers, Kubernetes and remote hosts report speaks the language of the window (SPEC-0369) (#2543)
- What databases and stores refuse speaks the language of the window, also in the status bar and the notifications (SPEC-0369) (#2542)
- What the AI Assistant and the Claude setup report speaks the language of the window (SPEC-0369) (#2541)
- The card of an agent's error and the reason a deleted item cannot be undone speak the language of the window (SPEC-0369) (#2540)
- **Welcome window**: screen readers get the projects, SSH hosts, settings, plugins and the menu of the gear, and hear the chosen project and the window's answers (SPEC-0355) (#2532)
- **Knowledge and Memory**: all buttons work by keyboard. Keys sent by a program cannot confirm, change or delete a record; on Windows and Wayland, which do not say who sent a key, these buttons need a click (SPEC-0372, SPEC-0343) (#2531)
- Changelists, context actions and refactorings, annotations, commit history, plugin and safe-mode questions and database outcomes speak the window's language (SPEC-0369) (#2528)
- Git operations in the status bar and the questions before using a vault entry or switching with changes speak the window's language (SPEC-0369) (#2527)
- The find bar, the database system import, Endpoints, settings import and export, usage highlighting, Problems, bookmarks and Find Usages speak the language of the window (SPEC-0369) (#2526)
- What fetch, push, update and reset did is said in the window's language (SPEC-0369) (#2526)
- File encoding and line separators, plugin actions, undo of file operations, Python Packages, completion, Copy Path, documentation popups and the project popup speak the language of the window (SPEC-0369) (#2525)
- The Database window with its tree, the documentation of a connection, the titles of Rename and the definitions it opens speak the language of the interface (SPEC-0369) (#2524)
- Changing a value of a store such as Redis in the Services window speaks the language of the interface (SPEC-0369) (#2524)
- SQL consoles and files, the consoles of other stores, comparing schemas and Copy Table speak the language of the interface, the question before a statement that changes every row included (SPEC-0369) (#2523)
- The connection dialog, its hints, the result of Test Connection and the warning about a weaker SSL mode are shown in the language of the interface (SPEC-0369) (#2521)
- Settings speaks the language of the window also in its status line (what changed, Undo, Reset), in the sections of AI Assistant, on the pages Dev Containers, System Settings, Notifications and Advanced Settings, and when settings.toml was changed from outside (SPEC-0369) (#2520)
- What stands on the pages of Settings speaks the language of the window: help and answers, inspections, dictionaries, trusted locations, plugins and their permissions, the exceptions for SSH and the stored API key (SPEC-0369) (#2518)
- The names of the pages, groups and settings in Settings speak the language of the window; the search finds a page by the words shown and by the English ones (SPEC-0369) (#2517)
- The AI Chat window speaks the language of the window: conversation, field, queue, the changes of a turn, usage and limits (SPEC-0369) (#2515)
- The list of AI sessions, its menus, the states of a session and the rows of an agent's tool calls speak the language of the window (SPEC-0369) (#2515)
- What the containers window answers speaks the language of the window, and the note about paused live updates follows a change of language at once (SPEC-0369) (#2513)
- The Remote Host window, its files and transfers speak the language of the window (SPEC-0369) (#2513)
- A remote project speaks the language of the window: connection, opening, saving, running, debugging and ports (SPEC-0369) (#2512)
- The Tickets tool window, its boards, forms and refusals speak the language of the window (SPEC-0369) (#2511)
- The Problems tool window with its inspections, the counts at the editor, why a program has no debugger, and what the status bar says about breakpoints and run configurations speak the language of the window (SPEC-0369) (#2510)
- Generating, overriding and delegating in Java and Kotlin, the type and method hierarchy, rename, change signature, move and the undo of several files speak the language of the window (SPEC-0369) (#2510)
- The menus of a tool window and what the status bar says after an action (reformatting, imports, generating, Local History, copyright notice, replacing, call hierarchy) speak the language of the window (SPEC-0369) (#2509)
- **Change Sets**: every button and switch works by keyboard. Keys sent by a program cannot accept, reject or undo a change; on Windows and Wayland, which do not say who sent a key, these buttons and the switches need a click (SPEC-0340) (#2508)
- The context menus, the name fields of the Project tree, Paste and Move, the question before files are deleted and the reasons a file operation was refused speak the language of the window (SPEC-0369) (#2507)
- Themes with a plain name (Dark, Light, High Contrast), the tooltips of the icons beside the lines and the names a screen reader says for dialogs and popups follow the language of the window (SPEC-0369) (#2506)
- MCP tool `close_project` lists agents at work and closes over them only with `agents: stop`; keeping them running without a window stays the person's; `agent_host_list` says whether an agent's project has a window (#2505)
- **HTTP client**: Approve and Run works by keyboard: Tab in the Services window reaches it. Keys sent by a program cannot approve (SPEC-0096) (#2504)
- **Git log**: filters, switches and the branch actions work by keyboard: Tab from the branches goes to them. Screen readers get the commits, files, branches and menus (SPEC-0086) (#2503)
- **Branch popup**: screen readers hear the chosen branch, whether it is checked out and how far it is from its upstream (SPEC-0068) (#2503)
- Quitting while an agent works asks first, also without a project window; Return keeps the agents running (#2502)
- **Find in Files**: all options, scopes and the filter work by keyboard, and screen readers get the fields, options and matches (SPEC-0066) (#2501)
- Settings: a new address asks before it is used, for the AI endpoint, the completion endpoint and the reports of database problems; it names the address, and the API key when that goes there too (#2487)
- **Editor tabs**: the close button and the pin are easier to hit, and screen readers say a tab's name, path, unsaved changes and pin (SPEC-0059) (#2486)
- Settings: what lowers security asks in its row before it is switched on, by mouse and by keys, and says what becomes reachable: AI features, MCP over HTTP, operating the window, force push, the classical SSH key exchange, an own ProxyCommand and the two switches of Dev Containers (#2483)
- Settings, AI Assistant: every button is reached and pressed with the arrow keys and Enter, and speaks the interface language (#2480)
- Settings, Advanced Settings and Dev Containers: Tab reaches the search, the box and the field beside the rows (#2480)

### Fixed
- In Settings > Appearance the notes beside Editor color scheme, Language and the options below the themes are no longer cut in a small or enlarged window (SPEC-0369) (#2600)
- Stopping an agent and quitting also end the programs the agent started when the computer is very busy (SPEC-0393) (#2599)
- Screen readers announce the close button and the search field of Settings when they have the keys, and the buttons of every dialog also when something smaller lies below it (#2598)
- Settings: the line that says where a page is kept is never cut, also at 150 % in a small window (#2595)
- Python: completion, usages and problems also work with older versions of basedpyright, such as 1.31.7, that showed nothing before (SPEC-0170) (#2588)
- In a small window at a large zoom the focus line of the status bar shows each part whole or not at all, and Grammar and Style, Python Packages, Search Everywhere, New Project and Clone no longer cut their words (SPEC-0369) (#2587)
- In Chinese, the note about folders left out of a change of file properties says how many there were (SPEC-0369 behaviour 14) (#2586)
- In German, Chinese and Bulgarian windows, text that a small window at a large zoom cut or squeezed now breaks or stays inside: Search Everywhere, Run configurations, the tips of an empty editor, several Settings pages, the Git log and New Project (SPEC-0369) (#2585)
- The popup of a finding stays inside the window when its word stands near the right or lower edge (#2583)
- AI Chat: Tab reaches every button of a sign-in, and Open Settings or Sign in of a chat that cannot answer yet (SPEC-0363) (#2579)
- Settings › Editor › Inspections: rows no longer lie on top of each other, and Reset no longer runs out of the dialog. The examples in a description stand below the line they belong to (#2578)
- Rolling the rows of a wide table no longer rolls its columns too; SVG files have the icon of a picture (#2573)
- Replace in Files: the notes shown before a search are whole and scroll when the panel is low or enlarged (SPEC-0369) (#2572)
- Settings, AI Assistant: the names of the kinds of request fit into their buttons and the hint beside them wraps (SPEC-0369) (#2572)
- AI Chat: while it cannot answer yet, only the reason and the button stand there; the explanation of the message field no longer ends cut above them (SPEC-0363) (#2572)
- Settings: the list of pages is as wide as its longest name needs; where the window has no room for that, the name wraps instead of being cut (SPEC-0369, SPEC-0105) (#2572)
- Settings, AI Assistant: "Kind of request" shows its two choices in the language of the window (#2568)
- Settings: the question of "Approve with the keyboard" and other questions about exposing something stay in view with their answers when the page above them grows or the window changes size (#2553).
- In Bulgarian the words on the Save and Debug buttons of the header are shorter, so they stay visible in an enlarged window (SPEC-0061) (#2548)
- German, Chinese and Bulgarian use one word for the same thing across the window; "not connected" of the Remote Host window is shown whole; the test ids of the Database tree stay the same in every language (#2528)
- The close button of a project window asks about agents at work like Close Project; it ended them without a question (#2516)
- Closing the window of a project on another computer over SSH names the agents at work there, which end with it, and asks first (#2516)
- Settings, Advanced Settings: `=`, `-` and `+` typed into a text value are no longer lost (#2487)
- Settings: screen readers and scripts are told the page's area where it is, also after the page was scrolled (#2487)
- **Diff viewer**: Close Tab closes the difference in front instead of the file behind it (SPEC-0084) (#2486)
- Settings: MCP over HTTP that did not start is no longer shown as on; its row names the reason (#2483)
- Settings, Inspections: a long description no longer runs over the help and the status line; severity and Reset stay in view (#2483)
- Settings, Terminal: after Enter or → in the page list, a typed path goes into the field, not into the search (#2483)
- Settings, AI Assistant: Edit Agent Configuration no longer closes Settings when the file is missing; it says so and offers to create the file (#2480)

### Security
- Decisions by keyboard in the dialogs for sharing and pairing check more strictly that the key was meant for them (#2555)
- Decisions by keyboard in Settings check more strictly that the key was meant for them (#2555)
- Decisions by keyboard in the AI Chat window check more strictly that the key was meant for them (#2533)
- Settings: Undo and Reset of a setting that only you may change take no click and no key of a program any more (#2498)

## Ferris IDEA v1.20.1 — 2026-12-31

Stage: stable

Ferris IDEA v1.20.1 is a small security update. Please install it if you let agents or scripts operate the window.

- **Security:** An agent or script that you had allowed to operate the window could change protected settings without you. Now every key, click and text is checked directly before it is carried out. Operating the window is off by default. Details: [GHSA-9fx8-34cr-c7w7](https://github.com/DamienDrash/ferris-idea/security/advisories/GHSA-9fx8-34cr-c7w7).
- **Coloured icons** have their own colours again. Since v1.16.0 red and blue were swapped, so warnings were blue and information was orange.

**After the update:** if you ever let a program operate the window, look at Plugins, Dev Containers, Version Control, Trusted Locations and AI Assistant in Settings for changes you did not make.

### Fixed
- **Coloured icons have their own colours again** — red and blue were swapped in every coloured icon since v1.16.0: warnings were blue instead of amber, information was orange instead of blue, and the app icon in the Welcome window was brown instead of dark blue (SPEC-0060) (#2529)

### Security
- Each step of an automated sequence is checked again before it is carried out, and the answer says which steps were (SPEC-0319)

## Ferris IDEA v1.20.0 — 2026-12-30

Stage: stable

**All your projects and their agents in one place**, a rollback that keeps a copy first, and more of the window in your
language.

- **Overview:** a new tab lists your projects with their agent tasks: state, last message, changes, recorded checks and cost.
  Open it with the button left of the project's name or with Ctrl+Shift+Y (macOS: ⌥⌘9). A click takes you to a task or a
  project, and no other agent stops.
- **Waiting for you:** the overview starts with every request, question, sign-in and error that waits for you, the longest
  wait first. A command can be allowed once right there, when all of it is in view, and only by your own click or key.
- **Group and filter** the overview by project, state, computer or agent. The Welcome window has it too.
- **Rollback** in the Commit window names the files it takes back and first keeps their text in the Local History. If it
  cannot keep one, for example a file over 2 MB, it says which before anything changes.
- **Commit window:** one click on a file shows its difference, and the question of Rollback can be answered with the
  keyboard.
- **Deleted files** keep their row in the Project tree, struck through, with a button that brings them back.
- **Search Everywhere** opens a result with one click and says under the list what Return will do.

**What changes for you**

- **The Commit window, the Git log, branches, push and update, and the Containers window** speak German, Simplified Chinese
  and Bulgarian. Parts of the window are still English, and native speakers have not proofread these texts yet.
- **The empty editor, the diff viewer and the list of run configurations** speak these languages too.
- **The Services window** with results, data editor and export speaks these languages too.
- **Settings by mouse and by keyboard:** shortcuts, plugins, trusted locations and dictionaries have buttons on their rows,
  and margins and indentation have − and +. "Sessions and agents" applies at once.
- **AI Assistant settings:** Enter saves only the field you are in, and closing asks while a field is not applied.
- **Dialogs:** more of them have buttons, a click beside a dialog no longer reaches the window below, and Escape closes it.
- **Screen readers** get each answer of the status bar once and in full. This was tested by program, not yet heard with VoiceOver.
- **Agents of a server:** `ferris-idea serve` and `ferris-idea mcp` end the agents they host when they end.
- **Commit window:** the toolbar and its menus now work by keyboard alone, and screen readers get names for files, tick boxes and buttons.
- **Debugging Python** takes debugpy from your project's environment, such as `.venv`. If it is missing, the message names the command that installs it.
- **On Linux and Windows** Ctrl+D shows the diff in the Git log, Ctrl+Alt+Shift+C copies the revision number, and Ctrl+Enter in Find in Files opens the match and keeps the results.
- **Debugger:** the line where the program paused can be read well in Ferris IDEA's own light and dark themes.
- **Breakpoints and author records** no longer show up as files to commit. To share breakpoints, write `!breakpoints.toml` into `.ferris-idea/.gitignore`.
- **Security:** looking for debuggers no longer runs anything from the project's folder.
- **Limits and permissions** of agents and plugins are applied more reliably. Updating is recommended if you use them.
- **Linux:** the library zbus, used for the desktop's message bus, was updated because of the advisories
  RUSTSEC-2026-0740 and RUSTSEC-2026-0741.

**Still limited**

- **Agents end with their project window.** Closing the window or quitting Ferris IDEA stops them. You are asked first while one is
  still working.
- **The overview** does not show the agents of paired computers yet.
- **A deleted file's row** stays until the file is back or the window closes; many rows cannot be cleared at once yet.
- **Windows** stays an unsigned preview without an installer, tried only in virtual machines, not on a
  Windows 11 PC. Agents that Ferris IDEA hosts, the link to Claude Code, most debuggers and a local Docker
  engine do not work there yet.
  [The full list](https://github.com/DamienDrash/ferris-idea/blob/v1.20.0/docs/PACKAGING.md#windows-preview).
- **Intel Macs:** the download is Experimental. A contributor tested a test build of 1.19.0; it is not tested on our own hardware.
- **Linux:** the packages are unsigned, and the window was not checked on a real desktop, only on virtual ones.
- **Agents on Linux** need user namespaces. Ubuntu needs a restart or one command after the Debian
  package is installed; with the AppImage it is not possible there.
  [How](https://github.com/DamienDrash/ferris-idea/blob/v1.20.0/packaging/linux/README.md#ai-agents-and-apparmor).
- The sandbox for agents that need the network was tested on Linux with a made-up agent, not with a real
  one from an installed package.
- **Phones:** the apps were tested on a simulator, an emulator and, as development builds, on one iPhone.
  The iPhone app is not offered in France.
- **Screen readers** get only parts of the window; the editor's text is not among them.

Thank you to the project's very first sponsor.

### Added
- **Group and filter the overview, also in the Welcome window** — tasks stand by project, state, computer or agent, and a filter leaves those with your words; the grouping and what you folded are kept. *Waiting for you* is never shortened by it. The Welcome window has the overview as its last section, with the number of tasks that wait (SPEC-0392, SPEC-0355) (#2471)
- **Waiting for you, across all projects** — the overview starts with every request, question, sign-in and error that waits for you, the longest wait first. A command can be allowed once right there, when all of it is in view; only your own click or key allows it, never a message, a tool or a second click on a list that just moved (SPEC-0392) (#2469)
- Settings: plugins, trusted locations, feature registries and dictionaries have buttons on their rows to switch, remove and take back permissions, by mouse or with the arrow keys (#2457)
- **Overview of all projects and tasks** — a button left of the project's name, or Ctrl+Shift+Y (macOS: ⌥⌘9), opens a tab that lists every project with its agent tasks: state, last message, changes, recorded checks and cost. A click or Return brings a task or a project to the front, and no other agent stops (SPEC-0392) (#2454)
- **Commit window**: Rollback names the files it takes back and first keeps their text in the Local History, also for a project on another computer; if it cannot keep one, it says which before anything changes (SPEC-0063, SPEC-0318) (#2453)
- MCP: `git_rollback` keeps the text of files that are not open in the local history; `without_history` goes on when it cannot (SPEC-0063) (#2453)
- Screen readers speak each answer of the status bar once, as soon as it comes and in full (SPEC-0319) (#2450)
- A deleted file keeps its row in the Project tree, struck through, with a button that brings it back (SPEC-0275) (#2446)
- Settings, Keymap: a shortcut is added, removed and restored with buttons on its row, by mouse or with the arrow keys (#2441)
- Settings, Code Style and AI Assistant: the right margin, the indentation of each language and the terminal lines to attach have − and +, tabs and spaces two buttons; until now they changed by keyboard only (#2441)

### Changed
- **Commit window**: the toolbar works without a mouse: Tab reaches it, Left and Right go through its buttons, Space or Enter presses. Its menus open with the keyboard in them, and Escape leads back to the button (SPEC-0063) (#2473)
- **Commit window**: files, folders, tick boxes, buttons and fields have names for screen readers, and a tick box above several files tells them how many are ticked (SPEC-0063) (#2473)
- The Services tool window (results, data editor, export, plan, schema diff, ports), the values of the settings page Editor Tabs and a settings search without a result speak the language of the window (SPEC-0369) (#2472)
- The empty editor, the project tree's own entries, the list of run configurations, the status bar's indentation and the diff viewer speak the language of the window (SPEC-0369) (#2470)
- **Commit window**: one click on a file shows its difference while the keyboard stays in the list, and the folder stands below the name (SPEC-0063, SPEC-0084) (#2465)
- **Commit window**: the question of Rollback can be answered with the keyboard; Cancel is selected first (SPEC-0063) (#2465)
- Settings, AI Assistant: "Sessions and agents" applies at once and is reached with the arrow keys; approving with the keyboard is switched on only after a question that names the risk (#2457)
- Logs, details and files beside the list of the Containers tool window speak the language of the window (SPEC-0369) (#2445)
- The Containers tool window speaks the language of the window: list, menu, fields and what asks before it removes something; that question stands whole under the header now (SPEC-0369) (#2445)
- The window title of a project on this computer, the line that says where the keyboard is, the Share button and Services in the macOS menu speak the language of the window (SPEC-0369) (#2444)
- The Git log speaks the language of the window: filters, list, details, the branches pane and the menu of a commit with the ways of Reset (SPEC-0369) (#2444)
- **Search Everywhere**: one click opens a result, and the second click of a double click no longer moves the caret (SPEC-0067) (#2439)
- **Search Everywhere** says under the list what Return will do, and that safe mode will refuse it (SPEC-0067) (#2439)
- The branch popup and what can be done with a branch speak the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2437)
- The Commit tool window speaks the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2437)
- The Push and Update Project dialogs, the questions of a rollback and of deleting a merged branch, and the stash popup speak the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2437)
- The VCS Operations popup, the list of what an update brought, the stash dialog and the interactive rebase speak the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2437)
- The German, Simplified Chinese and Bulgarian texts use one word for one thing and one form of address (SPEC-0369) (#2437)
- The changelists of the Commit tool window speak the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2435)

### Fixed
- Debugging Python uses the debugpy of your project's environment, such as `.venv`, and no longer only the one of the `python3` on your `PATH`. If debugpy is missing, the message names the Python and the command that installs it (#2474)
- Git log on Linux and Windows: Ctrl+D shows the diff and Ctrl+Alt+Shift+C copies the revision number; until now only the Mac keys worked (#2474)
- Find in Files on Linux and Windows: Ctrl+Enter pins the results and opens the match (#2474)
- Debugger: the code on the line where the program paused, and the values beside it, can be read in Ferris IDEA's own light and dark themes (#2474)
- Breakpoints and the record of who changed which line (`breakpoints.toml`, `attribution.json`) no longer show up as files to commit; lines you added to `.ferris-idea/.gitignore` stay, and `!breakpoints.toml` there keeps sharing the breakpoints (#2474)
- Resource bundle editor, rename preview, interactive rebase, Stash Changes, Attach to Process and the field for a new name have buttons: until now they could only be left, and most only be confirmed, by keyboard (SPEC-0275) (#2464)
- A click beside any dialog no longer reaches the window below, and Escape closes the dialog whatever was clicked last (SPEC-0275) (#2464)
- Settings, AI Assistant: Enter in a field no longer saves what is half typed in another one, and closing asks while a field is not applied (#2457)
- Settings, Plugins: a plugin with only some of its permissions can lose them without getting the others first (#2457)
- Settings: the page header, the help texts of System Settings and the search field are no longer cut off at a larger zoom or in German and Bulgarian (#2457)
- `ferris-idea serve` and `ferris-idea mcp` end the agents they host, with the programs those started, when they end themselves (SPEC-0393) (#2452)
- Settings, Font: Tab reaches the size, the line spacing, their − and +, the ligatures and the preview, and the one with the focus is outlined; a number typed is applied when its field is left, by Tab or by a click, and marked "not applied" until then; the list of fonts and the preview have a border that can be seen (#2441)
- Settings, Keymap: a click on another row while a shortcut is recorded ends the recording; until now the other action got the key (#2441)
- macOS shows its own entries of the Window menu and its file dialogs in the system's language when Ferris IDEA has it, instead of always in English (SPEC-0282) (#2436)
- The cap on the running time of an agent session (`session_seconds`) also ends a turn in which the agent reports nothing (SPEC-0393) (#2434)

### Security
- Looking for debuggers no longer runs anything from the project's folder (#2474)
- Linux: a faulty message on the desktop's message bus can no longer use up the memory of Ferris IDEA or cut it off from the keyring, file dialogs and the screen reader (RUSTSEC-2026-0740, RUSTSEC-2026-0741) (#2456)

## Ferris IDEA v1.19.1 — 2026-12-29

Stage: stable

This version repairs one fault of 1.19.0. **Updating is recommended if you let agents work.**

- **Closing a project window ends its agents.** In 1.19.0 an agent could go on working in the project, unseen, after
  "Stop and Close": most often when AI Chat had been open, and also when the agent was only just starting.
  It kept the rights it had and got no new ones.
  The notes of 1.19.0 said that closing the window ends the agents; in these cases that was not true.
- **Until you update:** wait until the agent has started, and stop it before you close its window.

Nothing else has changed since [1.19.0](https://github.com/DamienDrash/ferris-idea/releases/tag/v1.19.0).

### Fixed
- An agent that is still starting when its project window closes, or when Ferris IDEA quits, ends too (SPEC-0393)
- Closing a project window ends the agents of that project, as the question before closing says (SPEC-0393) (#2438)

## Ferris IDEA v1.19.0 — 2026-12-29

Stage: stable

**Updating is recommended**, above all if you let agents work or use a Git repository that keeps its files in another folder.

- **Agents end when you end them.** Stopping an agent, closing its project window and quitting Ferris IDEA now also end the
  programs the agent started.
- **Git actions** work on the right repository when it keeps its files in another folder.
- **Debug** asks for trust in every project you have not trusted.

**What changes for you**

- **Intel Macs** have a download, `FerrisIDEA-1.19.0-macos-x86_64.dmg`, signed and notarized. It is Experimental: a
  contributor, pengpercy, tested a test build of it on a MacBook Pro (15,1) with macOS 15.8.5; it is not tested on our own
  hardware.
- **Menus, tooltips, breakpoints, run configurations and the merge view** speak German, Simplified Chinese and
  Bulgarian. Much of the window is still English, and native speakers have not proofread these texts yet.
- **Safe mode** says before the press that Run, Debug and Commit are held back.
- **Empty places** in Run, Database and Search say what to do next.
- **Settings:** the search finds words in any order, and a text not saved yet is marked "not applied".
- **Settings** name the last change at the foot, and Undo takes it back.
- **Bring Back:** after a delete in the Project tree, a button in the status bar puts the files back.
- **Search Everywhere** tells screen readers what its field, tabs and results are, and the marked result is no longer cut off.
- **Replace in Files:** Replace, Replace All and Close can be reached with Tab.
- **Most text fields and tick boxes** have clearer borders in Ferris IDEA Dark and Light.
- A `settings.toml` that is a symbolic link stays one.
- **The notice at the end of a turn** stays until you are back, and the focus outline shows in Darcula.
- **Agents** find six short guides over MCP for work in several steps; a guide grants no right.
- **Agents** can ask for an overview of the project's sessions with the new tool `projects_overview`.
- **The caret** in an empty field stands before the hint. Reported by ekovovo.
- **Libraries** for Git, XML, system information and syntax parsing were updated to new major versions.

**Still limited**

- **Windows** stays an unsigned preview without an installer, tried only in virtual machines, not on a
  Windows 11 PC. Agents that Ferris IDEA hosts, the link to Claude Code, most debuggers and a local Docker
  engine do not work there yet.
  [The full list](https://github.com/DamienDrash/ferris-idea/blob/v1.19.0/docs/PACKAGING.md#windows-preview).
- **Linux:** the packages are unsigned, and the window was not checked on a real desktop, only on virtual ones.
- **Agents on Linux** need user namespaces. Ubuntu needs a restart or one command after the Debian
  package is installed; with the AppImage it is not possible there.
  [How](https://github.com/DamienDrash/ferris-idea/blob/v1.19.0/packaging/linux/README.md#ai-agents-and-apparmor).
- The sandbox for agents that need the network was tested on Linux with a made-up agent, not with a real
  one from an installed package.
- **Phones:** the apps were tested on a simulator, an emulator and, as development builds, on one iPhone.
  The iPhone app is not offered in France.
- **Screen readers** get only parts of the window; the editor's text is not among them.

### Added
- **Bring Back**: after a delete in the Project tree the status bar has a button that puts the files back (SPEC-0275) (#2428)
- Settings: a line at the foot names the last change with both values and the file it is saved in, and Undo takes it back (SPEC-0388) (#2421)
- **MCP tool `projects_overview`** — every agent session of the project with its state, changes, recorded checks and cost. Other projects are listed only with the right `portfolio`, by folder name and with numbers only (SPEC-0392) (#2413)
- **A download for Intel Macs** (`FerrisIDEA-<version>-macos-x86_64.dmg`), signed and notarized. It is Experimental: a contributor tested a test build of it on a MacBook Pro (15,1) with macOS 15.8.5; it is not tested on our own hardware (#2406)
- The MCP server offers six short guides (skills) for work in several steps, such as renaming with a preview, narrowing down a fault at a breakpoint or changing a database table; clients such as Claude Code list and load them, each names the rights it needs, and none grants one (SPEC-0391) (#2404)

### Changed
- The merge view speaks the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2431)
- The dialog Run/Debug Configurations speaks the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2430)
- The breakpoint popup and the Breakpoints dialog speak the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2427)
- Ferris IDEA Dark and Ferris IDEA Light: the borders of text fields and tick boxes are easy to see, at least 3 : 1 against what is beside them (#2426)
- **Search Everywhere for screen readers**: the field, tabs, switches and results have roles, names and states (SPEC-0067) (#2424)
- The tooltips of the buttons speak the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2423)
- The menus speak the language of the window: German, Simplified Chinese and Bulgarian (SPEC-0369) (#2422)
- Settings: "Reset Page…" (was "Restore defaults") asks first, says how many settings it resets and can be undone (SPEC-0388) (#2421)
- Settings: the search matches each word by itself, in any order and also in the plural, together with the page's name: "size font" goes to the font size, "warnings" to Inspections, "dark mode" to Appearance (SPEC-0388) (#2417)
- Settings: the title, the search field, "Revert changes", "Restore defaults" and the close button follow the interface language; the names and texts of most pages are still English (SPEC-0388) (#2412)
- **Empty Run window** says what to do and has a button for it: choose what to run, or add a run configuration (SPEC-0087) (#2409)
- **Search Everywhere without a result** offers the next place to look; Enter or a click takes it (SPEC-0067) (#2409)
- **Empty Database window** speaks the language of the window (SPEC-0089) (#2409)
- In a project in safe mode, Run, Debug, Commit, Commit and Push… and Rollback carry a shield and say before you press them that they are held back; the Commit window says it above the message. The press refuses at once, saves and asks nothing, and offers "Trust Project…", which only asks (SPEC-0278, SPEC-0063) (#2396)
- The safe mode banner is two lines high at most and names the key for "Trust Project…" in your language (SPEC-0278) (#2396)
- The trust question offers "Trust Project" before the wider "Trust Every Project in …" (SPEC-0278) (#2396)
- The questions before a rollback and about deleting a merged branch are written in the normal text color (SPEC-0061) (#2396)

### Fixed
- Replace in Files: Replace, Replace All and Close are reached with Tab and pressed with Enter or Space; until now they needed the mouse (#2425)
- **Search Everywhere**: the marked result keeps its right edge inside the list (SPEC-0067) (#2424)
- **Screen readers on Windows and Linux** get the words of plain labels, such as the state of a pairing or of an agent; they had no name there (SPEC-0319) (#2418)
- Settings: Protected branches and Shell path are saved when you leave the field, and text not saved yet is marked "not applied", so no branch looks protected that is not. Esc restores the saved value (SPEC-0129) (#2416)
- Settings: the Language row no longer says "100 % translated" for a program that is mostly English; it names the share of the texts prepared for translation and which parts those are (SPEC-0369) (#2415)
- Closing a project window always ends its agents, as the question before it says (#2414)
- Git actions also work in a repository that keeps its files in another folder (#2411)
- Notify when a turn ends: the notice of the session shown stays until you are back in the window; until now it went again at once (SPEC-0388) (#2408)
- Settings: the outline of the control that has the keys can be seen in the Darcula theme too (SPEC-0388) (#2408)
- Stopping an agent also ends the programs it started, and quitting Ferris IDEA ends every agent hosted by it (SPEC-0393) (#2405)
- **The caret** of an empty search field stands before the hint, not inside its first letter; reported by ekovovo (#2403)
- A `settings.toml` that is a symbolic link, for example into a folder of dotfiles, stays a link: a changed setting is written to the file it leads to, and one that leads nowhere is left alone with the reason in the status bar (SPEC-0129) (#2402)
- When the window loses the focus and a file could not be saved, the status bar now always says so and names the file, also while the project's session is busy (SPEC-0026) (#2396)

### Security
- Settings: agents and scripts that operate the window can no longer switch on by "Revert changes" or "Restore defaults" what only you may switch on (SPEC-0388) (#2421)
- Debug asks for trust in every untrusted project (SPEC-0278) (#2396)

## Ferris IDEA v1.18.0 — 2026-12-29

Stage: stable

**Update if you use an earlier version.** In rare cases a commit or a branch switch in Ferris IDEA could lose
changes. This affects every version from v0.2.0 to v1.17.0 and is repaired here.
If you come from v1.16.0 or earlier, you also get the security repairs of v1.17.0.

**What could be lost**

- **A quick second change.** If a file was changed again within the second in which it was staged or
  committed, and its length stayed the same, the next commit or branch switch could hide that change, also from
  `git status`. A later branch switch could then overwrite it.
- **What another program staged at the same moment** as a commit or a branch switch could drop out of the Git index.
- **After the update:** a change that an earlier version already hid shows up once the file is written again.
- **Projects on another computer:** update Ferris IDEA there too, because it commits and switches there.

**New for Rust**

- **Generate…** writes `new`, getters or setters for the fields of a struct that you choose. It needs no language server.
- **Optimize Imports** sorts the `use` declarations as rustfmt does and removes duplicates. In a saved file of
  a trusted Cargo project it also removes unused imports, when a fresh `cargo check` calls them unused. An import
  that tests or another configuration may need stays, and the status bar says why.

Both were contributed by shihuili1218.

**Repaired in the window**

- **Menus** open right under their buttons, and a second click on the button closes them.
- **The mouse pointer** is the text pointer over text in the editor, text fields, the commit message and the terminal.
- **The branch popup** shows long names shortened in the middle, with the whole name below the list, and its filter
  looks and works like a text field.
- **A branch switch right after another one** is no longer refused in a clean repository.

pengpercy reported the misplaced menus, the pointer and the branch popup.

**What changes for you**

- **Lists with check boxes** have Cancel and OK. A double click no longer takes the rows.
- **Self-hosted server:** the audit log has two entries for an answered AI request, one before it goes to the
  provider and one with its outcome. A request that cannot be recorded is not sent.

**Still limited**

- **Rust:** in a project on another computer, Optimize Imports only sorts and removes duplicates. Generate… leaves
  out tuple structs.
- **Windows** stays an unsigned preview without an installer, tried only in virtual machines, not on a
  Windows 11 PC. Agents that Ferris IDEA hosts, the link to Claude Code, most debuggers and a local Docker
  engine do not work there yet.
  [The full list](https://github.com/DamienDrash/ferris-idea/blob/v1.18.0/docs/PACKAGING.md#windows-preview).
- **Linux:** the packages are unsigned, and the window was not checked on a real desktop, only on virtual ones.
- **Agents on Linux** need user namespaces. Ubuntu needs a restart or one command after the Debian
  package is installed; with the AppImage it is not possible there.
  [How](https://github.com/DamienDrash/ferris-idea/blob/v1.18.0/packaging/linux/README.md#ai-agents-and-apparmor).
- The sandbox for agents that need the network was tested on Linux with a made-up agent, not with a real
  one from an installed package.
- **Intel Macs** have no download yet.
- **Phones:** the apps were tested on a simulator, an emulator and, as development builds, on one iPhone.
  The iPhone app is not offered in France.
- **Screen readers** get only parts of the window; the editor's text is not among them.

### Added
- Optimize Imports also removes unused imports in a saved Rust file of a trusted Cargo project, when a fresh `cargo check` calls them unused. What tests or another configuration may need stays, with the reason. Contributed by shihuili1218 (SPEC-0075) (#2391)
- Optimize Imports works in Rust files, in the editor, in Reformat File and over MCP (`optimize_imports`): it sorts `use` declarations as rustfmt does and removes exact duplicates. Contributed by shihuili1218 (SPEC-0075) (#2390)
- Generate… in a Rust struct writes `new`, getters or setters for the fields you choose, in the editor and over MCP (`generate_choices`, `generate_code`), without a language server. Contributed by shihuili1218 (SPEC-0122) (#2383)

### Changed
- Lists with check boxes, such as the fields of Generate…, have Cancel and OK, and a double click no longer takes the rows, because its first click had already changed one (SPEC-0122) (#2388)

### Fixed
- A second click on a button closes the menu or popup it opened, instead of opening it again: Settings, Run's More, the project, branch and run widgets, tool window options, Git log filters, AI Chat and more (SPEC-0061) (#2388)
- A branch switch right after another one is no longer refused in a clean repository: the Git index is read as it is on disk (SPEC-0035) (#2386)
- A commit or branch switch keeps what another program staged at the same moment, and never removes another Git process's lock on the index (SPEC-0034, SPEC-0035) (#2386)
- A file changed to text of the same length within a second of being staged or committed stays visible as changed after the next commit or branch switch, so a later switch cannot overwrite it (SPEC-0034) (#2386)
- The mouse has the text pointer over text in the editor, text fields, the commit message and the terminal, and the pointing hand over a name while ⌘ (Ctrl) is held; reported by pengpercy (SPEC-0061) (#2384)
- The menus of Settings, Run's More, a tool window's Options, the Project view and the Git log's filters open right under their buttons; reported by pengpercy (SPEC-0061) (#2384)
- The branch popup's filter looks and works like a text field, and long branch names are shortened in the middle with the whole name below the list; reported by pengpercy (SPEC-0068) (#2384)
- Ctrl+Enter in the branch popup merges the selected branch on Linux and Windows, as the popup says (SPEC-0068) (#2384)

### Security
- A self-hosted server writes an AI agent's request to the audit log before it goes to the provider, and its outcome before the agent has the whole answer; a request that cannot be recorded is not sent (SPEC-0386) (#2387)

## Ferris IDEA v1.17.0 — 2026-12-28

Stage: stable

**Update if you use an earlier version.** This version closes security gaps and stops several ways in
which unsaved or changed text could be overwritten without a question.

**Your work is safer**

- **Saving asks.** When another program changed a file you are editing, you can compare, overwrite, load
  the other version or cancel. Before, a second save overwrote it. Save All and saving on closing leave
  such a file alone and name it.
- **Git asks.** Switching a branch looks at text that is not saved yet. If something is in the way,
  nothing happens until you answer, and Cancel is selected.
- **The same holds for merge, rebase, cherry-pick, revert and reset.** Before, your next save could
  write the old text over what they had brought in.
- **And for Update Project,** after it fetched.
- **Deleted files come back.** Local History on a folder lists its deleted files and restores them.

**New**

- **Names instead of riddles.** The buttons of the side bars and Save, Run, Debug and Stop show their
  names. View › Appearance › Button Names switches them off.
- **From area to area by key.** Ctrl+Alt+Page Down and Page Up (macOS ⌥F6 and ⌥⇧F6) go round the
  window; a frame and the status bar show where the keyboard is.
- **Answers that stay.** What an action did, or why it was refused, stays in the status bar until your
  next action, with a button where there is something to do.
- **Readable commands.** Usages, the Git log, test results and database rows are laid out for people in a
  terminal. Scripts and pipes get the same bytes as before.
- **Try it first.** [A page in the browser](https://damiendrash.github.io/ferris-idea/try/) opens the editor with a
  sample project. It is not the full IDE.

**Repaired**

- **The trust question comes for every new project,** also from the Welcome window, File › Open and the
  recent projects. Before, only the first project after a start was asked about.
- **macOS:** Ferris IDEA no longer crashes when a window closes on a Mac with a Touch Bar; this was not tried
  on such a Mac yet. A double click on the empty part of the header zooms the window on macOS 15 too.
- **Linux passwords:** a locked keyring is asked to open instead of reporting a missing password, and saved
  database passwords work on KDE after you sign in.
- **Linux windows:** a new window fits its screen on KDE, and typing ÄÖ quickly on GNOME no longer opens the search.
- **Save As… and Update Project:** Save As… works again, and Update Project has buttons.

**What changes for you**

- **Projects on another computer:** update the window and the Ferris IDEA there together. An older one is
  refused when you open the project, and the message says what to do.
- **AI on another computer needs https.** An `http` address works only for this computer now. If you used one
  with an API key, replace the key: it was sent unencrypted.
- **Agents need your trust to start programs.** In a project you have not trusted, an agent's tools start
  none, whatever rights it has.
- **Merge and checkout with changes in the way** select Cancel at first, no longer the automatic way.
- **The side bars are wider** (52 px) while the names are shown.

**Still limited**

- **Windows** stays an unsigned preview without an installer, tried only in virtual machines, not on a
  Windows 11 PC. Agents that Ferris IDEA hosts, the link to Claude Code, most debuggers and a local Docker
  engine do not work there yet.
  [The full list](https://github.com/DamienDrash/ferris-idea/blob/v1.17.0/docs/PACKAGING.md#windows-preview).
- **Linux:** the packages are unsigned, and the window was not checked on a real desktop, only on virtual ones.
- **Agents on Linux** need user namespaces. Ubuntu needs a restart or one command after the Debian
  package is installed; with the AppImage it is not possible there.
  [How](https://github.com/DamienDrash/ferris-idea/blob/v1.17.0/packaging/linux/README.md#ai-agents-and-apparmor).
- The sandbox for agents that need the network was tested on Linux with a made-up agent, not with a real
  one from an installed package.
- **Intel Macs** have no download yet.
- **Phones:** the apps were tested on a simulator, an emulator and, as development builds, on one iPhone.
  The iPhone app is not offered in France.
- **Screen readers** get only parts of the window; the editor's text is not among them.

### Added
- The macOS release scripts can also build a signed and notarized DMG for Intel Macs, as an optional file of a release; no release has it yet. Contributed by pengpercy and shihuili1218 (SPEC-0282) (#2360)
- `ferris-idea git log` draws the history with its branches and merges at a terminal, with the day in your time zone (SPEC-0366) (#2358)
- Test runs and test reports show at a terminal what failed first and why, and database queries show their rows as a table that fits the terminal: `ferris-idea execution run-configuration`, `execution parse-test-report`, `database run-sql` and `database read-table-data` (SPEC-0366) (#2358)
- `ferris-idea code find-usages` shows its answer at a terminal as a readable list by file, in the terminal's own colors; `--linear`, `FERRIS_IDEA_LINEAR=1` or `TERM=dumb` gives plain sentences for screen readers, and `--json` and redirected output stay as they were (SPEC-0366) (#2358)
- The buttons of the two side bars show the name of their window and its key under the icon. What does not fit goes under "…", whose list now works with the arrow keys and Return; the right bar gets a "…" when it needs one (SPEC-0061) (#2350)
- Save, Run, Debug and Stop in the header have their word beside the icon; Save is a new button that saves every changed file (SPEC-0061) (#2350)
- View › Appearance › Button Names, also in Settings › Appearance, switches names and words off; the side bars and the header then look as before (SPEC-0061) (#2350)
- Search Everywhere finds a tool window by its name in your language as well as by its English name (SPEC-0061) (#2350)
- The README and the start page of the documentation, in all ten languages, link to the page to try the editor in the browser: a sample project and a SQLite database, without installation; it is not the full IDE (SPEC-0390) (#2344)
- An answer in the status bar can have a button: a run refused in safe mode offers "Trust Project…", which only opens the question. Alt+A (macOS ⌥⌘A) presses the button, a cross dismisses the answer (SPEC-0061) (#2313)
- In Notifications the arrow keys choose a row and Return presses its button (SPEC-0061) (#2313)
- View › Appearance › Success Notes hides messages about things that went well; failures always show (SPEC-0061) (#2313)
- Ctrl+Alt+Page Down and Page Up (macOS ⌥F6 and ⌥⇧F6) move the keyboard round the toolbar, the safe mode bar, the side bars, the shown tool windows, the editor and the status bar, from the terminal as well; the buttons there work with Tab, the arrows and Return (SPEC-0275) (#2304)
- A frame shows the area with the keyboard focus, and the status bar names it with the next keys; View › Appearance › Focus Line switches the line off (SPEC-0061) (#2304)
- Notifications, AI Chat and Database open, get the focus and hide with Alt+Shift+1, 2 and 3 (macOS ⌥⌘1, 2 and 3), from the terminal as well; the keys can be changed in the settings (SPEC-0028) (#2297)
- Agents list the deleted files of a folder with `local_history` and bring one back with `restore_local_revision` (SPEC-0044) (#2293)
- Local History › Show History on a folder lists its deleted files and puts one back, by keys or mouse, also in safe mode (SPEC-0085) (#2293)
- The question before a branch switch that clashes with your changes can show both versions side by side (SPEC-0231) (#2291)
- Ctrl+Shift+` (⌃⇧` on macOS) opens the Git branches (SPEC-0028) (#2289)

### Changed
- Git tools for agents that change the working tree name every file with unsaved text instead of the first, also in a repository above the workspace (SPEC-0220) (#2365)
- A project on another computer needs a Ferris IDEA there that looks at unsaved text before Update Project joins the upstream; an older one is refused when the project is opened, with the sentence to update it (SPEC-0318) (#2365)
- The question whether you trust a project says in your language what trusting means: the full path of the folder, that programs from it may start by themselves, that language servers restart with all their functions and build files may be run, and what each file that was found starts (SPEC-0278) (#2362)
- What safe mode refuses is said in your language, for example that Git changed nothing, with "Trust Project…" as the button also for Git; the command line and MCP keep their words (SPEC-0278) (#2362)
- The icon of the selected side bar button has the color of its name (SPEC-0061) (#2362)
- The questions about saving over a changed file, before a switch of the branch, about trusting a project on another computer and about forwarding a database port are written in the normal text color, over several lines if it is long (SPEC-0061) (#2362)
- A project on another computer needs a Ferris IDEA there that looks at unsaved text before a merge, rebase, cherry-pick, revert, reset or Drop Commit; an older one is refused when the project is opened, with the sentence to update it (SPEC-0318) (#2361)
- A merge with local changes in its way asks as a checkout does, with Cancel selected; so do Rebase onto, Cherry-Pick, Revert, Reset and Drop Commit (SPEC-0231) (#2361)
- Save All, saving on losing the focus, saving before a run and saving on closing leave a file another program changed as it is and name it, with a button to decide (SPEC-0026) (#2355)
- The side bars are 52 px wide instead of 37 to 40 while names are shown (SPEC-0061) (#2350)
- Checkout and Rebase asks when a change or text that is not saved is in its way, with Cancel selected, and can put the changes aside, rebase and bring them back (SPEC-0068, SPEC-0231) (#2348)
- A project on another computer needs a Ferris IDEA there that looks at unsaved text before a rebase; an older one is refused when the project is opened, with the sentence to update it (SPEC-0318) (#2348)
- README and documentation: the phone and tablet apps, paired devices, the window on Linux, the self-hosted server and project rooms are now called Experimental instead of In progress, with their limits beside them. The pages now say that development builds of the iPhone app ran on one real iPhone. (#2347)
- The README is an entrance of about 300 lines instead of 1,663: what Ferris IDEA is, how to install it, what is not finished; everything else is on the documentation website (#2331)
- Documentation website: the menu is ordered by what you want to do and is there on phones on the home page too, a search finds the guide before the pages of single MCP tools, the changelog has a page per version line, and What's new says the main changes in plain words (#2331)
- A project on another computer needs a Ferris IDEA there that starts a new branch where the window asks for it; an older one is refused when the project is opened, with the sentence to update it (SPEC-0318) (#2323)
- A project on another computer needs a Ferris IDEA there that looks at unsaved text when branches are switched; an older one is refused when the project is opened, with the sentence to update it (SPEC-0318) (#2314)
- What an action did, or why it was refused, now stands at the left of the status bar until you dismiss it or start the next action. Before it went after 10 or 30 seconds, and a problem at the caret hid it (SPEC-0070) (#2313)
- Switching to a branch that has another version of a changed file asks with Cancel selected, from the branch popup and the Git log alike (SPEC-0231) (#2291)

### Fixed
- Go to File, Go to Class, Go to Symbol and Search Everywhere find the project's files, classes, symbols and text again after a file outside the project folder or a scratch file was opened or came back with the tabs; before, they found nothing until the project was opened again without that file (SPEC-0318) (#2381)
- Close Project, Close All Projects and Close Other Projects ask about unsaved files outside the project folder and unsaved scratch files too; before, their text was lost without a question. Each unsaved file is named once (SPEC-0094) (#2380)
- macOS: the menu bar is no longer rebuilt each time macOS reports the keyboard without a change of its keys; a rebuild closes an open menu (SPEC-0124) (#2380)
- New Connection: in a low window the fields scroll, and Test Connection, Cancel and Save stay in view, also after a long error (#2378)
- Two capitals outside ASCII typed quickly, such as ÄÖ or ДА, no longer open Search Everywhere on GNOME (#2378)
- Ctrl+Shift+N in the Database window is Go to File again, not New Connection (#2378)
- Linux: on KDE Plasma and other Wayland desktops a new window is no longer larger than the usable part of its screen (#2378)
- KDE: saved database passwords work after the login although KWallet still counts as locked: Save, Test Connection, opening a connection and Retry let the keyring open itself or ask in its own dialog; background work and agents never do (#2377)
- On macOS 15, a double click on the empty part of the project window's header zooms or minimizes the window, as set in System Settings (SPEC-0061) (#2376)
- Linux: a locked keyring is asked to open before Ferris IDEA gives up, so one that needs no password for it opens at once (#2375)
- Linux: a password in a locked keyring is no longer "missing": the message says that the keyring is locked, to unlock it and then to press Retry (#2375)
- On a Mac with a Touch Bar, Ferris IDEA no longer crashes when a window closes, for example the Welcome window when a project opens (SPEC-0319) (#2374)
- Opening a project from the Welcome window, with File › Open or from the recent projects asks whether to trust it; only the first project of a start did (SPEC-0278) (#2373)
- After a merge "Keep" is selected instead of "Delete branch", so a Return meant for the text deletes nothing, and `main` and `master` are not offered for deletion (SPEC-0068) (#2373)
- Save As… works again in a project of this computer (SPEC-0317) (#2373)
- Update Project has the buttons Update and Cancel, so it can be started and left with the mouse alone (SPEC-0144) (#2373)
- The branch popup names its keys as they are on Linux and Windows (SPEC-0068) (#2373)
- Linux: a keyring that was locked while Ferris IDEA ran no longer looks like an empty one, so no new identity, pairing or vault key can replace the stored one (#2368)
- Error marks and the entries in the Problems window come back when a word is replaced and typed again, or an edit is undone, within a moment; before, they stayed away until the next edit (SPEC-0090) (#2367)
- In a project on another computer, Update Project looks at text that is not saved, in any session there, and asks instead of changing files beneath it (SPEC-0318, SPEC-0144) (#2365)
- Update Project (merge, rebase and reset) looks at text that is not saved after the fetch: before, the next save wrote the old text over what came in. Now nothing is joined and the program asks, with Cancel selected (SPEC-0144) (#2365)
- A phone or window that is newer than Ferris IDEA on the host says so in plain words and what to do: update Ferris IDEA on the host, then open the project again (SPEC-0321) (#2365)
- A phone no longer says "Done." when a pull on the host joined nothing: it names the files in the way, and a failed fetch, pull or push gives Git's reason; phones with version 1.16.0 say so too once the host is updated (SPEC-0326) (#2365)
- On Linux the refusal to start an AI agent names the step that fits: load the installed AppArmor profile, or install Ferris IDEA where only an administrator can write; so far it could advise a profile for a folder of your own or for an AppImage's changing path (SPEC-0347) (#2364)
- The AppArmor profile of the Debian package can also be read by AppArmor 3, whose service failed over it (SPEC-0347, SPEC-0354) (#2364)
- After a crash the folder of an agent's network proxy no longer stays in the temporary folder: the next agent that needs the network removes it (SPEC-0347) (#2364)
- In a project on another computer, Merge, Rebase onto, Cherry-Pick, Revert, Reset and Drop Commit look at text that is not saved, in any session there, and ask with Cancel selected instead of changing files beneath it (SPEC-0318, SPEC-0068) (#2361)
- Merge, Rebase onto, Cherry-Pick, Revert, Reset and Drop Commit look at text that is not saved, in a project on this computer: before, the next save wrote the old text over their result. Now nothing happens and the program asks (SPEC-0068) (#2361)
- A hard reset no longer replaces an untracked file that the commit has too without asking (SPEC-0068) (#2361)
- Saving over a file another program changed asks: Compare, Overwrite, Load the Other Version or Cancel, with Cancel selected. Before, a second ⌘S overwrote it, and even the first one when the change had been noticed (SPEC-0026, SPEC-0317) (#2355)
- An edit of an agent that would be saved over another program's change is refused with the reason (SPEC-0220) (#2355)
- Checkout Tag or Revision and New Branch from another branch look at text that is not saved: with a clash nothing happens and the program asks, with Cancel selected (SPEC-0068) (#2348)
- Checkout Tag or Revision works in a project on another computer (SPEC-0318) (#2348)
- The Linux packages contain `ferris-idea-sandbox-launch`, without which no AI agent could start in AI Chat: the Debian package, the AppImage, the archive and the server archive; the release script fails without it (SPEC-0347, SPEC-0354) (#2333)
- The Debian package installs an AppArmor profile that allows user namespaces to this one program, which Ubuntu refuses otherwise; no system setting changes. The README has the step for the archive, and says why the AppImage cannot have one (SPEC-0347) (#2333)
- Documentation: a new reference page says where settings, caches, logs and passwords are kept on macOS, Linux and Windows and what `.ferris-idea/` in a project holds; the instructions for agents name the Windows preview; shell completion, SDK versions, connector files and the comparison match v1.16.0 (#2330)
- On Linux an agent that needs the network, the Claude Agent included, starts in its sandbox and reaches only its listed hosts, where the system allows user namespaces; so far every such agent was refused (SPEC-0347) (#2329)
- Where the system refuses user namespaces, the refusal says why and what an administrator can do (SPEC-0347) (#2329)
- "New Branch from …" in a project on another computer begins at the chosen branch; it began at the current commit without saying so (SPEC-0318) (#2323)
- "New Branch from …" and the Git log's Checkout of a commit in a project on another computer never overwrite text that is not saved there: they are refused with the files named (SPEC-0318) (#2323)
- Documentation: the language, version control, terminal and editor pages say what a project in safe mode does not do (rust-analyzer, jdtls and others are not started, Git only reads), how unsaved text is kept, and the keys on Linux and Windows (#2322)
- Documentation: the database pages say which of the 41 systems were tested, which were never tried and which ten cannot be connected, and how to change MongoDB and Redis values (#2322)
- Documentation: the settings pages name all 19 themes, the languages of the window and the Dev Containers page; new sections describe how to translate the window and how to allow only pinned plugins (#2322)
- Switching branches in a project on another computer looks at text that is not saved, in every window and session: with a clash nothing happens and the program asks, with Cancel selected (SPEC-0068) (#2314)
- The action AI Chat focuses the shown window when the keyboard is elsewhere, instead of hiding it (SPEC-0028) (#2297)
- Notifications no longer lists a successful checkout as a failure because of the branch's name, and lists a run that could not start as a failure (SPEC-0070) (#2291)
- Switching branches looks at text that is not saved: it is never laid over another version of its file, and text that comes along is named (SPEC-0068) (#2291)
- Local History notes the deletion of a file, and keeps what a lately deleted file held when it drops old revisions (SPEC-0085, SPEC-0044) (#2291)
- Every answer of the question before closing a window, closing a project or quitting is reached with the keyboard alone: Tab, Shift+Tab and the arrows move the focus, Return gives the focused answer (SPEC-0261) (#2289)
- A refused checkout of a remote branch no longer leaves a new local branch behind (SPEC-0068) (#2289)
- Switching branches no longer stops half-way when a local file is where the other branch has a folder, or the other way round: it is refused with the path before anything is written (SPEC-0035) (#2289)
- Escape in the commit message goes back to the editor; the typed message stays (SPEC-0063) (#2289)
- Shift+Esc hides the tool window that has the keyboard, also Project, Commit, Bookmarks, Problems and Structure, and no other one (SPEC-0167) (#2289)

### Security
- Severity moderate (up to v1.16.0). Every command cleans what it prints at a terminal: folder names, text of files and errors stand as readable text on one line in `open`, `trust`, `call`, `quit`, `serve`, `device`, `agent-bench` and `drive`; `serve --pair` shows the name of a device in quotes, shortened to 60 characters; JSON at a terminal writes characters that draw nothing as `\uXXXX` and stays the same value; redirected output stays as it was (SPEC-0366) (#2371)
- Linux: a faulty message from another program on the computer no longer cuts Ferris IDEA off from file dialogs, desktop settings and the key store until it is restarted (RUSTSEC-2026-0724); only the link to screen readers still waits for a fixed release (#2368)
- Severity high (v0.6.0 to v1.16.0). Tools of agents that start programs need a trusted project (SPEC-0278) (#2363)
- Severity moderate (v0.6.0 to v1.16.0). Line breaks, marks of the writing direction and invisible characters in a folder's name are shown as codes in the trust question, so a name cannot change what the question appears to say (SPEC-0278) (#2362)
- Severity moderate (v1.7.0 to v1.16.0). `ferris-idea <domain> <verb>` cleans what it prints at a terminal: escape sequences, invisible and text-turning characters in file names, files, commit messages and database rows no longer reach it; `--json` and redirected output stay as they were (SPEC-0366) (#2356)
- Severity low (v0.4.0 to v1.16.0). If you entered an http address of another computer together with an API key, replace that key. AI endpoints on another computer are asked over https only: an http address, with or without an API key, is refused before anything is sent, and Settings › AI says so where it is entered; http keeps working for this computer, a saved address is not changed (SPEC-0138) (#2345)
- Severity low (v0.2.0 to v1.16.0). A restore from Local History writes only inside the project: not through a link, and not into .git or .ferris-idea (SPEC-0044) (#2293)

## Ferris IDEA v1.16.0 — 2026-12-26

Stage: stable

A security release: the fixes under *Security* concern everybody who lets agents operate the window,
who used the Edit menu while a dialog was open, or who paired more than one device. What you get, and
how far it is proven:

- **Windows 11 (x64):** a first preview, a ZIP that is not signed. By hand it was tried only in
  virtual machines, not on a Windows 11 PC. Not there yet: a signature, an installer, updates and a
  build for Arm; the link to Claude Code; agent sessions that Ferris IDEA hosts and the check runs of
  the merge queue (there is no sandbox for them yet); debugging other than Python (for Rust and C++ it has
  not been shown to work); profiling native programs; a local Docker engine and a shell in a container;
  approving response scripts of HTTP requests; traces of UI automation; hosting a self-hosted server.
  Remote Host and projects over SSH refuse the OpenSSH 9.5 of Windows 11; the `ssh.exe` of Git for
  Windows worked when it came first on the `PATH`. The first start takes some seconds, with nothing
  shown until then.
  [More about the preview](https://github.com/DamienDrash/ferris-idea/blob/v1.16.0/docs/PACKAGING.md#windows-preview).
- **Android:** an APK signed with the project's key, downloaded from this release and not from a store.
- **iPhone and iPad:** an IPA that is not signed. An iPhone installs it only after you sign it with an
  Apple account of your own; or build the app from source with Xcode. Installing the file on a real
  device has not been tried. The app is not offered in France
  ([why](https://github.com/DamienDrash/ferris-idea/blob/v1.16.0/docs/site/src/content/docs/start/install.mdx#iphone)).
- The mobile apps were tested on a simulator and an emulator.
- **Screen readers:** only parts of the window are described, and VoiceOver itself has not been tried.
- **Remote projects:** update the window and the server it connects to together.

### Added
- Documentation website: pages on the SQL client, on the MCP server for coding agents and on how Ferris IDEA differs from other IDEs; related tools on every MCP tool page; `llms.txt` (#2281)
- Find in Terminal in the Tools menu and Find Action searches the terminal's output (SPEC-0206) (#2273)
- The Commit window works with the keyboard alone: Tab leaves the message and goes round the file list, Amend and the buttons; the arrows choose a file and Space ticks it (SPEC-0063) (#2269)
- Linux and Windows show the main menu (File, Edit, View and the others): a button at the left end of the toolbar and in the Welcome window, or Alt (SPEC-0124) (#2269)
- Opening a SQLite or DuckDB file of the project offers to add it as a data source, also from its context menu; nothing connects before you save (SPEC-0108) (#2267)
- The connection dialog has a Choose… button for the database file, and SQLite and DuckDB stand first in the list of systems (SPEC-0108, SPEC-0300) (#2267)
- New Data Source… is an action in Search Everywhere and in the menu, and a button in the Database window while it has no connections (SPEC-0089) (#2267)
- Trust Project… in the File menu and in Find Action asks whether to trust a project that was opened in safe mode; the safe-mode banner names the key (SPEC-0278) (#2267)
- Typing on a selected cell starts editing it (SPEC-0107) (#2265)
- The iPhone app as an unsigned IPA on the release, for people who sign it with their own Apple account, and how to build it with Xcode instead (#2260)
- A privacy policy for the iPhone app on the documentation website (#2260)
- On Windows, Git takes a password from the vault and the vault reads KeePassXC, over a named pipe only you can open (SPEC-0353) (#2254)
- Known limit on every system: an entry of KeePassXC that the vault reads needs a URL, any will do; without one KeePassXC up to 2.8.0 crashes (its issue 13865) (SPEC-0353) (#2254)
- On Windows, Git over SSH takes an Ed25519 key from the vault when Win32-OpenSSH is installed in `C:\Program Files\OpenSSH`; the `ssh` that comes with Windows offers no post-quantum key exchange, so with that one alone Ferris IDEA says what to install instead of asking you; for such a connection `ssh` reads no configuration file, `~/.ssh/config` included (SPEC-0353) (#2254)
- An unsigned preview for Windows 11 on x64: a ZIP that runs unpacked. It was tried only in virtual machines, Windows may show a warning, and there is no signature and no installer yet (ADR-0036) (#2246)
- On Windows the program file, its title bar and the taskbar show the icon of Ferris IDEA (#2246)
- Agents and scripts that you let operate the window find context menus and the Commit buttons by role and name, and semantic requests such as "invoke" and "show context menu" work (SPEC-0319) (#2245)
- Screen readers get the names, roles, states and the focus of the parts of the window that describe themselves, such as Settings, the Delete question and many tool windows. What only you may answer, such as trusting a project or allowing an agent's request, is read out but cannot be pressed by another program. Some of these buttons, Allow once among them unless keyboard approval is switched on, have no key yet, and the editor's text, the Commit window and other views are not described yet (SPEC-0319) (#2238)
- A right click in a text field opens a menu with Cut, Copy, Paste and Select All (SPEC-0124) (#2237)
- The web page of a self-hosted server has a window "Agents": hand over your own provider key, start an agent that the operator defined, write to it, answer its questions and stop it, by mouse or by keyboard alone (SPEC-0383) (#2235)
- While you share a project of this computer, your guests see the runs you start; a terminal or debug session you open then stays yours until you share it. What ran before the sharing stays yours alone (SPEC-0323) (#2225)
- Share a terminal with the others in a project: above the shell choose Off, Watch, or Watch and type, or press Share Terminal in Room… in the shell's menu or Find Action. A terminal others share is listed there and opens in a tab; closing that tab never ends their shell (SPEC-0323) (#2225)
- File › Share Project… shares a project of this computer from its window: before anything can be reached the dialog says who will reach what; a guest enters a code, both sides compare six digits, and you choose Viewer (the default), Editor or Runner. The dialog lists who is here, changes a role, invites another guest and removes one, and Stop Sharing ends it for everybody at once. While the project is shared a mark in the status bar opens the dialog. Everything works with the mouse alone and with the keyboard alone (SPEC-0323) (#2222)
- Android: Clone a repository over HTTPS into a project on the phone; the token is stored encrypted with a Keystore key and goes only to its host (SPEC-0326) (#2217)
- Android: Commit, fetch, pull and push a project on the phone (SPEC-0326) (#2217)
- The URL field of the connection dialog takes the URL of a MongoDB or Redis store; its further options are named and kept, a password in it is refused (SPEC-0310) (#2216)
- The connection dialog is used with the keyboard alone: Tab reaches every button and checkbox, such as the SSL mode, Read-only and Test Connection; Space or Enter presses it (SPEC-0108) (#2214)
- MCP tool `change_store_value`: an agent changes a value of a MongoDB document or a Redis key by the rules of the window: it sees the change in words and as a command first, and writes it only while nobody changed the value meanwhile (SPEC-0310) (#2214)
- Values of MongoDB documents and Redis keys are changed in their tab: the change is shown in words and as the exact command, only "Write" sends it, and somebody else's change meanwhile is never overwritten; keys can also get an expiry, a new name or be deleted (SPEC-0310) (#2212)
- A MongoDB collection or a Redis key opens from the Database window by double click, F4 or "Open": documents page by page, and every type of key as a table or text with its size and expiry (SPEC-0310) (#2211)
- A workspace of a self-hosted server signs in to a cloud with tokens that live five minutes instead of a stored key: name the audiences in `[workspaces.oidc_audiences]` (SPEC-0387) (#2210)
- The console of a MongoDB or Redis connection completes commands, methods and operators, and the names of collections, fields and keys once it is connected; typing alone never connects (SPEC-0310) (#2208)
- "Query Console" opens a console for a MongoDB or Redis connection: ⌘⏎ or ▶ runs the command at the caret or the selection, `use` and `SELECT` hold for the next run, a command that empties a collection or a database asks first, and ■ stops waiting (SPEC-0310) (#2208)
- A saved MongoDB or Redis connection can be removed with Delete or "Delete…" in its menu; it asks first and takes the stored password along (SPEC-0310) (#2208)
- Documents from a MongoDB console are shown as a table, a tree of their nested values or JSON, and Next Page and Previous Page (Page Down, Page Up) read further documents from the server (SPEC-0310) (#2208)
- The session switcher, **Add** in Find Agents and the start card of **Claude Code in Terminal**, **Continue** of an earlier Claude Code session, **Run once** and **Start in a confined terminal** work with the keyboard; while an agent's request waits for an answer, Tab also reaches Mode, Model, the switcher, **+** and **⋯** (SPEC-0363) (#2207)
- iPhone: Clone a repository over HTTPS into a project on the phone; the token stays in the Keychain and goes only to its host (SPEC-0326) (#2196)
- iPhone: Commit, fetch, pull and push a project on the phone (SPEC-0326) (#2196)
- **+**, **⋯** and the chat's Attach list of the AI Chat window work with the keyboard: Tab goes on from the message field to them, Return, Space or ↓ opens, arrow keys, Return chooses, Escape closes; after a choice the keys are in the message field (SPEC-0363) (#2190)
- The **Model** control of an agent session works with the keyboard as Mode does: Tab from Mode, Return or Space opens the list, arrow keys, Return chooses, Escape closes; also the explanation of an agent that sets its model itself (SPEC-0363) (#2190)
- The Android app shows line numbers beside the code, with the caret's line marked (SPEC-0382) (#2189)
- The Android app shows Markdown files as a formatted page, with tables, tasks, coloured code and the project's own images; nothing is loaded from the web, and a link outside is asked about first (SPEC-0326) (#2189)
- Run configurations in the running workspace from the web page: start, both outputs, stop, run again and how a run ended (SPEC-0383) (#2168)
- Terminals in the running workspace from the web page, by mouse alone and by keyboard alone: output is shown as text, `Ctrl+Shift+E` leaves for the editor (SPEC-0383) (#2168)
- The web page shows how the project's workspace is, names what a start would change or why it cannot start, and starts and stops it (SPEC-0383, SPEC-0386) (#2166)
- On the web page, an admin of the room gives each person a role, and removes people (SPEC-0383) (#2160)
- On the web page, the owner starts a project's room, and makes and withdraws its links (SPEC-0383) (#2160)
- The **Mode** control of an agent session works with the keyboard: Tab from the message field, Return opens the list, arrow keys and Return choose, Escape goes back (SPEC-0363) (#2145)
- An agent session shows above its status line what the last turn used: tokens and estimated cost per model, and for the Claude Agent the limits of your plan with their reset time. What the agent did not report is said, never shown as 0 (SPEC-0368) (#2145)
- Claude Agent without the right to change files: Claude can propose each edit and you allow it one time from a card with its diff. Where your or an administrator's Claude Code settings could allow an edit without asking, editing stays off and the session says why (SPEC-0368) (#2139)
- A waiting request and the Claude Code configuration question can be answered with the keyboard: Tab moves between the buttons, Space or Return presses one; **Allow once** follows **Approve with the keyboard** (SPEC-0363, SPEC-0368) (#2139)
- The web page follows the browser's light or dark theme and fits a narrow window (SPEC-0383) (#2138)
- A self-hosted server starts isolated workspaces in containers when its file sets `organisation.max_role` to `runner` or `admin`; the default stays read-only (SPEC-0386) (#2133)
- A self-hosted server lets people edit the files of its projects with `organisation.max_role = "editor"` (SPEC-0386) (#2133)
- The "more…" row of a Redis database or key group loads the next page in place, by click or with Enter, and joins it with the keys already shown (SPEC-0310) (#2128)
- A saved MongoDB or Redis connection can be edited: F4, the Edit button or Properties open the connection dialog, and options of the URL that the dialog does not show are kept (SPEC-0310) (#2128)
- iPhone app: a Markdown file of a project on the phone has a preview with tables, task lists, coloured code and the project's images; nothing in the file is run, and a web address opens only after you have seen the whole of it (SPEC-0326) (#2105)
- A self-hosted server stops its workspaces with the reason when less than 2 GiB are free on the disk of its data folder, as it already refuses to start one then (SPEC-0386) (#2102)
- The start of a self-hosted project's workspace names what changed since its last start: the image or Dockerfile, features, lifecycle commands and other settings of `devcontainer.json`. Those who may run something see it, and the audit log records it without the commands' text (SPEC-0386) (#2102)
- In the browser, a person publishes a port of their running program for themselves and opens it in a new tab (SPEC-0383, SPEC-0387) (#2091)
- `server_previews` shows an agent the ports people published from the workspaces of a self-hosted server on the same computer (SPEC-0387) (#2091)
- `ferris-idea serve --rekey` makes new keys for everything the server keeps encrypted, also while it runs; `--accept-room` takes a room restored from an older backup (SPEC-0385) (#2086)
- A run or terminal that a paired device starts also shows in the computer's Run or Terminal tool window, named with the device, and can be stopped there (SPEC-0376) (#2077)
- The part of a self-hosted server that ends a project's workspace by itself: after `workspaces.idle_minutes` without anybody's work, after `workspaces.max_hours`, when a compute budget is used up, when its use cannot be written, and when a start takes 30 minutes. Use is kept in `usage/<year>-<month>.json`, so a restart gives no budget back; people who may run something are told five minutes before (SPEC-0386) (#2073)
- The part of a self-hosted server that sends everything a person runs in a project (terminal, runs, debugger, language servers, Git) to the project's own workspace and nothing into the server's process; a silent container engine refuses with its reason (SPEC-0386) (#2072)
- The part of a self-hosted server that starts a project's workspace on its container engine: it checks and records each start before anything is made, starts the project's container and the backend in it, opens one session per person inside, starts a crashed backend again up to twice in ten minutes, and removes container, gateway and network at the end (SPEC-0386) (#2072)
- `ferris-idea-serve serve <folder> --workspace --run-dir <dir>` and `serve --attach workspace`: the backend that a self-hosted server runs inside a project's container. It listens only on a Unix socket in a new folder of its own, gives each session only the rights it names, and ends all a session started when its connection closes (SPEC-0386) (#2064)
- Web client: a person who signs in with a passkey or an identity provider and has no place in the project's room yet is asked for a room link on the page (SPEC-0383) (#2060)
- The Android app colours code in its editor as the desktop does, for files on the host and on the phone, and typing in and scrolling a file of thousands of lines no longer stalls (SPEC-0382) (#2057)
- `ferris-idea-serve gateway` runs a workspace's egress gateway from an image you build with `packaging/gateway/Dockerfile` (SPEC-0387) (#2046)
- The Android app has a tool window **Agents**: the agents of the project on the host with their state and last message, one agent's conversation, its changes file by file, a field for a task or a reply, approving or refusing exactly the request shown, and Stop (SPEC-0326) (#2045)
- iPhone app: an Agents tool window lists a project's agents with their state and last message, shows their conversation and the changes of each turn as a diff per file, gives tasks and replies, stops them, and approves or refuses exactly the request on screen (SPEC-0326) (#2043)

### Changed
- Documentation website: search engines find each text once, under a title that says what the page is about: pages not translated yet name the English page as their original, and the home page says what Ferris IDEA is and loads a picture of 100 KB instead of 790 KB (#2281)
- On Linux and Windows Ctrl+Shift+F in the terminal is Find in Files, as everywhere else (SPEC-0062) (#2273)
- The window is built on GPUI 0.3.0. In every question of the system that grants a right, the focus and so Space stay on the answer that grants nothing (ADR-0019, SPEC-0281) (#2195)
- The message field of the AI Chat window wraps long lines, grows to 8 rows and then scrolls with the caret in view; ↑ and ↓ go by rows, ⇧Return breaks the line at the caret (SPEC-0363) (#2190)
- With a hardware keyboard, Tab and Shift+Tab indent and unindent in the code of the Android app, as on the desktop; Esc leaves the code, and from there Tab goes on. TalkBack and the system's list of shortcuts say so. The Tab key above the keyboard indents the same way (#2189)
- The Android app also counts programs in terminals and what the project's room shares with you among the things that run, says who started them, and offers Stop only where the computer lets this device stop them (SPEC-0382) (#2189)
- The Android app has the new layout of the mobile IDE: on a phone the commands and tool windows are at the thumb, a turned phone uses the whole glass with rails at both sides instead of rows across the code, a tablet or open foldable shows a tool window beside the code, and what runs is always in sight (SPEC-0382) (#2188)
- The iPhone and iPad app also counts programs in terminals and what the project's room shares with you among the things that run, says who started them, and offers Stop only where the computer lets this device stop them (SPEC-0382) (#2186)
- On a tablet the apps' two rows at the lower edge are one: the path at the left, connection, what runs, line and column at the right (SPEC-0382) (#2180)
- The iPhone and iPad app has the new layout of the mobile IDE: on a phone the commands and tool windows are at the thumb, a turned phone uses the whole glass with rails at both sides instead of rows across the code, an iPad shows a tool window beside the code, and what runs is always in sight (SPEC-0382) (#2165)
- With a hardware keyboard the iPhone and iPad app takes the desktop's shortcuts for tool windows, search, run, undo, save, find and tabs; holding ⌘ lists them (SPEC-0382) (#2165)
- An agent's messages are shown formatted (headings, bold, lists, tables, code) instead of as raw Markdown; web links and pictures in them stay plain text (SPEC-0363) (#2149)
- The technical lines at the start of an agent session (program, sandbox, folders, environment names) are one closed row **Start details**; refusals stay visible (SPEC-0363) (#2149)
- Rows of an agent's transcript that open (Start details, thoughts, Show full text) work with the keyboard: ⇧Tab from the message field, arrow keys, Return, Tab back (SPEC-0363) (#2149)
- `agent_host_list` answers what an agent reported of its last turn as `reported_use`: tokens and estimate per model, and the plan's limits; the Claude Agent no longer writes these figures among its thoughts, and a reached limit names its reset as a date instead of a number (SPEC-0368) (#2145)
- The right to write with Git starts Git for its own calls only: it no longer starts language servers or runs content filters while Git state is read. The hook folder and settings files that a repository names inside the project are kept from people who may not run programs, like `.git` itself (SPEC-0318 v13, SPEC-0386 v3.18) (#2133)
- Who may edit a shared project but not run programs in it can no longer write, move or delete Git's own files, by whichever name, link or undo: `.git` folders and files named `HEAD`. Reading them stays (SPEC-0386 v3.18) (#2133)
- A server with an audit log records a request that changes or runs something before it runs, as `asked`, and refuses it when the record cannot be written; the outcome follows as before (SPEC-0386 v3.18) (#2133)
- The self-hosting guide has the systemd unit, the commands for people, the images of workspaces, the roles and the set-up of a rootless engine (SPEC-0386) (#2133)
- Open windows take over a change of `settings.toml` within a second, whether you made it by hand or an agent did, and an open Settings dialog shows it without touching what you are typing (SPEC-0129) (#2130)
- Remote projects: the window and the server now need the same new version, so update both together; a window of this version refuses an older server and says so (SPEC-0389) (#2081)
- The Android app targets Android 16 (API 36), which Google Play asks of new uploads (M17.4) (#2062)
- The log lines of a paired device in Paired Devices can be read by VoiceOver and UI automation (SPEC-0376) (#2039)

### Fixed
- Save All on closing a window or project and on quitting saves the last keys too when they were typed while the project's files were busy. Until now they could be missing without a notice. What cannot be saved keeps the window open and is named (SPEC-0317) (#2288)
- The offer to restore unsaved files has the keyboard when a project opens: arrows, Enter and Escape answer it. Until now they could go into the open file behind it and add a line there (SPEC-0317) (#2285)
- Text you chose not to save, on closing a tab, a window, a project or Ferris IDEA, is not offered again when the project opens. After a crash, unsaved text is offered as before (SPEC-0317) (#2285)
- In Rust projects the editor and the Problems window show wrong types and missing modules while you type, and what `cargo check` says after every save. Until now only syntax errors appeared, on every system. Other language servers that report problems on request or after a save profit too (SPEC-0042) (#2279)
- On Linux Ctrl+Z and the Redo key in the Project tree undo and redo file operations, with the same question as the Edit menu; the keys did nothing (SPEC-0275) (#2276)
- After a rename in the Project tree the keyboard stays on the renamed row and the file is not opened, so the next Delete no longer removes a character of its text (SPEC-0275) (#2273)
- On Linux the context menu key opens the menu of the editor, the Project tree and the other lists with a context menu (SPEC-0275) (#2273)
- An open Commit window lists and checks a file as soon as it has unsaved changes; Commit said that no file was checked (SPEC-0063) (#2273)
- On Linux the keys of tool windows and searches (Alt+1, Alt+F12, Ctrl+Shift+A, Ctrl+Tab) work from the terminal, so the keyboard alone gets out of it; the shell keeps the keys it needs (SPEC-0062) (#2273)
- The project window has Minimize, Maximize and Close on Linux desktops that draw no title bar, and is moved by its top bar (SPEC-0061) (#2273)
- Open Containing Folder works again in a project on this computer instead of saying its files are on a host (SPEC-0317) (#2271)
- The question on closing a project on this computer names unsaved files by their path and no longer calls them remote (SPEC-0317) (#2271)
- Shortcuts work at all times, also with the Project window hidden and no file open, after a restart and after a question is answered (SPEC-0275) (#2269)
- Closing a tab with unsaved changes by its shortcut or from the menu bar asks whether to save them. Until now the second press closed the tab and the changes were lost; the only warning was a line in the status bar that other text could cover at once (SPEC-0059) (#2268)
- The Database window is used with the keyboard alone: it takes the focus when it opens, and Tab and the arrows reach its toolbar, with a visible focus (SPEC-0089) (#2267)
- New Console, Choose Data Source and running SQL without a connection open the connection dialog instead of naming a file to edit (SPEC-0089) (#2267)
- The Welcome window works without a mouse: Tab and Shift+Tab reach every control, a ring shows the focus, Ctrl+O and Ctrl+N work on Linux and Windows, and Ctrl+A (⌘A) selects the search text, and Escape leaves the New Project and Clone Repository forms (SPEC-0355) (#2267)
- Closing the last project, by Close Project, the window's close button or Don't Open, shows the Welcome window; on Linux it ended the program (SPEC-0094) (#2265)
- Closing a tab with unsaved changes by its close button, a middle click or Close in its menu asks whether to save them. Until now the close button and a middle click closed the tab without a word, and the changes were lost or stayed unseen in memory (SPEC-0059) (#2265)
- Editing a cell of a table shows the old value and what you type, also in a narrow column, and typing replaces the old value instead of being added to it (SPEC-0107) (#2265)
- Selecting another cell or pressing Submit keeps the text of the cell being edited; only Escape drops it (SPEC-0107) (#2265)
- Questions on Linux (trust a project, delete a file, an agent's request): Return gives the answer you selected with Tab, and without a selection the safe one, so Return alone no longer deletes a file (SPEC-0281) (#2265)
- On Linux the text of these questions wraps instead of being cut off, a very long one scrolls, and they have the colours of the theme (SPEC-0281) (#2265)
- The rename popup has Rename and Cancel buttons and its options take a click, so a rename can be finished with the mouse alone; a click elsewhere says that nothing was renamed and keeps the typed name for the next try (SPEC-0074) (#2265)
- Moving the caret and typing in the project window no longer slow down with the length of the file: the path in the status bar and the line ending are found without reading the whole file for each key (SPEC-0061, SPEC-0260) (#2263)
- Typing in a long file no longer starts a search of the whole file for ▶ markers with every key; one runs at a time (SPEC-0045) (#2263)
- In the context actions menu (⌥↩), the selection spans the whole menu and the arrow of a submenu stands at its right edge (SPEC-0154) (#2258)
- `ferris-idea drive open` and the tool behind it answer once the file is open, with its tab and caret, and name the reason when it was not opened (SPEC-0319) (#2245)
- A click of the UI driver keeps the modifier keys it was asked for: ⌥-click on a tool window button shows the window in the other half (SPEC-0319) (#2242)
- The menu bar no longer turns grey, and keys no longer go nowhere, when the tool window that has the focus gives way to another one, as the terminal does when you run the current file (SPEC-0275) (#2241)
- A third Claude Agent session beyond your limit is refused with **Show**, which opens the list with the running ones, by mouse and by keyboard; beside the chat the refusal was not visible at all (SPEC-0368) (#2240)
- The tokens and the estimated cost of a Claude Agent turn, in the session, the history and the budget, are the turn's own; before, every turn also counted the earlier ones of the same session (SPEC-0368) (#2240)
- After **Don't allow** the Claude Agent is told that you decided; before, it looked for a fault and proposed to repair the file with the agents' rights (SPEC-0368) (#2240)
- The question "Use my Claude plan" in Settings › AI can be answered with the keyboard: ← and → choose, Enter answers, Escape keeps the API key (SPEC-0368) (#2238)
- The SSL warning of the connection dialog wraps, so "Use verify-full" is always in view (SPEC-0108) (#2237)
- After Save in the connection dialog the new connection is selected in the Database window (SPEC-0108) (#2237)
- ⇧⌘A (Ctrl+Shift+A) opens Find Action while a result has the focus (SPEC-0099) (#2237)
- Results of MongoDB and Redis no longer show the page size of SQL results (SPEC-0310) (#2237)
- A connection to MongoDB or Redis lost during a command is told in a plain sentence, which says whether a change may have been made (SPEC-0310) (#2237)
- In Safari the web client's Share dialog gives the focus back to Share when it closes, and a question in it starts on Cancel (SPEC-0383) (#2233)
- In a shared project, a person who was removed is told so and their editors take no typing (#2232)
- The question before removing a person has a line of its own, a list of shared terminals and debug sessions says "watch only" to who may only watch, and two devices of the same name can be told apart (#2232)
- In a shared project a viewer no longer types text that nobody else gets: the editor is read-only and says why, and works again with a higher role (#2229)
- The terminal of the iPhone and Android apps keeps the columns of a command such as `ls` apart: a tab goes to the next column of eight (#2227)
- In the iPhone and Android apps, VoiceOver and TalkBack read the six digits of a pairing one by one, not as one number (#2226)
- In the Android app, TalkBack says the switch "Allow changes" of a database with its text, and the whole row takes the tap (#2226)
- In a shared project, Undo takes back a rename or quick fix over several files as one change and Redo brings it again; what others typed in those files stays (SPEC-0323) (#2224)
- In the Debug tool window, who may watch or control a debug session and opening a shared one work with the keyboard: Tab reaches the buttons, Space and Enter press them (SPEC-0323) (#2221)
- The Share dialog of a project room works with the keyboard alone: Tab and Shift+Tab move through its controls, Space and Enter press them, and Remove and Runner open on the answer that changes nothing (SPEC-0323) (#2221)
- A setting you change is no longer set back for a moment, when the window had read `settings.toml` just before the change, as Sync with OS could show (SPEC-0129) (#2219)
- After a shell has ended, the iPhone and iPad app offers to open another one; before, the project had to be opened again (#2215)
- The buttons at the bottom of the connection dialog are no longer cut off in a low window (SPEC-0108) (#2214)
- After a shell has ended, the Android app offers to open another one; before, the project had to be opened again (#2213)
- What runs names a terminal in the project's folder by that folder instead of "." in the Android app (#2213)
- The completion list takes the mouse: a click selects a suggestion, a double click inserts it and the wheel moves the list (SPEC-0072) (#2211)
- Removing a connection can be confirmed with the mouse: "Delete…" chosen a second time in the menu now removes it instead of asking again (SPEC-0108) (#2208)
- The terminal in the Android app shows its command field and its keys; they lay below the edge of the tool window (#2191)
- Line numbers in the Android app no longer run over the edge of the code onto the bar below (#2191)
- Return in an open menu of the AI Chat window no longer sends the question in the message field (SPEC-0363) (#2190)
- The terminal of a turned phone shows Tab and Esc once in the Android app, not at both sides (#2189)
- With a hardware keyboard, Tab and Shift+Tab walk through the whole project screen of the Android app: the bars, the open tool window and the code (#2188)
- In a narrow window an open project on the web page fits the window, also with a tool window open (SPEC-0383) (#2171)
- Tab goes through the web page without being held by the terminal, and a terminal that ended keeps no key (SPEC-0383) (#2171)
- An idle workspace with an open terminal stops after the set time, however busy its own backend is (SPEC-0386) (#2171)
- Examples in the fields of the web page have readable contrast in both themes, and an open project no longer scrolls by one pixel (SPEC-0383) (#2171)
- On a busy phone, the Markdown preview no longer refuses a large file as too slow to read (SPEC-0326) (#2170)
- The web page sends an edit once that the person is not allowed to make, says why, and shows the file without taking more typing (SPEC-0383) (#2168)
- On the web page, a person whose role changed comes back without signing in again, which would have lost the role Runner (SPEC-0383) (#2160)
- The iPhone, iPad and Android apps get the exit code of a terminal's shell when it ends; it was always missing (SPEC-0326) (#2157)
- After pairing, the Android app opens the project by itself; it used to stay on the start page until the computer was tapped (#2155)
- A connection lost while pairing is said on the Android app's start page; the message used to vanish at once (#2155)
- In the Android app the title row of Commit, Run and Debug, with the button that hides the tool window, no longer scrolls away with the content (#2155)
- With a hardware keyboard, Tab leaves the Android app's text fields of several lines instead of being typed into them (#2155)
- A host that refuses a device is named as refusing it also when its close arrives as a reset; the app and the window showed only "Connection reset by peer" (SPEC-0321, SPEC-0326) (#2152)
- A Claude Agent session without a chosen model shows **Model: Default** instead of an empty name (SPEC-0368) (#2149)
- Choosing **Edits without asking** for a Claude Agent without the right to change files says at once why that is not possible; before, it asked for a confirmation and then refused. The confirmation now names what the mode really does and the folder the session works in (SPEC-0363, SPEC-0368) (#2145)
- **Allow once** and the sign-in buttons no longer react to the release of Space or Return on a focused button, which approved under **Pointer only** and after one Space under **Space twice** (SPEC-0363) (#2139)
- When the computer is lost right after the digits were confirmed, the iPhone app goes back to the start page and says why, instead of asking for the digits again (#2132)
- The end of an isolated workspace is in the audit log before anybody is told that it stopped, and before a next start can be recorded (SPEC-0386) (#2131)
- The connection dialog shows the store's own URL for MongoDB and Redis instead of a PostgreSQL URL (SPEC-0310) (#2128)
- A self-hosted server that starts no programs reads only the repository in the `.git` folder of the project itself, without settings, objects or working trees that lie elsewhere; another one is refused with the reason, and submodules are left out of the status (SPEC-0386 v3.18) (#2125)
- AI Chat: a mode chosen in the first moment after an agent's session opened is kept; before, the check of the start mode could switch it back (SPEC-0357) (#2121)
- A device whose access was revoked is told so also when the host ends the connection before the device's first request; on a busy machine it read only "not connected" (SPEC-0321) (#2120)
- The message field of Stash Changes and the path field of a table export show their text whole; it was cut off at the lower edge (SPEC-0106) (#2119)
- Search, the list of project files, ignore files and module files follow no link out of the project folder, and a pipe in their place no longer holds a search up; an ignore file that is a link does not count, as in Git (SPEC-0317 v28) (#2118)
- A backend that serves a project reads each file of it only up to a limit that is checked while reading (32 MiB for a document, `too-large` above), also when the file grows meanwhile, and never waits for a pipe or device in the place of a file (SPEC-0317 v28) (#2116)
- Git log: a commit always stands below its children, also when several commits were made in the same second or a clock ran backwards; branches no longer hang loose in the graph (SPEC-0086) (#2113)
- In a workspace of the self-hosted server a terminal and a run go on when nobody types for 45 seconds (SPEC-0386) (#2110)
- A workspace of the self-hosted server stops idle although a terminal is open in it (SPEC-0386) (#2110)
- When the build of a workspace's image fails, the server's log holds the end of the builder's output (SPEC-0386) (#2110)
- The self-hosted server starts with a systemd credential on Ubuntu 24.04, where it said the key "is not owned by the service user" (SPEC-0385) (#2108)
- In a project room, a rename or quick fix that the host carries out is one change of the person who asked for it, also in files nobody has open, and that person's undo takes all of it back (SPEC-0323) (#2106)
- The first call of a revoked device says that it was probably revoked and what to do, not only that the connection closed (SPEC-0321) (#2104)
- The dialog with the QR code no longer mentions a link that it does not show (SPEC-0376) (#2104)
- In a project on another machine, what a language server says about a file is no longer about an older text when the file is typed in while the server is still busy with it (SPEC-0318) (#2102)
- iPhone app: the line with the caret stays above the keyboard and the key bar while typing (SPEC-0326) (#2101)
- iPhone app: VoiceOver no longer reads hidden tool windows and covered editors (SPEC-0326) (#2101)
- iPhone app: the header shows more than the first letter of a branch, the start page's title is readable in dark mode, and the SQL console has the theme's background (SPEC-0326) (#2101)
- iPhone app: the Run tool window follows a run on after the app was in the background, and Reconnect is offered only when the connection is gone (SPEC-0326) (#2098)
- Settings can be closed with the mouse: the title row has a close button, which the keyboard reaches with Tab (SPEC-0388) (#2097)
- Settings: a click beside the dialog no longer reaches the window below, and Escape closes the dialog whatever was clicked last. The click does not close the dialog, so nothing typed is lost (SPEC-0388) (#2097)
- Pair a Device and the list of paired devices work with the keyboard alone: Tab moves through every control, and a frame shows where you are (SPEC-0376) (#2095)
- Claude Agent on macOS: a pasted sign-in token is stored in the vault; before, its proposed name was refused (SPEC-0368) (#2082)
- Claude Agent on macOS starts in its sandbox; before, it ended at once with exit code 101 (SPEC-0368, SPEC-0347) (#2082)
- **Restart session** starts a stopped Claude Agent again, and the details of a failed start show what Claude Code said last (SPEC-0368) (#2082)
- A session on your Claude plan is called Claude Agent instead of `claude-plan-1` (SPEC-0368) (#2080)
- When the Claude Agent has no sign-in token, the error says so in plain words and offers Connect… (SPEC-0368) (#2080)
- A commit stores line ends and content filters as `git add` does, so a repository with `core.autocrlf` or `.gitattributes` rules no longer gets CRLF or unfiltered files (SPEC-0034) (#2076)
- A commit keeps the executable bit and links where the disk cannot say them, as on Windows (SPEC-0034) (#2076)
- A file created in a project room stands once in its history, also when the clock of the server is set forward right after it (SPEC-0323) (#2074)
- `ferris-idea-serve export` leaves out the data folder's `runtime/`: the server's own build for its workspaces and the id that marks what it made on its container engine belong to that one server (SPEC-0386) (#2072)
- Phone apps: a run is followed on after the connection broke, for example while the app was in the background, without missing or repeated output, and can still be stopped (SPEC-0326) (#2070)
- Debugging a Python configuration from the phone uses the debugpy of the project's own interpreter, such as its `.venv` (SPEC-0322) (#2070)
- Phone apps: an error the host answers with is no longer shown as a lost connection, and a refused device is told that its access may have been withdrawn (SPEC-0326) (#2070)
- A paired device again reaches the Git tools that can also rewrite history (pull, rebase, commit and branch actions) through the window, for everything that rewrites nothing; the rewriting itself is refused (SPEC-0324) (#2069)
- Pair a Device… works in the window Ferris IDEA starts with, not only after the project was closed and opened again; a project that cannot be opened at the start is named in the Welcome window with the reason (SPEC-0317, SPEC-0376) (#2068)
- A project opened in Ferris IDEA comes back with its tabs in their order, pins and editor groups and with its saved terminal tabs; code authors, usage counts and paths with `~` show in every local project window (SPEC-0317) (#2068)
- `ferris-idea serve --attach` ends when the backend's side of the connection ends, instead of waiting for more input (#2064)
- The Android app's own native library is aligned to 16 KB memory pages, as Google Play requires (#2062)
- Web client: Undo right after typing takes back all of it; before, the last keys on a slow connection were left out and came back (SPEC-0383) (#2060)
- Web client: a file closed and opened again takes what you type at once; before, the server took the first edits for repeated ones (SPEC-0383) (#2060)
- The shared history of a room no longer loses two entries each time entries older than 30 days are removed (SPEC-0323) (#2058)
- An unfinished copy that a crash leaves in the identity folder of `ferris-idea serve` no longer stops every later key rotation and start (SPEC-0385) (#2054)
- An open comment in a project room keeps its field, Reply, Resolve and Delete when the connection's response time changes; they disappeared for a moment before (SPEC-0323) (#2052)
- Settings: "Notify when a session needs me" and "Notify when a turn ends" take effect; until now the switches did nothing and the first notice always came (SPEC-0388) (#2042)
- Editor Tabs: "Preview tab" takes effect: with it on, a single click on a file in the project tree shows it in one preview tab that the next click reuses; a double click or an edit keeps the tab. It is off by default (SPEC-0388) (#2042)
- Settings: help texts are readable in every theme, and a clear outline shows which control has the keys (SPEC-0388) (#2042)
- Closing a project window ends the project's language servers and everything they started, unless another window still has the project open; before, they kept running until Ferris IDEA quit, about 1 GB of memory for each Java project (SPEC-0090) (#2035)

### Security
- Severity high. While an agent operates the window, a key it presses in a dialog, popup or menu needs the right of the button that key triggers. Before (v0.10.0 to v1.15.3), it could for example stash, push or run a configuration without the right to (SPEC-0319) (#2247)
- Severity moderate (v0.10.0 to v1.15.3). More questions are answered by you alone while an agent operates the window: before a plugin's command starts, before a connector plugin first connects, before a plugin is installed, and the dialogs that change a database (SPEC-0319, SPEC-0276, SPEC-0314) (#2245)
- Severity moderate (v1.2.0 to v1.15.3). Window screenshots for agents leave out the password and URL fields of the connection dialog, the environment of a run configuration, and a terminal that shows a token (SPEC-0319) (#2245)
- Severity moderate (v0.4.0 to v1.15.3): look into files that were open if you ever pasted a password into a dialog from the menu. Edit › Paste, Undo and every other text item of the Edit menu act on the field that has the focus; with a dialog open they no longer change the editor behind it, so a pasted password stays in its field (SPEC-0124) (#2237)
- Severity high. While an agent operates the window (off by default), a click by the agent is checked against the element that receives it. Before (v0.10.0 to v1.15.3), an agent with nothing but the right to operate the window could reach controls that need another right or are kept for you, such as Run, Commit or an approval (SPEC-0319) (#2220)
- An AI agent of a self-hosted server reaches its provider only through the server: the key stays there, the agent's own credential works from its container alone and ends with the agent and the sign-in, and a cap of the organisation holds over all agents (SPEC-0386) (#2209)
- An SSH key from the vault now signs only one login to a server, never a file or a commit, and the question before its use says that key files from your SSH settings may be tried after it (#2204)
- A price Claude Code did not report counts as unknown, not as $0, in the session history and the budget across agents; while a budget is set, such a turn holds it: further starts and prompts are refused with the reason until the person lifts it, and Settings says how many turns had no price (SPEC-0348) (#2190)
- A self-hosted server keeps a person's AI provider key in memory only while they are signed in, never passes it into a workspace, and records which provider it is for but not the key (SPEC-0386) (#2179)
- Pairing a device from the window, with the rights it got, and ending its sessions when it is revoked or loses rights are written into the log of the devices, where the device's own lines are; before, these lines went to a log of the project and were missing there (SPEC-0323, SPEC-0376) (#2164)
- The macOS app and the release builds of the iPhone and Android apps no longer hold folder names of the build machine (#2163)
- The self-hosted server refuses a systemd credential whose access list lets anybody besides the service user and root read or change the key, and names them (SPEC-0385) (#2153)
- On a server that runs no programs an admin can no longer allow commands for their sign-in, which gave them write access to Git's own files, and nobody else can change those files there either (SPEC-0323) (#2144)
- Every change of a paired device's rights is in the device log once, with the rights before and after and whether it was made in the window, on the command line or by an agent tool; without that line a right can be taken away but not given (SPEC-0321) (#2143)
- A change of `settings.toml` that lowers security, such as MCP over HTTP or operating the window, is never taken over silently by a running window: the status bar names it, and it counts once you set it in Settings or restart (SPEC-0129) (#2130)
- On a self-hosted server an administrator of a project room manages it from every device, but programs, terminals, debugging and ports are off until they allow them on that device with their passkey ("Allow Commands on This Device" in the People column). It holds for one sign-in and ends with it, with a changed role, a removal or a restart; allowing another device ends it on the first one (SPEC-0323) (#2129)
- On a self-hosted server the room role Runner is given to one signed-in session and never to the account: a second device or a new sign-in starts without it, and it ends with the sign-in, a changed role or a restart. A Runner stored for an account counts as Editor until an admin gives the role again (SPEC-0323) (#2106)
- Revoking a device is always in the device log, once and with who did it, also when the device was not connected (SPEC-0321) (#2104)
- Matching digits, granting a right and revoking a device are never the default answer: a held or early key confirms nothing, and Revoke offers Keep (SPEC-0376) (#2095)
- A server that listens (`--pair`, `--wss`, `selfhost`) encrypts the history, people, comments and deleted files of project rooms on its disk; rooms that exist are encrypted at the next start. A copy of the state folder opens only with the server's key store; the full export holds the rooms readable (SPEC-0385, SPEC-0386) (#2086)
- Agents need `vcs-history` in addition to `vcs-write` to amend a commit that is already pushed or that they did not make themselves; their own newest unpushed commit they amend as before (SPEC-0053) (#2069)
- Web client: when a session ends, for example because its room link was revoked, the names of the room and of the last file no longer stay in the text for screen readers (SPEC-0383) (#2060)
- A project whose room cannot be read, for example because `room.json` is damaged, is no longer opened as if it had no room: nobody is let in until the owner has looked, and no new room is made over the old one (SPEC-0323) (#2058)
- Severity moderate. An agent that a paired device started can be prompted, read and answered only by that device again. In v1.14.0 to v1.15.3 every other paired device you had given `agents` could read it, with `edit` also see and undo its changes, and with `run` also prompt it; now other devices only see that it runs, and can stop it. If you paired devices of different people, check their rights with `ferris-idea serve --devices` (SPEC-0324, SPEC-0349) (#2036)
- Revoking a paired device also takes the agents it started from it; they keep running for you (SPEC-0349) (#2036)

## Ferris IDEA v1.15.3 — 2026-12-24

Stage: stable

### Security
- Severity moderate. A project room shared with `ferris-idea serve --pair` (v0.18.0 to v1.15.2) did not keep a guest's role: within a tenth of a second after joining, a paired device had all the rights again that its owner gave it at pairing. A guest whose role was Viewer, or whose role an admin had lowered, could change files and start programs if the device was paired with those rights. A device never got more than it was given at pairing; rooms over SSH and people signed in with a passkey are not affected. The role now holds until the connection ends. Until you update: pair devices only with the rights their person may use, or take the rights from the device (SPEC-0323)
- Severity low. Settings no longer lose what was changed elsewhere, among it the protection of a branch. An open window wrote its own copy of all settings back at its next change. Lost without a word was what had changed in `settings.toml` meanwhile: by hand, through an AI agent, or in the Settings of a second project window. A branch added to Protected branches in one of these ways could lose its protection from a force push. A `settings.toml` with a typing error was replaced as a whole by the settings of the window. Every version from v0.4.0 to v1.15.2 is affected, with protected branches since v0.5.0. Update, then look once at Protected branches in Settings › Version Control, and at values you had set by hand. A change now writes only itself, one writer at a time; everything else in the file stays, comments included. A file that cannot be read is left as it is, and the status bar names the line (SPEC-0129)

## Ferris IDEA v1.15.2 — 2026-12-23

Stage: stable

### Security
- Severity moderate. A paired device whose access you revoked, or whose rights you reduced, could get them back when another window, server or command changed the list of paired devices at the same moment; remote access you had switched off could come back on in the same way. Every version from v0.12.0 to v1.15.1 is affected when devices are paired. Update every installation that shares the list, then look through Devices… (or `ferris-idea serve --devices`) and revoke again what should not be there. Changes are now made one after the other, and a revocation holds even while another process hangs or an older version writes the list back. The list of trusted locations had the same flaw (v0.6.0 to v1.15.1): a folder you no longer trust could count as trusted again; its changes are now made one after the other too, so look through it as well (SPEC-0321, SPEC-0278) (#2055)
- Revoking a paired device writes its audit line before the device is disconnected; an audit log that hangs still cannot keep it connected (SPEC-0321) (#2040)

### Changed
- The German README follows v1.15.1: parity and additions, the comparison with OpenIDEA, and what is new since 1.6 (#2051)
- The README opens with a one-line install, what is checked side by side with IntelliJ IDEA Ultimate, what Ferris IDEA adds, and a sourced comparison with OpenIDEA; its numbers are those of v1.15.1 (#2049)

### Fixed
- The documentation website builds again: its build tools use the patched `domutils` 4.1.2 and `css-select` 7.0.0 (#2050)
- Two windows or hosts that count agent costs at the same time take turns fairly, so a busy one no longer makes the other's budget count as used up (SPEC-0348) (#2041)

## Ferris IDEA v1.15.1 — 2026-12-22

Stage: stable

### Security
- Severity high. Safe mode: a project you have not trusted no longer starts programs named in its Git configuration. In v0.6.0 to v1.15.0 the window and the MCP server read such a repository with its whole configuration, so opening the folder or asking for its Git status could run a program from it with your account. A project fetched with `git clone` does not bring such a configuration; one that comes as an archive or a copied folder with its `.git` can. In safe mode Git now only reads: status, differences, annotations, log and branches stay, and commit, switch, stash, fetch, push and everything else that needs Git says how to trust the project. The same holds for a project opened through `ferris-idea serve`. Creating a Python environment and installing Python packages, which ran the project's interpreter, need trust as well. Files stored with Git LFS may show as modified there. Trusted projects work as before. Update to v1.15.1; until you have, do not open such folders from people you do not trust (SPEC-0278) (#2028)
- Severity high. Safe mode: language servers that can be made to run a program of the project no longer start until you trust it. In v0.6.0 to v1.15.0 opening a Rust, Java, Vue, Svelte or Python file (Python only with basedpyright), or asking for its diagnostics over MCP, started such a server also in a project you had not trusted, and files in that project could make it run a program with your account. If your `PATH` contains a relative folder, this could happen with every language server. In safe mode Rust, Java, Vue, Svelte, Groovy and Angular templates now have no language server of their own; highlighting, structure and search stay, and the status bar says how to trust the project. TypeScript, Go, Python (pyright), C and C++, PHP, shell, web and data files keep theirs, limited to what runs nothing of the project; Go code that uses C and Go packages not yet on your machine are not resolved there. Trusted projects work as before. Update to v1.15.1; until you have, do not open projects from people you do not trust, not even in safe mode (SPEC-0278) (#2031)
- Self-hosted server: people who may only view a project can no longer make the server start programs. In v1.14.0 and v1.15.0, opening a file or asking for its Git status could start a language server or a program named in the project's Git configuration, with the account of the server. `ferris-idea-serve selfhost` now starts no program for a project at all and refuses functions that would; reading, search and Git history stay. Update if you run `selfhost`; until then serve only projects whose content and `.git` folder you trust (SPEC-0386) (#2018)
- `ferris-idea serve` with `--pair` (since v0.12.0) or `--wss` (since v0.13.0), and devices paired with the window (since v1.14.0): a device, room guest or signed-in person with only the rights `view` and `edit` no longer starts language servers or Git programs on the host. They still get answers from a language server someone with more rights has started; outgoing commits, stashes and patches need such a right now. Update to v1.15.1 (SPEC-0318) (#2018)
- A project in safe mode opened through `ferris-idea serve` no longer runs the content filters of its Git configuration when its status is read; files stored with Git LFS may show as modified there. Versions up to v1.15.0 are affected; update to v1.15.1 (SPEC-0318) (#2018)
- When the list of paired devices cannot be read while remote access is on, every device session ends and devices are refused until the list can be read again; before, a device revoked in that time kept its open sessions (SPEC-0321) (#2025)
- The pairing listener remembers at most 4096 source addresses for its rate limit and forgets idle ones, so a flood from many addresses no longer grows its memory without bound; while all 4096 are active, a new address is refused and the console says so (SPEC-0321) (#2025)
- Opening and saving documents of a remote project, the file changes of a project room, the watch for changes and the export of a self-hosted server no longer follow a link that a program swaps in for a folder; deleting a folder in a room no longer keeps a copy of files its links name (SPEC-0317) (#2017)
- A program on the backend's machine can no longer make reading, writing, renaming or deleting a file of a remote project act outside the project by swapping a folder for a link (SPEC-0317) (#2017)
- Saving a file of a remote project writes its local history beneath the project folder, so a folder swapped for a link no longer leads outside; a save that cannot get its history entry says so in the status bar instead of passing over it (SPEC-0317) (#2017)
- Agents need the new right `vcs-history`, off by default, in addition to `vcs-write` to rewrite Git history: rebase, reset, deleting a branch, and undo, edit-message and drop of `git_commit_action`. A grant file with `vcs-write` keeps everything else; add `"vcs-history"` to `allow` in `agent-permissions.toml` to give it (SPEC-0053) (#2016)
- `git_stage` shows lines of files that commonly hold secrets only with `secret-read` (SPEC-0053) (#2016)

### Added
- `ferris-idea-serve selfhost` lets people sign in to the web client through OpenID Connect providers: each `[identity.provider.<id>]` section names the issuer, the client and whom it admits; none is configured by default, and the client secret is read only from an owner-only file (SPEC-0385) (#2032)
- A guide to hosting projects for an organisation: configuration file, passkeys, identity provider, and taking access away again (SPEC-0385) (#2032)
- `ferris-idea serve --make-admin <person id>` and `--revoke-admin <person id>` name the administrators of the organisation; `--people` marks them, each change is an audit record, and the last administrator can be neither revoked nor removed (SPEC-0385) (#2032)
- A web IDE workspace can build its image from a Dockerfile inside its own lock: same rights, private network, allowlist and size limits, no secrets and no shared cache; the result is checked before the engine takes it. The operator names the builder by digest; no product part uses it yet (SPEC-0387) (#2030)
- A paired device with the rights `agents`, `edit` and `run` can approve a hosted agent's permission request, exactly the one it was shown; refusing needs `agents` only, and an order sent over a broken connection never runs twice (SPEC-0324, SPEC-0326) (#2027)
- `agent_host_changes` answers one diff per file with `per_file`, and `agent_host_read` shows a request's command and folder (SPEC-0348) (#2027)
- Eleven new themes in the theme popup and Settings › Appearance, from well-known palettes: Catppuccin Latte, Catppuccin Mocha, Dracula, GitHub Dark, GitHub Light, Gruvbox Dark, Nord, One Dark, Solarized Dark, Solarized Light and Tokyo Night, each with its editor colours and 16 terminal colours; where an original palette colour reads below 4.5 : 1, the theme uses a lighter or darker shade that reads (SPEC-0060 v16.1) (#2026)
- Reset, merge, rebase, cherry-pick, revert, stash and pull can be undone and made again exactly, local changes and the order of the stashes included; one that stopped on conflicts counts as one action once it is through (SPEC-0389) (#2023)
- AI agents undo and redo their own Git actions exactly with `git_undo`: commit, amend, switch, branch creation and deletion (SPEC-0389) (#2016)
- `git_stage` with `discard` takes single lines back out of a file, through its editor when it is open; `git_undo` brings them back (SPEC-0389) (#2016)
- The High Contrast theme in the theme popup and Settings › Appearance: black with white text and bright accents, over Darcula; its terminal shows 16 distinguishable colours that read on black (SPEC-0060 v16) (#2013)
- Agents can stage and unstage single lines of a file with the new tool `git_stage`; `git_status` says whether a file is staged whole, partly or not at all (SPEC-0389) (#2007)
- Linux releases have a separate archive of the headless server, `ferris-idea-serve-<version>-linux-<arch>`, for self-hosting: the binary without window libraries, a sample configuration, first steps and the licences (#2006)
- The classic Darcula theme in the theme popup and Settings › Appearance, with its grey panels and editor; it draws the whole window without islands (SPEC-0060 v16) (#2005)
- `scripts/release-android.sh` builds the Android app's release bundle (`.aab`), signed with an upload key kept outside the repository or, without one, unsigned; the app's `versionCode` now follows the workspace version (#2003)
- The iOS app has an app icon, a privacy manifest and an encryption statement, takes its version from the workspace, and `scripts/release-ios.sh` builds a release archive and, where this Mac can sign it, an App Store `.ipa`, without signing in or uploading (#2002)
- An admin of a project room chooses each person's role in the Share dialog, up to Runner; Runner first says in one sentence that the person can then run any command on the host with the owner's rights (SPEC-0323) (#2000)
- iPhone app: the editor colours the code like the desktop editor, shows line numbers and the caret's row, and the status line shows the caret's line and column (SPEC-0382) (#1995)
- iPhone app: a row of code keys over the keyboard (Esc, Tab, Ctrl, arrows, brackets) with Ctrl+Z, Ctrl+Y, Ctrl+S and Ctrl+F as on the desktop; a swipe along it moves the caret (SPEC-0382) (#1995)
- iPhone app: the host's errors and warnings are underlined in the editor and shown in the gutter, where a tap shows the message; they are checked again every ten seconds (SPEC-0382) (#1995)
- In a project room the owner of a debug session chooses in the Debug tool window whether others may watch it, or watch and control it; it starts at Off (SPEC-0323) (#1990)
- The Debug tool window lists the debug sessions others in the project room share and opens them there: output, stops and call stack, and with control also variables, steps and evaluating (SPEC-0323) (#1990)
- The self-host configuration takes the engine's socket (`workspaces.engine`), the size of a workspace (`vcpus`, `memory_mib`), how many run at once (`max_running`), the image for projects without a `devcontainer.json` (`default_image`) and the highest role (`organisation.max_role`); the start summary says that this version starts no workspace yet, and every role above `viewer` is refused until it does (SPEC-0386) (#1988)
- `ferris-idea serve --wss` lets people sign in with passkeys at the first `--wss-origin` (or `localhost`), with `view` only in a folder without a project room, and in a room with their role within `--wss-rights`; every sign-in is an audit record (SPEC-0385) (#1985)
- `ferris-idea serve --add-person <name>` and `--enrol <person id>` give a server its first people: the owner of the state folder gets a one-time code, valid for an hour, with which the person registers a passkey; `--people` lists them (SPEC-0385) (#1985)
- `ferris-idea serve --passkeys <person id>` lists a person's passkeys, `--remove-passkey <person id> <passkey>` removes the one of a lost device and `--remove-person <person id>` a person; a running server ends their sessions within a second (SPEC-0385) (#1985)

### Changed
- In a project you have not trusted, commit, fetch, push, stash and switching branches now need you to trust the project first; each says how (SPEC-0278) (#2028)
- A signed-in person who may not run, debug, use agents or ports, or administer a project room is told that this needs a passkey sign-in of the last 12 hours, a role in the room and the rights of `--wss-rights` (SPEC-0385) (#2032)
- A web IDE workspace can run in the engine's default runtime where gVisor is offered too; a combination of engine and isolation that starts nothing is refused with the two set-ups that work, and so is a start with less than 2 GiB of free disk; no product part uses it yet (SPEC-0386) (#2024)
- The start of a web IDE workspace mounts the server's own backend read-only, runs everything as the server's user in a fresh home, and starts only when the running container's figures show that its memory, processor and process limits hold; no product part uses it yet (SPEC-0386) (#2024)
- STABILITY.md asks for twelve months' notice instead of 90 days before a stable interface is removed, and names the rule for replaced capability ids (ADR-0046) (#2010)
- A link to a project room hands out at most Editor: `room.share` and the MCP tool `room_share` refuse `runner` as they refused `admin`, and links that exist already with one of them admit as Editor. Give Runner to a person who is in the room, in the Share dialog or with `room_set_role` (SPEC-0323) (#2000)
- The MCP tool `room_set_role` gives `runner` and `admin` only with `allow_commands: true`, only to a person who is in the room and only within what their device may do (SPEC-0323) (#2000)
- A theme an agent sets through the MCP tool `themes` shows in the running window at once, as when chosen in the theme popup; before, the window kept its theme until the next start (SPEC-0060 v15.1) (#1997)
- iPhone app: find and replace is a bar over the editor, as on the desktop: match case, whole words and regular expressions, matches marked and counted, one or all replaced as one undo step (SPEC-0382) (#1995)
- Android app: buttons have the desktop's corners (SPEC-0382) (#1992)
- Android app: a project looks like the desktop window, with project, branch and run widgets, open files in tabs, docked tool windows at half or full height that keep their state, and a status line with the host, its latency, the branch and the file's problems (SPEC-0382) (#1992)
- `devcontainer_up` says in `network_isolated` that a local dev container runs on the engine's open network; the start of a web IDE workspace behind its egress gateway is built, but no product part uses it yet (SPEC-0371 v9, SPEC-0387) (#1987)

### Fixed
- Settings: a search without a hit says "No setting matches …" and offers similar words, Clear Search and the same text among the actions, instead of an empty Keymap page (SPEC-0388) (#2029)
- Settings: Enter or ↓ in the search goes to the first hit without pressing it, and Space then switches that row instead of going into the search; Escape on the row returns to the search, a further Escape clears it (SPEC-0388) (#2029)
- Settings: Enter on "Terminal lines to attach" no longer switches "Use AI features", and System Settings no longer has a fourth, invisible row (SPEC-0388) (#2029)
- Settings: Tab and Shift+Tab move between the search, the page list, the page and its buttons, and no longer change the page; the selected row rolls into view (SPEC-0388) (#2029)
- Settings: ⌫ in the search no longer removes the selected trusted location or feature registry when the search shows their page (SPEC-0388) (#2029)
- Overwriting a file another program changed on the host now keeps that program's text in the local history, as the question before the overwrite says (SPEC-0317) (#2017)
- An open file that another client of the project moves or renames keeps its tab and its unsaved changes, and is saved at its new place; saving it put a second copy at the old place before (#2001)
- Saving a file that another program moved or deleted always asks first; for a moment after the move it was written at its old place without a question, and the question went from the status bar after 10 seconds (#2001)
- The completion list in project files shows the type of a Python member and the class it comes from again (#2001)
- A role an admin takes away in a project room is gone at once and for good: it is saved before it is final, what the person was just typing or stepping no longer arrives, and a link that still works does not bring it back (SPEC-0323) (#2000)
- Switching to a branch where a file stands in the place of a folder no longer stops halfway (SPEC-0035) (#1996)
- iPhone app: a file open in the editor shows its new text after Replace all in Search; before, it kept the old one (SPEC-0382) (#1995)

## Ferris IDEA v1.15.0 — 2026-12-22

Stage: stable

### Added
- Line Authors (Git › Current File, or a right click on the line numbers) shows beside each line who wrote it: which agent, you in this editor, or unknown where nothing is recorded (SPEC-0340 v9) (#1970)
- `workspaces.gateway_image` in the self-host configuration names the image of the egress gateways, by registry host and digest only; the start summary shows it and says that this version starts no workspace yet (SPEC-0386) (#1968)
- In a debug session shared for control, everybody learns when another member resumes or steps the program: the owner's Debug tool window says who it was and shows the next stop (SPEC-0323) (#1966)
- An agent session's Model control shows the model the Claude Agent actually answered with, in the warning colour when it is not the one you chose (SPEC-0368 v2.8) (#1955)
- File › Join Project by Link… reads links to a paired host, says before anything connects whether this device is paired with it, and joins over the paired channel; the Share dialog of a project opened over that channel makes such links (SPEC-0323) (#1951)
- MCP tools that only read: `workspace_network_check` checks an egress allowlist and a destination, `preview_host` a preview domain and its hosts, `plugin_allowlist` shows the plugin pins and the quarantine (SPEC-0387) (#1950)
- The Change Sets window has the Hybrid mode switch: while it is on, agents' writes wait there for your review; Allow runs decides whether agents may still start programs (SPEC-0340 v8) (#1946)
- The owner of a debug session in a project room can share it for watching or for control: members watch what the debugger sends, members with the run role step, pause and inspect with answers only they see, and breakpoints and ending the session stay the owner's (SPEC-0323) (#1928)
- A paired device joins a project room with a link that names the host by its pairing key: the link never pairs a device or trusts a new key, the device's own rights cap the link's role, and no link makes anyone an admin (SPEC-0323) (#1918)
- The secure WebSocket endpoint takes the session cookie of a person signed in on the server for its single-use ticket; without a passkey sign-in in the last 12 hours the connection has no run, debug, agent or port rights (SPEC-0385) (#1912)

### Changed
- Files open in several editor groups keep their tabs, and what can be undone, when they are renamed or moved in the project tree; before, the tabs outside the main group closed (#1982)
- Android app: files and folders show the desktop's icons (SPEC-0382) (#1978)
- The complete MCP tool list is about 40 KB smaller: tools and arguments say what a call needs in fewer words, and lists of answer fields and examples moved to the full description that `find_tools` shows with `describe`; every right, default and confirmation still stands in the list (SPEC-0006) (#1963)
- Android app: it has the colours of the desktop themes Ferris IDEA Dark and Light, following the phone's appearance, and JetBrains Mono for code (SPEC-0382) (#1962)
- Remote projects: the window and the server now need the same new version, so update both together; a window of this version refuses an older server and says so (SPEC-0323) (#1928)

### Fixed
- Changes could be lost in a folder of your own computer, since v1.14.0: after an open file was moved or renamed (**Move** (F6), Rename, Cut and Paste of the file or its folder, or an undo or redo of one of these), saving it wrote nothing and said nothing, and closing the window dropped the changes. It is now saved at its new place (#1956)
- One Undo takes back a whole **Rename** (⇧F6) or context action again, in every file it changed; since v1.14.0 Undo took it back in the active file only and left the other files changed (#1982)
- A save the project's backend cannot take now says "Could not save" in the status bar, and the tab stays marked as modified (#1956)
- Closing a project window asks about unsaved scratch files and files in another encoding, and Save All writes them (#1956)
- A file shown in a second editor group follows when it is moved, and saving it there goes through the same save as in the first group (#1956)
- A project file gets the project's own code style, its SQL inspections and its plugin file type again when it opens (#1982)
- **Quick Definition**, **Go to Test**, **Go to Related**, **Header/Source** and **Test…** work again in project files; they said "not available for a remote document" (#1982)
- Saving a file starts its follow-ups again once it is written: a changed `.editorconfig` applies to the open files, and the TODO list, the build files and the source roots are read again (#1982)
- Typing in a project file checks it again as you type: SQL inspections, ESLint, inline completion, plugin inspections, the TODO list and Recent Locations follow every edit (#1982)
- **Rename** shows occurrences in comments, strings and text files for review again, and a renamed Java class takes its file along again (#1982)
- One Undo takes back an agent's refactoring in every file it changed, open or not (#1982)
- Containers on a Mac: with an engine in a virtual machine (a socket forwarded by Lima, for example), a request sometimes waited 30 seconds and then failed with "Resource temporarily unavailable" although the answer was complete, and a command could lose its exit code; an engine that sends nothing is now named as such (#1971)
- iPhone app: typed text could be lost when the connection to the computer was slow. Saving while the last keys were still being sent could write the file without them and still call it saved; text whose sending failed was never sent again; and a change someone else made while you kept typing could be taken back out. Each is kept now (SPEC-0326) (#1953)
- Two debug sessions with a Node.js or Go adapter that start on a host at the same moment both start; the second one could fail with "File exists" on macOS (SPEC-0322) (#1952)
- The connection dialog's Driver line names the client library of MongoDB and Redis instead of the PostgreSQL driver (#1948)
- Android app: typed text could be lost although the editor showed it. Now and then the last characters typed never got from the screen to the file, and a save, even much later, left them out; closing the editor within half a second of the last key skipped the question about unsaved changes; turning the phone, or switching between light and dark, dropped everything not saved; and a change someone else made while you kept typing could be taken back out. All of it is kept now (SPEC-0326) (#1937)
- A change made outside the IDE to the shared team memory file `.ferris-idea/memory/team.toml` reaches everyone in the project room; the rest of `.ferris-idea/` stays local (SPEC-0323, SPEC-0343) (#1925)
- Team memory is never passed on as yours: context packs say "by a team member", the knowledge graph records such an entry as the team's, a team fact you confirmed there stays confirmed until its text changes, and editing a team entry where the project is not trusted no longer lowers its trust for the whole team (SPEC-0343) (#1919)
- Removing someone from a project room is saved to disk on its own before their sessions close, so it no longer waits behind other pending writes and a restart never brings them back; a removal that cannot be saved is refused and changes nothing (SPEC-0323) (#1917)
- Pair a Device no longer points to the removed setting *Open local projects in process*; a window without a project of this computer says to open the folder with File › Open (#1911)

### Security
- When remote access is turned off but another program still holds the port on macOS, the window now says so and keeps the warning under Notifications; before, only the console of `serve --pair` did (SPEC-0376) (#1973)
- Turning remote access off, closing the window or stopping `serve --pair` now closes the port before it reports so. Before, the port could go on accepting connections for a fraction of a second when another program was just being started, for example a terminal or a language server; nobody was answered there, and no paired session went on. One rare case stays open on macOS: a program started at the exact moment the port is created could keep it for as long as it runs. This never happened in 65,000 measured rounds, nobody would be answered there, and `serve --pair` says so on its console. Affected: `serve --pair` since v0.12.0 and remote access of the window in v1.14.0 (SPEC-0376) (#1957)
- `ferris-idea-serve selfhost` writes each change of the organisation's AI mode, providers, public URLs and budgets, and `export` each export, to the sealed audit log; an export that cannot be recorded does not run, and the key file of `identity.allow_key_file` is never exported (SPEC-0385, SPEC-0386) (#1942)
- `workspaces.egress_allow` refuses loopback, link-local, unspecified and cloud metadata addresses in every spelling: IPv4-mapped, IPv4-compatible, NAT64, 6to4 and Teredo addresses, and names that the resolver reads as a number such as `127.1` (SPEC-0386) (#1934)
- A device paired with only the right to view stays a viewer in a project room: a link or a membership with a higher role no longer lets it comment there (SPEC-0323) (#1924)
- When the owner stops sharing a terminal in a project room, nobody keeps watching or typing: someone joining or typing at that very moment is refused too (SPEC-0323) (#1922)
- `ferris-idea serve --pair` and `--wss` write their audit lines, the device actions of the command line and the identity tools' calls to the sealed audit log, and do not start without a key store (status 78; `--key-file` allows an owner-only key file); `--audit-head` prints the log's newest record (SPEC-0385) (#1921)
- Plugins can be pinned in `plugin-allowlist.json` by name, exact version and SHA-256; with the file in place only pinned plugins install and load, and an unpinned or changed plugin waits in quarantine with its reason (SPEC-0387) (#1914)

## Ferris IDEA v1.14.0 — 2026-12-21

Stage: stable

### Added
- Linux: the AppImage carries update information and its `.zsync` file is on each release, so AppImageUpdate and AppManager can find and update it from the GitHub releases, downloading only changed blocks; Ferris IDEA itself still never looks for updates (SPEC-0354, DamienDrash/idecraft#38) (#1904)
- MCP tools for a server's identity data: `identity_status`, `audit_verify`, `audit_query` (needs the new `audit-read` right, off by default) and `encryption_rotate` (needs `settings` and a yes in the window each time); every call is written to the audit log (SPEC-0385) (#1901)
- The Memory tool window shows the team memory of the project under its own Team heading: what a member wrote reads as the team's, never as yours, and a team entry an agent wrote can be confirmed for the team (SPEC-0343 v8) (#1899)
- Tracker sync works with Jira Cloud too: the issues of one project are imported and kept in step in both directions, and write-back edits the issue and moves it through its own workflow after your confirmation; formatted descriptions are never flattened, and an API token with only `read:jira-work` is enough until write-back is on (SPEC-0380) (#1867)
- Self-hosting from one file: `ferris-idea-serve selfhost --config <file>` checks an owner-only configuration with secure defaults, prints what it uses and serves the projects of its data folder read-only over the secure web endpoint; it names the settings it does not enforce yet, such as isolation and budgets (SPEC-0386) (#1864)
- `ferris-idea-serve export --config <file> --out <archive>` writes the organisation's full export, uncommitted work included and secrets left out, with a checksum for every file (SPEC-0386) (#1864)
- `ferris-idea-serve --deprecations` lists announced removals; each comes with at least twelve months' notice (SPEC-0386) (#1864)
- Tracker sync works with Linear too: the issues of one team are imported and kept in step in both directions, and write-back uses the team's own workflow states and labels after your confirmation; a read-only API key is enough until write-back is on (SPEC-0380) (#1862)
- Team memory: agents can keep conventions, decisions and pitfalls in the project file `.ferris-idea/memory/team.toml` (`memory_write` with `layer: "team"`), which Git shares and reviews like code. What a team member wrote is shown with trust `team`, never as your own, and nothing secret is kept (SPEC-0343) (#1859)
- Tracker sync works with GitLab issues too, on gitlab.com and self-managed instances: import, two-way sync and confirmed write-back with a `read_api` token, or an `api` token once write-back is on (SPEC-0380) (#1854)
- Remote Development lists This Computer: choosing it fills in `local://` and your home folder, and the folder you complete opens through the in-process backend (SPEC-0317) (#1846)
- `tracker_push` sends your local changes of linked tickets back to GitHub Issues, only with write-back on and after your confirmation for each push; it reads each issue again first, so a change made on GitHub meanwhile becomes a conflict instead of being overwritten, and `tracker_resolve` settles a conflict for either side (SPEC-0380) (#1844)
- The web client edits: typing goes to the server as you type and other people's changes merge into your text, your caret stays where it was, Save writes the file, and in a room Undo and Redo take back only your own changes. Keys the browser would take are caught where the browser allows it; every action has a second key that always works, and in fullscreen the browser's own keys go to the client as well. `web_endpoint_check` also reports the web client the endpoint serves: whether its files match their integrity values, and which keys work in which browser mode (SPEC-0383) (#1843)
- A device paired with the window can use the window's agent tools: a tool runs as the device with your agent rights, writes reach the open editors, and while hybrid mode is on they wait for your review in Change Sets (SPEC-0376) (#1836)
- `tracker_sync` imports open GitHub issues into the tickets and keeps title, description, state and labels in step in both directions; when both sides changed a field, the conflict is kept for you to choose, and offline or on an error nothing is written (SPEC-0380) (#1833)
- `ferris-idea serve --wss` serves a web client at `/`: sign in with the server's credential or a room link, join the project's room, browse the project tree, open files and see other people's changes arrive, and see who is in the room. Nothing is kept in the browser: a reload signs out. Files open read-only in this first version. The connection check moved to `/check` (SPEC-0383) (#1832)
- In hybrid mode, refactorings, code actions, formatting, code generation, inspection fixes, and creating, deleting and renaming a file also wait in the "Held for review" change set instead of being refused (SPEC-0340 v7) (#1821)
- A merge queue for your agents' branches, used through the MCP tools `merge_queue`, `merge_queue_add`, `merge_queue_test`, `merge_queue_review`, `merge_queue_land` and `merge_queue_rollback`. Each branch is tested on its merged state with HEAD in a throwaway folder, using your workspace's own check gates. It lands only after another identity approves it, and it lands as a change set that never overwrites uncommitted work. A rollback restores the files from local history, and is refused once a file has changed again (SPEC-0381) (#1818)
- Tracker connections: `tracker_connect` connects a workspace to GitHub Issues with the token kept only in the system keychain and read-only access by default, and `tracker_status` lists the connections; without one, nothing is sent anywhere (SPEC-0380) (#1817)
- Every hosted agent session gets a runtime folder and a throwaway SQLite test database of its own, copied from `.ferris-idea/test-database.sqlite` when the project has one or empty otherwise, named in `FERRIS_IDEA_TEST_DATABASE` and `DATABASE_URL`, with `CARGO_TARGET_DIR` inside the session's folder; the database goes when the session ends. The MCP tool `agent_session_env` lists them and puts a session's database back to its seed (SPEC-0365 v3) (#1815)
- Hybrid mode: while it is on, text an agent writes with `replace_text_in_file` or `apply_patch` waits in its "Held for review" change set until you accept it, and tools that cannot be held are refused; `hybrid_mode` and `hybrid_mode_set` read and set it (SPEC-0340 v6) (#1814)
- `change_attribution` names the agent, session and change set of every line an agent wrote; the authors stay through undo, redo and saving (SPEC-0340 v6) (#1814)
- The device list in Tools › Remote Access › Devices… says when each device last connected ("last seen 5 min ago", or "never connected") (SPEC-0376) (#1811)
- A paired device can operate the window of its project when you tick *Operate this window* (`ui`) at pairing. It is never ticked to start with. What an action changes still needs the device's own right: with only viewing and `ui` it can open menus but not save. Nothing is asked in the window for a device, and the setting "Allow agents and scripts to operate the window" applies to devices too (SPEC-0324) (#1808)
- Tools › Remote Access › Devices… lists the paired devices with their rights and whether they are connected. Change a device's rights there (taking a right away ends its sessions within a second), read its log, or revoke it (asks once). While devices can reach the project, the status bar says how many are connected (SPEC-0376) (#1805)
- One command runs the self-tests of the iOS and Android apps in a simulator and an emulator, in the remote, local and SQLite modes, and writes a result file with the date, the app build, the device and each step's pass or fail (`scripts/mobile-selftest.py --all`, SPEC-0378) (#1804)
- On the iPhone and Android apps, a project stored on the phone can hold SQLite databases. You can make one, see its tables and columns, and run SQL in a console. A database opens read-only until you allow changes, and it never reaches a file outside the project. A long statement can be cancelled (SPEC-0326 v11) (#1801)
- Tools › Remote Access › Pair a Device… lets another computer use the local project open in this window, with this window's unsaved files. The window shows a short code or a QR code, both sides confirm the same six digits, and you tick what the device may do (only viewing is ticked to start with). Nothing listens until you start a pairing, and only this machine can connect unless you tick *Reachable from the network*. Turn Remote Access Off, or closing the window, ends the device's sessions within a second. Needs the setting "Open local projects through the in-process backend (preview)" in Settings › Appearance & Behavior › System Settings (SPEC-0376) (#1800)
- `remote_access_status` also lists the listeners of the desktop windows (SPEC-0376) (#1800)
- On the iPhone and Android apps, a project paired with a computer shows the computer's notices, such as a finished run or a failed push, and the editor shows the open file's problems. Problems come from the computer's inspections and, where one runs, its language server, and they cover unsaved text too (SPEC-0326 v10) (#1797)
- The MCP tool `agent_compare` gives one prompt to two to four agents, each in its own agent worktree from the same commit and within a budget, and sets their outcomes, turn times, costs and changed files side by side; you review the branches, nothing is merged (SPEC-0375) (#1794)
- A hosted agent given the IDE's tools can start agents of its own. Each start goes to the host that started it, which applies the agent's depth, its agents per conductor and its budget share. The agent's sandbox may connect to exactly one socket, and only once (SPEC-0349) (#1793)
- The Android app works on projects stored on the phone itself, with no computer and no connection, like the iPhone app. You can create projects; create, rename, copy and delete files and folders; find a file by name; and edit with undo. A save asks before overwriting another app's change. You can find and replace, search and replace across files, and bring back a version from the local history. The Run tab leads to a paired computer (SPEC-0326 v9) (#1791)
- The MCP tool `agent_route` suggests which agent to use in this project: the agents ranked by success rate, median turn or cost per kept change set in one currency, each place explained by its measured figures and sources; agents with too few records are listed with the reason, and nothing is started (SPEC-0375) (#1789)
- The iPhone app works on projects stored on the phone itself, with no computer and no connection. You can create projects; create, rename, copy and delete files and folders; find a file by name; and edit with undo. A save asks before overwriting a change made by another app. You can find and replace, search and replace across files, and bring back a version from the local history. The Run tab leads to a paired computer, because the iPhone app runs no code itself (SPEC-0326 v8) (#1783)
- The Cockpit window's Agents view lists each agent with its measured sessions, turn times, success rate and costs, "no data" where nothing was recorded, and the records each figure comes from (SPEC-0374) (#1780)
- Tickets can depend on tickets of your other projects: write `<project folder>:<key>` as a dependency, and the ticket waits until that ticket is done. The other project is found only through your portfolio list, never through a path in a project file. The Tickets window lists these dependencies under "Other projects", the portfolio has a column "Blocked by other projects", and agents use MCP `task_graph` with `across: true` and `task_depend`; they see another project's titles and states only with the `portfolio` right (SPEC-0373) (#1779)
- The MCP tool `agent_register` lists per agent and model the measured runtimes, success rate and costs of this project, each figure with its source (SPEC-0374) (#1775)
- A step of a UI script can name a capability by its id, such as `capability = "git.stash_list"`, with its arguments as a table; old and coarse ids still work and print which id replaces them (SPEC-0361) (#1773)
- The agent log records the id and version of the capability a call names, taken from the registry, beside the tool (SPEC-0361) (#1773)
- Settings › Appearance & Behavior › System Settings has a preview switch, off by default, that opens local projects through a backend in the IDE's own process; agents' edits of open files then go to that backend and are one undo step in the editor (SPEC-0317) (#1769)
- `agent-host.toml` can cap each agent session's tool calls, files written and running time (`session_calls`, `session_files`, `session_seconds`): at a cap the turn ends and the session takes no further prompt. With `share_percent`, each agent an MCP client starts gets a share of that client's budget and gives back what it did not spend when it ends (SPEC-0367) (#1768)
- Settings › Tools › AI Assistant › Agents shows the emergency stop, the rate limit, the session budgets and the delegates' shares; the MCP tool `agent_limits` answers the same, with the clients near their rate limit (SPEC-0367) (#1768)
- The window's actions that agents may invoke are capabilities of their own, such as `ui.action_editor_duplicate`, with the rights their effects need; `capabilities` lists them apart under `window_actions` because they need the window. The UI command, UI act and editor action tools carry one capability per operation; their coarse ids keep working until 2027-06-14 (SPEC-0361) (#1767)
- Each operation of the editor tabs, project tree, window layouts and Welcome tools and of the agent inbox, prompt queue and session focus tools is a capability and command of its own, such as `ui.editor_tabs_close_all` and `ui.welcome_open_recent`; the coarse ids such as `ui.welcome` keep working until 2027-06-14 and say which ids replace them (SPEC-0361) (#1766)
- Each operation of the debug resume, run-configuration edit, room comment and run, code generation, file-operation undo, file properties and file type tools is a capability and command of its own, such as `debug.resume_step_in` and `workspace.file_type_associate`; the coarse ids such as `workspace.file_type` keep working until 2027-06-14 and say which ids replace them (SPEC-0361) (#1765)
- Tools › Stop All Agents stops every agent at once and keeps them stopped, also across a restart, until you choose Tools › Resume Agents: running agents end, none starts or takes a prompt, and every MCP call that would change something is refused; reading and dry runs still answer. Each stop and resume is logged in your settings folder (SPEC-0367) (#1763)
- Each operation of the Docker Compose, container, image, network and volume tools and of the Kubernetes object, port-forward and workload tools is a capability and command of its own, such as `containers.docker_container_logs` and `containers.kubernetes_workload_restart`; the coarse ids such as `containers.docker_container` keep working until 2027-06-14 and say which ids replace them (SPEC-0361) (#1762)
- A message posted with MCP `message_post` to `agent:<id>` now reaches the running hosted agents of that definition: as data, never as an instruction, checked for secrets, at most 20 an hour per agent, and logged (SPEC-0360) (#1761)
- The Agents tile of the project cockpit shows each agent's success rate: the share of its change sets that were kept, not rejected or undone, in the period, with "no data" when none was decided; `agents.success_rate` takes a threshold (SPEC-0351 v8) (#1760)
- Agents can claim a ticket with a lease, renew or release it, and end each attempt as succeeded or failed with what it made (commits, branches, pull requests); a failed attempt waits before the next one, and after three the ticket is failed until you reopen it. MCP `task_claim`, `task_renew`, `task_release`, `task_end` and `task_runs`; the run log stays in your settings folder, never in the repository (SPEC-0359 v2) (#1758)

### Changed
- The iPhone app opens a project in the desktop's layout: a header with the project, the branch and the run configuration with Run and Debug, files in editor tabs, tool windows (Project, Search, Run, Commit, Terminal, Debug) from a bar at the bottom, and a status line with the connection, its latency, the branch and the file's problems (SPEC-0382) (#1875)
- The iPhone app shows the desktop's icons for folders, file types, branches, run configurations, test results and problems (SPEC-0382) (#1875)
- The setting `system.local_projects_in_process` and the MCP tool `local_projects_in_process` are gone: local folders always open through the in-process backend. Settings files that still have the key keep loading (SPEC-0317) (#1868)
- Local folders opened in this process are the workspaces of one set, each with its own backend; a project window lists the other open local projects in its backend information (SPEC-0317) (#1863)
- A local folder always opens through the in-process backend, as the `local://` window; the preview setting "Open local projects through the in-process backend" is gone from Settings (SPEC-0317) (#1858)
- The iPhone app takes its colours from the desktop themes Ferris IDEA Dark and Light, following the phone's light or dark setting, shows lists as panels like the desktop's tool windows and sets code in JetBrains Mono (SPEC-0382) (#1839)
- A project opened through the in-process path opens files of every encoding, files with a byte order mark and read-only files as a local project does, and its line separator, encoding, byte order mark and read-only actions work there (SPEC-0317) (#1834)
- A project opened through the in-process path changes its files as a local project does: Rename, Cut, Copy and Paste, Move and Delete in the project tree work on this machine, open files follow their new place, and the tree's Undo and Redo take each operation back (SPEC-0317) (#1819)
- A project opened through the in-process path saves and restores its tabs, reopens closed tabs, shows the file type, and runs Replace in Files on its files as a local project does (SPEC-0317) (#1809)
- A remote project highlights the usages of the symbol at the caret, and Highlight Usages in File and the step to the next or previous usage work there, through the host's language server (SPEC-0318) (#1803)
- A project opened through the in-process path offers the language features of a local project: Safe Delete, Refactor This, usage counts, parameter hints, code authors, the import hint, ESLint and the run rows of the context menu (SPEC-0317) (#1803)
- A project opened through the in-process path runs its Git actions on this machine as a local project does: stash, Fetch, Update Project, Push, interactive rebase, the branch popup and the Git log's commit actions use the folder's repository and the vault's credentials, and a checkout with local changes in the way asks the smart checkout question (SPEC-0317) (#1798)
- A project opened through the in-process path runs, debugs and opens terminals on this machine as a local project does: its run configurations, Safe Mode and Trust Project, the run markers, Run Anything and the terminal's saved tabs work as in a local window (SPEC-0317) (#1796)
- A project opened through the in-process path shows its Memory, Knowledge, Session History, Change Sets and Cockpit windows as a local project does; only a project on another machine says they are kept for projects here (SPEC-0317) (#1795)
- The notification of a test run with failures says how many of its tests failed, such as "unit: 3 of 12 tests failed" (SPEC-0324) (#1784)
- In a folder opened through the in-process backend, changelists, the commit message history and the diff viewer's Accept work as in a local project (SPEC-0317) (#1778)
- A folder opened through the in-process backend (This Computer) is the window's root, and bookmarks, scratch files, the TODO window and the Tickets window work in it as in a local window (SPEC-0317) (#1774)
- `[control] changes_per_minute` in `agent-host.toml` sets the rate limit per MCP client (default 120) (SPEC-0367) (#1768)

### Fixed
- Debugging a container on a remote host whose port is published on every interface now says how to publish it on `127.0.0.1` instead, in the window as the host already said it (SPEC-0322) (#1903)
- Completion again puts names declared in other project files first when listing the project or the machine is slow: the 300 ms count reading files only, and every list reads at least one new file (SPEC-0072) (#1885)
- In a project room, undo and redo keep each person's own steps across a restart of the server, and an undo of a file that changed while the server was down is refused instead of guessed (SPEC-0323 v16) (#1880)
- Who wrote which line keeps every agent's lines when several agents or calls write at once: the attribution records are written under a lock and readable by their owner only (SPEC-0340 v7.1) (#1877)
- On the phone, a change typed while another client edits the same host file no longer lands at the wrong place: it is computed and sent on the text it was made on, also for undo, redo and saving a local version (SPEC-0326) (#1876)
- AI Chat: a text you're reading no longer shifts by part of a pixel when the agent's oldest entries leave the top of the transcript (#1852)
- iPhone app, local projects: Return in the name field of New file, New folder, New database, Rename and Copy confirms the dialog; Run in the SQL console hides the keyboard so the result is not covered; typing in the editor no longer flashes the busy spinner over the text (SPEC-0326) (#1837)
- iPhone app: OK in New file, New folder, New database, Rename and Copy, and Delete in a local project, now change the files; before, the dialog closed and nothing happened (SPEC-0326) (#1812)
- The agent session view no longer slows down once a session has many entries: the error patterns it checks on every frame are compiled once, not on every draw (#1788)
- An agent a paired device starts through the host's tools keeps running after the call that started it, belongs to that device alone, and its end is a notification on the device (SPEC-0324) (#1784)

### Security
- Dev containers: a start that builds an image, from a Dockerfile or with features, now reports the runtime the build ran in beside the container's, and `isolation: "gvisor"` refuses such a start unless the engine builds in gVisor too; the build request takes no engine options from the project (#1892)
- A tracker token now belongs to one tracker kind and address: pointing a connection at another address never sends the stored token there, and the connection asks for a token stored for the new address. Tokens stored before this change need to be stored again under the account `tracker_connect` names (SPEC-0380) (#1883)
- Every room link now ends, after 1 day unless the admin picks up to 30 days, and no link hands out the admin role; admins name a person with `room_set_role` instead (SPEC-0323 v15) (#1871)
- Guests of a room no longer see the host's listening ports, and a participant's place in the room can only name a file inside the project (SPEC-0323 v15) (#1871)
- A tracker connection never sends its token to another tracker's address, and errors hide the token in its encoded form too (SPEC-0380) (#1867)
- A self-hosted server whose organisation has AI switched off starts no agent, even when a person's own AI setting is on (SPEC-0386) (#1866)
- The merge queue now tests your agents' branches inside the sandbox by default. The check gates can write only to the test's throwaway folder, read only their own programs and the system, and reach no network. If the sandbox can't be applied on your machine, the test is refused rather than run unconfined. To run a project's queue tests without the sandbox, list its folder under `unsandboxed` in `merge-queue.toml` in your own settings folder; the trusted-project and `run` checks still apply (SPEC-0381 v2) (#1830)
- A hosted agent never gets your own database connection: `DATABASE_URL`, `PG*` and `MYSQL_*` are no longer passed to it, even when `agent-host.toml` names them (SPEC-0365 v3) (#1815)
- A paired device reaches the host's MCP tools only within its own rights: a tool that edits, runs, debugs, commits or pushes needs the device's matching right, a tool needing anything no device is granted (such as SSH, settings or the vault) is refused, and the device log names the capability of each call. Before, the agents right alone let a device run every tool with the project's agent rights (SPEC-0324) (#1776)
- An MCP server started inside a hosted agent no longer starts agents, so a hosted agent cannot pass its depth, count and budget limits through its own server (SPEC-0349) (#1771)
- Each MCP client may make at most 120 calls that change something per minute; a call over the limit is refused and logged (SPEC-0367) (#1763)

## Ferris IDEA v1.13.0 — 2026-12-16

Stage: stable

### Added
- A terminal agent's confined terminal takes the width of its view in the AI Chat window, and the program is told its new size (SPEC-0348) (#1752)
- MCP `terminal_read` lists and reads a terminal agent's confined terminal as a tab, with the `terminal-read` right, masked and logged like any tab (SPEC-0348) (#1752)
- Settings › AI Assistant › Agents shows the budget across agents, read only: what all agents spent against the total cap, what each conductor's agents spent against the cap per conductor, and the latest budget refusal with its reason. Nothing there changes `agent-host.toml` (SPEC-0348 v9.8) (#1751)
- MCP `portfolio` takes `scope: all`: with the new right `portfolio`, off by default and granted only by you, an agent reads the numbers of every project of your portfolio by folder name, without their texts; each such call is in the agent log (SPEC-0351) (#1748)
- Cap what agents spend together: a `[budget]` table in `agent-host.toml` sets a total for all agents and a limit per MCP client that starts agents. Ferris IDEA refuses starts and prompts beyond it and logs each refusal; `agent_host_adapters` shows the sums (SPEC-0348 v9.6) (#1747)
- `knowledge_import` imports the workspace's tests (`analysis: tests`) and a database schema (`analysis: schemas` with `connection` and optional `schema`) into the project knowledge graph. Tests found by the run markers (JUnit, Vitest and Jest, pytest, Go and Rust) become `test` nodes linked to the files that define them and the files they test. A schema's tables and views become `table` nodes, with their foreign keys as `references` edges; the import reads only the catalogue, with the read-schema permission. Files whose names commonly hold secrets are always left out and counted, and an import over 50,000 nodes is refused whole (SPEC-0372 v1.10) (#1746)
- `knowledge_import` imports every symbol of the workspace into the project knowledge graph (`analysis: symbols`): files, their classes, interfaces, functions and methods, and how they nest, read from the syntax trees. Keys hold no line numbers, so moved code changes nothing, and a symbol that is gone is ended. Files whose names commonly hold secrets, large files and files that are not text are left out and counted. An import that would take the graph over 50,000 nodes is refused whole, naming both counts (SPEC-0372 v1.9) (#1745)
- Cockpit: Export › Save as PDF… writes the cockpit or the portfolio as a PDF of text pages (SPEC-0352) (#1738)
- Start a terminal agent from + in the AI Chat window: it runs in a confined terminal inside its sandbox, and its session shows that terminal read-only. Only you can click Start; an agent operating the window cannot. Settings › AI › Agents names it a terminal agent with its network (SPEC-0357 v5.9) (#1737)
- `knowledge_import` imports the Git history into the project knowledge graph: the newest commits that change the workspace (`limit`, default 200) become `commit` nodes with their subject, author name and time, linked to the files they changed. The history is read in process and only grows: commits are never ended, message bodies and e-mail addresses stay out (SPEC-0372 v1.5) (#1736)
- Settings › Build, Execution, Deployment › Dev Containers: turn the Debugger (`SYS_PTRACE`) and sudo switches on or off for this project, and edit your allow list of feature registries. Both are stored in your settings folder, never in the project, and only you can change them: agents and scripts that operate the window can read the page but not change it (SPEC-0371) (#1735)
- Memory and the project knowledge graph are linked: every task and project memory entry an agent writes or forgets over MCP is mirrored as a `memory` node, with the entry's author, its trust and validity, and the entry as its source. A deleted entry's node ends but keeps its history, and a node someone retracted in the graph stays retracted. Session notes and the person's own preferences never enter the graph (SPEC-0343 v5) (#1734)
- MCP `ticket_comment` takes `link_session: true` and links the calling agent session in the same write, once (SPEC-0352) (#1733)
- Agents can fill the project knowledge graph from the project model with `knowledge_import`: modules, their dependencies and members become records written by the analysis itself, `checked` with the build file as evidence. A repeated import writes nothing when nothing changed, ends what the build files no longer hold, and never changes or brings back what the person or an agent wrote or retracted. A dry run by default; a real import needs the `write` right (SPEC-0372 v1.4) (#1732)
- Cockpit window: Portfolio shows the main values and hint count of every project you list, each from that project's own cockpit settings, with Add This Project, Remove and Export; MCP `portfolio` answers only the server's own workspace, and `board_export` takes `board: portfolio` (SPEC-0351) (#1730)
- Cockpit: the Agents tile shows the recorded costs per currency, and a budget per project in Customize › Budget shows how much of it is spent, with a hint at 100 %; a budget never limits an agent; MCP `cockpit_settings` `budget` (SPEC-0351) (#1728)
- Tickets window: Export › Save as PDF… writes the board shown as a PDF of text pages without scripts, links or forms; MCP `board_export` takes `format: pdf` (SPEC-0352) (#1726)
- Dev containers with features now start. Each feature is fetched over HTTPS, its manifest and layer must match their pinned `sha256` digests before anything in them is read, and its `install.sh` runs in a second build on top of the image, in the order `dependsOn` and `installsAfter` ask for. A registry's anonymous pull token stays in memory for one fetch and never appears in output or errors. Features that ask for privileges, mounts or an entrypoint are refused (SPEC-0371) (#1725)
- Settings › AI › Agents describes each configured agent: ACP agent or headless CLI, its network, the features it denies, its tool kinds and its budget (SPEC-0348 v9.3) (#1724)
- Run a headless CLI from + in the AI Chat window: choose the agent, type its prompt and click Run, and it runs that prompt once. Only you can click Run; an agent operating the window cannot (SPEC-0348 v9.3) (#1724)
- Knowledge tool window: the project knowledge graph's nodes and edges with their trust level and its reason, who recorded them from which source, version and validity; Confirm, Retract with a reason and Purge (asked first) are yours alone, no agent or UI automation reaches them (SPEC-0372 v1.3) (#1723)
- Cockpit: a Databases tile counts the workspace's connections and the statements of their query history in the period, with the failed and slow ones and the slowest by their first keyword, never their text; MCP `project_cockpit` and `cockpit_settings` `slow_ms` (SPEC-0351) (#1722)
- Tickets window: dragging a row of the To do list or a card of the Scrum backlog onto another one ranks it above that one (SPEC-0352) (#1718)
- Remote access: the agent tool `remote_access_status` also reports the relay a running `serve --pair` is attached to (its address, key fingerprint, waiting connections, joined sessions and last failure), marked stale when the listener stopped updating it (SPEC-0324, ADR-0040) (#1717)
- `agent_host_start` starts a headless CLI over MCP: pass its one `prompt`, and it runs under the same rights, limits and conductor rules as every hosted agent. A tool call never adds hosts, Ferris IDEA's tools or vault values to it (SPEC-0348 v9.2) (#1716)
- `devcontainer_plan` now lists the features of a `devcontainer.json`. A feature is accepted only with a pinned `sha256` digest and only when its registry path is on your own allow list, `devcontainer-features.json` in your Ferris IDEA settings folder. Installing features follows, so a dev container with features does not start yet (SPEC-0371) (#1715)
- Tickets window: Stages… on the Kanban board joins adjacent columns into named stages with one limit, a card dropped on a stage takes the first state it may go to, and dragging a card onto another card of its column ranks it there (SPEC-0352) (#1713)
- Remote access: `ferris-idea device key` prints this device's public key and fingerprint for a relay's allow list, and a `serve --pair` attached to a relay keeps an owner-only `relay-status.json` with the relay, its key's fingerprint, waiting connections, joined sessions and the last failure, never a key (SPEC-0324, ADR-0040) (#1712)
- Tickets window: Save Baseline… on the Gantt board keeps today's schedule under a name, and choosing a baseline draws each ticket's saved span under its bar and says how many days later or earlier it now finishes, on the Gantt board and the to-do timeline (SPEC-0352) (#1706)
- Dev container workspaces whose `devcontainer.json` names a Dockerfile now start too. On every start the image is built again with the base image pulled fresh. The build context respects `.dockerignore`, never follows links, and is refused above 512 MiB. A failing build is reported with its output (SPEC-0371) (#1705)
- Remote access: a paired host can be reached through a relay you host yourself with the path `paired://<relay>:<port>@relay?k=<relay key>&h=<host key>`; pairing, opening a project and reconnecting go through it, and a path whose host key is not the one pinned is refused (SPEC-0324, ADR-0040) (#1703)
- The agent host runs headless CLIs such as `claude -p` or `codex exec`: an agent with `[agent.adapter.headless]` in `agent-host.toml` gets its one prompt on standard input and works in its own worktree, without Ferris IDEA's tools or vault values (SPEC-0348 v9) (#1701)
- Settings › AI has an Agents section: the Claude Agent with its state and Connect… or Replace Token…, each agent of your agent configuration, Find Agents on This Computer… and Edit Agent Configuration (SPEC-0138 v9) (#1699)
- The terminal tab that holds a private sign-in token shows a lock (SPEC-0368 v2.5) (#1699)
- Tickets window: a Roadmap board draws epics as bars filled by their progress and milestones as diamonds on a scale of months or quarters, lists a selected epic's children, and exports as CSV or Markdown (SPEC-0352) (#1698)
- Agents can read and grow a project knowledge graph over MCP: `knowledge_get`, `knowledge_neighbours`, `knowledge_path` (the shortest chain and its weakest link) and `knowledge_holding` read what holds at a time and what was known then, with each record's origin, version, validity and trust level with its reasons; `knowledge_write` and `knowledge_retract` record facts as the calling agent, only as hypotheses or untrusted content, with a required source and reason, a dry run by default and the `write` right. Secrets are refused, the graph stays private in the user's settings folder, and only the person can confirm or delete a record (SPEC-0372 v1.2) (#1697)
- Remote access: `ferris-idea serve --pair` takes `--relay <host>:<port> --relay-key <hex>` to accept paired devices through a relay you host yourself as well as on its own address; the start line names the relay and its key's fingerprint, and the options are refused without `--pair`, one without the other, or with a key that is not 64 hex digits. Without them nothing changes and no relay is used (SPEC-0324, ADR-0040) (#1695)
- Dev container workspaces from the project's `devcontainer.json`: `devcontainer_plan` shows what would start and names every refused property, `devcontainer_up` starts the workspace fresh in a hardened container with ports on 127.0.0.1 only and gVisor when the engine offers it, then runs the lifecycle commands, and `devcontainer_down` removes it. Starts and stops are dry runs unless asked otherwise, and a real start needs the `run` right and a trusted project. The `debugger` and `sudo` switches are set per project in your own settings folder, and the plan names every hardening they loosen (SPEC-0371) (#1694)
- Tickets window: a Lean board shows flow numbers, the value stream, cycle times with their percentiles and a Kaizen board of improvement tickets for the last 14, 30 or 90 days, and it exports as CSV or Markdown (SPEC-0352) (#1692)
- Settings › AI › Inline completion has Completion uses: Same as chat, OpenAI-compatible API or Other endpoint…. On your Claude plan "Same as chat" is disabled and says that inline completion never uses the plan (SPEC-0157 v4) (#1688)
- MCP `ai_assistant` answers inline completion's setup: on or off and the request style (SPEC-0160 v4) (#1688)
- Remote access: an optional relay you host yourself, `ferris-idea-relay`, for when host and device cannot reach each other directly; off unless you name one, only keys on its allow list can use it, every hop is the post-quantum hybrid paired channel with the relay's key pinned, and host and device encrypt end to end through it so the relay never sees content or keys (SPEC-0324, ADR-0040) (#1686)
- Tickets window: a Scrumban board shows one iteration (or all items) as a Kanban board beside a Backlog column; dragging a backlog card pulls it into the iteration with its state, and a planning trigger warns when too few tickets stand ready (SPEC-0352) (#1683)
- Tickets window: the detail lists an item's attachments with Reveal and Copy Path (never opened), Attach File… copies a chosen file into the item, and Cost and tests says in words what the linked agent sessions cost per currency and how the linked test runs ended (SPEC-0352) (#1670)
- MCP `claude_plan` answers the Claude Agent's sign-in token state (never the entry), each feature's line and the next step, as the Claude block shows them (SPEC-0368 v2.5) (#1667)
- MCP `ai_assistant` answers what chat uses and the setup lines of chat and the Claude Agent (SPEC-0160 v4) (#1667)
- Hosted agents get an adapter record that says what each one can do: Ferris IDEA picks it from the agent's program (Gemini CLI, Antigravity, Claude Code, Codex, the Claude Agent or an unknown ACP program). In `agent-host.toml` an agent's `[agent.adapter]` table can deny features such as mode and model switching, sign-in or resuming, limit the kinds of tool calls it may make and set a budget of reported use; the host refuses whatever is not allowed. The new MCP tool `agent_host_adapters` shows records, limits and what each hosted agent has spent (SPEC-0348 v8) (#1666)
- A folder on this computer opens as a project served in the window's own process with the host `local://` in Remote Development… or `remote_project_open` (experimental, SPEC-0317 v12) (#1661)

### Changed
- A terminal agent's confined terminal now also takes the height of the AI Chat panel, and the program is told its new size (SPEC-0348) (#1754)
- The budget across agents keeps its sums when Ferris IDEA restarts or an agent is resumed, in `agent-budget.json` beside `agent-host.toml`. While a cap is set, a missing or broken sums file counts as the cap reached; to start counting from 0, read `agent-host.toml` once without `[budget]` (SPEC-0348 v9.7) (#1750)
- The Memory window keeps the project knowledge graph in step at once: saving, confirming or deleting an entry there, or editing the memory file by hand and opening the window again, updates the entry's `memory` node right away, with the entry's author kept; a deleted entry's node ends. While an entry of the memory file cannot be read, no node is ended, so an unreadable entry is never taken for a deleted one; this also holds for the MCP memory tools (SPEC-0343 v6) (#1749)
- The project knowledge graph is stored in an SQLite database in the user's settings folder instead of a JSON file, so large graphs no longer rewrite one big file on every change. An existing graph is moved over on first use, and the old file is removed only after the database holds the same graph (SPEC-0372 v1.7) (#1743)
- Tickets window: a card dropped on a card in another column moves there and stands above that card (SPEC-0352) (#1738)
- SQL console: the query history keeps each statement's run time (SPEC-0351) (#1722)
- The complete MCP tool list is about 37 KB smaller: long descriptions show their first sentences and everything about rights, dry runs, effects and untrusted text, then point to `find_tools`, whose `describe` answers the full text and schema (SPEC-0006 v63) (#1708)
- `ferris-idea <domain> <verb> --help` shows a tool's full description also where the MCP tool list cuts it (SPEC-0366) (#1708)
- Connect… in Settings › AI opens Connect the Claude Agent over Settings, which stays open; Open in Terminal sets Settings aside while the private tab is in front, and Settings comes back with the sheet when the tab closes (SPEC-0368 v2.7) (#1704)
- After Save and Connect the sheet stays with Close Tab, now its primary button so Return closes the tab, only while the private tab it opened is still open; otherwise it closes at once (SPEC-0368 v2.7) (#1704)
- The commands that talk to a running window (`ferris-idea quit`, `ferris-idea open` of a file and `ferris-idea drive`) and the backend of a remote project speak MCP revision `2026-07-28` without a session. A window or remote host whose Ferris IDEA does not offer that revision is spoken to with a session as before (SPEC-0221 v7) (#1693)
- The OpenAI-compatible API section shows only while the chat or inline completion uses it, and the Completion endpoint field only with Other endpoint… (SPEC-0138 v9) (#1688)
- "Suggest code at the caret" says "Tab accepts" on a line below it (SPEC-0157 v4) (#1688)
- The Rust SDK `ferris-idea-sdk`, `ferris-idea call` and the `ferris-idea <domain> <verb>` commands speak MCP revision `2026-07-28`: no `initialize` and no session, the client named in each request. The SDK asks the program with `server/discover` first and keeps a session of `2025-06-18` with a program that does not offer the newer revision. A long call that Ferris IDEA turns into a task is waited for as one call, and cancelling it or its timeout stops the task (SPEC-0221 v7) (#1685)
- Settings › AI is ordered in sections — Use AI features, Claude, Chat, OpenAI-compatible API, Inline completion, Sessions and agents, Automation — and ↑/↓ follow that order (SPEC-0138 v9) (#1677)
- "Enable AI Assistant" is now "Use AI features", with a line that says what it covers (SPEC-0138 v9) (#1677)
- Inline completion's switch is "Suggest code at the caret", and its request style is a Chat | Fill in the middle control instead of a row that Enter cycled (SPEC-0157 v4) (#1677)
- Claude's switch reads "Connect with: My Claude plan | Anthropic API key" (SPEC-0368 v2.5) (#1677)

### Fixed
- The MCP tool reference of the documentation website shows every tool's full description: `send_http_request` lost its last sentences, about response handler scripts and what is logged (#1709)
- Settings › AI: the help texts of "Use AI features", "Serve MCP to local agents over HTTP", "Allow agents and scripts to operate the window" and "Terminal lines to attach", and the notes under "Approve with the keyboard", wrap inside the page instead of running off its right edge (SPEC-0138 v9) (#1700)
- Settings › AI no longer ends with the paragraph of the old layout; the OpenAI-compatible API section says that API use is billed by the provider (SPEC-0143 behaviour 3) (#1700)
- The MCP Bundle without an installed Ferris IDEA always ends on SIGTERM, SIGINT or SIGHUP; a signal that came just before it waited for input could leave it running (#1681)
- An opened Chat uses or Service list near the bottom of the page rolls into view (#1677)
- Pairing: a connection to `serve --pair` that sends nothing no longer keeps a device from pairing for up to 10 seconds; the pairing window is taken only by a handshake that can pair (SPEC-0321) (#1675)

### Security
- Agents that operate the window need the run right to type into a terminal tab; typing, Return and other keys are refused with the ui right alone (SPEC-0357) (#1727)
- Only you can start or continue Claude Code in a terminal: Start in terminal and Continue refuse agents that operate the window (SPEC-0357) (#1714)
- A headless CLI has no network unless you list exact host names under `[agent.adapter.headless] hosts`. Wildcards, ports and addresses are refused when the file is read. Listed hosts are reached over HTTPS only, through the allowlist proxy, and every connection, allowed or refused, is written to the agent log (SPEC-0348 v9) (#1701)
- A hosted agent that the watchdog resumes keeps the budget it had spent and its limits: a resume never raises the budget, widens the allowed tool calls or gives back a denied feature, and an agent with a budget whose earlier use Ferris IDEA no longer knows takes no prompt until you start it again (SPEC-0348 v8.1) (#1691)
- `ferris-idea serve --wss` checks the credential before the WebSocket upgrade: it buys a single-use ticket at `POST /ticket`, and an upgrade without a valid ticket is refused with 401 (SPEC-0325) (#1676)
- The connection check page loads its script from the binary under the script's SHA-256 with subresource integrity, and its policy requires Trusted Types (SPEC-0325) (#1676)

## Ferris IDEA v1.12.0 — 2026-12-14

Stage: stable

### Added
- Agents can propose a KeePassXC entry as a read-only vault reference: at each use Ferris IDEA asks the running KeePassXC over its browser integration, where you unlock it, name the connection and allow the entry yourself; the value goes only where it is used and nothing is written to KeePassXC (SPEC-0353 v10) (#1660)
- Tickets: agents file findings with MCP `ticket_finding` — a fingerprint per finding, so the same finding found again comments its open item (at most once an hour) instead of filing it twice, and one found after its item was closed is filed anew with a link to the old one (SPEC-0352) (#1656)
- Tickets: `ticket_show` answers the costs of the linked agent sessions per currency from the session history (priced, estimated and unbilled apart, lines without a price counted) and the results of linked test runs from the test history; `link_session` links the calling MCP session, `<configuration>@last` the newest test run (SPEC-0352) (#1656)
- Tickets: attachments as files — MCP `ticket_attach` copies a file of the workspace into the item's folder (at most 10 MiB, never changed once added, names of key material refused); text is scanned for secrets, a file that is not text needs a person's confirmation, and `ticket_show` lists attachments by name, size and SHA-256 without their content (SPEC-0352) (#1653)
- Session History has a Recording switch per project (on by default; off, nothing is written) and deletes a session after a second click; agents use `session_history_settings`, which needs the `settings` right (SPEC-0344 v6) (#1650)
- Open in Terminal on the Claude Agent's sign-in token card types `claude setup-token` into a private terminal tab, "Sign-in token (private)", without running it: the tab is never attached, shared, saved or read by MCP tools, is masked in screenshots, and its screen and scrollback are overwritten when it closes (SPEC-0368 v2.5) (#1643)
- Scheduled tasks can react to failed CI runs and comments on pull requests of the GitHub repository the cockpit is connected to: a `ci_failed` trigger starts when a workflow run fails, a `pr_comment` trigger when someone comments on a pull request. GitHub is asked only for an enabled task that has the `http` right, at most every five minutes, with the token from the keychain (SPEC-0342 v7) (#1639)

### Changed
- Settings › AI › Chat uses replaces the Provider row: choose Claude with your plan, Claude with an Anthropic API key, ChatGPT (Codex), Gemini or an OpenAI-compatible API from one list. Nothing changes until you choose an item, and "Claude — your plan" says when Claude must be switched to your plan first (SPEC-0160 v4) (#1651)
- An OpenAI-compatible API gets a Service list (OpenAI, Google, Local (Ollama) or Other URL) that fills in the endpoint (SPEC-0143 v2) (#1651)
- Codex and Gemini CLI show their sign-in on one line under Chat uses, with Sign in…; the separate Sign in row is gone (SPEC-0160 v4) (#1651)
- A hosted agent that reports no use shows "cost unknown" on its turns and in the session summary instead of a number (SPEC-0344 v6) (#1650)
- Settings › AI › Claude says in one headline how Claude Code stands, then one line for the chat and one for the Claude Agent, with the one button that fixes the state: Install Claude Code…, Update in Terminal, Sign in…, Connect… or Check again. Version, sign-in details, Sign out and Check again move under Details (SPEC-0368 v2.5) (#1647)
- With a sign-in token assigned, the Claude block offers Replace Token… and Remove Token; Connect… opens the Connect the Claude Agent sheet over the chat (SPEC-0368 v2.5) (#1647)
- The Claude Agent's sign-in token is set up in one sheet, Connect the Claude Agent: create the token with Open in Terminal, paste it into the Sign-in token field and choose Save and Connect, or use a token already in the vault. A start that finds no token waits for the sheet and continues after you save. The sheet names no internal variables or commands, and the token is stored for this project only (SPEC-0368 v2.5) (#1646)
- Claude Agent Sign-in Token… moves from the + menu to the Claude Agent session's ⋯ menu as Sign-in Token… (SPEC-0363 v1.6) (#1646)
- The AI Chat header shows what the chat uses ("Claude · your plan", "<model> · API key", "<model> · local", "Not set up", "Off"), and a chat that cannot answer shows one sentence and one button that opens the fix in place of the message field (SPEC-0363 v1.6) (#1645)
- The AI Chat + menu shows each way to start with a second line: what the chat uses, or why it cannot start and a click that opens the fix (AI Settings, Claude's sign-in or the sign-in token); Find Agents on This Computer…, Edit Agent Configuration and AI Settings… close the menu (SPEC-0363 v1.6) (#1644)
- The Claude Agent is offered in the AI Chat + menu whenever Claude is set to your Claude plan, whatever the chat uses, so you can chat through another service and still run the Claude Agent on your plan (SPEC-0368 v2.5) (#1642)

### Fixed
- A scheduled `ci_failed` task also starts when a GitHub workflow run times out, not only when it fails (SPEC-0342 v7) (#1652)

### Removed
- The chat's "Use the Anthropic API…" and "Open Claude Code in the Terminal" buttons, which no setting reaches any more (SPEC-0160 v4) (#1651)

### Security
- Turning off Use AI features now also stops agents. Running agent sessions say "AI features were switched off; this session was stopped." in their transcript and are stopped. No agent starts from the window or over MCP while AI features are off, and an answer that is arriving stops (SPEC-0357 v5.4, SPEC-0138 v9) (#1657)

## Ferris IDEA v1.11.0 — 2026-12-13

Stage: stable

### Added
- Agents can prepare the rotation of a database password held in the internal vault (`vault_rotate`, PostgreSQL, MySQL, MariaDB): you allow each rotation; the new password is set at the database, checked by a new login, and only then kept, and the old one goes back if anything fails (SPEC-0370) (#1637)
- The session history now shows what a hosted agent's turns cost: when the agent reports its use, each model gets a cost line with tokens and amount, marked as an estimate (and as not billed when Claude Code runs on a plan); estimates are summed apart from prices (SPEC-0344 v5) (#1636)
- Scheduled agent tasks can use a named time zone such as Europe/Berlin, so daily tasks and quiet hours follow daylight saving time; a daily time skipped in spring runs right after the gap, and a repeated autumn hour runs once (SPEC-0342) (#1635)
- You can paste your `claude setup-token` token into the vault and assign it to the Claude Agent from the AI chat's + menu (Claude Agent Sign-in Token…); once a token is assigned, only you can start the Claude Agent; each start you make takes it from the vault and hands it to Claude Code as `CLAUDE_CODE_OAUTH_TOKEN`, and the token is never shown or logged (SPEC-0368) (#1634)
- Context packs for agents now include the memory entries relevant to their target, ranked by relevance, trust and validity, each with where it came from, within a share of the budget; expired entries and entries with secrets never go in (SPEC-0339, SPEC-0343) (#1633)
- Scheduled tasks can react to merge conflicts and ticket status: a `merge_conflict` trigger starts when the working tree is left with unmerged files or the current branch stops merging cleanly with its upstream (checked locally with Git), a `ticket_status` trigger when a work item reaches a state, such as `* done`; each is reported once (SPEC-0342 v5) (#1630)
- Agents started in the agent host and runs of the scheduler now show up in the session history as sessions of their own: each finished tool call of the agent and each answered prompt get a line, and a scheduled run names its run and task; prompt texts, keys and vault values are never written (SPEC-0344 v4) (#1629)
- Agents can propose an entry of your 1Password as a read-only reference for the internal vault (`vault_reference`); it is stored only after you confirm it, and the value is read through 1Password's own program only when you allow a use, and is never stored or written back (SPEC-0353) (#1627)
- Git over SSH can use a private key from the vault, for agents and in the window: after you allow the use, a private ssh-agent gets the key over a pipe and a relay passes on exactly one signature for that Git command; the key never lies in a file (SPEC-0353) (#1623)
- The Memory tool window shows what agents keep for the project and the person, by layer, each entry with its trust level, origin, date and validity, untrusted ones marked; you can delete an entry, change its text, and confirm an agent's entry as yours, which only you can do: agents and UI automation cannot (SPEC-0343) (#1622)
- The Session History tool window lists the project's recorded agent sessions newest first and shows a session's summary (calls, errors, refusals, check gates, cost) and its timeline of tool calls in order, and replays it at the recorded pace with Play, Pause, Step and Speed; it only reads, and masks secrets once more (SPEC-0344) (#1620)
- The session history now records more than tool calls: a context pack handed to an agent, each check gate's result, every step of a change set and a booked model cost get their own line right after the call that produced them, redacted like the calls and never with a key (SPEC-0344 v2) (#1619)
- Fetch, Update Project, Reset, Push and Clone in the window can use a credential from the vault: when exactly one vault entry of the project allows Git for the remote's host, Ferris IDEA asks you first (Deny runs the action without it), then its own credential helper gives the value to that one Git command; the status line says whether Git took it (SPEC-0353) (#1617)
- Find agents on this computer also finds `claude-agent-acp`, the adapter's current name (SPEC-0368) (#1616)
- `agent_worktree_integrate` brings an agent's branch into your working tree as a change set: Git merges it with HEAD in memory, and you review and take it per file or hunk in the Change Sets window instead of a merge that writes at once (SPEC-0365 v2) (#1615)
- A change set can collect what an agent's other tools write: begin it with `collect`, and every file that `replace_text_in_file`, `apply_patch`, refactorings, code actions, `create_file`, `rename_file` or `delete_file` changes in that session shows up in the set as applied, ready to review and undo per file in the Change Sets window (SPEC-0340 v5) (#1614)

### Changed
- Hosted agents get the project's hooks with its rules and skills only from a project you trusted explicitly, scheduled runs included; otherwise hooks are only counted, and Ferris IDEA never runs them (SPEC-0346) (#1631)

### Fixed
- The Claude Agent now gets the project's rules and skills with its first prompt, like every other hosted agent (SPEC-0346) (#1631)
- A Claude plan session says when Claude Code does not answer: within 10 seconds of its start, or for 5 minutes during an answer, which you can then stop or keep waiting for (SPEC-0368 v2.2) (#1618)

### Security
- `run_command` no longer puts vault values into the environment of the program it starts, which runs outside the sandbox: `env_from_vault` there is refused with the reason before you are asked; hosted agents, which run in the sandbox, still take them (SPEC-0353) (#1627)
- The Claude Agent's sandbox opens exactly one Unix socket, its own bridge socket, and never the keychain; on macOS Claude Code signs in there only with a token you make with `claude setup-token`, handed in from the Ferris IDEA vault, and a start without one ends with a sentence that says so (SPEC-0347, SPEC-0368) (#1626)
- On systems without a private local channel (Windows for now), Git and SSH refuse a vault value with the reason before you are asked (SPEC-0353) (#1623)
- A Claude ACP adapter (`claude-agent-acp` or `claude-code-acp`) runs only your installed Claude Code, found and version-checked as for the Claude plan, never the copy it brings along; it is not started without one (SPEC-0368) (#1616)

## Ferris IDEA v1.10.1 — 2026-12-10

Stage: stable

### Added
- MCP clients of revision 2026-07-28 open a `subscriptions/listen` stream over HTTP or stdio and hear when the tools offered change; a stream stays with its project and the token that opened it, at most eight per token, for one hour (SPEC-0221) (#1606)
- Agents can clone over HTTPS with a credential from the vault: `vault` of `clone_repository` names an entry for Git and the address's host; after you allow the use, Ferris IDEA's own credential helper gives the value to that one clone, and the new repository keeps neither the value nor the helper in its configuration or remote address (SPEC-0353) (#1605)

## Ferris IDEA v1.10.0 — 2026-12-09

Stage: stable

### Added
- Hosted agents can now commit in their agent worktree: their Git writes into a Git folder and an object folder of their own there, and after each turn Ferris IDEA checks every new object and only then moves the branch `agent/<name>` to the agent's commit. The agent still cannot write the repository's objects, refs (its own branch included), hooks or configuration, and a corrupt object leaves the branch where it was (SPEC-0348) (#1601)
- The Change Sets tool window reviews agents' change sets: the sets newest first with agent, task, model and cost, each file's hunks as in the diff viewer, Accept and Reject per hunk, file or set, and Undo of an applied set; every button calls the same change-set tool an agent calls, so the base check, the local history and the agent log are the same (SPEC-0340) (#1597)
- Each operation of the Git stash, branch, rebase, line-change, changelist and commit-menu tools is a capability and command of its own, such as `git.stash_push` and `ferris-idea git stash-push`; the coarse ids such as `git.stash` keep working until 2027-06-07 and say which ids replace them (SPEC-0361) (#1596)
- MCP clients of revision 2026-07-28 that declare the Tasks extension get a task handle for a tool call that runs longer than two seconds, poll it with `tasks/get` and stop it with `tasks/cancel`, over HTTP and stdio; tasks stay with the project, belong to the token that started them and are limited in number and lifetime (SPEC-0221) (#1593)
- An agent in `agent-host.toml` can take environment variables from the vault (`[agent.env_from_vault]`, variable name to handle): each start through MCP asks you in the window, the values go only into that agent's process inside its sandbox and come back masked in its output; starts that ask nobody (Agents tab, scheduled runs, the watchdog's resume) are refused (SPEC-0348) (#1588)
- Agents can fetch, pull and push over HTTPS with a credential from the vault: `vault` of `git_fetch`, `git_pull` and `git_push` names an entry for Git and the remote's host; after you allow the use, Ferris IDEA's own credential helper gives the value to that one Git command, once, without passing it through an argument, the environment or your own credential helpers; the agent never sees it (SPEC-0353) (#1587)
- Agents can get their own Git worktree: `agent_worktree_create` makes one in `.ferris-idea/worktrees/<name>` on a new branch `agent/<name>`, `agent_worktrees` lists the worktrees with changed files and commits ahead, and `agent_worktree_remove` removes a clean one and keeps its branch; Git runs without the repository's hooks, and both changing tools are dry runs unless you grant `vcs-write` (SPEC-0340) (#1585)
- `ferris-idea serve` lists and calls capabilities by id: `capabilities.list` and `capabilities.call`, with the host project's agent rights and audit log (SPEC-0361) (#1584)
- The agent watchdog resumes a hosted agent that crashed, also after a restart of Ferris IDEA, through its own saved session when the agent supports loading sessions; it then waits for your next prompt, and an agent that keeps dying is reported to you instead of resumed again (SPEC-0341) (#1582)
- The model register keeps subscriptions used through Claude Code, Codex or Gemini CLI with their monthly fee: a task can run on a subscription and be moved to another model later, calls booked against it count as covered by the fee, and usage summaries show the fee with the calls and tokens per subscription; the program keeps its own sign-in; MCP `model_subscription_set` (SPEC-0350) (#1581)
- Agents can send an HTTP request with a credential from the vault: `{{vault:<handle>}}` in a header value of a `.http` request is filled in only when it is sent, after you allow the use, for the entry's hosts only, over HTTPS or to this machine, without following redirects; the agent never sees the value (SPEC-0353) (#1580)
- Scheduled agent tasks can be marked `unmetered = true` in `agent-schedule.toml`, so runs of subscription agents that report no spending are no longer stopped at once; such a task has no cost budget, stays limited by `max_minutes` and the runs per day, shows that Ferris IDEA does not know its costs, and only you can set it, never an agent (SPEC-0342) (#1576)

### Changed
- Hosted agents now work in an agent worktree of their own (`.ferris-idea/worktrees/<id>` on the branch `agent/<id>`) instead of your working tree; their sandbox can write only there and cannot change your branches, refs or hooks. Write `worktree = false` for an agent in `agent-host.toml` to keep the old behaviour; a resumed agent goes back to its worktree (SPEC-0348) (#1594)
- The Rust SDK 0.0.3 on crates.io (`ferris-idea-sdk` and `ferris-idea`) calls the capabilities by their `domain.verb` ids; version 0.0.2 keeps working until 2027-06-07 (SPEC-0361) (#1592)
- Capability ids are now `domain.verb`: a tool name that starts with its domain drops that word (`git.status`, `debug.start`, `remote.exec`, `ui.settings`, `ferris-idea git status`); the 98 older ids and commands keep working until 2027-06-07 and say so in a `deprecated` field or a `note:` line on standard error (SPEC-0361) (#1584)
- MCP clients of protocol revision 2026-07-28 are served without a handshake or session over HTTP and stdio: the window's question names the client of each request, and the tool groups a request names, or the URL's `?tools=`, apply to that request; older clients keep their sessions (SPEC-0221) (#1579)

### Fixed
- The agent log no longer records a reset, drop, revert or other real commit-menu action of `git_commit_action` as a dry run; only fixup and squash honour `dry_run` (#1599)
- `terminal_command` on a busy Windows host no longer ends the output while output is still waiting to be read: a time the machine did not run the wait does not count as the pause after the command (SPEC-0207) (#1598)
- The Claude Agent configuration question scrolls a long configuration inside its card, so its answers and the composer stay in view (SPEC-0368) (#1590)
- Shell scripts with unsaved changes no longer sometimes get completions, symbols and definitions from the saved file on a busy machine: bash-language-server gets the editor's text again only after it has finished reading the project's files (SPEC-0042) (#1589)
- A started local model server is reported as running only once it answers its health request, and as `loading` while it still loads its model; a llama.cpp model is named by its file name instead of its full path (SPEC-0350) (#1581)
- Scheduled agent runs now get the project's shared rules and skills ahead of the task's text, as a manual start does: secrets masked, hooks never passed, nothing in an untrusted workspace or for an agent listed in `no_shared_config` (SPEC-0342) (#1575)
- Acknowledging a watchdog escalation while a round saves its state is no longer lost (SPEC-0341) (#1575)

### Security
- Listing and removing agent worktrees no longer lets a file an agent wrote in its worktree make Ferris IDEA run a program (SPEC-0348) (#1594)
- A llama.cpp server Ferris IDEA starts gets a new random API key per start, passed in its environment and kept in memory only, so a web page in the browser can no longer use it; inherited `LLAMA_*` settings and `OLLAMA_ORIGINS` are removed from the started servers' environment (SPEC-0350) (#1581)
- The session history no longer records the value given to `vault_store` when the call is refused or fails (SPEC-0353) (#1580)

## Ferris IDEA v1.9.0 — 2026-12-09

Stage: stable

### Added
- A hosted agent gets the project's shared rules and skills (`AGENTS.md`, `CLAUDE.md`, Cursor, Copilot and the other agents' files, merged) with its first prompt; sections with secret-looking values are withheld, hooks never run, nothing is passed in an untrusted project, and `no_shared_config` in `agent-host.toml` switches it off per agent; the agent's output and `agent_host_list` say what was passed (SPEC-0346, SPEC-0348) (#1571)
- The agent watchdog now watches the agents Ferris IDEA hosts, scheduled runs included: a hung agent gets the wake prompt from your settings file, an agent waiting for your approval or answer is left alone, an agent whose process died is reported to you, and with `stop_when_escalated` an agent the watchdog gives up on is stopped (SPEC-0341) (#1570)
- Scheduled agent tasks now run: a task can name an agent from your agent host settings, a run starts it in its sandbox and gives it the task's text, a permission request waits for you and is never approved by the scheduler, and the history shows how each run ended (SPEC-0342) (#1569)
- Ferris IDEA starts a locally installed Ollama (`ollama serve`) or llama.cpp server (`llama-server -m <model.gguf>`) on 127.0.0.1 with a free port, lists the servers it started, stops them on request and when it quits, and can register a started server as a model provider; it never downloads a model or a program and never stops a server it did not start; MCP `model_servers`, `model_server_start`, `model_server_stop` (SPEC-0350) (#1559)
- An agent may use your macOS login keychain when its `[agent.sandbox]` says `keychain = true`, so Antigravity keeps its sign-in; it can then read every keychain item that macOS hands to `/usr/bin/security` without asking, so the window warns "may read your login keychain" in the agent's sign-in card and status line; refused on Linux (SPEC-0347, SPEC-0348, SPEC-0363) (#1558)
- An agent may listen on loopback inside its sandbox when its `[agent.sandbox]` says `listen_loopback = true`, so Antigravity can start its own language server; on macOS the sandbox cannot hold this to loopback alone; on Linux the agent listens on the loopback of its sandbox's own network namespace, reachable from inside the sandbox only (SPEC-0347, SPEC-0348) (#1551)
- A remote project window on a host that serves several folders shows its own workspace and the others you may open under Backend Info, and follows the list when the host's owner adds or removes a folder; `remote_projects` lists them too (SPEC-0364 v2) (#1543)

### Fixed
- Find Usages and navigation no longer fail with "content modified" while rust-analyzer indexes; commands are never sent twice (SPEC-0090) (#1566)
- The question card of an agent in the AI Chat window shows every answer the agent offers, not only the first two (SPEC-0363) (#1565)
- A tool call of an agent that failed reads "Could not run …" with "failed" instead of "Ran …" (SPEC-0363) (#1565)
- A Markdown link in an agent's answer shows its label instead of the raw Markdown; a link to a file of the project opens that file in the editor, web addresses and files outside the project stay plain text (SPEC-0363, SPEC-0138) (#1565)
- Agents in the sandbox can run commands in a terminal of their own again: Antigravity no longer fails every command with "failed to create PTY", while the terminals you have open stay out of their reach (SPEC-0347) (#1564)
- An agent in the macOS sandbox that reaches the network can verify server certificates again: its HTTPS requests, such as the token request after signing in, no longer fail with a certificate error (SPEC-0347) (#1561)
- An agent in its sandbox that opens its sign-in page in the browser (Antigravity's "Log in with Google") now shows the page in the sign-in card with Open in browser and Copy link instead of waiting forever; Ferris IDEA opens only `https://` pages, and only when you click (SPEC-0347, SPEC-0348, SPEC-0363) (#1557)
- Linux: hosted agents start in the namespace sandbox again where user namespaces are allowed; before, every launch was refused with "cannot make the mounts private" (SPEC-0347 v3.3) (#1552)
- Linux: the sandbox counts user namespaces as available only when a probe through them succeeds, so machines that only allow `unshare` use Landlock and seccomp instead of refusing every agent (SPEC-0347 v3.3) (#1552)
- Debugging a Java program, its last output lines are in the Debug console when the end is shown, also on a loaded machine: Ferris IDEA waits for java-debug to forward them (SPEC-0039) (#1547)
- A request declined in Claude Code's terminal leaves Needs approval again when Claude Code writes a large attachment into its transcript after the answer (SPEC-0357) (#1546)

## Ferris IDEA v1.8.0 — 2026-12-07

Stage: stable

### Added
- Tickets: a To do board lists the open tickets as a checklist in rank, due and backlog order with each ticket's Gantt bar beside it; ticking walks the ticket to done one legal step at a time, and the line on top adds a task ranked first; `board_export` and `ticket_board` take `todo` (SPEC-0352) (#1533)
- The crate `ferris-idea`: the Rust library under the program's name, re-exporting `ferris-idea-sdk` of the same version; it has no binary, so it never stands before the program on `PATH` (SPEC-0366) (#1532)
- The documentation website's page Commands and the Rust SDK: `ferris-idea <domain> <verb>`, its options and exit statuses, shell completion and the SDK (#1532)
- `ferris-idea serve --add-workspace <folder>` and `--remove-workspace <id>` change the folders a running `--pair` or `--wss` process serves, without a restart; only the user who started it can, through an owner-only control socket. Sessions of a removed workspace end, paired devices keep their grants, and sessions that may see the change get `workspace.changed` (SPEC-0364 v2) (#1527)
- Tickets: the roadmap over MCP `ticket_roadmap` — epics with their span from their own dates or their children in the Gantt schedule, progress with points, lateness, milestones and unscheduled epics (SPEC-0352) (#1526)
- Claude Agent (your plan) asks before it runs your own or the project's Claude Code configuration (hooks, plugins, MCP servers, settings) and remembers the answer until that configuration changes; other agents cannot prompt, answer or queue into a plan session (SPEC-0368) (#1525)
- MCP: `claude_plan` reads how Claude is used (backend, program, sign-in without account details, plan sessions), `claude_plan_check` checks the program and sign-in now, `claude_plan_stop` stops a plan session's running turn (SPEC-0368) (#1525)
- Tickets: baselines of the Gantt schedule — MCP `gantt_baseline` saves today's schedule under a name that is never reused, and `gantt_schedule` with `baseline` answers how many days each item and the finish moved since (SPEC-0352) (#1523)
- Tickets: the Lean numbers over MCP `ticket_lean` — throughput, lead and cycle time with 85th percentiles as the cockpit counts them, the value stream per state with its share of work, cycle times and a Kaizen board of the improvement items (SPEC-0352) (#1522)
- Tickets: stages join adjacent Kanban columns under one name and one WIP limit; a card dropped on a stage takes the first state the transition table allows; over MCP `ticket_board` takes `set_stages` (SPEC-0352) (#1521)
- Tickets: ranks order items by hand — Kanban columns and the Scrum backlog show ranked items first; over MCP `ticket_update` takes `rank_before` or `rank_after`, which an agent may use only with a person's confirmation (SPEC-0352) (#1511)
- `ferris-idea-sdk` has typed calls for the main capabilities (workspace info, list, read and search files, replace text, diagnostics, Git status, log and diff); reading a JSON file gives its text unchanged (SPEC-0366) (#1510)
- `ferris-idea serve --stdio` and `--wss` serve several folders as separate workspaces, as `--pair` does: a session opens one of them, and a guest of a shared link reaches only its own workspace (SPEC-0364 v2) (#1509)
- `ferris-idea completions bash|zsh|fish` prints a completion script generated from the capability registry: the domains, a domain's verbs and a verb's options; completing a word starts no program (SPEC-0366) (#1508)
- Cockpit: Export in the toolbar copies or saves the cockpit as CSV or Markdown — values, hints, tiles without enough data and the weekly series, without the folders the values were read from (SPEC-0351) (#1505)
- `ferris-idea-sdk` limits how long a call may take, cancels a call from another thread or when it is dropped, and makes calls from several threads at once or as futures on any async executor; a cancelled or timed-out call is stopped in Ferris IDEA too (SPEC-0366) (#1504)
- The README and the documentation website (home page, Install, Connect an AI agent, questions and answers) in Arabic, drafted with AI and marked as waiting for a native speaker's review (#1498)
- The README and the documentation website (home page, Install, Connect an AI agent, questions and answers) in Turkish, drafted with AI and marked as waiting for a native speaker's review (#1497)
- AI Chat › + › Claude Agent (your plan) runs a session on your Claude plan through your installed Claude Code, drawn like every agent: streamed text, the thinking line, tool calls with their kinds, approvals with the diff of the file on disk, Stop without a restart, mode and model, and the plan's limit as Claude Code reports it (SPEC-0368) (#1496)
- The README and the documentation website (home page, Install, Connect an AI agent, questions and answers) in French, drafted with AI and marked as waiting for a native speaker's review (#1495)
- The README and the documentation website (home page, Install, Connect an AI agent, questions and answers) in Russian, drafted with AI and marked as waiting for a native speaker's review (#1494)
- The README and the documentation website (home page, Install, Connect an AI agent, questions and answers) in Spanish, drafted with AI and marked as waiting for a native speaker's review (#1492)
- The README and the documentation website (home page, Install, Connect an AI agent, questions and answers) in Italian, drafted with AI and marked as waiting for a native speaker's review (#1491)
- The README in Bulgarian (`README.bg.md`); the German README shows the Awesome GPUI listing too (#1490)
- The window speaks German, Bulgarian and Simplified Chinese besides English: the Welcome window and Settings › Appearance come first, the rest follows area by area; the language follows the system and is chosen in Settings › Appearance › Language, and every window switches at once, without a restart; translations are plain-text files in `crates/i18n/locales/` that anyone can improve in a pull request (SPEC-0369) (#1489)
- Settings › Tools › AI Assistant has a Claude switch, API key or My Claude plan, with a status block for your installed Claude Code (version, sign-in, plan), guided install (Anthropic's command typed into a terminal, not run) and Sign in… in a terminal; a Claude chat shows the same switch beside its model (SPEC-0368) (#1485)
- Translate Ferris IDEA, a page of the documentation website and a section of CONTRIBUTING.md on adding or improving a language; `scripts/new-locale.sh` creates the files of a new language, and docs/TRANSLATIONS.md has a generated status table of the languages (#1481)
- The documentation website in German and Bulgarian for its home page, Install, Connect an AI agent and the questions and answers; every translated page says while no native speaker has reviewed its language yet (#1474)
- The README in German (`README.de.md`); the Simplified Chinese README follows v1.7.0 again; the translated READMEs say that the application's interface is English only today (#1473)
- The README shows that Ferris IDEA is listed in Awesome GPUI, under developer tools (#1467)

### Changed
- The Claude plan setting Chat/Terminal is replaced by the switch; Chat becomes My Claude plan, Terminal the API key (SPEC-0368) (#1485)
- The MCP tool list with every tool is 7 % smaller (485 KB instead of 524 KB). Annotations leave out MCP's default hints. Schemas leave out `minimum: 0`, `default: null` and the `null` type of optional parameters. Listed descriptions leave out references to specifications, and the untrusted sentence is shorter. New tools have room again under the 512 KiB budget (SPEC-0006) (#1482)
- Claude Code for your Claude plan is only used from a folder no project controls, owned by you and not writable by others, and at least version 2.1.334; it starts with an allowlisted environment, so an API key in Ferris IDEA's environment can no longer displace your plan's sign-in (SPEC-0368) (#1479)
- Inline completion never uses your Claude plan; it asks its own completion endpoint or the Anthropic API key, and otherwise says why (SPEC-0368) (#1479)

### Fixed
- AI Chat: a Claude Code (Terminal) session whose request you decline in its terminal leaves Needs approval and shows Ready, with the turn closed as declined; Claude Code reports a refusal by no hook, so Ferris IDEA reads the end of its transcript (SPEC-0357) (#1541)
- AI Chat: a question an agent asks through its own question tool (Antigravity's `ask_question`) shows Needs input, its row reads "Asked you a question" and its numbered options keep their numbers instead of "data from the agent (1 items)" (SPEC-0363) (#1540)
- AI Chat: Stop leaves the session Stopped ("You stopped …") until the next message, and Resume of its queue holds while it stays Stopped (SPEC-0363) (#1540)
- AI Chat: a tool row reads "Running sleep 45" while the call waits for approval or runs, and the header's state word no longer runs over the needs-you count (SPEC-0363) (#1540)
- MCP `agent_host_list`: `terminal_sessions` entries carry `status`, `status_sentence` and `since`, the same as the window (SPEC-0363) (#1540)
- macOS: turning on notifications for Ferris IDEA in System Settings while it runs takes effect with the next session that needs you, without a restart; Ferris IDEA reads the permission again whenever a notification is due and never asks with the system's dialog again after an answer (SPEC-0363) (#1539)
- `ferris-idea quit` ends within 10 s also when connecting is slow: connecting, the call and withdrawing an unanswered call share one deadline (SPEC-0261) (#1506)
- Saving the cockpit settings of two projects at the same time keeps both: one save no longer drops the other or fails on a shared temporary file (SPEC-0351) (#1477)

### Security
- A database connection saved with an SSL mode weaker than verify-full now says what is not checked, in the connection dialog with a one-click "Use verify-full", in the status line after saving and in the connection's details; agents get the same as `ssl_warning` from `save_connection` and `list_connections` (SPEC-0016) (#1517)
- Agents started by the agent host run inside the sandbox: they write only the workspace and a temporary folder of their own, read only their own program files and what you list under `[agent.sandbox]` in `agent-host.toml`, and reach only the hosts listed there; when the sandbox cannot be applied the agent is not started and the reason is named. On Linux the sandbox uses user, mount, PID and network namespaces with a root of its own where the system allows them, Landlock at the newest version the kernel offers and a seccomp filter, and an agent is not started when these together would protect less than on macOS; an agent that needs the network is not started on Linux yet (SPEC-0348, SPEC-0347) (#1499)
- A Claude Agent with your plan also runs inside the sandbox: it changes only the workspace, its own session folder and Claude Code's settings, and reaches only Anthropic's API. On macOS it cannot start yet, because the sandbox does not reach the sign-in that Claude Code keeps in the keychain (SPEC-0368) (#1499)
- `ferris-idea serve --wss` writes the web access secret to the controlling terminal itself instead of standard error, so a wrapper that copies standard error never gets it; without a controlling terminal the start is refused and names `--wss-secret-file` (SPEC-0325) (#1478)

## Ferris IDEA v1.7.0 — 2026-12-04

Stage: stable

### Added
- Tickets: Export in the toolbar copies or saves the board shown — List, Kanban, Scrum, Gantt, Eisenhower or Flow — as CSV or Markdown; cells that a spreadsheet would run as formulas get a leading apostrophe and ticket text is escaped in Markdown; MCP `board_export` answers the boards and the project cockpit the same way (SPEC-0352, SPEC-0351) (#1463)
- The iOS and Android apps debug Python and native run configurations on the paired host: breakpoints, Continue, Step Over, Step Into, Step Out, Pause, Stop, the stack and its variables, also after the phone was away (SPEC-0326 v5) (#1462)
- Every capability is a command: `ferris-idea <domain> <verb> --<option> <value>`, generated from the capability registry, with `--json`, `--help` per domain and verb, and an exit status per stable error code; it has the rights and safe mode of `ferris-idea call` (SPEC-0366) (#1459)
- `ferris-idea-sdk`, an early preview of a Rust library that calls the capabilities over `ferris-idea mcp` with stable error codes (SPEC-0366) (#1459)
- Cockpit: Customize moves the tiles with ↑ and ↓ and sets a threshold per value with None, Min or Max and a number; a wrong number is named and nothing is saved (SPEC-0351) (#1455)
- Tickets: the Flow board shows the cumulative flow diagram, the tickets per state and day over 14, 30 or 90 days, with a legend and the counts per day; MCP `ticket_flow` (SPEC-0352) (#1454)
- Tickets: the Scrum board shows the burnup as its own chart, done work beside the scope per day (SPEC-0352) (#1454)
- Tickets: the Gantt board draws an arrow for each dependency, in the error colour and named "critical" on the critical path (SPEC-0352) (#1454)
- The iOS and Android apps list, create, switch and delete branches and fetch, pull and push on the paired host; a push needs the device right `push`, and the phone offers no force push (SPEC-0326 v5) (#1452)
- The README in Simplified Chinese (`README.zh-CN.md`), with a language switcher at the top of both READMEs (#1446)
- The documentation website in Simplified Chinese for its home page, Install, Connect an AI agent and the questions and answers, with a language picker; pages not translated yet show the English text with a notice (#1444)
- Remote control: one `ferris-idea serve --pair` listener serves several folders as separate workspaces; a paired device opens only the workspaces it was granted, with rights per workspace, and a session of one workspace can neither read nor learn about another (`--grant-workspace`, `--revoke-workspace`, `--grant-workspaces`, `workspace.list`) (SPEC-0364) (#1443)
- The iOS and Android apps open a terminal on the paired host: type commands, Tab, Ctrl-C, Ctrl-D and the arrows, plain text without escape sequences, and the terminal goes on after the phone was away (SPEC-0326 v5) (#1441)
- Test configurations run from the phone show their results: counts and every test with its status and failure message, failed tests first (SPEC-0326 v5) (#1441)
- Documentation website at https://damiendrash.github.io/ferris-idea/: install per platform, guides by use case, a searchable reference of every MCP tool with its arguments and rights, a keyboard-shortcut finder for macOS and for Linux and Windows, the command line, a cost calculator, and step-by-step tours made from real frames of the window; no cookies, no analytics, nothing loaded from other servers (ADR-0039) (#1398)
- Every release is also a container image, `ghcr.io/damiendrash/ferris-idea` for linux/amd64 and linux/arm64: the release's `ferris-idea` program on a distroless non-root base for the MCP server and the other headless commands, with build provenance and SBOM attestations (#1386)
- Remote debugging: agents attach to a headless Delve server on the host's loopback with `remote_debug_attach` and a `port` (SPEC-0322) (#1382)

### Changed
- Cockpit: the Agents tile counts the approvals the agent sessions of the project wait for, on every server and also without a window, and says "n approvals waiting"; `agents.waiting_approvals` takes a threshold (SPEC-0351) (#1455)

### Fixed
- A link to the documentation website shows the Ferris IDEA card with name and tagline on X, Mastodon and in chat apps (#1456)
- The MCP Bundle no longer exits before the handshake when Ferris IDEA is not installed or the project folder is missing: it answers `initialize`, lists no tools and names the reason and the fix in every tool call (#1453)
- Saving a Java file in a remote project during a Java debug session offers Reload Changed Classes and reloads it on the host, as a local save does (SPEC-0322) (#1440)
- Remote debugging: Run › Attach to Process in a remote project attaches the Go row for `host:port` on the host's loopback to a headless Delve server instead of refusing it (SPEC-0322) (#1424)
- `remote_backend_call` on a disconnected remote project says to reconnect it with `remote_project_reconnect` instead of starting a backend (SPEC-0318) (#1422)
- The Database window lists a connection an agent saved with `save_connection` within a second instead of after a restart (SPEC-0089) (#1421)
- SQLite and DuckDB connections are saved without an SSL mode (SPEC-0108) (#1421)
- Settings › Languages & Frameworks shows SQL and `.properties` as built in instead of a red "missing — no server known" (SPEC-0129) (#1420)
- Refactor › Extract/Introduce and Find Action name Extract Variable…, Extract Constant… and Extract Field…, as the editor's context menu and Refactor This do; they said Introduce … (#1419)
- A data sources exchange file with the TLS mode `verify-ca` is accepted on import; the published schema `sources.schema.json` lacked the mode (#1419)
- Messages of the command line, the UI driver and the MCP server, the README and the install guide for agents name the page where you switch on MCP over HTTP and UI automation as Settings › Tools › AI Assistant, where it is (#1419)
- Step Over on a Python `return` stops in the caller instead of running the program to its end when the call was the caller's last line (SPEC-0091) (#1418)
- Profiling a Python module run with `-m`, such as `python3 -m pytest`, measures the run instead of reporting 0 ms (SPEC-0120) (#1418)
- The MCP Registry entry (`server.json`) names v1.6.0 and its bundle instead of v1.5.1, and the install guide for agents, the registry entry and the MCP Bundle say "more than 400" tools instead of 300; the README counts 439 tools (#1416)
- Remote debugging: Stop of an attach to a headless Delve server leaves the program running instead of paused at the breakpoint, and the debug console says that the server stays up (SPEC-0322) (#1414)
- Remote debugging: an agent's debug session survives a lost connection to the host once the remote project is reconnected, and otherwise ends with a clear reason instead of answering only "broken pipe" (SPEC-0322) (#1414)
- A remote project an agent opens without a window keeps its connection while a long host call runs or nothing happens for 45 s; before, the backend ended and the call got no answer (SPEC-0317) (#1412)
- A response handler script that asks for too much memory on Linux is stopped at once and the result names the memory limit, not the time limit (SPEC-0046) (#1394)
- Remote debugging: `debug_hot_swap` takes the changed files of an agent's remote Java session on the host, relative to the project folder or as host paths, and reloads them through the host's Java language server (SPEC-0322) (#1388)
- Remote hosts: listing folders, opening, saving, creating, renaming and deleting single files now work on Windows hosts, through Windows PowerShell instead of POSIX tools (SPEC-0321) (#1387)
- Remote hosts: a backend on a Windows host ends when its connection breaks or the window disconnects or closes, instead of staying behind on the host (SPEC-0321) (#1387)
- Remote hosts: messages of `wsl.exe` and other programs that print UTF-16 are shown as text instead of letters separated by NUL characters (SPEC-0321) (#1387)
- Remote hosts: `terminal_command` on a Windows host runs the command in PowerShell (or `cmd.exe`) in the project folder instead of an interactive `cmd.exe` in `C:\Windows`, and its timeout ends the command and everything it started before the window gives up (SPEC-0207) (#1387)
- Remote hosts: folders on a Windows host are shown as `C:\…` instead of `\\?\C:\…` in `workspace_info` and `trust_project` (SPEC-0207) (#1387)
- `terminal_command` returns the whole output of a command that ends at once, also on a loaded Linux machine, where its last output could still be on the way when the exit status came (SPEC-0207) (#1383)
- Remote projects: an installed app no longer uploads its own program as the backend to a host of the same platform, which macOS stopped at start; it uses the backend build it carries or says that none is there (SPEC-0322) (#1379)
- Remote debugging: a debug adapter and its paused program no longer keep running on the host after the connection is lost and the debug session cannot resume; they end after 5 minutes, or at once when the debugger was stopped during the break (SPEC-0322) (#1369)

### Security
- A response handler script does not run when its process cannot set its time and memory limits, and on Linux its process writes no crash report with the response in it (SPEC-0046) (#1394)

## Ferris IDEA v1.6.0 — 2026-12-03

Stage: stable

### Added
- The README compares what Ferris IDEA costs with IntelliJ IDEA Ultimate, DataGrip, VS Code with Copilot, Grok Build (formerly Cursor) and Zed, for one developer and a team of ten over three years, names its own gaps, and has a Support Ferris IDEA section; docs/COMPARISON.md holds every price, license, account, telemetry and AI claim with its source, read on 2026-12-03 (#1372)
- Java profiles offer "Allocations" next to CPU and total time: the memory the run allocated, from the same recording, in Call Tree, Hot Spots and Flame Graph (`T` cycles through the three); MCP `profile_recording` with `view: allocations` reads them (SPEC-0120) (#1366)
- The profiler lists every event type of a Java recording by category in a new Event Types view (`6`); Enter lists a type's events, with each event's properties and stack below; values that may hold secrets stay hidden; MCP `profile_recording` with `view: events` reads the same (SPEC-0120) (#1364)
- The profiler's Timeline zooms (`=` and `-`, ←→ to move, `0` for the whole run) and draws the CPU load of the JVM and the machine above the threads; MCP `profile_recording` reads any part of it (SPEC-0120) (#1357)
- Agent log: ⋯ › Agent log and Show agent log of an error open the session's standard error as a read-only tab "Agent log — <name>", control codes taken out, Rust log lines as level and message, secrets masked (SPEC-0363) (#1355)
- Prompts for an AI Chat session can wait in a queue while the agent works: they go one at a time when it is ready, wait while it needs you, stay paused after Stop until you resume, and MCP clients manage them with `ai_queue` (SPEC-0363) (#1355)
- The AI Chat window shows the prompt queue above the composer: reorder it by dragging, with ⌥↑ / ⌥↓ or from an item's context menu, edit your own items in place, remove one and put it back with ⌘Z, pause and resume it; each change is announced (SPEC-0363) (#1355)
- The AI Chat window counts the sessions that need you in its header and on its stripe button, names the oldest in a banner with Go to, and F2 / ⇧F2 in the window show the next and previous one (SPEC-0363) (#1355)
- While the AI Chat window is hidden, the status bar says how many sessions need you; a click opens the window on the oldest (SPEC-0363) (#1355)
- A session that needs you while Ferris IDEA is in the background posts a system notification, on by default; ⋯ in the AI Chat window says why when notifications cannot reach you (SPEC-0363) (#1355)
- The agent inbox (Tools › AI Assistant › Agent Inbox, or Open inbox in the session switcher) lists what agents need from you or hand to you in five groups; a row opens its session or ticket, informational rows can be dismissed and restored (SPEC-0363) (#1355)
- Settings › Tools › AI Assistant has a section "Sessions and agents" with Apply and Revert: "Notify when a session needs me" (on), "Notify when a turn ends", "Show No sign of life after" (30 s, 15–600) and "Approve with the keyboard" — Pointer only (the default), Space twice (Space on a focused Allow once after a second, a second Space within 2 seconds; never Enter, never key repeat) or System check (Space opens Touch ID or the account password, where the system offers it); keys sent by programs or by the UI driver never approve (SPEC-0363) (#1342)
- MCP tool `ai_settings_sessions` reads these settings and writes the notification switches and the seconds; the keyboard setting can only be set back to Pointer only over MCP (SPEC-0363) (#1342)
- MCP `agent_host_respond` takes an optional `reason` with a rejecting option; it goes to the agent as its next prompt once its turn ended (SPEC-0363) (#1334)
- On macOS, a session of the AI Chat window that needs you while the project window is not focused posts one system notification without buttons, replaced by its next need and withdrawn once answered; macOS asks once for permission when the first one is due, and a refused or missing permission is reported as the reason (SPEC-0363) (#1332)
- MCP tool `ai_inbox` lists what agents need from you or hand to you across sessions and tickets, opens an item's target and dismisses or restores informational items; `agent_host_start` takes `ticket` to link a session to a work item, and the cockpit's `agents` tile counts the open inbox items (SPEC-0363) (#1329)
- MCP tools `ai_sessions` and `ai_session_focus` list the AI Chat sessions with their status and change which one the window shows; `agent_host_list` gains the status, its sentence and the error (SPEC-0363) (#1327)
- Each release carries an MCP Bundle, `ferris-idea-mcp-<version>.mcpb`, that installs Ferris IDEA's MCP server in clients such as Claude Desktop; the server is listed in the official MCP Registry as `io.github.DamienDrash/ferris-idea` (#1299)
- After a release is published, the package manifests are regenerated from it and offered as a branch with a test run, and the Homebrew tap is updated when its token is set up (#1299)
- Linux packages for x86_64 and aarch64 (AppImage, Debian package, portable archive) are listed as downloads in the README and llms-install.md (#1298)

### Changed
- An agent session's error stands in the request dock as one plain sentence that names the session, such as "Codex can't use gpt-6.2-sol with your ChatGPT account.", with one line what to do and one fix — Open Codex settings, Choose another model, Try again, Sign in, Restart session, Show agent log or Edit agent configuration; Details puts the masked raw text in place of the explanation and Hide details brings it back; the failed prompt goes back into the message field, unsent, and the transcript keeps a muted line (SPEC-0363) (#1355)
- A session whose agent ended unexpectedly shows its newest ERROR line and "This session has ended. Restart it to go on." with Restart session in place of the message field (SPEC-0363) (#1355)
- Every kept turn that changed files ends with a card "Turn 3 done · 10:52 · 2 files changed" listing each file with its kind and line counts, files changed by a command of the agent marked as such; a file row and Review changes ⌘D open the turn read-only in the diff viewer with the banner "Changed by … in turn 3" and Back to the request; Undo turn stays on the newest card (SPEC-0363) (#1355)
- The message field says "Answer Codex…" while the agent asks you a question, else "Message Codex…" (SPEC-0363) (#1355)
- The Mode of an agent session is a list with plain labels first — "Asks before changes", "Read only", "Plans only", "Edits without asking", "Edits and commands without asking" — and the agent's name in parentheses; a mode without questions switches only after "Codex will change files and run commands in ~/demo without asking you, until you switch back or this session ends." and a click on Switch to No questions, lasts for that session only, and shows "⚠ No questions" and "· no questions" in the status line; `agent_host_configure` refuses such modes (SPEC-0363) (#1355)
- The Model of an agent session is a list; an agent without a model list shows "Model: set by Codex ⓘ", which explains where its model is set (e.g. `~/.codex/config.toml`) with Open Codex settings and Copy path (SPEC-0363) (#1355)
- Escape in the AI Chat window closes a popup, then cancels an open step, then stops the running answer or agent turn, then removes the newest chip, and otherwise returns to the editor with the window still open; ⇧Escape hides it. A session waiting for your decision is never stopped by Escape (SPEC-0363) (#1355)
- The reason of "Don't allow, tell why…" goes to the head of the session's queue and is the agent's next prompt (SPEC-0363) (#1355)
- What an agent session needs of you stands in a request dock directly above the status line and the message field, at most half the window high, with its buttons always in view; several requests are paged "1 of 3" with ‹ › (⌥← / ⌥→) and the one you look at never changes under the pointer (SPEC-0363) (#1335)
- Approvals are named by what they do, never by the agent's own labels: Allow once, Don't allow and Don't allow, tell why…, whose reason goes to the agent as its next message; the agent's title of the request stands as "Codex calls it: …", a command is shown whole with Copy command, its folder and warning lines such as "Deletes files: rm -r target", and standing approvals are never offered (SPEC-0363) (#1335)
- Allow once and the sign-in methods ignore clicks for 700 ms after the shown request changed, with a filling bar, so a double click cannot approve the next request; "Only you can approve: click to allow." stands under Allow once (SPEC-0363) (#1335)
- Signing in to an agent goes in phases: the methods with their descriptions and More ways, "Signing in with … — finish it where the agent opened it" with Cancel, and "didn't work" with Try again (SPEC-0363) (#1335)
- After a decision the transcript keeps one line, such as "You allowed once: rm -r target" or "You didn't allow: edit src/parser.rs — reason: …" (SPEC-0363) (#1335)
- AI Chat draws a chat and an agent session in one conversation: an agent's steps read as rows such as "Read src/parser.rs" or "Ran cargo test" instead of protocol names, its thinking is folded under "Thought for N s" and its plan is a checklist; a status line above the message field says what the session is doing, and its Stop (⌘F2) stops the running turn and keeps the session (SPEC-0363) (#1331)
- The transcript follows new output only while it is scrolled to the bottom: scrolled up or with a full text open it stays where it is read and offers Newest ↓ (SPEC-0363) (#1331)
- A Claude Code session says "Type in Claude Code's terminal" with Show terminal in place of a message field; ending an agent program moved to ⋯ › Close session (SPEC-0363) (#1331)
- An agent session's status sentence names its step in words, such as "Codex is running cargo test" or "Codex is editing src/parser.rs", instead of the tool's protocol title (SPEC-0363) (#1330)
- The AI Chat window chooses its session in a switcher in the header instead of the Chat and Agents tabs: sessions grouped by Needs you, Running, Chats and idle, and Earlier Claude Code sessions, each named by a status sentence with its age; + starts a new chat, an agent or Claude Code, or finds installed agents (SPEC-0363) (#1328)
- AI Chat Agents tab: "Show full text (N more lines)" replaces an entry's summary with the whole text in view, JSON laid out, and "Show less" brings the summary back (SPEC-0357) (#1323)
- AI Chat Agents tab: when an agent offers no model list, the card says that the agent chooses its model, and "Why?" explains how to change it (SPEC-0357) (#1323)
- The Homebrew cask follows each release within three hours without a maintainer token, and docs/PACKAGING.md lists how every directory listing (MCP Registry, Homebrew, Glama, LobeHub) follows a release (#1305)
- The README explains what is new in 1.5 with four animations recorded from the real window of the v1.5.1 release build (Tickets boards, Move to on Kanban, inline completion word by word, Zoom IDE), shows the stage as "stage: stable" instead of "status: 1.0", and brings every section to v1.5.1: feature rows compared side by side are marked Works, new areas for tickets and agents, counts of tools, rights and rows, install channels and the missing Windows build (#1304)

### Fixed
- AI Chat Agents tab: agent output and stderr no longer show colour codes or other terminal control codes, and Rust log lines are shown as level and message (SPEC-0357) (#1323)
- AI Chat Agents tab: an error about a model your plan does not include names the model and says how to choose another (SPEC-0357) (#1323)
- AI Chat Agents tab: long agent errors wrap and no longer run over the Mode button (SPEC-0357) (#1323)
- AI Chat Agents tab: a Claude Code session no longer stays Working when its turn's Stop is missing or late (SPEC-0357) (#1323)

### Security
- `ferris-idea serve --wss` shows the web access secret only on a terminal; under a service manager it goes to an owner-only file named by `--wss-secret-file`, and without one the start is refused, so the secret never lands in a log (SPEC-0325) (#1322)
- A database profile written by hand without an `ssl` setting now checks certificate and host name (`verify-full`) instead of accepting any certificate (SPEC-0016) (#1322)
- Release files cannot change after publishing: every file, the macOS download included, goes onto the release while it is a draft, `SHA256SUMS` covers all of them and is attested, and publishing makes the release immutable (SPEC-0282) (#1314)
- Paired connections and SSH use curve25519-dalek 5.1.0, which fixes a wrong result of the AVX-512 backend on x86_64 (RUSTSEC-2026-0620), and snow 0.10.3 with stricter length checks in the Noise handshake (#1302)

## Ferris IDEA v1.5.1 — 2026-12-01

Stage: stable

### Added
- Install on macOS (Apple Silicon) with Homebrew: `brew install --cask damiendrash/tap/ferris-idea` installs the notarized app and the `ferris-idea` command (#1297)

### Fixed
- Releases carry the Linux packages (portable archive, AppImage and Debian package for x86_64 and aarch64), which the release build of v1.5.0 could not make: the aarch64 build links with lld on the release runners, and downloads of the build tools retry every failed request (#1297)
- `SHA256SUMS` of a release also lists the macOS DMG, so one file covers every download (#1297)

## Ferris IDEA v1.5.0 — 2026-12-01

Stage: stable

### Added
- The repository is REUSE compliant: every file names its copyright and licence, and the licence texts are in `LICENSES/` (#1292)
- The OpenSSF Scorecard and a REUSE check run on the public repository (#1292)
- The public repository's Release workflow builds the Linux packages for x86_64 and aarch64 (archive, AppImage, Debian package) on a tag, with a `SHA256SUMS` list and GitHub build provenance for every file; `scripts/packaging/generate.py` writes the Homebrew cask, AUR and Flatpak manifests from a release's checksums, and the Packages workflow installs and runs them (docs/PACKAGING.md) (#1291)
- The README starts with a banner in dark and light, shows live badges for release, downloads, CI, stars and sponsoring, and has an Install section that marks package managers as Planned (#1290)
- `llms-install.md` tells an AI agent how to install and connect the Ferris IDEA MCP server; `server.json` and `glama.json` describe the server for the MCP Registry and Glama (#1290)
- Inline AI suggestions can be taken word by word with ⌥→ and line by line with ⌘→, the rest staying shown, and asked for at once with ⇧⌥\ or ⌃⌥↩, also while automatic inline completion is off (SPEC-0162) (#1263)
- Inline completion can use a model and an endpoint of its own, with the chat's key on the same host and no second key field, and the fill-in-the-middle form of the completions API for code models (SPEC-0157) (#1263)
- AI Chat: "+" attaches files chosen by name, a symbol's declaration, one of the newest commits and the project structure, and @ in the question field chooses a file; every choice is a visible, masked chip before anything is sent (SPEC-0313) (#1262)
- AI Chat: Regenerate asks the newest question again with exactly what went the first time; the earlier answers stay and ‹ › steps through them (SPEC-0138) (#1261)
- Run Anything: Control tapped twice opens a popup that runs a typed command line, a run configuration or a command run before in the Run tool window (SPEC-0087) (#1258)
- Zoom IDE: ⌃⌥= and ⌃⌥- zoom every window as a whole in steps from 50 to 200 %, ⌃⌥0 resets it, View › Appearance › Zoom IDE, kept in the settings (SPEC-0061) (#1257)
- Tab completes a command in Search Everywhere: `/fi` and Tab open the Files tab, a line under the field lists the commands of the tabs (SPEC-0067) (#1256)
- Surround with Live Template (⌥⌘J, Code menu) puts region or editor-fold comments around the selected lines (SPEC-0072) (#1256)
- ⌥⇧⌘ with a drag adds a column selection beside the carets there are (SPEC-0130) (#1256)
- Dump Lookup Element Weights (⌥⇧⌘W) copies the order keys of the open completion list (SPEC-0072) (#1256)
- Tickets tool window: the board choice adds Gantt and Eisenhower. Scrum gets New Iteration and Edit Iteration and draws the burndown with the ideal line and the velocity as bars, each with a text alternative; Gantt shows a day scale, a line at today and a bar per ticket with milestones, slack, critical bars named "critical" and late tickets; the Eisenhower matrix shows four quadrants and dropping a card on another one changes its priority and urgency, or says why not (SPEC-0352 v4) (#1235)
- Tickets tool window: the toolbar chooses the board, List, Kanban or Scrum, kept per project; the New and Edit form has Estimate, Iteration, Start, Due, Duration and Urgent; Scrum shows the backlog with carry-over beside the chosen iteration's groups with their points and days left, the velocity, and dragging a ticket onto the iteration or back plans it (SPEC-0352 v4) (#1234)
- MCP `ticket_scrum` (backlog with carry-over, the iteration's groups and points, burndown and burnup per day, velocity), `gantt_schedule` (schedule by the critical path method with slack, the critical path, milestones and late items) and `ticket_eisenhower` (four quadrants by priority and urgency) over the project's tickets (SPEC-0352 v4) (#1233)
- Tickets get planning fields — estimate, iteration, start, due date, duration and urgent — and iterations (sprints) as files of the ticket store; MCP `iteration_save`, the planning fields in `ticket_update` (an agent's planning change needs your confirmation in the window) and the board choice (`set_view`, `set_estimate_unit`, `set_urgent_days`) in `ticket_board` (SPEC-0352 v4) (#1232)
- Cockpit tool window (View › Tool Windows › Cockpit): your chosen tiles in a grid with their main value, a sparkline of the weekly series, threshold hints in the warning colour or "Not enough data" with the reason; select a tile for its values, definition and sources; Refresh computes in the background and fetches connected pull requests; Customize chooses the tiles and the period (SPEC-0351 v2) (#1231)
- In a project room, the status line tells you when someone starts or ends a run, and while you follow someone, the run they start opens read-only in your Run tool window (SPEC-0323 v13) (#1228)
- MCP tools `message_post`, `message_list` and `decision_log`: agents ask, answer, hand off, escalate and record decisions on tickets or the project; an agent replacing a person's decision needs the person's confirmation (SPEC-0360) (#1222)
- Tickets and projects keep typed messages between people and agents (question, answer, handoff, decision, escalation) as append-only text that merges in Git, and a decision log where later decisions supersede earlier ones (SPEC-0360) (#1221)
- MCP tools `team_show`, `team_set` and `ticket_review`: agents read the project's team and their own role, a person confirms every team change in the window, and reviews say whether they count before a ticket is done; ticket changes made over MCP record the client program, model and host (SPEC-0360) (#1219)
- Tickets record who did each change with its program, model and host, and a project's team gives people and agents roles (owner, maintainer, contributor, reviewer, viewer) and agents a capability profile; a project can require a review by someone who did not do the work before a ticket is done (SPEC-0360) (#1217)
- Tickets tool window: a Kanban board (toolbar Board) with a column per state; dragging a card to another column changes its state along the state table and a refused move says why; WIP limits per column with − and + warn above the limit; swimlanes by assignee or kind; the list's filter and Show Closed apply; the choices are kept per project in your settings folder (SPEC-0352 v3) (#1202)
- MCP `ticket_board`: the Kanban board of the project's tickets with a column per state, counts, WIP limits and cards under the list's filters, and `set_wip` / `set_swimlanes` for your board settings (dry run by default, the `settings` right to write) (SPEC-0352 v3) (#1201)
- The iOS and Android apps open the paired computer's project without typing a folder, edit and save files with undo, redo and a question when the file changed on the computer, search in files, start run configurations and follow their output, show the Git status and commit (SPEC-0326 v4) (#1198)
- The apps carry on where they left off after the phone suspended them, and pair by scanning the QR code that `ferris-idea serve --pair --qr` shows (SPEC-0326 v4) (#1198)
- Tickets tool window: New, Edit (kind, title, priority, assignee, labels, description), Comment and Move to along the state table, as the person at the keyboard; Save writes only the fields you changed and refuses when one of them changed meanwhile; text that looks like a secret is refused (SPEC-0352 v3) (#1197)
- MCP `ticket_update` takes `kind`; an agent's change to a kind other than task, bug, finding or question needs a person's confirmation (SPEC-0352 v3) (#1197)
- Mobile apps: the paired host searches the project, runs its configurations and commits for the phone (SPEC-0326 v4) (#1195)
- Java profiles can be read in total time as well as CPU time, so time spent sleeping, waiting for locks or reading files shows up; the Profiler window adds a Timeline with one lane per thread and an Events list with garbage collections, waits and thread starts, and agents get the same through `profile_last` and `profile_run` (SPEC-0120) (#1180)
- Agents tab: modes and models the agent offers, signing in through the agent, session titles, the open file or selection as context, and Ferris IDEA's own tools for agents you name in `ide_tools`; MCP `agent_host_configure` (SPEC-0348 v3) (#1175)

### Changed
- The Agents tab of the AI Chat lists the agents on top with one action each, keeps configured and found agents under a collapsed "Add or start an agent", and shows only the selected agent's card (SPEC-0357 v4) (#1284)
- "Needs input" and "Needs approval" badges lead to the sign-in choices, the approval with its diff or the task field, framed under the agent's header with the keyboard focus (SPEC-0357 v4) (#1284)
- Agent errors and model lists are shown in words, with the raw text behind Details (SPEC-0357 v4) (#1284)
- Settings › Tools › AI Assistant: every text field has Apply and Revert and shows when it is not applied; Escape drops the change and Enter still applies (SPEC-0138) (#1277)
- A stored API key is shown masked (`sk-ant-…a1b2`) with Replace and Remove, and the page confirms "Key stored in the keychain" or "Key removed" (SPEC-0138) (#1277)
- Agents can press Enter in the debug console through the UI driver with the `debug` right; Enter in the editor and other views still needs only `write`, and ⌘↩ in the database console stays yours (SPEC-0319) (#1268)

### Fixed
- Find Usages in Go lists the mentions in comments also when gopls is still loading the project and answers the declaration late (SPEC-0293) (#1286)
- Agents tab: a Claude Code card shows Idle once the turn ended, even while a background agent of Claude Code goes on, and quitting no longer names it as working (SPEC-0357 v3.1) (#1279)
- Agents tab: after signing in through an agent the card shows the outcome: signing in, ready, failed with the agent's message, or "Try again" buttons, never the same sign-in buttons again (SPEC-0348 v3.1) (#1279)
- Java profiling reads JFR timestamps with a trailing date in parentheses (JDK 21, e.g. `14:48:40.930 (2026-11-28)`), restoring total time, timeline and events on Linux (SPEC-0120, SPEC-0136) (#1273)
- `build_project` strips ANSI colour codes before parsing compiler diagnostics, so errors are listed even when `CARGO_TERM_COLOR=always` is set (SPEC-0006) (#1273)
- `scripts/build-mobile.sh` builds a debug profile (`MOBILE_PROFILE=debug`) with the macOS shell again (#1198)

### Security
- A new agent session starts in the agent's mode that asks before changes instead of "Full Access"; a mode without questions is only the person's choice and is labelled so (SPEC-0357 v4) (#1283)
- A program started under a debugger on a remote host no longer has its debug port offered or forwarded to this computer, also when its command line names no debugger, such as Node.js under js-debug (SPEC-0322) (#1272)
- `url` 2.5.9: closes RUSTSEC-2026-0592, a stack overflow in `Url::origin()` on nested `blob:` URLs (#1270)

## Ferris IDEA v1.4.0 — 2026-11-26

Stage: stable

Ferris IDEA is now open source under the Apache License 2.0 (ADR-0038).

### Added
- Project cockpit: the `flow` tile (throughput, lead and cycle time, WIP, blocked items and time, flow efficiency, incidents from the tickets' history), the `agents` tile (sessions, tool calls, errors, refusals and failed gates per client from the session history) and the `pull_requests` tile (from a connected GitHub repository's snapshot, off by default); weekly series, thresholds with hints, and your tile choice per project with MCP `cockpit_settings` (SPEC-0351 v2) (#1230)
- `ferris-idea capabilities [--json] [<domain> | <id>]` lists the capability registry from a shell (SPEC-0361) (#1229)
- Agents can list every operation of Ferris IDEA as a capability with a stable id, version, input and output schema, effects, rights, error codes and cancellation through the MCP tool `capabilities`, and `ferris-idea call` takes a capability id; a check refuses incompatible contract changes (SPEC-0361) (#1227)
- In a project room, everyone sees the runs of the others and can watch their output read-only; you can share a terminal read-only or let people with the Runner role type in it, and only Runners and Admins can stop someone else's run. Guests see none of it (SPEC-0323 v11) (#1224)
- New MCP tool `room_runs`: agents list the runs and shared terminals of a project room and stop a run with the `run` right (SPEC-0323 v11) (#1224)
- MCP tools `task_graph`, `task_ready`, `task_why_blocked`, `task_depend` and `task_undepend`: agents read the ready tickets, the critical path and why a ticket is blocked, and add or remove dependencies under `ticket-write` (SPEC-0359) (#1210)
- Tickets form a task graph: an item waits while a dependency is not done, a refused cycle names its items, and a merged or hand-edited dependency list shows as unverified (SPEC-0359) (#1207)
- Tickets tool window (View › Tool Windows › Tickets): the project's tickets newest first with key, kind, state, priority and assignee, Show Closed, a typed filter that searches every term, and the selected ticket's fields, description and comments as plain text; read-only for now (SPEC-0352 v2) (#1189)
- Send to Claude Code: the selected lines go to Claude Code connected to the project, from the editor menu, Tools › AI Assistant and MCP `claude_code_mention` (SPEC-0358 v2) (#1185)
- Agents tab: Claude Code sessions of earlier runs are listed with Continue, which resumes them in a new terminal tab with their mode and model (SPEC-0357 v3) (#1182)
- MCP tools for more Kubernetes kinds in sections, YAML and describe with secret values masked, and debug containers with a pinned image; `docker_compose` scales a service and names the containers a scale-down removes (SPEC-0119 v7, SPEC-0242 v5) (#1176)
- The Containers window is a tree of folding sections with Networks, Volumes and the Kubernetes sections Workloads, Network, Configuration, Storage, Custom Resources and Events; a context menu on every row shows its actions with their keys (SPEC-0119 v7) (#1176)
- Containers window: prune a section, remove networks and volumes, pause, processes, files of a container, YAML and describe of Kubernetes objects, debug containers, saving a log, Compose scaling and Jump to Source (SPEC-0119 v7, SPEC-0242 v5) (#1176)
- Generate Request fills query parameters, writes path variables as `{{name}}` and adds a JSON body for the request body type; the Endpoints window previews the request below the list (SPEC-0103) (#1171)

### Changed
- Ferris IDEA is open source under the Apache License 2.0 instead of the PolyForm Shield License 1.0.0; third-party parts keep their licences, the name and logo stay reserved, and the Contributor License Agreement is version 1.2 (ADR-0038) (#1249)
- In a remote project window, ⌘Z takes back only your own typing: changes by other people in the project room, by agents or on the host stay, and your earlier edits are undone around them (SPEC-0323 v10) (#1224)
- A ticket cannot move to In Progress, In Review or Done while one of its dependencies is not done, and an agent needs a person's confirmation to remove a dependency it did not add (SPEC-0359) (#1207)

### Fixed
- Explain Code with a selection sends the selected code once instead of twice (SPEC-0138) (#1250)
- A system question such as Delete in the project tree reaches VoiceOver like any other system alert: its focus sits on an answer only while keyboard navigation is on, and when Ferris IDEA is in the background the Dock icon bounces once and the question is announced (SPEC-0281) (#1200)
- ⇧⌘8 switches column selection mode on a US keyboard layout too; the editor no longer waits for a folding level after it (SPEC-0028) (#1196)
- After Stop, a Claude Code session in the Agents tab waits for input, lists what the interrupted turn changed, and quitting no longer names it as working (SPEC-0357) (#1194)
- A minimized window stays reachable for the UI driver: macOS no longer naps the process while external driving is on (SPEC-0319 v9) (#1185)
- The UI driver refuses an agent's Allow naming the button instead of "trusting the project" (SPEC-0319 v9) (#1185)
- An MCP client with the `agents` right can read, prompt and stop an agent started in the Agents tab (SPEC-0349 v2) (#1185)
- UI driver calls to a window in the background answer at once, or with the reason after their deadline instead of hanging (SPEC-0319 v10) (#1185)
- UI driver screenshots of the whole window take well under a second in a debug build instead of minutes (SPEC-0319 v10) (#1185)
- The UI driver lets agents use the Search Everywhere button, select rows of the Database tree and press F4, and Enter with the `write` right (SPEC-0319 v10) (#1185)

### Security
- The mobile apps end a transfer from the host that grows past its limit while it arrives, instead of buffering whatever the host sends (SPEC-0326 v4) (#1192)
- Agents cannot reach a database through the window: opening table data, connecting and running SQL stay with the user (SPEC-0319 v10) (#1185)
- Secret values are never read from the cluster for lists, and YAML masks secret data, secret-looking environment values and the last-applied annotation of every object (SPEC-0119 v7) (#1176)

## Ferris IDEA v1.3.0 — 2026-11-24

Stage: stable

### Added
- MCP tools for Docker networks, volumes and prune, and processes, files and pause of a container; prune removes exactly the items it listed and never named volumes (SPEC-0119 v7) (#1172)
- The HTTP client runs a request's response handler script (`> {% … %}`, `> handler.js`) after you approve it for the project with Approve and Run above the response; it runs in a sandboxed process with time and memory limits, and its test results show in Output (SPEC-0046, SPEC-0096) (#1169)
- The HTTP client keeps cookies between requests in memory only, and Tools › HTTP Client › Clear HTTP Cookies forgets them (SPEC-0046, SPEC-0096) (#1169)
- MCP tools `http_cookies` and `clear_http_cookies`; `http_requests` and `send_http_request` report whether a handler needs approval and return the results of approved ones (SPEC-0046) (#1169)
- MCP clients over HTTP can pick their tool groups in the URL (`?tools=all`, `?tools=vcs,database`), for clients that do not reload the tool list (SPEC-0006) (#1167)
- Drag files and folders between the Project tree and the Remote Host window to upload or download them, and onto another host folder to move them; nothing is ever replaced and links are not followed (SPEC-0253 v4) (#1166)
- MCP `remote_upload` and `remote_download`, and `drag` for agents in the UI driver, with the drop target's declared effects (SPEC-0253 v4, SPEC-0319 v8) (#1166)
- Agents tab: Claude Code runs as a terminal agent with its state, the mode it really runs in, Stop and Undo turn; closing or quitting asks while an agent works (SPEC-0357 v2) (#1162)

### Changed
- Insert Live Template (⌘J) lists the templates sorted by abbreviation and leaves out suggestions that are code rather than an abbreviation (SPEC-0072) (#1160)
- External Libraries in the Project tree lists the SDK and the downloaded libraries of a project saved by IntelliJ IDEA (SPEC-0049) (#1158)
- The code style IntelliJ IDEA saves in an `.ipr` project file now applies when formatting and in the editor, as the one in `.idea/codeStyles` does (SPEC-0049, SPEC-0150) (#1158)

### Fixed
- In Islands Light, Search Everywhere marks matches in pale yellow and draws its header and footer in light grey, as the theme defines them (SPEC-0060) (#1170)
- In Islands Light, the Settings dialog is light grey with white fields and buttons, and the result grid shows the row of the current cell in pale blue and the cell itself in the selection blue, as the theme defines them (SPEC-0060) (#1170)
- SQL Server: `SCOPE_IDENTITY()` in a later statement names the row just inserted, as in sqlcmd (SPEC-0116) (#1167)
- Java call hierarchy lists calls of a record's accessors, such as `r.name()` (SPEC-0082) (#1167)
- HTTP request run configurations written by IntelliJ IDEA are taken over, including the request by position and the default of all requests (SPEC-0049) (#1167)
- In a Java project saved by IntelliJ IDEA without Maven or Gradle, the editor now knows the classes of its libraries, also those IntelliJ IDEA downloaded into the local Maven repository, and the source and test folders of its modules (SPEC-0042) (#1159)
- An application run configuration saved by IntelliJ IDEA now compiles the modules it depends on first, so it runs in projects with several modules (SPEC-0049) (#1158)

### Security
- Connector plugins for PostgreSQL, MySQL and SQL Server can connect encrypted to a server on another machine: Ferris IDEA sends the protocol's request for TLS itself and makes the TLS with the checks of the connection's SSL mode, the plugin writes nothing before the TLS, and a server that refuses TLS closes the connection instead of continuing in plain text (SPEC-0314) (#1163)

## Ferris IDEA v1.2.1 — 2026-11-24

Stage: stable

No change to the program: v1.2.0 with the clean-up of the source tree that its publication needed (#1150).

## Ferris IDEA v1.2.0 — 2026-11-23

Stage: stable

### Added
- Claude Code run in a Ferris IDEA terminal connects to the window as its IDE: it sees the selection and the open files, reads the editor's problems, and shows each change it proposes as a diff with Accept and Reject; the status bar says "Claude Code connected", and the MCP tool `claude_code_link` reports the link (SPEC-0358) (#1146)
- Settings › Tools › AI Assistant has a Claude plan setting: Chat (the default) uses your Claude plan behind AI Chat as before, Terminal runs your own Claude Code in a terminal tab of the project and AI Chat then uses Claude only with your Anthropic API key (SPEC-0160) (#1145)
- With the Claude plan set to Terminal and no Anthropic API key, AI Chat sends nothing, says why and offers the Anthropic API template or Claude Code in the Terminal (SPEC-0160) (#1145)
- Agents tab in the AI Chat tool window: start the agents of agent-host.toml, add ACP programs found on this computer (Gemini CLI, Antigravity, the Claude Code and Codex adapters) with one click, follow each agent's state and output, prompt it, approve or reject each edit and command on a card that shows the command or the diff (no "always allow"), and undo the files a turn changed; MCP `agent_host_detect` (SPEC-0357) (#1141)
- Agents hosted over ACP report what each turn changed in the workspace, also files their commands created, and the newest turn can be undone, all or nothing; an edit request carries its diff, and a request that repeats a refused one says so; MCP `agent_host_changes` (SPEC-0348 v2) (#1139)
- ⌘N (Generate) in a Java class also offers Override Methods…, Implement Methods…, Delegate Methods…, Test… and Copyright where they can act; Test… opens the class's test or creates it in the test root, and the MCP tool `create_test` does the same for agents (SPEC-0122 v10) (#1133)
- ⌃T (Refactor This) lists every refactoring that can act at the caret, in a fixed order: Rename, Change Signature, the extractions, Inline, Move, Copy and Safe Delete (SPEC-0095 v14) (#1133)
- ⌥⌘Z (Rollback) lists every changed file with the current one checked, so several files roll back at once after a confirmation that names their number; the Local History keeps the state before (SPEC-0109 v4) (#1133)
- Settings › Keymap marks shortcuts that macOS takes itself, such as ⌃Space for the input source, and says so when you record one (SPEC-0105 v12) (#1133)
- Agents and scripts can operate the window without the screen: `ferris-idea drive` and the MCP tool `ui_command` open a project file at a line, show, focus and close tool windows, open Settings pages, invoke allowed actions, type into the editor or a popup field, and read and choose items of popups such as ⌥↩, each with a declared effect, behind the user's switch and the right `ui` (SPEC-0319 v7, Experimental) (#1124)
- `ui_screenshot` and `ferris-idea drive screenshot` return a PNG drawn by the window itself, also while it is covered or minimized, with secret fields and the terminal filled; macOS only (SPEC-0319 v7, Experimental) (#1124)
- Clicks and hovers of the UI driver reach the window through its own input handler, also while it is minimized; the Problems, Containers and Remote Host windows declare the effects of their controls, so agents can operate them (SPEC-0319 v7, Experimental) (#1124)
- "Apply all writing suggestions in file" in the ⌥↩ list of a grammar or spelling mark corrects every such mark of the file at once, taken back with one ⌘Z; `fix_inspection` previews it under the same title (SPEC-0155 v8) (#1123)
- A key that other files of a resource bundle lack has the fix "Add missing translation to <locales>", which adds it with an empty value to those files as one undo step, or says why it cannot (SPEC-0163 v3) (#1123)
- Settings › Editor › Natural Languages › Grammar and Style sets where grammar and spelling are checked: commit messages, and per file type its comments, documentation and string literals (off by default), next to the writing rules; `set_ide_settings` `grammar` and `check_grammar` `context` do the same over MCP (SPEC-0155 v8) (#1123)
- Pull images from the Containers window with progress, digest and a warning for references without a tag or with `latest`; Delete twice removes an image and is refused while a container uses it; image details list the containers that use it; MCP tool `docker_image` (SPEC-0119 v6) (#1118)
- The Containers window updates by itself when containers or images change outside the IDE, says when the engine went away and reconnects (SPEC-0119 v5) (#1117)
- Container logs follow the output, pause when you scroll up, keep earlier runs folded apart and can be searched with case, whole word, regular expression and a matching-lines filter (SPEC-0119 v5) (#1117)
- `i` shows a container's environment, ports, mounts, labels and inspect JSON, with secret-looking values masked; MCP `docker_container` gains `inspect` and log `since`/`pattern` (SPEC-0119 v5) (#1117)
- Git reaches the hosts of Ferris IDEA's own SSH host list: clone, fetch, pull and push work with a remote such as `ssh://<alias>/<path>` or `user@<alias>:<path>`, and the Docker Compose CLI reaches them too; every other remote connects exactly as before, with strict host keys (SPEC-0121, SPEC-0055) (#1114)
- The spell check tells American and British spellings apart: with English (United Kingdom) "color", "center", "gray" and "organize" get a calm dotted mark with the British spelling as the fix, with English (United States) the reverse, and the less used of two spellings of one word in a file is marked as mixed spelling; `check_grammar` and `inspect_code` name the kind of each spelling problem (SPEC-0155 v7, SPEC-0159 v5) (#1113)
- The Remote Host window keeps a host list of its own next to `~/.ssh/config`: Add Host… takes an alias, host name, port, user and key file, Remove Host takes one away, and every host says where it comes from; the list is an OpenSSH configuration in the settings folder that `ssh -F` can use, holds no passwords and never changes your `~/.ssh` (SPEC-0121) (#1109)
- Agents can add and remove such hosts with `remote_host_add` and `remote_host_remove` once you grant them the `settings` right (adding also `ssh`), and `remote_hosts` names each host's source (SPEC-0121) (#1109)
- After a profile, the editor shows each line's cost in the gutter; a click on it selects the line's method in the profiler's call tree, and the costs disappear when the file changes or the profile is closed (SPEC-0120, SPEC-0136) (#1105)
- The profiler dims code outside the project in Call Tree, Hot Spots and Flame Graph, and "Only project code" (P) hides it; agents get `in_project` on every frame, the same filter and the costs per line of a file (SPEC-0120) (#1105)
- Room History in a shared project's window (File › Room History…, Find Action, or History in the Share dialog): every change of the room newest first with who made it, when and which files, typing gathered into editing phases, the diff of a change, and Restore this version for editors, which asks first and brings all its files back as one new change the room's undo takes back (SPEC-0323 v9) (#1101)
- MCP tool `room_diff` shows what a room change did to a file, and `room_restore` restores several files as one change with `docs` (SPEC-0323 v9) (#1101)
- English (United Kingdom) is built in for the spell check, so British spellings such as "colour" and "organise" are accepted without a download, and several dictionaries can be used at once (Space in Settings › Editor › Natural Languages); `set_ide_settings` and `check_grammar` take the dictionaries (SPEC-0159 v4) (#1100)
- Projects of the reference IDE in the `.ipr` format show their code style too: margin and indentation per language, read only (SPEC-0049) (#1097)
- The Database window offers the data sources of a project's `.idea/dataSources.xml` that are not added yet; Add… fills the connection dialog, and nothing is saved or connected before you save it (SPEC-0089, SPEC-0049) (#1092)
- MCP `idea_project` lists those data sources with cleaned URLs, and `add_idea_data_source` adds one as a connection, as a dry run unless asked and only with the `write` right (SPEC-0049) (#1092)
- Agents start the run configurations taken over from `.idea` and `.ipr` by name with `run_configuration`, as the window does; `run_configurations` marks them read only and `run_configuration_edit` refuses to change them, naming their file (SPEC-0047) (#1090)
- The UI driver reads which icon a Project tree row shows, so a package, a module file and a plain folder can be told apart without a screenshot (SPEC-0275) (#1089)
- A project's own code style from IntelliJ IDEA's `.idea/codeStyles` sets indentation and the right margin for editing and Reformat Code when the project turns it on; an `.editorconfig` still wins, and `format_file` tells which of the three gave the values (SPEC-0150, SPEC-0049) (#1086)
- Comments of the project room in the editor: a mark in the gutter on lines with comments, with the count when there are several; a click opens the thread with author, time and text to reply, resolve, reopen or delete your own; Add Comment in the editor's context menu and Find Action; marks follow their lines while you type (SPEC-0323 v8) (#1080)
- MCP tool `room_comment` lists, adds, answers, resolves, reopens and deletes room comments (SPEC-0323 v8) (#1080)
- Join a project room by link from any window: File › Join Project by Link… shows the host, its key fingerprint, the project, the role and how long the link works before anything connects. The fingerprint is checked against your own known_hosts: a different key is refused as a possible attack, and for an unknown key the dialog explains how to check and add it (Ferris IDEA never adds one itself). Errors for ended, withdrawn, no post-quantum key exchange and unreachable say what to do. The MCP tool `room_join_link` does the same, with a dry run by default (SPEC-0323 v7) (#1072)
- Links made in the Share dialog of a project opened over SSH now carry the host, port, project folder and host key fingerprint, so whoever gets one can check the host before joining (SPEC-0323 v7) (#1072)
- Share a remote project from its window: File › Share Project… or the Share button in the toolbar starts the project room, makes a viewer or editor link that always expires (1 hour to 30 days), copies it only when you click Copy, lists the links in force with Revoke and the people with their roles, and lets an admin remove someone (SPEC-0323 v6) (#1065)
- A room widget in the status bar shows how many people are in the project room and the connection; `room_presence` also reports it (SPEC-0323 v6) (#1065)
- Run configurations can send the requests of a `.http` file with the built-in HTTP client, one request or all of them, in a chosen environment; the Run tool window shows requests and responses with private environment values masked, and agents need the `http` right to start them (SPEC-0047, SPEC-0087) (#1063)
- HTTP request run configurations stored in IntelliJ IDEA's project files are taken over instead of being listed without a counterpart (SPEC-0049) (#1063)
- Project room in the window: the other participants appear as avatars with initials and their own colour in the main toolbar, with role and an away marker in the tooltip; their carets and selections show in the editor in that colour, with a name label that fades after a move (SPEC-0323 v5) (#1062)
- Follow another participant with a click on their avatar: the window opens their file at their caret and goes along until you type or move the caret; MCP tools `room_presence` and `room_follow` (SPEC-0323 v5) (#1062)
- MCP `apply_patch` applies a unified diff of one or more files, as `git diff` writes it: a dry run first, every hunk matched exactly (a shifted one is reported with its offset), all files or none, through the open editors, with the `write` right; new files, deletions and renames stay with `create_file`, `delete_file` and `move_file` (SPEC-0006 v59) (#1056)
- A ▶ marker on the `if __name__ == "__main__":` line of a Python script runs the file, as for Go and Rust programs (SPEC-0097) (#1053)
- The Welcome window has a Remote Development › SSH section: your recent SSH projects and the hosts of your SSH configuration, with search. Open a recent project with a click or Enter, start a new one with New Project (host, user and port, then choose the folder on the host), or remove an entry from the list with ⌘⌫. It uses the same connection as Remote Development…: your SSH agent or configured keys, no passwords, and only host keys you already know. The sections are now ⌘1 to ⌘5. Agents list, remove and open recent SSH projects with the `welcome` tool's new actions `list_ssh`, `remove_ssh` and `open_ssh` (SPEC-0355 v3) (#1050)

### Changed
- The program is now `ferris-idea` (and `ferris-idea-serve`), its settings folder `~/.config/ferris-idea`, a project's folder `.ferris-idea/` and its environment variables `FERRIS_IDEA_*`; variables set under the former prefix are still read, and the former folders are taken over on the first start (SPEC-0356) (#1142)
- The macOS app is `FerrisIDEA.app` (identifier `dev.ferrisidea.FerrisIDEA`) and the Linux packages install `ferris-idea`; the Debian package replaces the package of the former name. MCP client settings that start the former command need the new one (#1142)
- Files written by older versions stay readable: the envelope of project and exchange files under the former name, room links of the former name, plugins built against the former host module (SPEC-0356) (#1142)
- The Project tree shows packages in source folders and `.iml` module files with the open package and module icons (SPEC-0275 v25, SPEC-0004 v13) (#1134)
- Saving a remote file that changed on the host no longer overwrites it on the second save: you choose Merge, Compare, Overwrite or Cancel, and Overwrite names what it discards (SPEC-0121) (#1129)
- The Remote Host list is a tree: → opens a folder in place, typing jumps to a name, and names sort without regard to case with folders first (SPEC-0253) (#1129)
- `remote_write` answers a stale stamp with a conflict that names both stamps (SPEC-0121) (#1129)
- The spell check also looks at words with a capital first letter, such as names and the first word of a sentence, and reports `is is` and other repeated words except `that that` and `had had` (SPEC-0155 v8) (#1123)
- The values of English translations in a resource bundle are spell-checked; the values of other languages are left alone instead of being checked with an English word list (SPEC-0159 v6) (#1123)
- Python docstrings are checked as documentation, like documentation comments (SPEC-0155 v8) (#1123)
- The startup animation shows Ferris IDEA: the crab is built row by row on its grid, then the wordmark "Ferris IDEA" is revealed beside it (SPEC-0355) (#1120)
- Compose containers show under their service with the project network instead of again in the flat list, and Compose projects of other folders are grouped by their labels (SPEC-0242 v4) (#1118)
- Settings, project folders, saved passwords and API keys, themes, keymaps, environment variables and plugins of the former name are taken over once, so nothing is lost when the technical names change (SPEC-0356) (#1116)
- When a host key is not known yet, the message names the terminal command that reaches the host as Ferris IDEA does: `ssh -F '<file>' <alias>` for one of Ferris IDEA's own hosts, ready to copy into a shell (SPEC-0121) (#1114)
- IDECraft is now called Ferris IDEA: the new name is shown in the window, menus, dialogs, messages, the MCP server and the documentation (#1112)
- The Contributor License Agreement is now version 1.1: it names Ferris IDEA, and its terms are unchanged (#1112)
- New artwork for Ferris IDEA: the app icon, symbol, logo, avatar and social preview show a crab drawn on a square grid with a text cursor at its centre (#1111)
- Find Usages in Go groups usages as receivers, struct initializations, types and calls, and lists mentions of a function, method or type in comments as a group of their own; MCP `find_usages` counts those apart in `comment_count` (SPEC-0293) (#1082)
- The MCP tool `run_markers` points to `package_scripts` for the scripts of a `package.json` (SPEC-0097) (#1070)
- MCP: every tool that returns text from files, programs, Git, databases, the web or other agents says so in the last sentence of its description, and its results carry `_meta["ferris-idea/untrusted"]` with the sources, so agents treat that text as data (SPEC-0006) (#1066)
- MCP: `tools/list` is smaller: no `$schema` line, no Rust number formats, descriptions over 1,200 characters cut with a pointer; `find_tools` with `describe` answers a tool's full description and schema (SPEC-0006) (#1066)
- MCP tools refuse an argument they do not declare, with the code `unknown_argument`, the unknown names and the names the tool takes, instead of passing over it; `limit` given to a tool without it no longer returns every row (SPEC-0006 v59) (#1056)
- MCP `list_files` says when it stopped: past `limit` a second block gives `truncated`, `total` and `next_offset`, and `offset` returns the next page (SPEC-0006 v59) (#1056)
- Project room: the others now learn at once when a participant goes away, comes back, is shown as gone and returns after that (SPEC-0323 v4) (#1055)

### Fixed
- Agents operate the Containers and Remote Host windows through the UI driver: the keys of the Containers list, the image pull field, the Add Host… fields and the keys of the Remote Host window state what they do and ask for `run` or `ssh` instead of being refused as undeclared (SPEC-0319) (#1140)
- Keys and text an agent sends right after clicking a field reach that field, not the one that had the focus before (SPEC-0319) (#1140)
- `kill <pid>` ends Ferris IDEA within 5 s also when its window does not respond (SPEC-0262) (#1136)
- `ferris-idea quit` answers within 10 s: when the window does not answer in time, nothing is done, the request is withdrawn, and the message says what to do, instead of waiting minutes without a word (SPEC-0261) (#1136)
- Go to Line, Recent Files and Recent Locations close when a navigation such as ⌘B or ⌘[ moves the caret elsewhere, and Escape closes them wherever the focus is (SPEC-0069 v5) (#1133)
- Editing a number below 1 in an Oracle table no longer fails as changed meanwhile; numbers are compared as numbers in every database, floats in their own precision (SPEC-0017) (#1132)
- SQL Server decimals keep their scale, so SCOPE_IDENTITY() shows 4, not 4.0; Oracle NUMBER(p, s) values show their scale too (SPEC-0116, SPEC-0142) (#1132)
- The Database window shows procedures, functions, triggers and tables a script created, without Refresh (SPEC-0089) (#1132)
- ROLLBACK on Oracle in auto-commit notes that there was nothing to undo (SPEC-0142) (#1132)
- The Remote Host window's host list follows changes to the SSH configuration and Ferris IDEA's own host list without a restart, keeping the selected host (SPEC-0121) (#1129)
- `remote_write` without `expected_stamp` on an existing file says the stamp is missing and how to get it, instead of claiming a change on the host (SPEC-0121) (#1129)
- The ⌥↩ list no longer opens an empty submenu at the left of the list (SPEC-0163 v3) (#1123)
- Inspect Code, `inspect_code` and `properties_file` report a key missing in other files of its resource bundle, naming the base file `default`, as the editor does (SPEC-0163 v3) (#1123)
- `check_grammar` accepts the words of the project dictionary, as the editor and `inspect_code` do (SPEC-0163 v3) (#1123)
- Profiling a native program on Ubuntu with only the `perf` launcher installed now says which package is missing, instead of failing when the run starts (SPEC-0252) (#1122)
- Text from input methods, dictation or computer use lands correctly in the Containers window's search and pull fields; Compose output over MCP shows each line once (#1118)
- Changing the spell check's dictionary, in Settings or with `set_ide_settings`, re-checks the open editors at once instead of after a restart (SPEC-0159 v5) (#1113)
- A SQLite data source taken over from the project's `.idea` no longer asks to add a user; servers still do, in the window and over MCP (SPEC-0049) (#1104)
- ⌥↩ on a misspelt word lists its replacements at once: a word's suggestions are found in milliseconds instead of up to half a second, and the word list is read in the background at start (SPEC-0155) (#1095)
- Find Usages never lists the symbol's own declaration, also when the language server names none or no server is installed and the text occurrences are shown (SPEC-0293) (#1082)
- Completion puts the names declared in the file, then in the project, before built-ins the language server ranks alike, and functions first before a `(`: `gr` in `echo gr|eet("you");` with intelephense now offers `greet` first (SPEC-0072) (#1082)
- On Linux, profiling says before anything runs, also in a dry run, when the kernel does not allow `perf` to record (SPEC-0252) (#1069)
- Attach to Process in a remote project attaches to a headless Delve server by host:port on the host's loopback; an address outside it is refused, as its port is not protected (SPEC-0322) (#1068)
- A Java debug session no longer reports exit code 0 for a program that exited with another code; it ends without a code, since the Java debugger does not know it (SPEC-0322) (#1068)
- Don't Open in the trust question of the only project window shows the Welcome window instead of quitting Ferris IDEA (SPEC-0278) (#1064)
- Long paths in the Welcome window's project list are shortened in the middle, so the folder name stays visible (SPEC-0355) (#1064)
- The Welcome window's heading "Editor color scheme" is spelt as in Settings (SPEC-0355) (#1064)
- The submenu of a context action opens to the left of the list when the window's right edge would cut it off (SPEC-0076) (#1060)
- In Java, hovering over a method reference such as `Item::totalCents` describes the referenced method instead of the functional interface, and the callees of a method include record constructors (SPEC-0024 v2, SPEC-0082 v8) (#1059)
- MCP `file_diagnostics` no longer answers an empty list, the answer of a clean file, when a language server asked through an opened document says nothing in time; it reports the timeout (SPEC-0006 v59) (#1056)
- Run Current File on a Java class of a module without Maven or Gradle compiles the whole module into out/production and runs the class from there, so it finds the module's other classes (SPEC-0097) (#1049)

### Security
- The Claude Code link listens on 127.0.0.1 only and accepts only the fresh token of its private lock file; files outside the project are refused, and the link itself writes no file (SPEC-0358) (#1146)
- A question for an agent's right disappears at once when the agent's connection closes without cancelling the call, instead of staying for up to two minutes (SPEC-0053) (#1110)
- A question for an agent's right disappears when the agent cancels the call, its call times out or its session ends; answering it later can no longer allow anything (SPEC-0053) (#1099)
- URLs from `.idea/dataSources.xml` lose user info and password-like parameters before anything shows or keeps them; `dataSources.local.xml` is never opened, and a server connection made from a data source starts at `verify-full` (SPEC-0008, IMP-0530) (#1092)
- Project room: a presence update has a fixed shape and size; anything else is refused and reaches nobody, so no participant can pass large data on to everyone (SPEC-0323 v4) (#1055)

## IDECraft v1.1.0 — 2026-11-18

Stage: stable

### Added
- ⌥↩ on a class with `main`, its `main` method or a test now offers Run, Debug and, where the profiler can run it, Profile, the same targets as the ▶ in the gutter (SPEC-0076) (#1046)
- Intentions in the ⌥↩ list have a submenu (→) with "Disable '…'" and "Edit intention settings"; disabled intentions are listed in Settings › Editor › General, where Enter turns one on again. MCP `context_actions` and `apply_context_action` list and apply the same rows and options (SPEC-0076) (#1046)
- CSS, SCSS, Less and HTML files show a small square in the colour beside each line with a colour (`red`, `#00f`, `rgb()`, `hsl()`), with the colour in its tooltip; the MCP tool `document_colors` lists them (SPEC-0042) (#1045)
- A short startup animation of IDECraft's logo while it starts from the app bundle or `idecraft launch`: drawn from the brand's vector paths, gone as soon as the first window is ready and never longer than 1.5 s; a still logo with Reduce Motion, and Settings › Appearance › Startup animation (`appearance.startup_animation`, also in `set_ide_settings`) switches it off (SPEC-0355) (#1038)
- A Welcome window of its own at a start without a project and after the last project window: recent projects with search, branch and missing folders marked with Remove, New Project, Open, Clone Repository, Customize (theme, Sync with OS, editor scheme and font size, compact mode, keymap, Import Settings, All Settings), Plugins, Learn and a gear menu; MCP tool `welcome` (SPEC-0355, SPEC-0094) (#1035)
- `.properties` files are a language of their own: keys, separators, values, comments and escapes in colour, `Properties` in the status bar, ⌘/ comments with `#` (SPEC-0004, SPEC-0155) (#1022)
- The Project tree shows the files of a resource bundle under one node "Resource Bundle 'name'"; Jump to Source on it opens the Resource Bundle Editor (SPEC-0212) (#1022)
- Update Copyright asks for the scope — whole project, current file or its folder — and `update_copyright` takes `scope` (SPEC-0155) (#1022)
- `--help` and `-h` print the usage for `idecraft`, `idecraft-serve` and each of their commands; `idecraft serve --help` explains every option (SPEC-0321) (#1013)
- Linux packages for x86_64 and aarch64: a portable archive, an AppImage and a Debian package, built and checked by `scripts/release-linux.sh`, with the `idecraft` command on the `PATH`, a menu entry, icons, file types for IDECraft's own files, a SHA-256 checksum list and a signature with the project owner's key. They carry no telemetry and no update check. Not published yet. (SPEC-0354) (#1012)
- F6 in the Project tree moves the selected file or folder, and ⌘Z in the tree takes the move back after asking (SPEC-0275) (#1011)
- Find Usages and Quick Documentation on a class or id name in an HTML file find the stylesheet's rule, as Rename does (SPEC-0042) (#1011)
- Project cockpit without a window: MCP `project_cockpit` answers tiles for test health (last runs, green share), coverage (newest LCOV or Cobertura report), IDECraft's inspections, dependency vulnerabilities (Cargo.lock and package-lock.json against a local OSV copy you provide), Git (commits, unmerged branches) and delivery (deployment frequency, lead time, change failure rate and recovery time from `v*` tags). Every value comes with its definition, sources and their time; where data is missing the tile says so instead of guessing. Computed on your machine as of a time you choose; nothing is sent (SPEC-0351) (#1009)
- An internal vault for agents: agents store or generate credentials and get only a handle, never the value; IDECraft puts the value in place itself as a database connection's password or an environment variable of a command, after you allow the use in the window (no window, no use). Entries are encrypted with a key kept in the macOS Keychain or the Secret Service, are limited to their project, form and hosts, and every use is in an authenticated audit log; output that prints a value shows `«vault:<name>»` instead. MCP `vault_list`, `vault_store`, `vault_generate`, `vault_remove`, `vault_audit` with the new `vault` right (SPEC-0353) (#1002)
- Tickets for you and your agents: tasks, bugs, findings, questions and epics with states, priority, assignee, labels, comments, dependencies, acceptance criteria and links to branches, commits, pull requests, change sets, test runs and agent sessions, kept as text files that merge well; private beside your settings by default, in the project's repository only when you choose it. Full-text search over every item. MCP `ticket_list`, `ticket_search`, `ticket_show`, `ticket_create`, `ticket_comment`, `ticket_update` and `ticket_store`; agents need the new `ticket-write` right, and closing, cancelling or reprioritising an item needs your confirmation in the window each time. Ticket text is handed to agents as untrusted data (SPEC-0352) (#1001)
- Models and providers for agents: one register of the providers you set up (OpenAI-compatible APIs, Anthropic, local Ollama and llama.cpp servers) with their endpoint and models, the model of each task (changeable later, with its history), local servers found on the usual ports without starting anything or downloading a model, and costs booked from the token counts a provider reports against prices you enter (no price, no guessed cost). Keys stay in the system keychain and only go to their own endpoint. MCP `model_providers`, `model_list`, `model_detect_local` and `model_usage` read; `model_provider_set`, `model_price_set`, `model_assign` and `model_usage_record` change with the `settings` right (SPEC-0350) (#999)
- Agents conduct agents: the agent that starts a hosted agent becomes its conductor and the only one that may prompt, read, wait for, answer or stop it; starts are bounded by depth (default 1) and by agents per conductor (default 2) in `agent-host.toml`. New MCP `agent_wait` waits for a state with a bound of at most 120 seconds, and `agent_message_send` and `agent_message_read` exchange messages through a store in your settings folder that refuses secrets and keeps the newest 1,000 messages of 30 days; messages are data, never instructions. Every call on agents is in the agent log with its caller, and approving an agent's permission request always asks you in the window (SPEC-0349) (#998)
- Agent benchmark: small tasks of our own in `tests/agent-benchmark`, each with a starting project and deterministic checks (file contents, a tool's answer, a command's exit code), run through IDECraft's MCP server in a temporary copy. Recorded tool scripts replay without a model, so CI runs them without credentials and fails when a change breaks a tool agents use. Each run reports success, duration, tool calls and cost when known; the suite sums them per agent and model. `idecraft agent-bench` writes the report as JSON; MCP `agent_benchmark` lists the tasks and, with the `run` right in a trusted project, runs them (SPEC-0345) (#997)
- Agent host over ACP: IDECraft starts a coding agent you configured in your settings folder, speaks the Agent Client Protocol with it in the workspace, and shows its state at any moment (working, waiting for approval, waiting for input, idle, done, failed, unknown), with a notification when it needs you. Permission requests wait for your answer and are never approved by IDECraft, never "always"; the agent gets a cleaned environment without credentials. MCP `agent_host_list` shows the agents; `agent_host_start`, `agent_host_prompt`, `agent_host_read`, `agent_host_respond` and `agent_host_stop` need the new `agents` right (SPEC-0348) (#996)
- Sandbox for agent processes: a program can be started so that it reads only the folders you allow, changes only the folders you allow and reaches only the hosts you allow, through Seatbelt on macOS and Landlock on Linux; when the sandbox cannot be applied the program is not started. MCP `sandbox_policy` shows and checks a policy. Agents are not started in it yet (SPEC-0347) (#995)
- Shared agent configuration: IDECraft reads the project rules, skills and hooks of AGENTS.md, Claude Code, Gemini CLI, Copilot, Cursor, Windsurf, Cline and Junie from their usual places in the project, shows them as one merged list in which every item names its files and lines, and writes them in another agent's format, so you keep your rules in one place and import an existing agent's files. Nothing outside the project is read, hooks are never run or copied, and a section with a secret-looking value is left out. MCP `agent_config` shows the list; `agent_config_export` previews the file and writes it with the `write` right in a trusted project (SPEC-0346) (#992)
- Agents can keep notes in four memory layers over MCP: the current session, a task, the project and the user's own preferences. Each note records who wrote it, when, how long it holds and how far it can be trusted. Notes are stored only on this computer, outside the project, and never hold secrets. (#991)
- Session history for agents: every MCP session of the stdio server and the window's HTTP server records its tool calls (tool, arguments, result size, duration, outcome) in your own settings folder, owner-only and never in the project; passwords, tokens, keys and credentials in URLs are replaced before anything is written, old sessions go after 30 days or beyond 100 per project, and nothing leaves your computer. MCP `session_history_list` and `session_history_read` list the sessions and page through one in order, with each step's time from the start for replay (SPEC-0344) (#989)
- The MCP tool `run_configurations` also lists the run configurations of a project from the reference IDE, with where they come from and whether a configuration of `run.toml` hides one. Environment values are never listed. (#986)
- The MCP tool `idea_project` reports the code style of a project from the reference IDE: whether the project has its own scheme, the right margin, and the indentation per language. IDECraft does not apply it to the editor yet. (#980)
- Scheduler for agent tasks: tasks you define run once, on a schedule or when an event arrives (a changed file now; CI, pull request comments, merge conflicts and tickets later), wait in a queue by priority and dependency, never exceed the limits you set per resource, per day and per run, and hold off in quiet hours. A run never gets more rights than its creator held, its instruction is always your text, and every run, skip and stop goes to the agent log. MCP `schedule_list` shows it; `schedule_add`, `schedule_remove` and `schedule_configure` change it with the `settings` right. It starts runs once IDECraft hosts agents (SPEC-0342) (#979)
- Heartbeat for agents: a watchdog notices agents that hang, fall asleep or die, wakes them with a prompt you write in your own settings folder or resumes their saved session without wider rights, never nudges an agent that waits for you or whose state is unknown, and tells you instead of trying forever once its limits on attempts, actions or budget are reached; every wake, resume and escalation goes to the agent log. MCP `agent_watch_status` shows it, `agent_watch_configure` changes it with the `settings` right but never sets the prompt. It acts once IDECraft hosts agents (SPEC-0341) (#977)
- A file without an extension that starts with an XML declaration or an HTML doctype is now treated as XML or HTML, with highlighting and its icon; the MCP tool `file_type` names the reason (`prolog`) (SPEC-0004) (#975)
- Change sets for agents: an agent's edits form one named unit with its task, agent, model and cost. MCP `change_set_begin`, `change_set_edit`, `change_set_status` and `change_set_diff` propose and preview them without the right to write; `change_set_apply` takes them in whole, per file or per hunk, `change_set_reject` turns hunks or files down, and `change_set_undo` takes an applied set back through the local history (SPEC-0340) (#972)
- Agents can ask for a context pack with the MCP tool `context_for`: for a symbol, a file or a failing test, the declaration, signature, callers and implementations, diagnostics, related tests, project rules files and recent commits, ranked and cut to a size budget the agent sets. Each piece names its source and version, what did not fit is listed, files that commonly hold secrets give no content, and the same project state always gives the same pack (SPEC-0339) (#970)
- Agents find the IDE's tools with `find_tools`, by group or keyword, and enable them for their session; the server then announces the changed tool list. Every tool belongs to a group such as `vcs`, `database` or `debug` (SPEC-0006 v58) (#967)
- Check gates per project: format, build, inspections without new errors, the tests the changed files affect and, on request, all tests, derived from the project's Cargo, Go, npm, Python, Maven and Gradle modules and adjustable in `.idecraft/check-gates.toml`. MCP `list_check_gates` shows them; `run_check_gates` runs them offline and without a shell in a trusted project with the `run` right, and answers per gate with its status, duration, findings (file, line, message, suggestion) and the end of its output. Only the runs decide whether a gate passed (SPEC-0338) (#966)
- Create File in the connection dialog makes a new, empty SQLite or DuckDB database; `save_connection` does the same with `create_file`, only inside the workspace (SPEC-0108) (#964)
- The database tree lists the procedures, functions and triggers of SQL Server and Oracle schemas and opens their source (SPEC-0116, SPEC-0142) (#960)
- SQL completion offers SQLite's own words such as `RETURNING`, `PRAGMA` and `GLOB` (SPEC-0011) (#960)
- MCP: every tool says whether it only reads, changes something or reaches the network, as MCP annotations, so an agent's client can decide what to ask you (SPEC-0006) (#959)
- MCP: every error carries a stable code such as `not_granted`, `safe_mode` or `not_found`, so agents no longer depend on the wording of a message (SPEC-0006) (#959)
- Usage counts in every language: methods, functions, fields and properties of Rust, C++, Python, Go and other files show `N usages` like types, from the language server's usage lenses where it has them (rust-analyzer) and its references otherwise. A click on a count opens Find Usages for the declaration. The visible declarations are counted first, so large files show their counts quickly; a file opened again with the same text shows its counts at once. MCP `usage_counts` counts a line range on request and says whether it counted everything (SPEC-0292) (#957)
- A ▶ in the gutter on `func main` of a Go program and on `fn main` of a Rust binary or example runs or debugs it, as for tests; `run_markers` lists them (SPEC-0097) (#953)
- Debugging `cargo run` builds the program first and debugs it, not cargo (SPEC-0097) (#953)
- Run › Toggle Breakpoint Enabled switches the breakpoint on the caret line off or on and keeps its condition; ⌥-click on a line number does the same, or sets a temporary breakpoint on a line without one (SPEC-0127) (#902)
- Remove All Breakpoints and Remove All Breakpoints in File in Search Everywhere, and `remove_all` for the MCP tool `set_breakpoint` (SPEC-0127) (#902)
- ↑ and ↓ in the Debug window's expression field bring back the expressions evaluated before, also from earlier debug sessions of the window (SPEC-0091) (#902)

### Changed
- The preview of a context action (F1 in the ⌥↩ list) stands beside the list and shows the lines before and after side by side; the list's footer names the key (SPEC-0076) (#1046)
- The recent projects list keeps a folder that no longer exists until you remove it in the Welcome window; the project popup still leaves it out (SPEC-0094) (#1035)
- A project made with New Project opens trusted, without the trust question; a clone still asks (SPEC-0094) (#1035)
- `move_file` over MCP can be taken back with `undo_refactoring` and made again with `redo_refactoring` (SPEC-0114) (#1031)
- `.gitignore`, `.dockerignore` and other ignore files have an ignore icon instead of the Git icon, `.iml` module files a module icon instead of the XML icon (SPEC-0004 v12) (#1024)
- Packages in source and test folders show a package icon in the Project tree instead of the folder icon (SPEC-0275 v23) (#1024)
- ⌥↩ on a typo offers up to five corrections, the most common word first (`mesage` → `message`); `check_grammar` returns them as `suggestions` (SPEC-0155, SPEC-0159) (#1022)
- A duplicate key and a key missing in a resource bundle are errors, trailing spaces in a value a warning (SPEC-0155) (#1022)
- Copyright notices in Python and shell scripts are written as IntelliJ IDEA writes them, so neither IDE rewrites the other's notice (SPEC-0155) (#1022)
- A file's own indentation decides what Tab inserts and what the status bar shows, unless an EditorConfig says otherwise (SPEC-0150) (#1011)
- An agent connected over MCP is offered a small core set of tools at first instead of all of them. `idecraft mcp <folder> --tools all`, or the `initialize` option `idecraft/tools`, restores the full list; every tool keeps its rights checks (SPEC-0006 v58) (#967)
- MCP: `read_file` reads files larger than 1 MiB in parts by line range, so an agent can read a long log (SPEC-0006) (#959)
- `complete_code` narrows its suggestions by the name typed before the position, exactly as the editor's list does, and answers one page at a time with `total` and `next_offset` instead of a bare list (SPEC-0072) (#953)
- Running `src/main.rs` of a Rust package names its binary (`cargo run --bin <package>`), so it also runs when `src/bin/` holds further programs (SPEC-0097) (#953)

### Fixed
- Settings: a click on an option's label switches it as a click on its box does and selects its row; Space and Enter then switch the selected option instead of typing into the search, on every page with options (SPEC-0105 v11) (#1048)
- Context actions (⌥↩) open at once with the spelling, grammar and other own fixes; the language server's actions join the open list (SPEC-0076) (#1047)
- Documentation from language servers shows `<color>` instead of `&lt;color&gt;`, beside the completion list and in Quick Documentation (SPEC-0077) (#1045)
- Back returns to the previous file and caret after a file was opened from the Project tool window or from Recent Files (SPEC-0071) (#1041)
- Files and folders another program creates, deletes or renames in the project show in the Project tree within a second, without File › Reload All from Disk, also in new subfolders and for a project opened through a symbolic link such as `/tmp` (SPEC-0059) (#1040)
- The path tooltip of the active editor tab, and any other tooltip, goes when the pointer leaves the tab or the window (SPEC-0294) (#1040)
- The completion list shows the documentation of the item selected when it opens or after it narrows at once, not only after moving the selection (TypeScript and Python) (SPEC-0072) (#1036)
- A long Location in Clone Repository and New Project stays inside its field instead of running into the editor, and an error goes as soon as a field is edited (SPEC-0094) (#1035)
- New Project no longer shows the clone's hint about HTTPS and SSH addresses (SPEC-0094) (#1035)
- The Recent group of the branch popup lists the current branch too, first (SPEC-0068) (#1032)
- Parameter info with many wide overloads stays over the editor at the caret instead of jumping over the project tree (SPEC-0080) (#1032)
- Moving a Java class with F6 updates the imports and qualified names in other files, also in files the language server has not seen yet (SPEC-0114) (#1031)
- A move with F6 is one undo step: ⌘Z in the editor or in the Project tree moves the file back and restores every updated file (SPEC-0193) (#1031)
- Rename (⇧F6) is no longer offered on a keyword such as `record`; the status bar says to put the caret on an identifier (SPEC-0074) (#1031)
- Merge Conflicts: file tabs keep the width of their names and the tab row rolls instead of squeezing a tab to a sliver; the Resolve Simple note stays on one line in the header (SPEC-0101) (#1027)
- Settings: a page's status note, such as "Font: defaults restored", no longer shows on the next page (SPEC-0105) (#1027)
- Settings › Keymap: with a search typed, a click on a row or Tab gives the keys to the list, so ⌫ removes and ⇧⌫ restores the row's shortcuts, and Escape goes back to the search instead of closing Settings (SPEC-0105) (#1027)
- A relative file path in the terminal is a link again after starting a nested shell that does not report its folder (such as `bash` on macOS) and changing folder in it: the terminal follows the program in the foreground (SPEC-0161) (#1025)
- Files that open as plain text — without an extension or with one IDECraft does not know, such as `Makefile`, `data` or `notes.data` — show the text icon in the Project tree and on their tab instead of the question mark; the question mark is left for files that do not open, such as binaries (SPEC-0004 v12) (#1024)
- ⌘/ comments lines in `Makefile`, `GNUmakefile` and `*.mk` with `# `, and in `.gitignore`, `.dockerignore` and other ignore files with `#`; ⌘/ again removes the comment (SPEC-0004 v12) (#1024)
- On a Linux system without any font configuration the window draws its text in the bundled JetBrains Mono instead of stopping with "failed to resolve font" (SPEC-0060) (#1013)
- In a live template, Tab on the list of suggested names takes the name and moves to the next place in one press; ⇧Tab at the first place no longer outdents the line (SPEC-0072) (#1011)
- Undo in the Project tree says at once why a step cannot be taken back, instead of asking first (SPEC-0275) (#1011)
- Files created or deleted outside IDECraft show up in the Project tree within two seconds while the window stays in front (SPEC-0026) (#1011)
- The documentation beside the completion list no longer shows underscores around emphasised text (SPEC-0077) (#1011)
- CSS value completion leaves out obsolete values such as `flexbox` and offers `flow` for `display` (SPEC-0042) (#1011)
- Debugging a Node.js program on a busy machine no longer stops at the first line of a function that has no breakpoint; the program runs on to your breakpoint. (#994)
- SQL files are coloured in their dialect: MySQL and MariaDB backticks, `\'` and `#` comments, SQL Server `[names]`, `@variables`, `GO` and `TOP`, Oracle `q'[…]'`, `/` and `FETCH FIRST`, and the keywords of SQLite and DuckDB, in the editor and in `highlight_file` (SPEC-0005) (#964)
- Explain Plan works on read-only Oracle connections and through `explain_sql`; the explained statement still never runs (SPEC-0142) (#960)
- DDL generated for an Oracle table runs again: defaults and identity columns come before `NOT NULL`, identity columns keep their clause instead of a system sequence, and comments are kept (SPEC-0135, SPEC-0142) (#960)
- The Oracle tree no longer lists the hidden sequences behind identity columns (SPEC-0142) (#960)
- `SELECT … FROM DUAL` is no longer marked as an unknown table on Oracle, MySQL and MariaDB (SPEC-0015) (#960)
- MCP: cancelling a call stops it; a command, run configuration or build it started ends at once instead of running on unseen, and the agent log says `cancelled` (SPEC-0006) (#959)
- Usage counts no longer stay missing when a file is opened before its language server is ready: the count is asked again until the server answers (SPEC-0292) (#957)

### Security
- A change set is applied only over the text each file had when the edit was proposed: if one file changed meanwhile, nothing of the set is written. Applying and undoing need the `write` right, files whose names commonly hold secrets also `secret-read`, no file outside the workspace, `.idecraft/` or `.git/` is ever written, and every step is in the agent log (SPEC-0340) (#972)
- MCP: an agent can no longer create files or folders, move a file or write an image outside the project through a folder that is a link to elsewhere; previously such a path counted as inside the project (SPEC-0006) (#959)

## IDECraft v1.0.0 — 2026-11-17

Stage: stable

Version 1.0: both priority workflows meet the beta criteria (v0.20.0), and this version is a
published release: a GitHub release of the public repository with a macOS download signed with a
Developer ID, notarized by Apple and stapled. From this version on, the interfaces listed in
[STABILITY.md](docs/STABILITY.md) stay stable as that page describes.

### Added
- The database tree lists the procedures, functions and triggers of SQL Server and Oracle schemas and opens their source (SPEC-0116, SPEC-0142) (#960)
- SQL completion offers SQLite's own words such as `RETURNING`, `PRAGMA` and `GLOB` (SPEC-0011) (#960)
- Press ⌥ twice and hold it, then press ↑ or ↓ to add a caret on the line above or below, once per press (Ctrl twice on Windows and Linux) (SPEC-0025) (#896)
- Drag with the middle mouse button to select a rectangle of text. With ⌥⇧ held, a middle click selects the rectangle from the caret to the click (SPEC-0130) (#896)
- In the `class` and `id` values of an HTML file, Code Completion and the list that opens while typing offer the class names and ids of the linked and the project's other stylesheets, each with its file and line, and a name with `-` is typed and narrowed as a whole. The MCP tool `complete_code` returns them with `file:line` (SPEC-0042, SPEC-0072) (#878)
- The View menu has Context Info (⌃⇧Q), Jump to Source (⌘↓), Recent Locations (⇧⌘E), Compare With… (⌘D), Compare with Clipboard and Increase/Decrease Font Size in All Editors, in the reference's order; Navigate has Previous and Next Occurrence (⌥⌘↑, ⌥⌘↓) and File Path (⌥⌘F12) (SPEC-0124) (#801)
- A signed, notarized and stapled macOS download (DMG): Gatekeeper opens it without a warning (#963)
- STABILITY.md says which interfaces stay stable from 1.0 (command line, MCP server, the session protocol of `idecraft serve`, files and formats) and how long a deprecated one keeps working (#974)
- File › Manage IDE Settings › Export Settings… saves your editor, appearance, version control and code style settings and your keymap changes as one settings file; Import Settings… shows each change before anything is written (SPEC-0105) (#900)
- Each Settings page says whether its settings apply to the IDE or to the project, and where they are kept; pages of the project are marked in the page list (SPEC-0105) (#900)
- Focus Gutter (⌥⇧6 F) puts the keys on the editor's gutter icons: arrows move between them, Enter or Space acts as a click, Escape returns to the text (SPEC-0058) (#898)
- Tab steps out of a closing bracket or quote, and expands a Python live template named as typed (SPEC-0056, SPEC-0072) (#891)
- External Documentation (⇧F1) opens the documentation's https link, Find Usages with its settings (⌥⇧⌘F7) asks for the scope, and Quick Actions (⌥⌘↩) opens the context actions (SPEC-0077, SPEC-0293, SPEC-0076) (#891)
- Jump to Type Source (⇧F4) in the debugger's Variables list, and Emoji & Symbols on macOS (SPEC-0091, SPEC-0061) (#891)

### Changed
- Menu shortcuts follow your keyboard layout as in other Mac apps: on a German keyboard Back and Forward show ⌘Ö and ⌘Ä. Edit › Duplicate Line shows no shortcut, and ⌘D shows at View › Compare With…, as in IntelliJ IDEA; ⌘D in the editor still duplicates (SPEC-0124) (#801)
- Islands Light: method declarations in the text colour, parameter name hints on a grey pill in every theme, and the selected editor tab in its active colours only while the editor has the focus (SPEC-0060 v13, SPEC-0291 v9, SPEC-0061 v19) (#951)
- When a Java file opens, a one-line method folds only if its name and parameter list are on one line and the folded line fits within the right margin, as in IntelliJ IDEA's defaults (SPEC-0083) (#807)

### Fixed
- Explain Plan works on read-only Oracle connections and through `explain_sql`; the explained statement still never runs (SPEC-0142) (#960)
- DDL generated for an Oracle table runs again: defaults and identity columns come before `NOT NULL`, identity columns keep their clause instead of a system sequence, and comments are kept (SPEC-0135, SPEC-0142) (#960)
- The Oracle tree no longer lists the hidden sequences behind identity columns (SPEC-0142) (#960)
- `SELECT … FROM DUAL` is no longer marked as an unknown table on Oracle, MySQL and MariaDB (SPEC-0015) (#960)
- A failed test of Node's built-in test runner (TAP) now shows its message and duration in the test results, and a failed Rust test the message and place of its panic; before, both were only in the raw output (SPEC-0045) (#947)
- A completion chosen while the editor has several carets now goes in at every caret as one undo step. Before, it went in at one caret and the other carets were lost (SPEC-0025) (#896)
- Bold and italic code keeps its font when it follows text of the same colour: calls of static methods such as `List.of(…)` are drawn in italics in Java, not only static fields in their own colour (SPEC-0290) (#971)
- Rename (⇧F6) on a class selector such as `.card` in a CSS, SCSS or Less file keeps the dot and renames every use of the class with it: the `class` words in the project's HTML files and the same selector in other stylesheets and `<style>` blocks. It works the same when started on a class in an HTML file and for `#id` selectors and `id` values, and one ⌘Z takes back every file. A new name that is not a valid CSS class name or id is refused with the reason. The MCP tool `rename_symbol` does the same (SPEC-0042) (#878)
- Go to Declaration (⌘B) on a class or id in an HTML file puts the caret on the name in the rule, no longer before the dot (SPEC-0042) (#878)
- Find Usages without a language server for the file lists the text occurrences instead of failing, and says which server is missing and how to install it; `find_usages` answers the same with `source: text` (SPEC-0293) (#968)
- Ruby files show their problems: ruby-lsp is asked for them, so syntax errors appear in the editor and through `file_diagnostics` instead of nothing after 30 seconds (SPEC-0042) (#950)
- Problems of a PHP file appear within seconds of opening it, not after 30 seconds (SPEC-0042) (#950)
- Code completion keeps the suggestions the language server ranks best: after `r.` in Rust the type's own fields and methods come first, and a PHP project's own function is no longer cut off behind built-in ones; `complete_code` returns them in that order (SPEC-0072) (#950)
- The structure of a PHP file no longer lists function parameters (SPEC-0079) (#950)
- Linux: saved database passwords and AI keys survive a restart. They are now kept in the desktop keyring (Secret Service, such as GNOME Keyring or KWallet), encrypted under your login, instead of the kernel keyring, which forgets them when the computer restarts. A password saved earlier in the current login session moves over the first time it is used; one already lost to a restart has to be entered once more (SPEC-0008) (#949)
- Status messages, hints and links that name the key of an action (Find Usages, Rename, Inline, context actions, Debug, Undo, the first quick fix, the previous inline suggestion) take it from the keymap in use and write it for the platform; without a key they leave it out (SPEC-0028) (#892)
- Outside macOS, the run configurations, Push, Update Project, stash, Go To, remote files, interactive rebase and profiler dialogs name their keys as Ctrl, Alt and Shift, and the remote file list and Recent Locations take Ctrl where macOS takes ⌘ (SPEC-0028) (#885)
- On Linux and Windows the breakpoint popup and the breakpoint dialog name their keys as Ctrl+Shift+F8, Alt+K or Ctrl+Enter instead of the macOS symbols; "More" shows the shortcut of View Breakpoints from the keymap in use (SPEC-0127, SPEC-0028) (#876)

### Security
- Linux: without a desktop keyring (for example on a headless machine) saving a password fails and says why; IDECraft never falls back to a file or to a store that does not encrypt it at rest (SPEC-0008) (#949)
- An agent connected to one project can no longer read the folders of your other recent projects unasked: the MCP tool `recent_projects` now needs the new agent right `recent-projects`, which is not granted unless you grant it, and each read is logged with the number of folders only. The project popup in the window is unchanged (SPEC-0094 v9) (#943)

## IDECraft v0.20.0 — 2026-11-17

Stage: beta

Beta from this version, for both priority workflows: (a) a project in a priority language (open,
edit, navigate, run or debug, commit with Git) and (b) SQL against PostgreSQL or MySQL. Evidence:
every hand test of both workflows in round 5 passed in an agent run (SQL on 2026-11-16 after #921
and #926; workflow (a) on 2026-11-17 after #927 and #936, hand test 19 retested after #936, #939),
with no open defect left for them; the window self-test green on the tag `v0.19.0` (1,065 checks,
0 failed, every window performance budget met); every feature-matrix row of both workflows at
parity stage 3 or higher. Not checkable with screen control and named as limits: the trackpad part
of hand test 193, ⌘Tab in 208 and step 6 of 209.

### Added
- `themes` shows Sync with OS with the preferred dark and light themes and which theme is shown, and can switch Sync with OS. While it is on, a theme chosen by an agent becomes the preferred theme of its kind, as in the theme popup (SPEC-0060) (#940)

### Fixed
- Show DDL of a MySQL or MariaDB table now keeps the prefix length of an index term, such as `KEY (body(20))`. Before, the script wrote an index on a `text` column that could not be run. Copy Table keeps it too (SPEC-0013 v9) (#941)
- Show DDL now keeps `DESC` and `COLLATE` of index terms on PostgreSQL, MySQL and MariaDB, and `NULLS FIRST`/`NULLS LAST` on PostgreSQL (SPEC-0013 v9) (#941)
- Show DDL now keeps `AUTO_INCREMENT`, PostgreSQL identity columns, and generated columns with their expression. A PostgreSQL generated column's expression no longer shows as its default (SPEC-0013 v9) (#941)
- Show DDL, `describe_table` and the schema now include table and column comments on PostgreSQL, MySQL and MariaDB (SPEC-0013 v9) (#941)
- Asking for the tables or the DDL of a schema that does not exist now says that the schema does not exist (SPEC-0013 v9) (#941)
- Recent projects list each folder once, also when the list names it in several spellings, such as with a trailing slash, through `..` or through a link (SPEC-0094) (#940)

### Security
- Installing a plugin installs exactly the file that was shown for review. Before, Install read the file again, so a file that changed after the review was installed unreviewed (SPEC-0211) (#940)
- What you granted a plugin stays with that plugin. A different plugin installed under the same file name is shown as "Replace" and starts with nothing granted. Before, it took over the rights and network grants of the plugin it replaced, or of one removed by hand (SPEC-0211) (#940)

## IDECraft v0.19.0 — 2026-11-17

Stage: alpha

### Added

- In Python, a name that is not defined can now be imported with ⌥↩: from a module of the project that defines it, or from the standard library (`Import 'defaultdict' from 'collections'`). The import fix comes before Create parameter (SPEC-0098) (#928)
- MCP tools `debug_registers`, `debug_memory` and `debug_disassemble` read the registers, memory and machine code of a stopped native debug session, with limits on the amount and hexadecimal addresses (SPEC-0054) (#911)
- A file whose name does not say its language now takes the language from a Vim modeline (`vim: set ft=yaml :`) or an Emacs modeline (`-*- mode: python -*-`). The modeline is checked before the hashbang line. The MCP tool `file_type` reports the source `modeline` (SPEC-0004) (#906)
- The status bar shows the language of the open file, or `Plain Text` if it has none. Click it to open Override File Type (SPEC-0004) (#906)
- The Database tool window shows whether a connection it has read is encrypted ("TLS" or "TLS: no") (SPEC-0089) (#879)
- The schema of PostgreSQL, MySQL, MariaDB and SQLite connections now includes foreign key actions (`ON DELETE`, `ON UPDATE`). Show DDL, the Database tree, quick documentation and `describe_table` show them (SPEC-0013 v8, SPEC-0089 v15) (#938)
- PostgreSQL indexes now include their partial-index condition and their access method, such as `gin`. MySQL and MariaDB tables now include their check constraints (SPEC-0013 v8) (#938)
- Agents can redo a refactoring they undid: `redo_refactoring` applies it again in every file it changed, refuses when one of them changed since, and labels the files "Redo <name>" in Local History (SPEC-0193) (#935)
- `terminal_render` finds text in the output as the terminal's find field does and lists the matches (SPEC-0206) (#935)
- Reformat Code formats a selection in Go, Rust, TOML, YAML and Svelte files: the selected lines take the layout of the whole file, and every other line stays as it is. Before, the selection was refused (SPEC-0043) (#933)
- Configuration keys complete with ⌃Space: inside `${…}` and in the `name` of `@ConfigProperty` and `@Property` the keys your configuration files define, with the value the application gets (secrets as `•••`); in `application.properties` and `application.yml` the keys the code reads that the file lacks, then those of the other files. `complete_code` returns them too (SPEC-0115, SPEC-0134) (#930)
- Spring Boot, Quarkus and Micronaut projects get a suggested run configuration that starts the application: "Spring Boot" (`spring-boot:run`, `bootRun`), "Quarkus dev" (`quarkus:dev`, `quarkusDev`) and "Micronaut run" (`mn:run`, `run`) (SPEC-0048) (#930)

### Changed

- The query plan's diagram opens fitted but no smaller than 60 %, so its boxes stay readable in a low tool window, and starts at its top step; Fit still shows the whole diagram (SPEC-0110) (#920)
- A hashbang line or modeline you type takes effect as soon as you save the file, without reopening it (SPEC-0004) (#906)

### Fixed

- Java refactorings and quick fixes indent new lines with the file's indentation instead of tabs (SPEC-0095) (#928)
- After Extract Field or Introduce Parameter in Java, the name popup opens at the new name, and `apply_code_action` reports it as `new_name` (SPEC-0095) (#928)
- Extract Field and Introduce Parameter in Python, and Introduce Parameter in JavaScript and TypeScript, now say that the refactoring is not available for the language. Before, they asked for a different selection (SPEC-0095) (#928)
- Quick fixes of a TypeScript file opened just before, such as Add import, are no longer missing when the language server reports its checks one after another (SPEC-0042) (#928)
- `code_actions` lists each title once (SPEC-0041) (#928)
- The preview of the Export dialog in the Services window shows all its lines at the window's default height, beside the choices, and scrolls with a scroll bar when longer (SPEC-0021) (#926)
- After Copy Table the Services window names the connection the copy ran on, not the one of the last console run (SPEC-0191) (#926)
- The selection in the Database window stays on its table while a connection is read again, as after Copy Table, and goes to the nearest parent when the table is gone (SPEC-0089) (#926)
- Copy Table (F5 in the Database window) now opens the Services window on Output, where the number of copied rows is listed (SPEC-0191) (#921)
- The functional tests run where Git has no user identity of its own, as on a fresh CI runner: their test repositories carry one (#919)
- SQL Server: a script with a variable (`DECLARE @n …`) or with `IF`, `WHILE` and `BEGIN TRY … END CATCH` blocks runs as one batch up to its `GO`, so the variable is known and the blocks work (SPEC-0005, SPEC-0116) (#869)
- SQL Server: every result set comes back, also from `EXEC` of a procedure with two queries and from two queries of one batch (SPEC-0116) (#869)
- SQL Server: Test Connection says whether the connection is encrypted, also for a login without server rights (SPEC-0116) (#869)
- Oracle: a procedure, function, package, trigger or type that does not compile is reported as an error with the line and column of each compile error (SPEC-0142) (#869)
- Show DDL kept a PostgreSQL partial index without its `WHERE` clause, and a `gin` index without `USING gin`. Such a partial unique index no longer counts as a key of the table (SPEC-0013 v8) (#938)
- When a server's certificate is refused, the connection test now points to the CA file and no longer suggests SSL mode `disable` (SPEC-0016 v5) (#938)
- The connection test names a MariaDB server's version once: `MariaDB 12.3.3` (SPEC-0108 v12) (#938)
- A double click or Enter on a test in the Run window's test results opens its file at the test, for pytest, Jest and Vitest (SPEC-0088) (#936)
- A failed test's message in the Run window starts at its top, with the expected and received values, not at the end of the stack trace (SPEC-0088) (#936)
- After Replace All in Replace in Files the result list shows the text of open, unsaved files, so replaced matches are gone from it (SPEC-0066) (#936)
- A library source opened read-only, such as `String.java` from the JDK, shows no inspection warnings and leaves the Problems window's File tab empty (SPEC-0149) (#936)
- The ▶ of a Jest test offers Debug as well as Run, and debugging stops at breakpoints in the test (SPEC-0045) (#936)
- A second rename or refactoring by an agent right after the first now changes every file again. Before, the language server still had the old text of files the first one had written, so the second could leave a usage with the old name (SPEC-0042) (#935)
- Redoing several undone refactorings goes in the order they were made (SPEC-0193) (#935)
- `terminal_sessions` names the cell of each shell, so shells stacked in one split can be told apart (SPEC-0205) (#935)
- Reformat Code through a language server keeps the selection and every caret on their text, and leaves the file alone when it was changed while formatting. Before, a single caret was left at the end of the selection (SPEC-0075) (#933)
- Reformatting a selection in a Kotlin file no longer splits a name at the end of the selection or drops the indentation of the selected lines (SPEC-0043) (#933)
- Formatting follows `trim_trailing_whitespace` and `insert_final_newline` from `.editorconfig` (SPEC-0043) (#933)
- In C, C++, Ruby, Lua, Swift and R files, function and method names are coloured as functions, and YAML keys are coloured as keys instead of like their values (SPEC-0027) (#933)
- Debugging a Node.js program no longer ends IDECraft when a variable holds a function: its source shows on one line after the code (SPEC-0091) (#927)

### Security

- serde_with 3.24.0: serializing an empty sequence or map as a key-value map no longer panics (GHSA-7gcf-g7xr-8hxj) (#918)
- SSL mode `prefer` no longer falls back to an unencrypted connection without a word: a PostgreSQL, MySQL, MariaDB, SQL Server or Oracle server on another machine is reached only with TLS, and the error says how to give that server TLS; a server on this machine may still answer unencrypted, and Test Connection and the Database tool window then say "TLS: no" (SPEC-0016) (#879)
- SQL Server connections are encrypted on macOS too, at TLS 1.2 or newer, and `verify-full` checks the certificate against a CA file that the connection dialog now takes for SQL Server (SPEC-0116) (#879)
- MongoDB and Redis stores saved from the connection dialog with `prefer` use TLS when they are on another machine (SPEC-0310) (#879)
- The saved terminal history reaches an agent only with the `terminal-read` right, with secrets masked, and each read is written to the agent log. Before, `terminal_sessions` returned up to 1,000 saved lines per shell to any agent (SPEC-0205) (#935)
- The window toolkit's layout library is updated to taffy 0.9.2, which brings grid 1.0.1 with the fix for GHSA-38c5-483c-4qqp (integer overflow in `Grid::expand_rows`); IDECraft's own views do not use grid layout (#929)
- A CA file is the only trust anchor of a SQL Server connection too: a server whose certificate was not issued by a certificate in the file is refused before the login is sent, also when the system trusts the authority that issued it (SPEC-0116) (#883)
- Database connectors from WebAssembly plugins follow the connection's SSL mode: a connection without TLS only for `disable`, or for `prefer` to a server on this machine; elsewhere IDECraft makes the TLS for the plugin, with the mode's certificate checks and the connection's CA file (SPEC-0314) (#883)

## IDECraft v0.18.0 — 2026-11-16

Stage: alpha

### Added
- The Database tool window lists functions, procedures, triggers and types in folders of their own, and Show DDL opens their definition as the database states it; over MCP `object_definition` gives it, read-only (SPEC-0013, SPEC-0089) (#905)
- The MCP tool `schema_objects` names the kinds of objects a schema can hold with their counts and lists its sequences, functions, procedures, triggers and types on PostgreSQL, MySQL, MariaDB and SQLite, read-only (SPEC-0013) (#899)
- `file_diagnostics` takes `paths` and answers several files in one call, each with its findings or its own error, so one missing file no longer costs the others; files of one language server share one start of it (SPEC-0023) (#895)
- `git_repositories` lists the Git repositories of the workspace and those below it, each with its branch, its last commit and how many files are staged, changed, untracked or in conflict, read-only and without a right (SPEC-0032) (#895)
- `debug_sessions` lists the debug sessions an MCP server holds, with whether each is stopped, its thread, its debug adapter and whether it attached, so an agent that lost a session number can find it and stop it (SPEC-0054) (#890)
- `file_diagnostics` takes `min_severity` and returns only errors, or errors and warnings, as you ask (SPEC-0023) (#890)
- Every match of `search_in_files` has its end, `end_line` and `end_column`, so the length of a regular expression's match is known, also over a line break (SPEC-0029) (#890)
- After ⌘Z takes back a file change of a database rename or type change, the status bar says what the database keeps, and a popup at the caret offers to keep it or to open the dialog that renames it back (or changes the type back). Keep is preselected, Escape does the same, and nothing runs in the database before you confirm the dialog. The MCP tools `rename_sql_object` and `change_column_type` return the statement that takes the change back as `inverse_ddl`, and never run it themselves (SPEC-0164) (#886)
- Compare Schemas reads a PostgreSQL table's storage parameters, such as `autovacuum_enabled = false` and those of its TOAST table, lists a difference with the table, and the migration script creates a new table `WITH (…)` and sets or resets them on a changed one. The table's DDL shows them too (SPEC-0018) (#886)
- The Plan tab shows the plan as a diagram and as a flame graph by total cost, start-up cost or measured time, next to Tree and Raw; ⌥R goes through the four views (SPEC-0110) (#884)
- The properties of the selected plan step list every field the database reports, its share of the plan's cost and its hints; `explain_sql` returns them per step (SPEC-0110, SPEC-0020) (#884)
- Compare With… in the context menu of a table or view in the Database window, also in Tools › Database, compares it with one other table or view: of the same connection under another name, of another schema or of another connection of the same dialect. The Schema Diff tab and the migration script work as for whole schemas: dropping a column starts unchecked and needs a confirmation, and the script changes only the target object and names its schema. The MCP tool `compare_schemas` takes `source_object` and `target_object` for the same comparison (SPEC-0110, SPEC-0018) (#874)
- The export menu of the ER diagram (⌥E) offers yEd GraphML and draw.io after the PNG entries. Each file holds every table and view with its columns, keys and types, the boxes where you placed them and the lines with their routes and crow's feet. Like the other exports, it is written to `.idecraft/diagrams/` and copied, and nothing is sent anywhere. Table and column names stay plain text in the file, so a name cannot add markup to it. The MCP tool `er_diagram` returns both as `graphml` and `drawio` (SPEC-0111, SPEC-0022) (#867)
- Insert Live Template (⌘J; Ctrl+J; Code menu) lists the templates the language server offers at the caret — rust-analyzer's `tfn` and `tmod`, jdtls's `sout` and `main` — and Enter inserts one with its places to fill in; without one the status bar says "No live templates here" (SPEC-0072) (#816)
- ⇧Tab goes back to the previous place of an inserted template and selects what you typed there; Tab and Enter go on as before, now from the keymap in use (SPEC-0072) (#816)
- ⌘E (Ctrl+E) in the Switcher moves to the next file, as ⌃⇥ does (SPEC-0059) (#816)
- A folder used with IntelliJ IDEA in the older single-file format, with a `<name>.ipr` instead of `.idea`, opens with its modules, libraries and version control folders like one with `.idea` (SPEC-0049) (#864)
- Run configurations saved by IntelliJ IDEA in `.idea/runConfigurations`, in the `.ipr` and in the personal `workspace.xml` or `.iws` appear in the run list after those of `.idecraft/run.toml`, translated for Application, JUnit, Gradle, Maven, Python and Shell Script; nothing is written into `run.toml`, and they start only in a trusted project. A configuration IDECraft cannot translate, such as npm or a compound one, is named with the reason. Of `workspace.xml` nothing but its run configurations is used. The MCP tool `idea_project` lists them as `run_configurations` with the names of their environment variables, never the values (SPEC-0049) (#864)
- The facets of a module (Spring, Web, JPA and others) are read as hints of the frameworks it uses and listed by `idea_project` (SPEC-0049) (#864)
- What PostgreSQL reports while a statement runs, such as `RAISE NOTICE` and `RAISE WARNING` in a `DO` block, appears in Output under that statement's line as `NOTICE: …`. The MCP tool `run_sql` returns it per statement as `notices` (SPEC-0093) (#859)
- A `.sql` file that is not bound to a data source yet and reads like one dialect, for example MySQL with `DELIMITER` lines, gets a connection of that dialect preselected when you choose its data source, and the popup names the dialect. Running it on a connection of another dialect says so in the status bar (SPEC-0192) (#859)
- An open file follows its `.editorconfig` as soon as that is saved in IDECraft or changed by another program: indentation, tab width, the status bar's indent label, the save rules and the right margin switch within two seconds without reopening the file, and Reload All from Disk reads it at once. `max_line_length` draws the right margin at that column, and `max_line_length = off` draws none (SPEC-0137) (#852)
- Request files take `{{$random.integer(from, to)}}`, `{{$random.float(from, to)}}`, `{{$random.alphabetic(n)}}`, `{{$random.alphanumeric(n)}}`, `{{$random.hexadecimal(n)}}` and `{{$random.email}}`, generated afresh for each request. `to` itself never comes, and a generated address is always at example.com (SPEC-0046) (#843)
- Run All Requests in File is in the editor's context menu of a `.http` or `.rest` file (SPEC-0096) (#843)
- ⌥↩ (Alt+Enter) on a repeated word or a wrong article such as `an user` offers, after the correction, Ignore 'an user' and Disable rule. Ignore keeps the text in the project's `.idecraft/grammar-ignore.toml`, and that finding is no longer reported on the same text in the project. Disable rule turns the rule off in the project's inspection profile, where Settings can turn it on again. The MCP tool `fix_inspection` takes both by title, and `inspect_code` and `check_grammar` leave out the ignored texts (SPEC-0155) (#840)
- Tools › HTTP Client › Run All Requests in File (also in Find Action) sends every request of a `.http` file in order. A request that cannot go is named in Output with its reason, the others still go, and the Response tab shows the last response (SPEC-0096) (#815)
- Settings has a search field above the page list, and on the page shown each label that matches the search is framed (SPEC-0105) (#825)
- Each settings page with settings of its own has "Revert changes", which takes back what changed on that page since Settings opened, and "Restore defaults". A dot after a page in the list shows that it holds a setting changed from its default (SPEC-0105) (#825)
- Editor › Font lists the font families to choose from, has fields to type the size and line spacing, and shows a preview with text you can edit (SPEC-0129) (#825)
- Advanced Settings has a search of its own and "Show modified only" (SPEC-0337) (#825)
- The AI Chat draws answers as formatted text: headings, lists, tables, bold and italic, inline code and links, which open in the browser only after you confirm. Lines break between words. Code blocks show their language and the editor's colours, with Copy, Insert at Caret, Replace Selection and Apply… buttons, and long lines scroll sideways with a fade at the edge. Apply… first shows the diff against the open file, and Apply Changes makes the change as one undo step. The open file is offered as a chip below the conversation and is sent only after you click it. "+" attaches the file, the selection, problems, terminal output or the Git diff. The question field takes several lines (⇧↩), and has Send and, while an answer arrives, Stop with the seconds elapsed. The header names the model, and its tooltip shows the endpoint (SPEC-0138) (#829)
- Toggle Line Breakpoint (⌘F8; Ctrl+F8) on the line with a Java method's name sets a method breakpoint for that method, shown as a red square in the gutter; pressing it there again removes it. A method breakpoint can stop on entry, on exit after the method returned, or both, and can be switched off without removing it (SPEC-0146) (#800)
- Edit Breakpoint (⇧⌘F8; Ctrl+Shift+F8) or a right click on a breakpoint opens a small popup beside the line: Enabled, Suspend with All or Thread, the condition, and for a method breakpoint Method entry and Method exit. Enter keeps the changes, Escape drops them, and More (⇧⌘F8) opens the Breakpoints dialog with that breakpoint selected. On a line without a breakpoint the key opens the dialog as before (SPEC-0127) (#800)
- The Breakpoints dialog groups exception breakpoints by language (Java, Python, JavaScript, Native, Go), and each debug session uses its own language's settings. Every row has a check box that ⌥E switches at once. Suspend is a check box with All or Thread, and "Disable until hitting" is picked from the other breakpoints, with "After hit: Disable again / Leave enabled" (SPEC-0127, SPEC-0146) (#800)
- The MCP tool `set_special_breakpoints` takes `language` for one language's exception settings and, per method breakpoint, `entry`, `exit`, `enabled`, `file` and `line`; `saved_breakpoints` returns them (SPEC-0146) (#800)
- The Project tree and the editor tabs show the icon of the language a file is treated as: a script with `#!/usr/bin/env python3` shows the Python icon, and a file whose type you overrode or associated shows that type's icon. Overridden files carry a small mark. The list of file types shows an icon on each row and selects the exact match as you type (SPEC-0004) (#793)
- Kotlin editors mark classes, objects, functions and properties that nothing in the project uses — "Function 'helper' is never used" — the way Java editors do, also for public and top-level functions and properties. Uses count across Java and Kotlin both ways: a Kotlin function that only Java calls, a property that Java reads through `getName()` and a Java getter that Kotlin reads as `name` are not reported. `main`, annotated declarations (tests, `@JvmStatic`, `@JvmField`, Spring, `@Serializable`), `override` and `operator` functions, the properties of data classes, enum entries, companion objects, Ktor modules and the API folders of `.idecraft/entry-points.toml` count as used. ⌥↩ offers Safe delete and Suppress for declaration, class or file, which writes `@Suppress("unused")` or `@file:Suppress("unused")`; `@Suppress` now also hides IDECraft's other Kotlin warnings. Inspect Code, `reference_index` and `suppress_inspection` include the Kotlin findings (SPEC-0098, SPEC-0316). (#781)
- A folder that was used with IntelliJ IDEA shows its modules in the Project tree: the folders its `.idea` module files name are marked as modules (with the module's name when it differs from the folder's), sources, tests, resources and excluded folders, also without a Maven or Gradle build file. A build file still wins for its folders, and Synchronize reads them again. Nothing in `.idea` is changed. The MCP tool `idea_project` lists these folders under `folders` (SPEC-0049) (#785)
- Inline (⌥⌘N; Ctrl+Alt+N; Refactor menu) in a `.sql` file inlines the `WITH` query at the caret: each place that reads it gets the query in parentheses, keeping its alias or taking the query's name, and the definition is removed as one undo step. ⌥↩ offers the same. It needs no connection. A recursive query, one with a column list or `MATERIALIZED`, one that is written to and one that nothing reads are refused with the reason. The MCP tool `sql_refactorings_at` returns the edit as `inline` (SPEC-0152) (#782)
- Override File Type (Find Action, the editor tab menu and the Project tree's menu) makes a file a language of your choice, or plain text, whatever its name says; Revert File Type Override takes that back, and Associate with File Type… makes every file with the same extension a language. The list narrows as you type. Open editors switch their highlighting and comment character at once and keep their text, unsaved changes and undo steps. The choices are kept in the project's `.idecraft/file-types.toml`, so agents see the same (SPEC-0004) (#783)
- A script without an extension gets its language from its first line, such as `#!/usr/bin/env python3` or `#!/bin/bash` (SPEC-0004) (#783)
- The MCP tool `file_type` tells what language a file is treated as and why, and sets or removes overrides and file name patterns, as a dry run unless asked; `detect_language` follows them (SPEC-0004) (#783)
- Java editors mark classes, methods and fields that nothing in the project uses — "Method 'getCount()' is never used" — once the project's reference index is ready, also for public ones. The check runs in the background after you stop typing, counts what you have typed but not saved, and never holds up typing. `main` methods, annotated members, `toString` and the other platform methods, serialization members, overrides of library methods and a file's top-level class are never marked. ⌥↩ on a mark offers Safe delete and the Suppress options. Folders listed under `api` in `.idecraft/entry-points.toml` are treated as a library's public API. Inspect Code and the MCP tool `inspect_code` report them as before (SPEC-0098, SPEC-0316) (#768)
- Java files show three new weak warnings with a quick fix: an anonymous class of a functional interface that can be a lambda, a block lambda with one statement that can be an expression, and a lambda that only passes its parameters on and can be a method reference. The message names the method reference, and the anonymous-class fix goes straight to the shortest form. They are weak warnings, so the warning count of a file counts only likely mistakes. `inspect_code` and `fix_inspection` report and apply them (SPEC-0098). (#766)
- In Java, a local variable or parameter that gets a new value after its declaration, such as a loop counter, is underlined wherever it is named, without a language server; schemes that define the reassigned-variable colours set the line (SPEC-0027). (#766)
- Safe Delete… (⌘⌦; Alt+Delete; Refactor menu) deletes the declaration at the caret — with its comment, documentation and attribute lines — only after looking for its usages through the language server. Without usages it is deleted at once as one undo step; with usages a list shows them with Cancel selected, a usage opens when chosen, and only Delete anyway deletes. A declaration in a file that is not open is changed on disk with a Local History revision. In the Project tree it checks whether other project files mention the file's name before the usual Delete question. The MCP tool `safe_delete` does the same, as a dry run unless asked (SPEC-0095) (#758)
- Reformat File… (⌥⇧⌘L; Ctrl+Alt+Shift+L; Code menu) lists what IDECraft can do with the file: the selected text only, only the lines changed since the last commit, and Optimize imports. Formatting and optimizing are applied together as one undo step, and the list remembers your last choice (SPEC-0075) (#758)
- Force Refresh (⌥⇧⌘R; Ctrl+Shift+F5; File menu) reads the project again without trusting what IDECraft remembers: every open file is compared with the disk even when its time stamp did not change, the change markers re-read the last commit, and the Git state and run configurations are read again. Nothing is saved or discarded (SPEC-0059) (#758)
- Header/Source (F10; Navigate menu) switches between a C, C++ or Objective-C header and its source file by name, preferring the file in the nearest folders; several candidates are listed. The MCP tool `header_source` returns the candidates (SPEC-0071) (#758)
- Settings has the reference's outline: Appearance, System Settings, Notifications and Trusted Locations stand under Appearance & Behavior at the top, and Advanced Settings is the last page (SPEC-0337). (#755)
- Settings › System Settings: Confirm before quitting (off by default) makes ⌘Q and the menu ask "Quit IDECraft?" also when nothing is unsaved — scripts, agents and `idecraft quit` are never asked; Reopen the last project at start-up (on) can be switched off so IDECraft asks for a folder; Save files when the window loses the focus (off) saves a window's modified files as Save All does when you switch away (SPEC-0337). (#755)
- Settings › Notifications: Keep informational notes in the Notifications tool window can be switched off; failures are always kept (SPEC-0337). (#755)
- Settings › Appearance: Editor color scheme chooses IDECraft Dark, IDECraft Light, Islands Dark, Dark or Light for the editors, consoles and diffs apart from the theme; "Same as theme" keeps the theme's own (SPEC-0337). (#755)
- Settings › Advanced Settings lists the settings that have no page of their own — compact middle packages in the project tree, the largest chat attachment, the address for database problem reports — with their key, default and a reset; the dialog's search finds them by label, key or description (SPEC-0337). (#755)
- The MCP tool `set_ide_settings` takes `confirm_quit`, `reopen_last_project`, `save_on_frame_deactivation`, `notifications_log_info`, `editor_scheme` and `advanced` (keys of the Advanced Settings list, `null` resets); `ide_settings` lists the Advanced Settings rows under `advanced` (SPEC-0337). (#755)
- ER diagrams name the columns of every foreign-key line (`customer_id:id`, or `sku` where both sides use the same name), in the window and in the SVG and PNG exports. Tab and ⇧Tab select the boxes one after another, ⌥E opens the export menu, where ↑/↓ and Enter choose a format, and ⌥L puts the boxes back in their layout (SPEC-0111, SPEC-0022). (#747)
- The Plan tab has Tree and Raw: Raw shows the plan exactly as the database reported it, ⌥R switches. ↑/↓ or a click selects a step, which is then written out in full below the table, and ⌘C copies the plan. Explain Plan and Explain Analyze are in the context menu of a `.sql` editor, and the SQL toolbar's Cancel stops a running Explain Analyze (SPEC-0110). (#747)
- Compare Schemas… is in the Database tool window's context menu and compares the selected connection. The Schema Diff tab says which side becomes like which and has Swap, which compares again the other way round with every destructive statement unchecked, and Open Script. ↑/↓ and Space choose statements, and a destructive one still asks first. Cancel Schema Read (Tools › Database, or the SQL toolbar's Cancel) gives up a comparison or a diagram that is still reading, and nothing is written (SPEC-0110, SPEC-0111). (#747)
- Complete Current Statement (⇧⌘↩; Ctrl+Shift+Enter; Code menu) finishes the line you are on: it closes an open string and the parentheses and brackets the line leaves open, adds the semicolon in Java, JavaScript, TypeScript, C, C++, C#, PHP and Rust, gives an `if`, `for`, `while` and similar line its block, adds the colon to a Python block line, and puts the caret where the next statement starts. It reads the line, not a syntax tree, so a statement over several lines is completed on the caret's line only (SPEC-0056) (#752)
- Unwrap/Remove… (⇧⌘⌦; Ctrl+Shift+Delete; Code menu) lists the blocks around the caret that can be unwrapped — `if`, `for`, `while`, `do`, `try`, a bare block and others — innermost first, and removes the chosen block's opening and closing lines, keeping its body. Blocks followed by `else`, `catch` or `finally` are not offered yet (SPEC-0056) (#752)
- Class Name Completion (⌃⌥Space; Ctrl+Alt+Space; Code menu) shows only the suggestions for classes, interfaces, enums and structs. macOS may take ⌃⌥Space for switching the input source; the menu and Find Action reach it too (SPEC-0072) (#752)
- ⌃. (Ctrl+.) in the completion list inserts the selected suggestion and types a dot after it, after the parentheses of an empty call (SPEC-0072) (#752)
- In parameter info, ⌥↓ and ⌥↑ (Ctrl+Down, Ctrl+Up) highlight the next or previous signature when the call has several; the choice holds while you type (SPEC-0080) (#752)
- Inspect Current File (⌥⇧I; Alt+Shift+I; Code menu) inspects the active file at once, without the scope dialog. Run Inspection by Name… (⌥⇧⌘I; Ctrl+Alt+Shift+I; Code menu) lists every inspection under its language, filters as you type, and runs the one you choose on the scope you pick (SPEC-0098) (#752)
- In the Git log and a file's history, ⌃⌘A (Alt+Shift+A) lists every file the selected commit changed, also when the log shows one file's history; Enter opens the diff of the chosen file (SPEC-0086) (#752)
- ⌥⇧6 then T (Alt+Shift+6, T) shows the tooltips of the gutter icons on the caret's line — run marker, breakpoint, bookmark, folding and declaration marks — below the caret (SPEC-0294) (#752)
- Recompile (⇧⌘F9; Ctrl+Shift+F9; Build menu) builds only the module of the active file, or of the file selected in the Project tree: `mvn compile`, the Gradle module's `classes` task, `cargo build` in the crate or `go build .` in the package, in a Run tab of its own. The MCP tool `build_task` returns that step for a `file` (SPEC-0100) (#752)
- Introduce Parameter… (⌥⌘P; Ctrl+Alt+P; Refactor › Extract/Introduce) offers the language server's refactoring that turns the selected expression into a parameter of the method, as jdtls does for Java; servers without one say so. The MCP tool `code_actions` takes `refactoring: "introduce_parameter"` (SPEC-0095) (#752)
- Quick Evaluate Expression (⌥⌘F8; Ctrl+Alt+F8; Run menu) evaluates the selection or the expression at the caret in the paused debug session and shows the value below the caret, without touching the Debug window (SPEC-0091) (#752)
- ⌃⇧→ and ⌃⇧← (Alt+Shift+Right and Alt+Shift+Left) select the next and previous editor tab (SPEC-0059) (#752)
- The MCP tool `editor_action` has `complete_statement` and `unwrap` (with `level` for the block, 1 = innermost) (SPEC-0056) (#752)
- Lists go to their first and last row: Home and End, and on macOS ⌥↑ and ⌥↓, select the first and the last row in the popups and choosers (the list popups, Recent Files, the Switcher, File Structure, the branch popup, context actions, Show Usages and others) and in the lists of the tool windows (Find, Git log, Problems, TODO, Bookmarks, Endpoints, Spring, Profiler and others). In a popup with a text field Home and End move the caret while the field holds text. In the Project tree ⇧Home and ⇧End, and ⌥⇧↑ and ⌥⇧↓, extend the selection to the first and the last row (SPEC-0275). (#745)
- Custom Folding… (⌥⌘.; Ctrl+Alt+.; Navigate menu) lists the custom folding regions of the file by name and line, with the one around the caret selected, and puts the caret on the region you choose; Back returns (SPEC-0083). (#745)
- Type Info (⌃⇧P; Ctrl+Shift+P; View menu) shows the type of the expression at the caret, or at the start of a selection, below the caret. The type is read from the language server's hover, so what is shown depends on the server (SPEC-0077). (#745)
- Send EOF (⌘D; Ctrl+D, with the focus in the Run tool window) ends the input of the program in the selected tab: a program that reads its input to the end goes on and finishes by itself (SPEC-0087). (#745)
- Stop Background Processes… (⇧⌘F2; Ctrl+Shift+F2; Run menu) lists the background tasks of the window that are running and can be stopped — cloning a repository, opening a remote project, Find Usages, the TODO scan, a console statement, an answer of the AI Assistant — and stops the one you choose (SPEC-0061). (#745)
- A Notifications tool window on the right stripe (bell icon; View › Tool Windows, Find Action) lists the notes the status bar showed in this project window, newest first, with the time and how often a note came again; failures are marked. Clear All empties the list. The newest 100 are kept while the window is open, nothing is written to disk. Agents read the list with the MCP tool `notifications` (SPEC-0061). (#749)
- SQL scripts for MySQL and MariaDB can use the `DELIMITER` command: `DELIMITER //` before a procedure, `//` after it and `DELIMITER ;` again run as in the `mysql` client, and the `DELIMITER` lines are never sent to the server. The splitter also knows PostgreSQL's `E'…'` strings, nested `/* … */` comments in PostgreSQL, DuckDB and SQL Server, SQLite's `[name]` identifiers and MySQL's rule that `--` needs a blank after it (SPEC-0005)
- Indexes, sequences and named foreign keys in the Database tool window can be renamed with ⇧F6 (Shift+F6) or Rename… in the context menu, with the statement of the connection's database and the places in the project's SQL files; a database that cannot rename them says why. ⌘F6 (Ctrl+F6) or Change Column Type… on a column opens the type change (SPEC-0164)
- The MCP tool `rename_sql_object` renames sequences (`sequence`) and named constraints (`constraint` with `table`), and it and `change_column_type` return `notes` (what the statement risks) and `transaction` (whether it runs in one) (SPEC-0164)
- The Database tool window lists the sequences of MariaDB, DuckDB, Oracle and SQL Server databases, not only PostgreSQL's (SPEC-0116)
- The Find tool window has filters: Show Read Access (⌃R; Ctrl+R), Show Write Access (⌃W; Ctrl+W) and Show Import Statements (⌃I; Ctrl+I) hide the usages of their kind when switched off; calls and usages of unknown kind always stay. Directory Structure (⌃D; Ctrl+Alt+D) shows one row per folder instead of the package row, and Flatten Modules (⌃O; Ctrl+Alt+O) switched off puts a module with a dotted name below groups of its name parts. The keys act while the window has the focus (SPEC-0293). (#733)
- Exclude (Delete or Backspace in the Find tool window) strikes a usage, or every usage of a group, out of the result: it is no longer counted, and Next and Previous Occurrence pass it. Include (⇧⌫; Insert) takes that back. Export to Text File (toolbar button; Alt+O, on macOS ⌃O while Group by Module is off) writes the usages shown to a text file, without the excluded ones (SPEC-0293). (#733)
- Search Everywhere: Page Down and ⌘↓ (Ctrl+Down) select the first result of the next group, Page Up and ⌘↑ (Ctrl+Up) the first result of the current group and then of the group before (SPEC-0067). (#733)
- While parameter info is shown, Tab moves the caret to the next argument of the call and ⇧Tab to the one before. At the last and first argument the keys do what they do in the editor (SPEC-0080). (#733)
- Show Source (⌘↩; Ctrl+Enter) opens the file selected in the Project tree, or the usage selected in the Find tool window, and leaves the focus where it is. Copy… (F5; Refactor menu) asks for a name and copies the selected file or folder beside the original (SPEC-0275). (#733)
- Show List of Tabs (⌃⇧↓; Alt+Down) lists the tabs of the focused Terminal or Run tool window and selects the one you choose (SPEC-0167). Go to Mnemonic… (⌥⌘F3; Ctrl+Shift+F11; Edit › Bookmarks) lists the bookmarks that have a mnemonic and opens the chosen one (SPEC-0331). (#733)
- New Scratch File… (⇧⌘N; Ctrl+Alt+Shift+Insert; File menu) creates an empty file of a chosen kind in your scratches folder and opens it; the files are named `scratch`, `scratch_1`, `scratch_2` … and belong to no project (SPEC-0059). (#733)
- Activate Next Window and Activate Previous Window (⌘` and ⇧⌘`; Window menu) step through every window of IDECraft, not only the project windows (SPEC-0094). Show Filter Popup (⌃⌥F; Ctrl+Alt+F) opens the filter menu of the find bar (SPEC-0065). (#733)
- Run configurations have a template per type. In Run › Edit Configurations…, "Edit templates per type…" below the list shows the types (Command, Shell script, Node.js file, npm script, Python file, Cargo, Maven, Gradle, Go test, pytest). The template of a type holds what a new configuration of that type starts from: the interpreter and its options, the working directory, the environment, the instance switch, the before-launch list and the timeout. Add copies the template into the new configuration. Configurations that exist are not changed, and a template starts nothing by itself. Templates are stored in `.idecraft/run.toml` as `[template.<type>]`; a file without them reads as before (SPEC-0327, SPEC-0047). (#731)
- Folders of run configurations can be made, renamed and removed in the Edit Configurations dialog. New Folder makes a folder, a click on a folder shows its name to change and Remove Folder, and the folders under a configuration's Folder field put it into a folder or take it out with one click. Removing a folder keeps its configurations; they are listed on their own again. A folder is written to `run.toml` with its first configuration (SPEC-0327). (#731)
- The before-launch task Open browser can wait for a port: `browser wait=3000 http://localhost:3000` in the form, `{ browser = "…", wait_port = 3000 }` in `run.toml`. The page is opened once that port of this machine accepts connections. If the program ends first, or after 60 seconds, the page is not opened and the Run tab says why. Only http and https pages and pages of the project are opened, as before (SPEC-0047). (#731)
- The MCP tool `run_configuration_edit` has `set_folder`, `rename_folder`, `remove_folder` and `set_template`, and `add` takes a `type` to start from that type's template. `run_configurations` lists the folders, the types and the templates. Writing still needs the `run` and `write` rights and a trusted project; a template with problems is refused and the file stays as it was (SPEC-0327, SPEC-0047). (#731)
- The project popup in the main toolbar has New Project… (an empty folder, optionally with a Git repository), Clone Repository… (an HTTPS or SSH address, progress and Cancel; the clone opens with the trust question) and an Open Projects section that brings another project's window to the front. Addresses with a password or token are refused; credentials stay in the credential helper or the SSH agent. Agents get `clone_repository` and `new_project`, each with a dry run first (SPEC-0094). (#726)
- Custom folding regions: the lines between `// region Name` and `// endregion` fold as one region that shows its name. `//region`, `# region` and `#region` in languages with `#` comments, `<!-- region Name -->` in markup, and `<editor-fold desc="Name">` … `</editor-fold>` in a comment work the same way, and regions nest. A marker without a partner folds nothing (SPEC-0083). (#727)
- Expand Doc Comments and Collapse Doc Comments (Code › Folding, Find Action) open and fold the documentation comments of a file: `/** … */` comments and runs of `///` lines (SPEC-0083). (#727)
- Code › Folding lists every folding action: Expand and Collapse, the recursive pair, Expand All and Collapse All, Expand to Level and Expand All to Level 1–5, the documentation comment pair, Fold Selection / Remove Region and Fold Code Block (SPEC-0083). (#727)
- Editor › General › Code Folding has *Show code folding arrows*: `on hover` (the default) or `always`; `folding_arrows` in the settings file and in `set_ide_settings` (SPEC-0083). (#727)
- The MCP tool `editor_action` has `collapse_all`, `expand_all`, `collapse_recursively`, `expand_recursively`, `expand_all_to_level` and `expand_to_level` (with `level`), `collapse_doc_comments` and `expand_doc_comments`. Each returns in `folds` the regions the action leaves folded, with the text shown in their place; no file is written. `folding_ranges` lists custom regions and gives every region its `collapsed_text` (SPEC-0083, SPEC-0030). (#727)
- Merge conflicts: the Result column of the merge view is a text you can edit. Click into it and type, delete, select, copy, cut and paste; Undo and Redo (⌘Z, ⇧⌘Z; Ctrl+Z, Ctrl+Shift+Z) take back edits and choices alike and belong to the merge of that file only. An open conflict shows its base text until you resolve it. Typing inside it resolves it by hand. Apply writes exactly the text of the Result column; if that text still has conflict markers, IDECraft asks first. Nothing is written to disk before Apply (SPEC-0101). (#723)
- Merge conflicts: `»` and `«` between the columns take the left or right side of a conflict or change, `×` ignores it. Taking a side resolves the conflict in one step; the other side can still be appended below it. Ignoring both sides keeps the base text, and `×` on a change that does not conflict puts the base text back. These controls replace the Left, Both and Right buttons in the Result column (SPEC-0101). (#723)
- Merge conflicts: words that differ inside a changed line are marked in the two side columns. F7 and ⇧F7 move to the next and previous change or conflict, and the header counts the changes and the conflicts still open (SPEC-0101). (#723)
- The MCP tool `git_resolve_conflict` called with only `path` returns the result text as the merge view holds it and every conflict with its lines and its base, ours and theirs text. `choices` resolves single conflicts with ours, theirs, both, base, the word-by-word merge or a text. Writing is refused while a conflict would stay open (SPEC-0101). (#723)
- Undo and Redo in the Project tree take back and repeat file operations: New, Rename, Paste of cut or copied files, and Delete. With the focus in the tree, ⌘Z (Ctrl+Z) asks first, naming the operation and the path; ⇧⌘Z (Ctrl+Shift+Z) makes it again. A deleted file or folder comes back with its content, tabs follow a renamed or moved file, and the tab of a file that goes closes. The text in the editor is never touched from the tree. Edit › Undo and Redo name the step while the tree has the focus. The history holds 100 steps and ends with the project window (SPEC-0275, SPEC-0057). (#722)
- The history of a file outlives its tab: after closing and opening a saved file again, Undo still takes back the edits made before, and Redo the steps undone before. The history is dropped when the file on disk no longer holds the same text (SPEC-0057). (#722)
- The MCP tool `file_operation_undo` lists the file operations of the Project tree that can be undone and redone, and takes the next one back or makes it again. `undo` and `redo` need the `write` right and are written to the agent log; the tool takes no path and no content (SPEC-0275). (#722)
- Cut up to Line End (⌃K in the macOS keymap, Find Action everywhere) cuts from the caret to the end of the line and puts the text on the clipboard. At the end of a line it takes the line break, so the next line joins. Pressed several times at one place, the cuts add up on the clipboard and one paste brings them all back. Every caret cuts; a read-only file and the clipboard stay as they are (SPEC-0057). (#715)
- Overwrite mode: Insert (Toggle Insert/Overwrite in Find Action) switches an editor between inserting and overwriting. In overwrite mode typed characters replace the ones after the caret up to the end of the line, the caret is a block, and the status bar shows Overwrite; a click there switches back. The mode belongs to one editor and is not saved (SPEC-0057). (#715)
- Auto-Indent Lines (⌃⌥I, Ctrl+Alt+I) gives the selected lines, or the caret's line, the indentation their brackets ask for, in languages with braces; without a selection the caret then moves one line down. In other languages nothing changes and the status bar says that there is no rule (SPEC-0057). (#715)
- Context Info (⌃⇧Q, Alt+Q) shows the line of the method or class the caret is in at the top of the editor when that line is scrolled out of view. Pressed again it shows the next declaration outwards; a caret move, a scroll or Escape takes it away (SPEC-0057). (#715)
- Fold Code Block (⇧⌘., Ctrl+Shift+.) folds the innermost `{…}` block of a Java file around the caret and, pressed again, the next one outwards. Fold Selection / Remove Region (⌘., Ctrl+.) folds the selected lines as a region of their own; without a selection it opens the fold on the caret's line or folds the region around the caret (SPEC-0083). (#715)
- Increase Font Size in All Editors (⌃⇧., Alt+Shift+.) and Decrease Font Size in All Editors (⌃⇧,, Alt+Shift+,) change the editor font size of the settings by one, between 8 and 40. The status bar names the new size, or the limit (SPEC-0129). (#715)
- The MCP tool `editor_action` has `cut_to_line_end`, `type` with `overwrite`, `auto_indent_lines`, `context_info`, `fold_block`, `fold_selection`, `increase_font_size` and `decrease_font_size`. None of them writes a file, the clipboard or the settings; `editor_keystrokes` carries out ⌃K, Insert and ⌃⌥I (SPEC-0057, SPEC-0083, SPEC-0129). (#715)
- Changelists: the Commit tool window sorts the changed files into named changelists. One list is active and takes new changes; a file is in exactly one list, and a list stays when it becomes empty. New Changelist…, Edit Changelist… (F2 or Shift+F6), Set Active Changelist (Ctrl+Space), Delete Changelist and Move to Another Changelist… (⇧⌘M, Alt+Shift+M) are in the Changelists menu of the window's toolbar and in Find Action; the keys act while the Commit tool window has the focus. Deleting a list moves its files to the active list. Each list has a checkbox for its files, and a commit takes the committed files out of their lists. Changelists belong to the IDE, not to Git: IDECraft keeps them in `.idecraft/changelists.toml`, which the generated `.idecraft/.gitignore` lists. Lines of one file in different lists, shelving and changelist comments are not part of this (SPEC-0335). (#706)
- The MCP tool `git_status` reports the `changelist` of each change. The new tool `changelists` lists the changelists and creates, renames, activates and deletes them and moves files between them. Every change is a dry run unless `dry_run` is false, and then needs the `write` right (SPEC-0335). (#706)
- Copy Reference (⌥⇧⌘C, Ctrl+Alt+Shift+C; also in Find Action) copies a reference to the symbol the caret is in, from the language server's symbols of the file: `shop.Cart#total` in Java and Kotlin, `shop.cart.Cart.total` in Python, `crate::cart::Cart::total` in Rust. Where there is no symbol to name — outside every symbol, in other languages, without an answer from the language server — it copies the file's path and the caret's line, `src/notes.txt:12` (SPEC-0332). (#704)
- Copy Path/Reference… has three more rows, each also an action in Find Action: Path with Line Number, Path from Source Root (the path below the source folder of a Java or Kotlin project) and Copy Reference. While the Project tree has the focus the popup and the path actions copy the paths of the selected files and folders, one line per item. The Project tree's menu has Path From Source Root, a tab's menu also Path With Line Number and Copy Reference. The status bar names what was copied (SPEC-0332, SPEC-0275, SPEC-0059). (#704)
- The MCP tool `editor_action` has `copy_reference`, `copy_path_with_line` and `copy_source_root_path`, which return the text the action would copy in `copied` (SPEC-0332). (#704)
- Close Project, Close All Projects and Close Other Projects (File menu, Find Action) close the current project window, every project window, or all but the current one. Before anything closes, unsaved files and running work of those projects are named once in one question: Save All and Close, Close Without Saving or Cancel; when only something is running, Stop and Close or Cancel. A file that cannot be saved keeps every window open. Closing stops the windows' run configurations, tests and debug sessions, and each closed project moves to the front of the recent projects. After the last project window IDECraft shows the folder chooser; cancelling it quits. With a single window, Close All Projects and Close Other Projects only say in the status bar that they are not available (SPEC-0094). (#699)
- The MCP tool `close_project` closes this project's window, every other one or all of them. It defaults to a dry run that names the projects, their unsaved files and running work. Closing needs the `quit` right, and with pending work `pending=save_all` (also needs `write`) or `pending=discard`. It is written to the agent log. A closed project is no longer served by the MCP server over HTTP. UI automation declares the three actions as quitting (SPEC-0094). (#699)
- Search Everywhere has an Endpoints tab. Endpoint… (Navigate and Find Action; no shortcut in the bundled keymaps) opens it, Tab reaches it from the other tabs. Typing finds the HTTP endpoints the Endpoints tool window lists — every framework it knows — by a part of the path (`orders`, `api/ord`), by the handler's name, or by a method and a path (`GET users`; `POST ` alone lists the endpoints of that method). Paths that match come before handlers; a row shows methods, path, handler and file, and Enter opens the handler's declaration (SPEC-0067, SPEC-0103). (#693)
- The MCP tool `endpoints` takes `query` and returns the matching endpoints, best first, with the same matching as the Endpoints tab (SPEC-0103). (#693)
- Thirteen more actions of the bundled keymaps exist under their ids, so their keys, Find Action and the Keymap settings page reach them. In the Project, Database, test and Build Tools trees, Expand Tree Node and Collapse Tree Node (numpad + and −) follow the keymap, and Fully Expand Tree Node (numpad *) opens the selected node with everything below it, at most 200 nodes. Expand All and Collapse All (⌘+ and ⌘−, Ctrl++ and Ctrl+−) press the buttons of the tree that has the focus: Project, Commit, Find, the test tree and Build Tools, and Collapse All in the Database tree; in the editor the keys fold as before. The MCP tool `project_tree` takes `expand_all` and `collapse_all` (SPEC-0275). (#685)
- File Path (⌥⌘F12, Ctrl+Alt+F12) shows the open file in Finder or the file manager, or the selection of the Project tree while the tree has the focus. New in This Directory… (⌃⌥N, Ctrl+Alt+Insert) opens the New menu for the folder of the open file without going to the tree. Open in Right Split (⇧↩) opens the file selected in the Project tree in the right split (SPEC-0275). (#685)
- Text… (Navigate; ⌥⇧⌘E, Ctrl+Alt+Shift+E) opens Search Everywhere on its Text tab (SPEC-0067). Browse Query History (⌥⌘E, Ctrl+Alt+E) opens and closes the query history of a SQL file (SPEC-0093). (#685)
- HTTP client: `.http` and `.rest` files are coloured like the other languages — method, URL, headers, separators, comments, variables and a JSON body — and each request has a ▶ mark in the gutter that sends it. Tools › HTTP Client › Send Request at Caret runs the request at the caret, also from Find Action. A response with an error status names its class in Output ("404 Not Found · client error"); red stays for requests that got no answer (SPEC-0096). (#686)
- The menus reach more of what IDECraft already does. Edit has Search in Selection Only (for the open search bar), a Find Usages submenu with Find Usages, Show Usages, Find Usages in File and Highlight Usages in File, Extend Selection and Shrink Selection, Indent Selection and Unindent Line or Selection. Navigate has Text…, which opens Search Everywhere on its Text tab (⌥⇧⌘E in the macOS keymap; the action is new), Last Edit Location and Next Edit Location, a Navigate in File submenu with Next Method and Previous Method, and Jump to Navigation Bar. File has Plugins…, which opens the Plugins page of Settings (SPEC-0124). (#688)
- Edit has six more editing commands, also in Find Action. Sort Lines and Reverse Lines reorder the selected lines, or all lines of the file without a selection; sorting compares whole lines, capitals before small letters. Transpose swaps the characters around the caret (at the end of a line the two before it) and, with several selections, moves each selected text on to the next selection. Add Carets to Ends of Selected Lines (⌥⇧G, Alt+Shift+G) puts a caret at the end of every line of the selection. Convert Indents › To Spaces and To Tabs rewrite the indentation of the selected lines or of the whole file with the file's tab width and say in the status bar how many lines changed. Each command is one undo step and keeps the file's line breaks; a read-only file stays unchanged (SPEC-0332). (#690)
- Copy Path/Reference… (Edit) lists the absolute path, the file name and the path from the project folder of the file in the editor and copies the chosen one; Absolute Path, File Name and Path from Content Root are also actions of their own in Find Action (SPEC-0332). (#690)
- The MCP tool `editor_action` has the new commands: `sort_lines`, `reverse_lines`, `transpose`, `add_carets_to_line_ends`, `indents_to_spaces` and `indents_to_tabs` (with `tab_size`), and `copy_absolute_path`, `copy_file_name` and `copy_content_root_path`, which return the text the action would copy (SPEC-0332). (#690)
- The TODO tool window lists the TODO and FIXME notes in the comments of the project's own files: `todo` or `fixme` as a word, in any mix of upper and lower case, from the word to the end of the line, with deeper-indented comment lines below it joined to it. View › Tool Windows › TODO and Find Action open it at the bottom; the bundled keymaps give it no shortcut. The tabs Project and Current File choose the scope. The tree shows folders, files and items with their counts, and a preview shows the source around the selected item. Enter, F4 or a double click opens the place; Next Occurrence and Previous Occurrence step through the items. Group by Modules (⌃M, Ctrl+Alt+M), Group by Packages (⌃P, Ctrl+Alt+P) and Flatten Packages (⌃F, Ctrl+Alt+C) act while the window has the focus; All, todo and fixme filter by pattern. The list follows saves, unsaved text in open editors and changes on disk while the window is shown. Comments are told from code by the file's grammar; plain-text files are searched as a whole, and files of types without a grammar are not searched but counted below the tree. At most 5 000 items are listed. Not available in remote projects (SPEC-0334). (#701)
- The MCP tool `todo_items` returns the TODO items to agents: for the project or one file, for both patterns or one, with a limit; each item has its path, line, column, pattern and text (SPEC-0334). (#701)
- Commit Message History (⌃M in the message field of the Commit tool window; also in Find Action) lists the messages you committed with in this project, newest first, and Enter or a click puts the chosen one into the field; one Undo brings back what was typed before. IDECraft keeps the last 25 messages of the Commit tool window, each once, in `.idecraft/commit-messages.toml`, which the generated `.idecraft/.gitignore` lists; commits made outside the window are not in it. In the rest of the Commit tool window ⌃M stays Group By Module (SPEC-0063). (#698)
- The MCP tool `git_commit` takes `message_history: true`: it commits nothing and returns the commit messages of the Commit tool window, newest first (SPEC-0063). (#698)
- Window › Layouts keeps arrangements of the tool windows under names of your own. Save Current Layout as New… saves which tool windows are shown, their sides, order, sizes and view modes, the stripes and the focused tool window; the editor's splits and tabs are not part of a layout. Each saved layout has a submenu with Apply, Rename… and Delete…; the selected one has a ✓ and offers Restore and Save Changes instead. Restore Current Layout (⇧F12) brings the selected layout back as it was saved, and Default is the built-in layout, which cannot be changed or deleted. Names have 1 to 64 characters without `/` and `\`, and two layouts cannot differ only in capitals. The layouts belong to you, not to a project: they are kept in `window-layouts.json` in the settings folder (schema in `docs/formats/`). A file that cannot be read leaves the default layout and says so in the status bar (SPEC-0333). (#696)
- The MCP tool `window_layouts` lists the saved layouts and saves, applies, restores, renames and deletes them. Every change is a dry run unless `dry_run` is false, and then needs the `write` right (SPEC-0333). (#696)
- The diff viewer has more actions of the bundled keymaps; Find Action lists them under Diff and the Keymap settings page shows their keys. Accept Left Side (⌃⌘→, Ctrl+Alt+R) and Accept Right Side (⌃⌘←, Ctrl+Alt+A) take the current difference from one side into the other: against HEAD, a branch or a commit only into the working copy, between two compared files in both directions. In an open editor this is one undo step and nothing is saved; the lines taken get the line breaks of the file they go into (SPEC-0084). (#695)
- Compare Next File and Compare Previous File (⌃⇧→ and ⌃⇧←, Alt+Shift+Right and Alt+Shift+Left) show the diff of the next or previous changed file. F7 on the last difference of a file says that another press goes to the next file, and the second press shows it; ⇧F7 on the first difference does the same towards the previous file. Select Opposite Diff Pane (⌃⇧Tab) switches the current pane of the side-by-side view, and Show Diff Settings Popup… (⇧⌘D, Ctrl+Shift+D) switches between the side-by-side and the unified view (SPEC-0084). (#695)
- The MCP tool `compare_files` lists the `changes` of two files and takes one over with `apply` and `take`. `dry_run` defaults to true and returns the text the other file would get; writing needs the `write` right (SPEC-0084). (#695)
- File › File Properties changes a file's line separators, encoding and read-only state; the actions are also in Find Action. Line Separators converts the open file, or the files selected in the Project tree, to CRLF, LF or classic CR; mixed line breaks are normalised, the status bar says how many changed, and in an open editor the conversion is one undo step. File Encoding lists UTF-8, UTF-16LE, UTF-16BE, ISO-8859-1, windows-1252 and US-ASCII and asks whether to reload the file in the chosen encoding or to convert it, with Cancel as the default answer; a reload that would drop unsaved changes and a conversion that cannot write every character ask a second time, and a reload is only offered when every byte of the file is valid in the encoding. Add BOM and Remove BOM set the byte order mark of a UTF-8 file. Toggle Read-Only Attribute sets or clears the file's write permission (the read-only attribute on Windows), and the editor follows. A click on the line separator or the encoding in the status bar opens the same lists. Folders, binary files, files over 20 MiB, files outside the project and files of a remote project are refused with the reason (SPEC-0336). (#710)
- The MCP tool `file_properties` reports a file's encoding, line separators and read-only state and changes them with `set_line_separator`, `convert_encoding`, `reload_encoding` and `set_read_only`. Each change is a dry run unless `dry_run` is false, then needs the `write` right and is written to the agent log; a conversion that loses characters also needs `lossy: true` (SPEC-0336). (#710)
- Configuration keys in Spring, Jakarta EE, Quarkus and Micronaut projects: Go to Declaration (⌘B, Ctrl+B) on a key in `@Value("${…}")`, `@ConfigProperty`, `@Property` or the prefix of `@ConfigurationProperties` and `@ConfigMapping` opens the line of `application*.properties`, `.yml` or `.yaml` that defines it — also in a profile's file, in a document of a multi-document YAML file and for a key written in camel case where the code uses kebab case. Several defining lines open a chooser with file, line, profile and value. From a key in the configuration file, Go to Declaration leads back to the code that reads it. Find Usages and the usages popup list those places, and quick documentation shows the key's value, its defining lines and how often it is read (SPEC-0115, SPEC-0134). (#725)
- The Java editor shows the value of a configuration key in place of its `${…}` placeholder, so `@Value("${shop.name}")` reads `@Value("Corner Shop")`. The text is not changed, and a placeholder under the caret is shown as written. The value is the one of the default profile, or of a profile the configuration itself switches on (`spring.profiles.active`, `quarkus.profile`, `micronaut.environments`). Switch it off with *Show configuration values in place of ${…} placeholders* on the Editor settings page (`config_values`) (SPEC-0115, SPEC-0134). (#725)
- Gutter marks for beans and injection points in Spring, Jakarta EE, Quarkus and Micronaut projects: `●` on a bean class, a `@Bean` or producer method leads to the places the bean is injected, `→` on an injection point leads to the beans that fit. One target opens directly, several open a chooser (SPEC-0115, SPEC-0134). (#725)
- The Spring tool window narrows its beans by typed text and by kind, and a panel beside the list shows what the selected bean needs and which beans need it; a click opens that bean (SPEC-0115). (#725)
- The MCP tool `config_key` returns the defining lines, the usages and the value of a configuration key, by name or by a place in a Java or configuration file. `spring_beans` returns the gutter marks and shown values of a file with `path`, the dependencies and dependents of a bean with `bean`, and counts `main_beans` and `test_beans`. `set_ide_settings` has `config_values` (SPEC-0115, SPEC-0134). (#725)
- The MCP tool `replace_text_in_file` replaces a text in a project file as the window shows it, saved or not. Without `replace_all` the text must occur exactly once; otherwise nothing changes and the answer names how many places there are and on which lines. It is a dry run unless asked and writes through the open editor as one undo step (SPEC-0006) (#830)
- The MCP tool `list_files` takes `glob`, such as `*.rs` or `src/*Test.java` (SPEC-0006) (#830)
- The MCP tool `editor_selection` returns the path, range and text of the selection in the focused editor of the running window, with secrets masked (SPEC-0006) (#830)
- The MCP tool `build_project` runs what Build Project runs and returns each step's outcome and the compilers' errors and warnings with file, line and column. It is a dry run unless asked and needs the `run` right and a trusted project (SPEC-0006, SPEC-0100) (#830)

### Changed
- Outside contributions can be merged under the new IDECraft Contributor License Agreement: you keep your copyright, accept the CLA with one sentence in your first pull request and sign off your commits (#901)
- The Plan tab keeps its view switches and hints at the top while the plan below them scrolls. Several hints take one line with the first and how many more there are; a click or ⌥H shows them all (SPEC-0110) (#893)
- The plan's diagram fits the space below the switches when you show it and whenever the tool window changes size; the 100 % switch shows it at full size (SPEC-0110) (#893)
- The call, type and method hierarchies and Go to Super Method over MCP give places in the project as paths relative to it, like the other tools; places outside it keep their full path (SPEC-0082) (#890)
- `test_connection` and `remove_connection` take the connection as `connection`, like every other database tool; `id` still works (SPEC-0108) (#890)
- ⌘⏎ or ▶ in a `.sql` file without a data source opens the list of connections at once, with a connection of the dialect the file reads like preselected, and runs as soon as you choose one. Before, the status bar only pointed to the Database window and you had to press ⌘⏎ again (SPEC-0192) (#886)
- Running one statement after a script replaces only that statement's result tab, in its place, and keeps the tabs of the script's other statements; running the whole script again still replaces them all. Pinned tabs stay as before (SPEC-0190) (#886)
- Explain Analyze runs every statement, also a read, in a transaction that is rolled back; on MySQL and MariaDB a change to a table without transactions is named in a hint (SPEC-0020) (#884)
- Name, symbol, wordmark, logo and app icon are not under the code licence; TRADEMARKS.md alone governs them, and the release of 2026-11-07 under the former licence is withdrawn (#872)
- Local History (Show History) is titled with the file, "Local History: Inventory.java". Each entry names the change and when it was made, "Change · 2026-11-15 13:56" or the refactoring's name, and shows the file as it was before that change against the current text, so the newest entry shows the last change; Revert puts that state back. Typing narrows the list to the entries whose earlier state contains the text, ⌫ shortens it and Escape clears it. Create Patch copies a unified patch to the clipboard, the comparison has Previous Difference and Next Difference buttons, and an added or deleted line is also marked on the other side's empty row (SPEC-0085) (#811)
- The breakpoint popup and the Breakpoints dialog show a line breakpoint's Enabled, Suspend and All/Thread by one rule, so a change applied in one is what the other shows. Screen readers and agents that drive the window can find the popup's switches (Enabled, Suspend, All, Thread, Method entry and Method exit) by name, with their state, as they can the dialog's (SPEC-0127) (#849)
- With several HTTP environments and none chosen, a request that uses a variable of one is no longer sent with the first environment: Output names the environments, and "Env: none ▾" in the Services window opens a list to choose from. The choice holds for each request file, a single environment is used as before, and a request that needs no environment still goes. The MCP tools `http_requests` and `send_http_request` refuse such requests without `environment` and name the environments (SPEC-0102) (#843)
- A request URL without a scheme, such as `127.0.0.1:8080/api` or `{{host}}/users`, is sent over `http://` instead of being refused. A URL with a scheme keeps it (SPEC-0046) (#815)
- The Breakpoints dialog shows All chosen while Suspend is on, as the popup does. Its switches (Enabled, Suspend with All and Thread, the two log options and Remove once hit) form a vertical list of check boxes, and the keys stay the same (SPEC-0127) (#815)
- In Settings, the − and + buttons of Editor › Font are named by what they change ("Increase Size", "Decrease Line spacing"), and they, the values next to them and the Protected branches field of Version Control can be found by name by screen readers and agents that drive the window (SPEC-0129, SPEC-0150) (#818)
- Add Selection for Next Occurrence (⌃G) and Select All Occurrences (⌃⌘G) from a caret without a selection match whole words only, so in `x xz x` they select the two `x` and not the one in `xz`. A selection you made yourself still matches its text anywhere (SPEC-0025) (#812)
- Pasting several lines at one caret in a plain-text file indents every line after the first to the caret's column. A rectangle copied in column mode and pasted at the end of a line keeps its shape on new lines below (SPEC-0025) (#812)
- The breakpoint popup (⇧⌘F8) is headed by the kind of breakpoint with its place under it, shows Enabled, Suspend, Method entry and Method exit as check boxes and All/Thread as options with All chosen, groups a method breakpoint's entry and exit under Watch, and its condition field expands with ⇧↩ and recalls the conditions used last with ↑/↓. Method breakpoints are drawn as diamonds in the gutter (SPEC-0127, SPEC-0146) (#805)
- Add Selection for Next Occurrence (⌃G) and Select All Occurrences (⌃⌘G) keep the caret where it stood in the word: from a caret at the start of a word, every added caret stands at the start of its occurrence; after a selection made backwards, every caret stands at its start (SPEC-0025) (#795)
- Find Action and the tab and Project tree menus offer Override File Type only for a file without an override, and Revert File Type Override only for one with it (SPEC-0004) (#793)
- The documentation presents IDECraft as an IDE AI harness. The README is rewritten: what the idea was, what the goal is now, how far the project is and what comes next; the agent side with its rights, its limits and two known gaps that are being fixed, with examples you can run; the status of every feature by area; what the remote paths enforce; and the known gaps. ARCHITECTURE.md and CONTRIBUTING.md match `main` again (29 crates, 308 MCP tools, 13 rights, the checks before a commit). CONTRIBUTING.md says what an outside reader can do today; the notes on batch merges and the window self-test moved to `docs/testing/CHECKS_AND_SELFTEST.md`. New: SECURITY.md with a private way to report vulnerabilities, a code of conduct and a roadmap in English (`docs/public/ROADMAP.md`). (#717)
- The project's licence is PolyForm Shield 1.0.0 instead of MIT OR Apache-2.0: IDECraft is source-available and free to use, privately and at work; providing a product that competes with it needs the consent of the licensor, Damien Frigewski, who takes licence requests by e-mail (README, `LICENSING.md`). Third-party parts keep their licences (`LICENSE.md`, `LICENSING.md`, `THIRD-PARTY-NOTICES.md`, ADR-0032). (#717)
- Settings › Trusted Locations moved from Build, Execution, Deployment to Appearance & Behavior (SPEC-0278). (#755)
- A program started from the Run tool window now has an open input, so that Send EOF can end it. A program that reads its input waits for it, as in a terminal, until Send EOF, Stop or the configuration's timeout; before, it read the end of its input at once. Tools that read their input only when they are given one behave like that too. Runs on a remote host and runs started by agents are unchanged (SPEC-0087). (#745)
- The Structure tool window has the open New UI structure icon on its stripe button. The Build tool window gets its stripe button only once the project has a Maven or Gradle build file, a build ran, or the window was opened. The "+" in the Project window's header carries a small menu marker, as it opens the New popup (SPEC-0061). (#749)
- While the run widget shows "Current File", Run and Debug in the main toolbar are grey and do nothing when the current file offers nothing to run, such as a text file or no file at all; their tooltip says so (SPEC-0061). (#749)
- The connection dialog says under the system how far IDECraft has tested it: "Tested with" and the version for supported systems, that a Beta system has not been tested against a server, and for SQL Server and Oracle that their live tests do not run on every build (SPEC-0116)
- A SQL file that a rename changes without an open editor gets a local history revision before and after the change, so Show History has the old text; the status bar says how to take the changes back (SPEC-0164)
- Agents' edits now land in your open editor. When an agent changes a file you have open, through the window's MCP server, the change appears in the editor as one step that Undo (⌘Z; Ctrl+Z) takes back. A file without unsaved changes is saved with it; a file with unsaved changes keeps them, next to the agent's edit, until you save. The disk is no longer written behind the editor. This holds for generated code, IDECraft's own quick fixes and suppressions, copyright notices, Optimize Imports, ESLint fixes, Prettier and restoring a local history revision (SPEC-0220). (#750)
- Agent tools that compute their change from the saved file refuse a file that is open with unsaved changes and say to save it first: refactorings and formatting through a language server, file operations, Git operations that change the working tree, SQL renames in files, resource bundles and exports into the project. Nothing is overwritten (SPEC-0220). (#750)
- Agents' renames, code actions, formatting and refactorings now work on files with unsaved changes. Rename, code actions, formatting, Change Signature, Override Methods, Delegate Methods, Extract Interface, Extract Superclass and Pull Members Up work on the text your editor shows, so what you typed but did not save is renamed or formatted too. Every open file that the change touches gets it in its editor as one step that Undo (⌘Z; Ctrl+Z) takes back, and `undo_refactoring` takes back the whole change in all files. The change goes into every file or into none: if you type in one of the files while the agent's change arrives, nothing changes and the agent is told (SPEC-0220). (#756)
- Agents' renames and refactorings now see what you typed in every open file, not only in the file they start from. Before a rename, a code action, Change Signature, Extract Interface or Pull Members Up is planned, the text of every open file with unsaved edits goes to the language server, so usages you typed but did not save are changed too, wherever they are, and no file of the change is refused with "save it first" any more. The change is refused only when you type in one of its files while it arrives. Undo (⌘Z; Ctrl+Z) in any editor of an agent's refactoring now takes back the whole refactoring in every file it changed, as after a refactoring you applied yourself, and Redo (⇧⌘Z; Ctrl+Shift+Z) applies it again; what `undo_refactoring` changes is taken back the same way. Moving a file with reference updates (`move_file`) changes the files that refer to it in their editors, saved or not; only a moved file with unsaved edits still has to be saved first (SPEC-0220, SPEC-0193). (#760)
- Agents' Git rollback, conflict resolution and gutter rollback, Accept Left/Right Side of Compare Two Files, SQL renames in `.sql` files, resource bundle edits and line separator changes now work on files with unsaved changes. They compute from the text the editor shows and change open files in their editors, all or nothing, as one undo step each. Rollback and conflict resolution save the editor before Git takes the file, and Undo brings back what you had typed. Before, these tools refused a file with unsaved changes. Deleting or renaming such a file and changing its encoding still ask you to save it first. (#765)
- Documentation comments have their own colour: `/** … */` in Java, Kotlin, JavaScript, TypeScript, Groovy, Scala and PHP, and `///`, `//!` and `/*! … */` in Rust. With Islands Dark they are green and italic, with IDECraft Dark and IDECraft Light italic in the comment colour. Other comments look as before (SPEC-0027).
- Java fields are coloured without a language server too: a field where it is declared, after `this.` or another dot, and where a method uses it by name and no parameter or local variable of the same name hides it. Static fields, interface fields and enum constants are italic. With Islands Dark fields are purple, with the IDECraft themes they have the colour of constants (SPEC-0027, SPEC-0060).
- With Islands Dark and Islands Light the main toolbar is tinted with the theme's own, muted project colour, mixed into the window colour and fading out to the right and downwards, instead of the bright accent blue. Each project keeps its colour. The other themes keep the accent tint (SPEC-0061).
- Collapse All leaves the outermost container of a file open and folds what is in it: in a Java or Kotlin file with one top-level type the class body stays open and its comments, regions, methods and nested classes fold; in JSON the root value stays open, in HTML and XML the root element. It used to fold the class as well, which left a few lines (SPEC-0083). (#727)
- Expand All to Level 1–5 no longer counts that outermost container as a level: level 1 of a Java class leaves the method bodies open and folds the blocks in them (SPEC-0083). (#727)
- A folded region shows what it hides instead of `…` behind its first line: a block reads `{...}` with both braces, a block comment `/*...*/`, a documentation comment `/** First sentence. ...*/`, imports `import ...`, a run of line comments `//...`, a custom region its name. A caret that moves into the hidden rest of such a line opens the region (SPEC-0083). (#727)
- An `if` block and its `else` block fold separately, and the line with `} else {` stays visible. A method with an annotation on the line above folds from the line of its signature (SPEC-0030). (#727)
- The folding arrows in the gutter are shown at folded regions and, at the others, only while the pointer is over the editor. The new setting brings back arrows that are always there (SPEC-0083). (#727)
- Go to Declaration, Go to Implementation, Quick Definition and Change Signature now give the language server's answer the 30 s they promise; a slow answer used to keep them waiting up to 60 s more. The agent tools wait 60 s as before (SPEC-0071, SPEC-0042). (#713)
- In the Commit tool window a click on the row of a changelist — before, the group Changes — selects it; its checkbox checks or unchecks its files (SPEC-0335, SPEC-0063). (#706)
- The key that opens a result of Search Everywhere in the right split is the shortcut of Open in Right Split in the keymap (⇧↩), and the key that opens the recent searches of the find bar is the shortcut of Search History (⌥↓, Alt+Down); both can be changed in Settings › Keymap (SPEC-0067, SPEC-0065). (#685)
- In the editor, the click that starts a column selection (⌥-click) and the click that adds a caret (⌥⇧-click) are the mouse shortcuts of their actions in the keymap, and a ⌥⇧-click on a caret removes it again while another caret remains (SPEC-0130). (#685)
- File, Edit, Navigate, Refactor and Window arrange their items as the main-menu groups of the open IntelliJ platform do. File Structure moved from View to Navigate; Line/Column… is titled Line:Column…; the highlighted-error steps stand after Line:Column…; Local History is a submenu with Show History; the Introduce and Extract refactorings are in a submenu Extract/Introduce, and Move… follows Inline…; Next and Previous Project Window end the Window menu, after Restore Default Layout and the two submenus. Find Action names the submenu as the group of the actions that moved into one (SPEC-0124). (#688)
- Restore Default Layout is now Restore Current Layout in Window › Layouts, as in the open IntelliJ platform. It still gives the default layout until you save or select a layout of your own; Default in the same submenu always does. Find Action finds the default layout as Restore Default Layout (SPEC-0333, SPEC-0167). (#696)
- Apply Left Side of the diff viewer is titled Accept Left Side, as in the open IntelliJ platform. The diff of the working copy against a branch or commit shows `»` on each difference too (SPEC-0084). (#695)
- The Switcher (⌃⇥, Ctrl+Tab) shows two columns: on the left the tool windows, each with a character, and Recent Locations with its shortcut; on the right the recently used files by name, with the folder of the selected file on the bottom line. ⌃ with a tool window's character shows that tool window, ← and → change the column, and ⇧Enter or the split control on the selected file opens it in a new editor group on the right (SPEC-0059). (#689)
- The first item of an editor tab's menu is named Close (SPEC-0059). (#689)
- The editor opens text files that are not UTF-8: a file with a UTF-16 byte order mark is read as UTF-16, and other bytes that are not UTF-8 are read as windows-1252 and saved in it. The byte order mark of a file is no longer part of its text and is written back on saving. The status bar shows the file's real encoding and `CR` for classic line breaks. A file that is not text does not open and the status bar says so (SPEC-0336). (#710)
- An editor whose file is read-only on disk takes no edits until the file is writable again (SPEC-0336). (#710)
- The choosers of configuration keys and of the gutter marks of beans are as wide as their rows, up to four fifths of the editor. Each row starts with the file name and line, followed by what stands there and, dimmed, the folder. The chooser of a gutter mark opens at the mark, under its line or over it. (SPEC-0115) (#725)
- View › Tool Windows › Spring and Find Action open the Spring tool window like its stripe button does: the window at the bottom gives way at once, and a shown Spring window without the focus takes the focus (SPEC-0115). (#725)
- The Spring tool window lists the beans of the application by default: beans declared under `src/test/` are left out and counted in the header ("18 beans · 3 in tests not listed"). *Tests* lists them too, marked as test beans. The problems are listed while no filter narrows the list (SPEC-0115). (#725)
- Undo (⌘Z, Ctrl+Z) puts every caret and selection back where it was before the undone edit, and Redo (⇧⌘Z, Ctrl+Shift+Z) where they were after it. An edit made with several carets or in column selection is undone with all its carets still there, typing over a selection brings the selection back, and after undoing Move Line, Delete Line, Duplicate, Reformat Code, Optimize Imports, a quick fix or a reload from disk the caret is where it was. Until now one caret went to the end of the changed text (SPEC-0057). (#716)
- The MCP tool `create_file` takes `text` for the new file's content and is a dry run unless `dry_run: false` is passed; it never overwrites. A client that relied on creating the file at once passes `dry_run: false` (SPEC-0006, SPEC-0275) (#830)

### Fixed
- In the Remote Host window, Enter on a listed search hit, symbol, problem or run configuration opens it at its line or runs it while the field still holds the query that listed it (`?text`, `@name`, `!`, `>`), and ↑ and ↓ choose the row from the field. Before, Enter asked IDECraft's backend on the host again, so nothing in the list could be opened or started with the keyboard. A double click on such a row opens or runs it too (SPEC-0158) (#861)
- The Remote Host window keeps its buttons in view when the folder shown is long: the folder and the help line are shortened instead, so Start Backend and Delete can always be clicked (SPEC-0158) (#861)
- A run configuration started on a host from the Remote Host window opens its SSH terminal tab under the configuration's name (SPEC-0158) (#861)
- ⌘⏎ in a `.sql` file without a data source now also opens the list of connections while the Database tool window is open. The window's tree has no selected row until you select one, so a file no longer runs on its first connection without asking; ↓ in the tree selects the first row (SPEC-0192) (#909)
- A table a script creates earlier, temporary tables included, is no longer underlined as unknown in the script's later statements (SPEC-0192) (#909)
- Search Everywhere finds Java records and enums under Classes and Symbols, nested ones too, in the window and over MCP (SPEC-0031) (#890)
- Renaming a PostgreSQL sequence now also renames it inside `nextval('…')`, `currval`, `setval` and `'…'::regclass` when the text names that sequence without doubt, so the file keeps working. A name written with another schema stays as it is, and a name the file may resolve elsewhere (after its own `SET search_path`) is listed for you to check (SPEC-0164) (#886)
- The status message for a refactoring that SQL files do not offer reads as a whole sentence and lists what is offered (SPEC-0152) (#874)
- The list under "Env: … ▾" and the other lists of the Services window's toolbar open wholly inside the window instead of past its left edge (SPEC-0102, SPEC-0190) (#873)
- A single HTTP request with unresolved variables or a refused body file is named in red in Output, not only in the status bar (SPEC-0096) (#873)
- Run All Requests in File names a request it could not send at its place in the file, not after the others (SPEC-0096) (#873)
- Lines in the ER diagram no longer run through boxes or close along them. A foreign key or view line that would cross another table, or pass within 8 px of it, goes around it through the middle of the free space, in the window and in the SVG, PNG, GraphML and draw.io exports alike, also after you drag a box, and lines through the same gap keep apart (SPEC-0111) (#867)
- A table or column name with a control character no longer breaks the SVG and PNG export of the ER diagram (SPEC-0022) (#867)
- Renaming a column that a `WITH` query or a subquery in `FROM` selects keeps that query's result columns: inside it the column becomes `text_body as body`, so `select b.body from big b` still runs and still returns `body`. A query that passes the columns through with `*` has its outer places renamed instead. Before, only the inner place changed and the outer one named a column that no longer existed (SPEC-0019) (#855)
- The SQL editor marks `b.body` as an unknown column when the `WITH` query `big` has no such result column, and offers the closest one as a fix (SPEC-0015) (#855)
- Comparing PostgreSQL schemas keeps check and unique constraints: a new table is created with them as constraints, and they are compared, added and dropped as constraints. Before, the migration script lost a check and turned a unique constraint into a unique index, so a difference remained after it ran (SPEC-0013, SPEC-0018) (#855)
- A table drop left out of the migration script also leaves out the drops of its foreign keys and of other tables' foreign keys to it, so a table that stays keeps its foreign keys. Before, the script dropped them although the table stayed (SPEC-0018, SPEC-0110) (#855)
- A view that the migration script creates between two schemas reads the target schema's tables: names of the source schema in its body are written with the target schema, other schemas stay. PostgreSQL view bodies, column defaults and checks are read relative to their own schema, so comparing again after the script ran finds no difference (SPEC-0013, SPEC-0018) (#855)
- On Linux, IDECraft's questions can be answered with the keyboard: an agent's request for a right, whether to trust a project, Delete in the project tree, pairing with a host and closing tabs with unsaved changes. Return gives the default answer and Escape the cancel answer. A blue ring marks the button Space presses, which starts on the answer that grants and removes nothing (Deny, Preview in Safe Mode, Cancel), and Tab and Shift+Tab move it. Typing on into a question that appeared while you typed gives at most that answer, no key or click reaches the window behind the question, and the question keeps the focus until it is answered. For the UI driver the question is a modal alert dialog whose answers are reserved for you: an agent driving the window cannot press them. Before, only the mouse could answer these questions on Linux (SPEC-0281, SPEC-0319) (#860)
- An open file keeps its indentation when its whole text is replaced, for example when a remote session's text takes over. Tab, the status bar's indent label and Convert Indents go on following its `.editorconfig` and Code Style; before, they fell back to four spaces (SPEC-0137) (#862)
- After a `.sql` file runs a statement that changes the schema, such as `CREATE TABLE`, the table it created is no longer marked unknown in the same file; no Refresh is needed (SPEC-0192) (#859)
- Refactor › Inline and ⌥⌘N (Ctrl+Alt+N) in a `.sql` file inline the `WITH` query at the caret, as ⌥↩ did. Refactor This shows the ⌥↩ list, and refactorings SQL files do not have say so instead of asking for a language server (SPEC-0152) (#859)
- Query plan hints name a step without a table once, `Sort` instead of `Sort Sort` (SPEC-0110) (#859)
- A placeholder with spaces in a request line, such as `{{$random.integer(1, 5)}}`, is no longer cut at the space and sent in part. Every placeholder that cannot be filled — an unknown name, arguments that do not fit, a `{{` without `}}` — keeps its request from being sent and is named, also in Run All Requests in File (SPEC-0046, SPEC-0096) (#843)
- ⌘A (Ctrl+A) in the Settings search marks its text, so what you type replaces it and ⌫ empties it. Select All, Copy, Cut, Paste, Undo and Redo, by key or from the Edit menu, act on the Settings field that has the focus and never on the editor behind the dialog. Before, the status bar said that Select All was not available here (SPEC-0105, SPEC-0129) (#844)
- Settings uses the height of the window, and its page list scrolls with the mouse wheel and a scroll bar, so Advanced Settings can be reached without the search. After a click on the list, ↑ and ↓ go from page to page and keep the page shown in view. A page taller than the dialog scrolls as well (SPEC-0105, SPEC-0129) (#844)
- Save All (⌘S; Ctrl+S; File menu and Find Action) now saves every changed file of the window, in both split groups, also with the focus in the Project tree or another tool window. Before, it saved only the file in front and left the other changed tabs unsaved. A file that cannot be saved stays modified, and its editor says why (SPEC-0058) (#838)
- A key that occurs more than once in a `.properties` file is now marked at every place, and each mark names the other lines. ⌥↩ (Alt+Enter) on one of them offers Remove property, which removes that property with the lines its value continues on, as one undo step. Before, only the later place was marked and ⌥↩ offered nothing. The MCP tool `properties_file` lists every place, and `fix_inspection` removes one (SPEC-0155) (#840)
- Typos in comments, Markdown and text are marked from the first start: English (United States) is now built in, so `recieve` is marked with the suggestion `receive` without downloading a dictionary first. A dictionary you choose or download in Settings › Editor › Natural Languages still comes first; English word lists of the system are no longer read, so the check is the same on every machine. The MCP tool `spelling_dictionaries` marks the built-in dictionary (SPEC-0159) (#840)
- A SQL console of a connection whose Auto-commit option is off now starts in Manual, as data editors already did, so ROLLBACK takes back what it ran. Before, the console committed every statement. A console you switch to Auto stays Auto (SPEC-0093) (#806)
- In Manual mode a COMMIT or ROLLBACK in the script now starts the next transaction, so later statements are not committed at once (SPEC-0093) (#806)
- When a SQL file gets another data source, its Manual session on the old connection is left and its open transaction is rolled back, with a line in Output. Before, the file could keep running on the previous connection, also after you switched it to a read-only one (SPEC-0093) (#806)
- A database error names where it is in the statement when the database reports it, such as `ORA-00904: … (at column 8)` (SPEC-0093) (#806)
- A plugin's status bar widget shows as soon as a file is opened or another tab is chosen; until now it appeared only after the first caret move (SPEC-0210) (#813)
- The migration script of Compare Schemas now runs on the target connection when you run it in the editor. Before, it ran on whatever connection the Database window had selected, often the source (SPEC-0110) (#802)
- The question before including a statement that loses data now scrolls into view when it appears, so you can read it before you answer. Before, it could sit below the visible rows of the Schema Diff tab (SPEC-0110) (#802)
- An ER diagram opens fitted to its area. Before, it could open at 100 % with tables cut off until something else redrew the window (SPEC-0111) (#802)
- Comparing SQLite schemas no longer drops and re-creates a view when a column is only added to a table it uses (SPEC-0018) (#802)
- Typing into the Git log's filters and branch name fields, the Structure popup, the ⌥↩ list, Recent Files and the tab list, the dependency analyzer, the profiler's process list and the merge window's result now enters what you type, also from other tools, dead keys and input methods, instead of the letter a (SPEC-0004) (#798)
- Typing into the speed search of the Database tool window and the filter of the Spring tool window now enters what you type, also from other tools, dead keys and input methods, instead of the letter a (SPEC-0004) (#798)
- Typing in the Override File Type and Associate with File Type lists and the run configuration chooser now enters what you type, not the letter a: input from other tools, dead keys and input methods works, upper case and letters such as ä and ü included. The same holds for the other lists that narrow as you type, such as Generate and the Run/Debug lists (SPEC-0004) (#793)
- `idecraft ui` and `idecraft launch` with a path to a file open the file's project — the nearest folder opened as a project before, else its repository, else the folder with its build file, else the file's folder — and show the file in an editor at once; if that project is already open in IDECraft, the file opens in that window. Before, the window took the file itself as the project and opened nothing. `idecraft mcp`, `call` and `open` refuse a file and name the project folder to pass instead. The MCP tool `editor_tabs` can now `open` a file of the workspace (SPEC-0094). (#788)
- In the Remote Host window, Enter in the field now goes to the typed host or folder, creates or renames with the typed name, and runs `?`, `@`, `!` and `>` queries; before, it put a line break into the field. ⌘⌫ in the field deletes text, never a file on the host (SPEC-0253) (#784)
- The Refresh button in the Database window's toolbar now also refreshes what open `.sql` files know. Before, the tree showed a new table, but the editor kept marking it unknown, even after you typed. Every way to refresh the Database window now works the same (SPEC-0089, SPEC-0192) (#782)
- A right-click inside a selection in the editor keeps the selection and the caret, so the menu offers Cut and Copy for it. Before, a click on the selection's edge, or a Control-click on macOS, removed the selection first (SPEC-0275) (#782)
- Renaming a database object no longer changes `.sql` files bound to another connection. A rename on a PostgreSQL connection changed a file bound to a MySQL connection, whose database kept the old name. Such files are now listed with their connection's name and left unchanged, in the rename dialog and over MCP. (#775)
- Explain with only part of a statement selected, such as the word `FROM`, now explains the statement at the caret and says so. Before, it explained the selected word and refused with a wrong reason. With no statement at the caret, the message says exactly that. (#775)
- `CALL` of a MySQL or MariaDB procedure that returns several result sets now shows each of them as a result tab of its own. Before, only the first appeared. (#775)
- Compare Schemas compares two schemas of one connection on PostgreSQL, DuckDB, MySQL and MariaDB. You choose the source schema, then the target connection (the source's own connection comes first), then its schema. The script starts by switching to the target schema, and Swap keeps both schemas. The MCP tool `compare_schemas` takes `source_schema` and `target_schema`. Messages now name the database as written, such as "PostgreSQL" instead of "PostgreSql". (SPEC-0110) (#779)
- In PostgreSQL, DuckDB and SQL Server files, a nested block comment such as `/* a /* b */ c */` is now coloured as a comment to its last `*/`, the same way statements are split. Before, the editor ended it at the first `*/`. (SPEC-0005) (#779)
- A table created while a `.sql` file is open is no longer marked unknown after Refresh in the Database window. Refresh now inspects the open files of that connection again, and a schema read before the refresh is no longer kept. (SPEC-0192) (#779)
- Foreign-key lines in ER diagrams no longer run on top of each other: each line gets its own vertical segment, so you can follow it to its end (SPEC-0111). (#779)
- On Linux (Ubuntu 24.04 and others with procps-ng's `kill`), ending a debug session no longer ends every program of your login: stopping the debug adapter sent SIGTERM to all of your processes, IDECraft and its terminals included. IDECraft now signals the adapter's own process group directly. (#769)
- On Linux with X11 and no window manager (Xvfb, a kiosk session), an IDECraft window draws its first frame and works; before, it stayed empty because the toolkit never handled the window's map event. (#769)
- IDECraft builds from source on Linux on 64-bit ARM: the debug build is linked with lld (install the `lld` package); GNU ld failed on it with "relocation truncated to fit". (#769)
- Sign in for a subscription in Settings › Tools › AI Assistant now types `claude auth login`, `codex login` or `gemini` into the new terminal tab. Insert into Terminal into a new tab works too. Before, the text was lost because the shell had not started yet (SPEC-0160, SPEC-0313). (#770)
- When the completion list and the grey AI suggestion show at the same time, Tab inserts the suggestion and Escape hides both. Before, Tab chose the list item and Escape left the suggestion in place (SPEC-0157). (#770)
- The AI chat scrolls to the newest message, so the answer and its Insert into Terminal button stay in view. A long chip now wraps inside the chat and its × stays clickable (SPEC-0138, SPEC-0313). (#770)
- On Linux without a display (neither `DISPLAY` nor `WAYLAND_DISPLAY` set), `idecraft ui` and the window commands end at once with “cannot open a window” and a failure exit code; before, they printed the error and kept running without a window. (#759)
- When the system keychain cannot be reached in a session (on Linux, a shell without a usable session keyring), IDECraft says so instead of "No matching entry found", and removing a connection keeps the profile rather than leaving its password behind (SPEC-0008). (#739)
- `+` and `*` are typed again in the Terminal tool window and other places outside a tree; since the tree keys became keymap actions, they expanded the Project tree instead and `echo $((40+2))` reached the shell as `echo $((402))` (SPEC-0275) (#753).
- In the Database tool window a connection you select while another one is still being read stays selected. Before, the rows that appeared above it moved the selection, so the second Delete right after saving a connection asked about the connection above it instead of removing the one you chose (SPEC-0089) (#753).
- A run configuration ended by quitting IDECraft is always reported as stopped, and the next step of its chain never starts after quitting; before, a busy machine could report it as ended on its own (SPEC-0261).
- Change Column Type and the other database refactorings no longer report success when no statement ran; the dialog and the status bar say that nothing changed (SPEC-0164). (#732)
- Close Project, Close Other Projects, Close All Projects and the window's close button no longer end IDECraft with all its windows; the project popup opens without a crash, with one window as with several (SPEC-0094).
- Tool windows that were open when IDECraft quit, such as Terminal and Database, open again with the project (SPEC-0061). (#729)
- A status message goes by itself: hints and outcomes after 10 seconds, failures after 30 seconds (SPEC-0070). (#729)
- Refresh and saving a connection keep the Database tree open and its row selected (SPEC-0089). (#729)
- After an action from Find Action, the focus goes back to the tool window that had it, and the action acts on that window (SPEC-0067). (#729)
- With a diff tab in front, the navigation bar names the compared file (SPEC-0061). (#729)
- The New popup in the Project tree opens with its first entry chosen (SPEC-0275). (#729)
- In the SQL console, Run on a comment line right before a statement runs that statement (SPEC-0093). (#729)
- In the connection dialog, the SSL button tries the stricter modes before `disable`, a test result is marked outdated once a field changes, and "Connect timeout" stays on one line (SPEC-0108). (#729)
- Two quick clicks on a control in the title bar — the project, branch and run widgets, Run, Debug, Stop, the search and settings buttons — press the control twice. macOS no longer takes them as a double click on the title bar, which zoomed the window and lost the second click. A double click on the empty part of the title bar still zooms the window (SPEC-0061). (#742)
- The Run/Debug Configurations dialog shows every row of its form: it grows with the form down to the lower edge of the window. In a window too low for that, the form scrolls and Run, Debug, Cancel, Apply and OK stay in view (SPEC-0327). (#742)
- In the connection dialog, Test Connection, Cancel and Save stay where they are when a test result arrives. The result has its own area above the buttons from the start; a long error scrolls inside it (SPEC-0108). (#742)
- Find Action started from the list of changes in the Commit tool window, or from another list, tree or field of a tool window, runs the action on that tool window and gives the focus back to the element that had it. A tool window's shortcut hides the window wherever in it the focus is (SPEC-0067). (#742)
- A file opened while a diff tab is in front — with Go to File, from the Project tree, by a navigation or with the next tab — becomes the tab in front, and the diff closes as it does on a click on a file tab. Before, the diff stayed over the opened file (SPEC-0084). (#742)
- The documentation beside the completion list no longer covers a tool window left of the editor. It stands right of the list, narrower if the window ends there, and left of the list only inside the editor (SPEC-0072). (#742)
- Undo and Redo in a read-only file no longer move the caret; the status bar says that the file is read-only (SPEC-0057). (#716)
- A name field that opens with a name has that name selected, so typing replaces it and End or an arrow key keeps it. In New Changelist…, Edit Changelist… and Move to Another Changelist… of the Commit tool window the name stood unselected with the caret in front of it: typing `wip` into New Changelist… made a list named `wipNew changelist`. The table name proposed by Copy Table… is selected too (SPEC-0335). (#711)
- The open editor tabs (`.idecraft/editor-tabs.json`) no longer show up as an unversioned file. The generated `.idecraft/.gitignore` now also lists `editor-tabs.json`, `terminal-sessions.json`, `run-pins.json`, `profiles/`, `deps/` and `browser-profile/`. A generated ignore file of an earlier version gets the missing entries appended the next time IDECraft writes such state; lines you added to it stay. Until now a generated file that differed from the current list was replaced as a whole, which dropped added lines (SPEC-0069). (#711)
- ⌃M in the message field of the Commit tool window opens Commit Message History. Until now the field's own Move Caret to Matching Brace took the key first, so the history opened only from Find Action. In the message field ⌃A, ⌃E, ⌃B, ⌃F, ⌃N and ⌃P keep moving the caret and Return stays a line break (SPEC-0028, SPEC-0063). (#709)
- In the Commit tool window ⌃M and ⌃P group by module and by directory after a click on a row of the file list, and ⌃O opens the commit options from there too. Until now the keys of the window counted only while the message field had the focus, where ⌃M and ⌃P belong to the caret, so the two never grouped from the keyboard. A key the input method leaves over while it composes in a field of the window runs none of the window's actions (SPEC-0028, SPEC-0063). (#709)
- The editor and the text fields do not insert a control character that the system's text input hands over as typed text for a chord with ⌃ that no action took (SPEC-0028). (#709)
- Closing a project window with its close button no longer loses unsaved changes or leaves its programs running. It now works like Close Project: unsaved files and running work are named in one question (Save All and Close, Close Without Saving, Cancel), the window's run configurations, tests and debug sessions are stopped, and after the last window the folder chooser opens. A remote project's window keeps its own question (SPEC-0094). (#708)
- Renaming, moving (Cut and Paste, Move with F6) and deleting a file from the Project tool window reach its tabs in every editor group: a tab in a second group follows the file or closes with it instead of staying on the old path, and a file whose unsaved changes are shown only in a second group is not renamed or moved until it is saved (SPEC-0275, SPEC-0112). (#689)
- Find Usages, Find Usages in File and Show Usages say at once that the caret is not on a name when it stands before the `@` of an annotation, in white space, on an empty line or between signs, as Highlight Usages in File does; the Find tool window no longer opens to search for a symbol without a name. A search whose result holds no usage says so instead of showing an empty tree, and a search that has not ended after 40 seconds is stopped with a message (SPEC-0293). (#698)
- A click on a row of Quick Switch Scheme chooses the theme and no longer also moves the caret of the editor under the popup. The same holds for the recent projects popup and the short choice popups (the menu of a ▶ run marker, the Run, Debug and Generate choices, the Python interpreter, the comparison target and the choices of the SQL editor): clicks and the wheel inside a popup stay in it (SPEC-0275). (#698)

### Security
- The MCP server over HTTP of the running window is now off by default, so no port is open unless you want one. Switch it on in Settings › AI Assistant › "Serve MCP to local agents over HTTP"; it starts at once, without a restart; if you used it before, switch it on once. Agents can switch it off with `set_ide_settings`, but never on (SPEC-0221) (#904)
- The migration script of Compare Schemas always names its target schema first, so it creates and changes objects only there, whatever schema the console that runs it is in — for example after you ran the reverse script in the same console. On PostgreSQL it does so with `SET LOCAL search_path` inside the script's transaction, so the console's search path is the same afterwards, also after a failed script; on MySQL, MariaDB and DuckDB a comment says that `USE` or `SET search_path` stays for the session. The MCP tool `compare_schemas` returns the same script (SPEC-0018, SPEC-0110) (#857)
- A table, column or schema name with a line break can no longer end a comment in the migration script and turn the rest of the name into a statement, also in a left-out `DROP`: names in the script's comments are written on one line (SPEC-0018, SPEC-0110) (#857)
- With keyboard navigation on, Space in a system question presses its safe answer, which grants nothing and removes or closes nothing: Deny when an agent asks for a right, Preview in Safe Mode when IDECraft asks whether to trust a project, and Cancel for Delete in the project tree, pairing with a host and closing tabs with unsaved changes. Return still gives the default. Before, Space pressed the last button, so one press in an agent's question could answer "Always for This Workspace" and grant the right for good (SPEC-0281, SPEC-0053) (#854)
- The AI Assistant never shows your API key in an error. Some endpoints repeat a wrong key in their reply ("Incorrect API key provided: …"), and the chat and the settings page now show it as `‹masked›` (SPEC-0138). (#770)
- Inline completion masks secrets in the code around the caret before it sends that code, as chips already do, so a token in an open `.env` or settings file stays on your machine (SPEC-0157). (#770)
- An assignment inside a quoted word of a command line, such as `printf 'API_TOKEN=…'` or `echo "DB_PASSWORD=…"`, is masked in terminal chips and in the request; before, only its output line was masked (SPEC-0313). (#770)
- Database refactorings run in one transaction on PostgreSQL, SQLite, SQL Server and DuckDB: if the database refuses the rename of a derived constraint or index name, the main rename is rolled back too and no file changes. On MySQL, MariaDB and Oracle, where each schema statement commits on its own, the preview says so before anything runs. A change of a column's type is marked in the preview as one that may lose data (SPEC-0164, SPEC-0128)
- A port opened on a remote host by a program that a shell started with `exec` is named and classified by that program, not by the shell before it, so a debugger's port is never offered as a service. (#740)
- Database access for AI agents is now granted by you, outside the project. Before, the four permissions of a connection (`read-schema`, `read-data`, `modify-data`, `modify-schema`) were read from the project file `.idecraft/connections.toml` and reading was on by default: a cloned repository could bring a connection with all four, and `run_sql` then created tables and inserted rows through it — in a folder that was not trusted, without a preview and without a line in the agent log. Now an agent has a permission only when you granted it for this workspace, this connection and what the connection reaches: a `[[connection]]` entry in `agent-permissions.toml` in your settings folder, or "Always for This Connection" in the window's question, which no longer writes the project file. Nothing is granted by default. The grant ends when the project file leads the connection somewhere else (host, file, user, tunnel, keychain entry or startup script). The `ai` line of the project file and `read_only` only take permissions away. The same holds for MongoDB and Redis stores. Agents that worked with a database before have to be granted the permissions again, once per connection (SPEC-0012, ADR-0031). (#724)
- In a project that is not trusted, AI agents use no database connection or store the project describes: every tool that names one is refused with the safe-mode message (SPEC-0012, SPEC-0278). (#724)
- `run_sql` and `run_store_command` change nothing unless the call says `apply: true`. Without it a script that can change data or schema only returns what each statement needs. For agents `SELECT … INTO`, queries that call functions such as `set_config` or `nextval`, and statements that cannot be read count as changes (SPEC-0012). (#724)
- A connection whose file lies outside the workspace gave an agent its rows, although `read_file` refuses the same path. Now such a file is reached only with your grant for exactly that file, and question and refusal say that it lies outside. In an agent's session SQLite attaches only existing files inside the workspace and refuses `VACUUM INTO`; DuckDB reaches no other file at all. This holds for the connection's startup script too (SPEC-0012). (#724)
- An agent's call uses only the keychain entry IDECraft keeps for a connection. A project file that names another entry of yours is refused, and `remove_connection` removes no other entry (SPEC-0012). (#724)
- Every use of a connection by an agent writes a line to the agent log: tool, connection, permissions, preview or real, allowed or refused — with the length and kinds of the statements, never their text. `run_store_command` no longer logs the command text. `test_connection`, `sql_history` and `cancel_sql` connected or answered without any permission and now need one; a connection through an SSH tunnel also needs the `ssh` right (SPEC-0012). (#724)
- Tools that changed your own settings without a right now need the new right `settings`: `set_shortcut` wrote your keymap, `themes` and `set_ide_settings` your IDE settings — the terminal shell among them, which now also needs `run` — and `project_tree` the Compact Middle Packages setting; `import_file`, `import_connector` and `window_layouts` wrote them with the `write` right alone. `revoke_plugin_network` and `revoke_plugin_run_permission` need `settings`, `revoke_project_trust` needs `trust` (SPEC-0053). (#724)
- More tools that changed something without a right now need one: `git_branch_favorite` wrote `.idecraft/branch-favorites.toml` (`write`); `editor_tabs` and `project_tree` changed the window's tabs and tree (`ui`); `quit_ide` quit with nothing pending and `remote_project_close` closed a window's project (`quit`); `debug_stop` ended a debuggee (`debug`); `remote_backend_stop` (`ssh`); `remote_port_close` (`ports`); `python_language_server` with `apply` (`write`). `idecraft quit` therefore asks in the window unless `quit` is granted (SPEC-0053, SPEC-0261). (#724)
- `git_commit_action` with `push-up-to` pushed with `vcs-write` alone and now also needs `remote`. `import_connector` downloaded from an address without the `http` right, also in a dry run. `export_file` wrote to any path of the computer with the `write` right and now writes inside the workspace only. `python_create_venv`, `run_configuration_edit` and a UI trace written into the workspace also need `write`; `er_diagram` created the folder of its PNG before checking it (SPEC-0053). (#724)
- Every MCP tool is now classified by what its code does, and a test fails when a tool that changes files, the repository, your settings, the state of the IDE or a database checks no right — also for a tool added later. The emergency stop `ui_driver_stop` stays free on purpose (SPEC-0053, ADR-0031). (#724)
- Every agent tool call that changes something now leaves a line in the agent log: files, Git, databases, settings, the window, processes, remote hosts and network. Refused calls and dry runs are logged too, with paths and names but never contents. Until now `copy_file`, `create_file`, `git_commit`, `run_sql` and many others left no line (SPEC-0053). (#720)
- Undoing a file operation never overwrites or loses data: it is refused, with the reason, when the file changed on disk since, when an editor has unsaved changes of it, or when something else is at the place it would go back to. A deleted item is kept in IDECraft's own store inside the project (`.idecraft/history/undo`, up to 64 MiB per item) and comes back only from there, only to the path it was deleted from; a store folder that is a link is not used. Delete says so when an item was too large to keep (SPEC-0275). (#722)
- The saved terminal tabs (`.idecraft/terminal-sessions.json`, with up to 1,000 lines of each shell's history) are listed in the generated `.idecraft/.gitignore` before they are written, so text typed into a terminal is not offered for a commit. The same holds for a browser profile an earlier version left in `.idecraft/browser-profile` (SPEC-0069). (#711)
- AI agents no longer get the text of files whose names commonly hold secrets without the new right `secret-read`: `.env` files, private keys, SSH identities, credential files such as `.npmrc` and `credentials.json`, Terraform state and `http-client.private.env.json`. The MCP tools refuse to read, diff, preview, copy or rename such a file and say which right is missing; when an agent connects through the IDECraft window, the window asks first. Searches leave these files out and list them as `withheld`. The window and its editor are not affected, and every refusal is written to the agent log without any value (SPEC-0053, SPEC-0156). (#687)
- `http_requests` and the dry run of `send_http_request` show values from `http-client.private.env.json` as `{{name}}` and list them in `masked` unless the agent has `secret-read`. Sending a request still needs only the `http` right and uses the real values (SPEC-0102). (#687)
- The diff viewer never writes into a revision, a stash, a local history revision, a file the file system marks read-only, a read-only editor or a file of a remote project, and it writes nothing when the files changed since the diff was shown; the status bar names the reason. The MCP tool `compare_files` refuses a read-only target and a file with unsaved changes in the window (SPEC-0084). (#695)
- Changing a file's line separators or encoding never loses text silently: a file these actions or `file_properties` rewrite is replaced through a temporary file and a rename with its permissions kept, a save fails instead of writing characters the file's encoding cannot hold, and no file property action or `file_properties` call reaches a file outside the project, also not through a symbolic link (SPEC-0336). (#710)
- The value of a configuration key whose name contains password, passwd, secret, token, key or credential is never shown: the editor draws `•••` in place of the placeholder, and the chooser of defining lines, quick documentation and the MCP tools `config_key` and `spring_beans` return `•••` for it. No setting shows these values, and `spring_beans` returns no configuration values at all (SPEC-0115). (#725)

## IDECraft v0.17.0 — 2026-11-13

Stage: alpha

### Added
- Six more actions of the bundled keymaps exist under their ids, so their keys, the menus, Find Action and the Keymap settings page reach them. Toggle Temporary Line Breakpoint (⌥⇧⌘F8, Ctrl+Alt+Shift+F8; Run menu) sets a breakpoint on the caret line that is removed once it is hit, and removes the breakpoint a line already has (SPEC-0127). Debug… (⌃⌥D, Alt+Shift+F9; Run menu) opens the configuration chooser for debugging: Enter, a click and a digit debug the chosen configuration and holding ⇧ runs it (SPEC-0087). Rerun Tests (⌃⌘R or ⌥⇧R, Alt+Shift+R; Run menu) runs every test run of the Run tool window again in its own tab, whichever tab is selected and wherever the focus is (SPEC-0088). (#681)
- Next Project Window and Previous Project Window (⌥⌘` and ⌥⇧⌘`, Ctrl+Alt+] and Ctrl+Alt+[; Window menu) bring the project window opened after or before the current one to the front, wrapping at both ends (SPEC-0094). Toggle Full Screen (⌃⌘F on macOS; Window menu) puts the window into the system's full-screen mode and takes it out again (SPEC-0061). (#681)
- The Database tool window shows what makes a SQLite index special: a partial index ends in its condition, for example `(city) · where deleted = 0`, and a term that is not compared as binary names its collation, `(city collate nocase)`. The quick documentation, the schema comparison and the MCP tools `describe_table` (`condition`, `collations`) and `object_doc` say the same, and a generated `CREATE INDEX` keeps both (SPEC-0013, SPEC-0089). (#682)
- Next Highlighted Usage and Previous Highlighted Usage (⌃⌥↓ and ⌃⌥↑ in the macOS keymap; Find Action elsewhere) move the caret to the next or previous usage of the symbol it is on in the file, and from the last usage on to the first. When the usages are not highlighted yet, the file's language server is asked first; the status bar says why there is nothing to go to, or that the caret is on the only usage. The MCP tool `document_highlights` also returns `next` and `previous`, the usages these actions go to from the given position (SPEC-0295). (#679)
- Find Usages in File (⌘F7, Ctrl+F7) searches like Find Usages and shows only the usages in the open file in the Find tool window, which is then named after the file; Rerun searches in the file again. The MCP tool `find_usages` takes `in_file` for the same restriction (SPEC-0293). (#679)
- Cyclic Expand Word (⌥/, Alt+/) completes the word before the caret with a word of the file that begins with the same characters, without a language server: the nearest one before the caret first, the next one with each further use, then the words of the other open files, and after the last one the typed characters alone. Cyclic Expand Word (Backward) (⌥⇧/, Alt+Shift+/) starts with the words after the caret. One undo takes a whole cycle back, and every caret is completed with its own words. The MCP tool `editor_action` has `expand_word` and `expand_word_backward` (SPEC-0057). (#679)
- Bookmarks mark lines of the project's files. Toggle Bookmark (F3, F11) sets a bookmark on the line of the caret, or removes the one that is there, and the gutter shows it in place of the line number. A bookmark stays with its line while text is inserted or removed above it, goes when its line is deleted, follows a file that is renamed or moved in IDECraft, and is there again after a restart. The bookmarks are kept in `.idecraft/bookmarks.toml`; its schema is `docs/formats/bookmarks.schema.json` (SPEC-0331). (#675)
- A bookmark can carry a mnemonic, one of 1–9, 0 and A–Z, and a description. Toggle Bookmark with Mnemonic (⌥F3, Ctrl+F11) shows the characters as a grid, with the line's own and the ones in use marked, and a field for the description: typing a character sets the bookmark with it. ⌃⇧0 to ⌃⇧9 (Ctrl+Shift+0 to 9) set or remove a bookmark with that digit, ⌃0 to ⌃9 (Ctrl+0 to 9) jump to it from any file. A mnemonic is unique in the project: giving it to another line takes it from the bookmark that had it. Go to Next Bookmark and Go to Previous Bookmark, in Find Action, move through the bookmarks of the current file (SPEC-0331). (#675)
- Show Bookmarks (⌘F3, Shift+F11) lists all bookmarks, newest first, with file, line and the line's text, and shows the source around the selected one beside the list. Enter jumps, a typed mnemonic jumps to its bookmark, ⌫ removes the selected one. The Bookmarks tool window (⌘2, Alt+2, under More tool windows) shows them as a tree of project, files and bookmarks: Enter or a double click jumps, ⌫ removes, F2 or ⇧F6 changes the description (SPEC-0331). (#675)
- The MCP tools `bookmarks`, `set_bookmark` and `remove_bookmark` list, set and remove bookmarks. A change defaults to a dry run, needs the `write` right and is written to the agent log; an open window shows it within a second (SPEC-0331). (#675)
- The Edit menu has a Bookmarks submenu with Toggle Bookmark, Toggle Bookmark with Mnemonic, Show Bookmarks, Go to Next Bookmark and Go to Previous Bookmark, each with its shortcut (SPEC-0124). (#683)
- HTTP client: a response body with the content coding gzip, x-gzip or deflate is shown decoded, also when the server applied several of them. Output and the MCP tool `send_http_request` say from which coding the body was decoded and give both sizes, the bytes received and the bytes decoded. Decoding stops at 16 MiB and at 100 times the bytes received (1 MiB is always allowed), so a small response cannot fill the memory; a body cut there, and one whose coded stream is damaged, is shown up to that place with a note. A coding IDECraft does not decode, such as br or zstd, is still described by its size (SPEC-0046, SPEC-0096). (#673)
- Quick Definition (⌥Space or ⌘Y, View menu) shows the source of the symbol at the caret without leaving the editor: its implementations from the language server, or its definition when there is no implementation, read-only in the popup of Quick Documentation, each with its file and line; a long declaration is cut after 40 lines and at most five targets are shown. The MCP tool `quick_definition` returns the same sources (SPEC-0081). (#668)
- Go to Test (Navigate › Test, Find Action) goes from a source file to its test and from a test to the file it tests, by file names among the project's own files: `test_x.py` and `x_test.py`, `x_test.go`, `x.test.*` and `x.spec.*`, `XTest` and `XTests` for Java, Kotlin, Groovy, Scala, C#, PHP and Swift. Several candidates are offered in a chooser, nearest folders first; none is said in the status line and nothing is created. On macOS ⇧⌘T stays Reopen Closed Tab, so Go to Test has no key there until one is set in Settings › Keymap; elsewhere it is Ctrl+Shift+T. The MCP tool `goto_test` returns the candidates (SPEC-0071). (#668)
- Go to Related (⌃⌘↑, Navigate › Related Symbol…) goes from an HTML file to the stylesheets it links and from a CSS, SCSS or Less file to the HTML files that link it, with a chooser for several; the MCP tool `related_files` returns them. Other kinds of files have no related files yet (SPEC-0071). (#668)
- Recently Changed Files (View menu, Find Action) opens Recent Files with only the files changed in this session. The key that flips "Show edited only" inside Recent Files is now the shortcut of its action in the keymap (⌘E, Ctrl+E outside macOS) and can be changed in Settings › Keymap (SPEC-0069). (#668)
- The grouping buttons of the Find tool window have keys while the window has the focus: Group by Usage Kind (⌃T), Module (⌃M), Package (⌃P), and Class and Method (⌃S); their tooltips show the keys and Find Action lists them under Find (SPEC-0293). (#668)
- HTTP client: a response body with the content coding gzip, x-gzip or deflate is shown decoded, also when the server applied several of them. Output and the MCP tool `send_http_request` say from which coding the body was decoded and give both sizes, the bytes received and the bytes decoded. Decoding stops at 16 MiB and at 100 times the bytes received (1 MiB is always allowed), so a small response cannot fill the memory; a body cut there, and one whose coded stream is damaged, is shown up to that place with a note. A coding IDECraft does not decode, such as br or zstd, is still described by its size (SPEC-0046, SPEC-0096). (#673)
- HTTP client: a request body can come from a file. A body line `< path` is replaced by that file when the request is sent, also inside a multipart body. The path is relative to the request file and the file must lie inside the project: absolute paths, links that lead outside, the private environment file and files under `.git` and `.idecraft` are refused, and then nothing is sent. Multipart bodies are sent with CRLF line ends, and a form body can be written one field per line (SPEC-0046). (#667)
- HTTP client: `{{$uuid}}`, `{{$timestamp}}`, `{{$isoTimestamp}}` and `{{$randomInt}}` are generated for each use. A comment line `# @no-redirect` or `# @timeout N` before a request sets how it is sent, and a header value can continue on an indented line (SPEC-0046). (#667)
- The MCP tools `http_requests` and `send_http_request` return a request's settings, the files its body comes from and notes on what was left out or kept back; the dry run of `send_http_request` reads body files in under the same rules as sending (SPEC-0046). (#667)
- The editor highlights the other usages of the symbol under the caret in the file once the caret has rested on it for about a third of a second: places that change it in the colour scheme's write colour, places that read it in its read colour, with marks in the stripe at the editor's right edge. The usages come from the file's language server, so files without a server, and servers without this feature, show none; nothing is guessed from equal text. The marks go when the caret leaves the symbol or the text changes. "Highlight usages of the symbol at the caret" under Settings › Editor › General › Code Insight switches it off (`highlight_usages_at_caret` in `settings.toml` and in the MCP tool `set_ide_settings`) (SPEC-0295). (#663)
- Highlight Usages in File (⇧⌘F7, Ctrl+Shift+F7) marks the usages of the symbol at the caret in the file and keeps them while the caret moves, until Escape or a change of the text. The status bar says how many usages are highlighted, or why none are: no usage in the file, a language server that does not offer usage highlights, or a server that is still loading the project (SPEC-0295). (#663)
- The MCP tool `document_highlights` returns the usages of the symbol at a position within its file, each with its range and its kind `read`, `write` or `text` (SPEC-0295). (#663)
- Twelve more actions of the bundled keymaps exist under their ids, so their keys, Find Action and the Keymap settings page reach them. In the diff viewer: Next Difference and Previous Difference (F7, ⇧F7) from anywhere while a viewer is open, and Apply Left Side (⌃⌘→), which takes over the current change as its `»` does. In the Commit tool window: Show Diff (⌘D), Amend Last Commit (⌃⌥M), Group By Directory (⌃P), Group By Module (⌃M) and Commit Options (⌃O). In the branch popup: New Branch… (⌥⌘N, also in the Git menu) and Rename Branch… (F2, ⇧F6) on the highlighted local branch. In the Git log: Edit Commit Message… (F2, ⇧F6) and New Branch at Commit… (⌥⌘N) on the selected commit, through the commit menu, which keeps saying why an entry is not available. These keys act only while their part of the window has the focus (SPEC-0084, SPEC-0063, SPEC-0068, SPEC-0086). (#661)
- Compare Two Files (⌘D) shows two files selected in the Project tree side by side in the diff viewer, read-only; the MCP tool `compare_files` returns the same rows for two workspace files (SPEC-0084). (#661)
- Jump to Last Tool Window (F12) returns the focus to the tool window that had it last and shows it again when it was hidden; Close Active Tab (⌃⇧F4) closes the selected tab of the focused Terminal or Run tool window; Restore Default Layout (⇧F12) puts every tool window back to its default side, order and size and shows the stripes, as does the MCP tool `tool_windows` with `restore_default`. All three are in the Window menu (SPEC-0167). (#661)
- Select in Project Tree (⌥F1, Navigate menu) selects the open file in the Project tree and moves the focus there; Reload All from Disk (⌥⌘Y, File menu) reads the Project tree, the open files, the file status and the branch from disk at once; Save As… (⇧⌘S, File menu) writes the text of the open editor to a file chosen in the system's save dialog and opens it, leaving the original as it is (SPEC-0059). (#661)
- The search in Settings finds a page by the label of any setting on it, for example "sync" for Sync with OS, "ligatures", "hard wrap", "protected branches" or "shell path"; before, a page was found by its name and a fixed word list only (SPEC-0105). (#656)
- `docs/research/KEYMAP_COVERAGE.md` lists every action the macOS keymap binds with its keys and whether IDECraft carries it out, the actions that are still missing by area, and every key IDECraft adds to the keymap with the reason; `scripts/keymap-coverage.py` writes it from the repository alone (SPEC-0028). (#654)
- Go programs are debugged with Delve. Debug on a Go file, on a run configuration that runs `go run` or `go test`, and on the ▶ marker of a Go test function builds the program and stops at its breakpoints, with conditions, pass counts and log messages; goroutines are the threads, and a breakpoint on uncaught exceptions stops on a panic nothing recovers. Delve (`dlv`) is found on the `PATH`, in Go's `bin` folder or through `IDECRAFT_DLV`; it serves each session on a private socket, builds the program outside the project folder and ends with the session. A command Delve cannot debug, such as `go test ./...` over several packages, is refused with the reason. Before, Debug on a Go file started the debugger for native programs on the `go` tool itself (SPEC-0039, SPEC-0091, SPEC-0146). (#652)
- The MCP tool `debug_start` debugs a Go file or package with Delve, and with `go_test` the tests of a package or one test function. `debug_attach` takes the runtime `go` for a running Go process or a Delve server on this machine, and Attach to Process lists Delve servers and offers Go for a typed local port (SPEC-0054, SPEC-0147). (#652)
- Show DDL in the Database tool window and the MCP tool `table_ddl` show, for a SQLite table or view, the statements the database itself stores: the table as it was created, with its check constraints, generated columns, collations, foreign key actions, `AUTOINCREMENT`, `WITHOUT ROWID` and `STRICT`, then its indexes and triggers; a virtual table shows its `CREATE VIRTUAL TABLE`. Run against an empty database the text creates an equivalent object (SPEC-0089). (#650)
- The Database tool window lists the generated columns of a SQLite table, marked "generated (virtual)" or "generated (stored)", also in the quick documentation and in the MCP tools `describe_table` and `object_doc`; completion and the SQL inspections know them, so `select gross from …` is no longer reported as an unknown column (SPEC-0013). (#650)
- After the alias of a table written in quotes, such as `select * from "order items" o where o.`, completion offers that table's columns, and after `join` the join clauses from its foreign keys (SPEC-0014). (#650)
- Java: ⌥↩ offers Wrap using 'String.valueOf()' where an `int`, `long`, `double`, `boolean` or `char` value is assigned to a `String`, and removes an unused local variable also in a method that still has an error (SPEC-0076). (#644)
- The terminal understands more of what programs written for `xterm-256color` send: the line-drawing character set (frames of `dialog`, `mc` and other curses programs are lines instead of `lqqk` and `x`), tab stops a program sets or clears, insert mode, origin mode, autowrap switched off, the repeat sequence, the soft reset of `tput init`, and the cursor saved together with its colours. The alternate screen follows xterm: modes 47 and 1047 switch the screen only, 1048 saves the cursor, 1049 does both. It answers the status query and the primary device attributes besides the cursor position. The MCP tool `terminal_render` returns `modes` and `answers` (SPEC-0038). (#642)
- Insert, Delete, Page Up, Page Down and F1–F12 with Shift, Alt or Control send the sequences the terminfo entry `xterm-256color` names for them, for example Control+Delete `ESC [3;5~` and Shift+F5 `ESC [15;2~`; Control with `?`, `8` and `/` sends DEL and US (SPEC-0062). (#642)
- The menu bar has a Build menu between Refactor and Run with Build Project (⌘F9) and Sync Build Changes (⇧⌘I), and a Window menu between Git and Help with Minimize (⌘M), Zoom (⌃⌘=), Active Tool Window (Hide Active Tool Window, Hide All Tool Windows, Stretch to Left, Right, Top and Bottom, Maximize Tool Window) and Editor Tabs. On macOS the Window menu also lists the open project windows. ⌘M and ⌃⌘= now minimise and zoom the window (SPEC-0124). (#638)
- Go to Declaration (⌘B) in an HTML file leads from a class in `class="…"` and from an id in `id="…"` to the rules that define it: first in the stylesheets the page links and in its `<style>` blocks, then in the project's other CSS, SCSS and Less files. Several rules are offered in the chooser, the linked stylesheets first. On the fragment of a jump link such as `href="#prices"` or `href="other.html#prices"` it leads to the element with that id. IDECraft answers these itself, also without an HTML language server; it reads only the project's own files, at most 200 stylesheets of up to 1 MiB each, and never follows an `http(s)` address. The MCP tool `find_symbol_locations` answers the same (SPEC-0042). (#636)
- Find Usages on a class or id selector of a CSS, SCSS or Less file also lists the `class` and `id` attributes that use it in the project's HTML files. A note says how many usages come from IDECraft's own index instead of the language server, and the MCP tool `find_usages` marks each of them with `source: own_index` (SPEC-0293). (#636)
- In a project without a Maven or Gradle build file the project tree recognises source folders from the files: the folder that is left when the package a Java or Kotlin file declares is taken off its folder, for example `src/main/java` for `src/main/java/lab/inventory/Inventory.java` with `package lab.inventory;`. Such a folder has the source folder icon, a folder at or below `src/test` the test folder icon and tint, and the packages below it are shown as one row (`empty.a.b`) like below a declared source folder. A new Java class or Kotlin file there starts with its package, also outside a folder named `src`, and the MCP tool `project_tree` reports the role. Only the project's own files are read, at most 1 000 of them and 3 of a folder; a folder with a build file keeps what the build file says. The Java language server keeps its own rule for such projects (SPEC-0048, SPEC-0275). (#634)
- A field annotated `@Autowired` in a Spring project, or `@Inject` in a Micronaut project, gets the weak warning "Field injection: constructor injection is recommended" at the annotation, as both frameworks' documentation recommends the constructor. Test sources are left out, and Jakarta EE and Quarkus projects get none, since their documentation treats field injection as a usual form. The Spring tool window lists these after the wiring problems, and the MCP tool `spring_beans` gives every problem a `severity`, `warning` or `weak`. A quick fix is not offered yet (SPEC-0115, SPEC-0134). (#634)
- Go files show parameter names before the arguments of a call, as Java, Kotlin, C and TypeScript files do: gopls gives these hints only when asked, and IDECraft now asks. The MCP tool `inlay_hints` lists them (SPEC-0291). (#632)
- The project tree shows a chain of packages in a source or test folder of a Maven or Gradle module as one row: `lab.shop.core` instead of the three folders `lab`, `shop` and `core`. A row ends where a package has files or more than one sub-package. New, Rename, Delete, Cut, Copy and Paste on such a row act on its innermost folder; Rename renames that folder only. "Compact Middle Packages" at the top of the Project tool window's ⋮ menu switches it; it is on by default and kept in the IDE settings as `project_view.compact_middle_packages` (also `compact_middle_packages` of the MCP tool `set_ide_settings`). Folders outside source folders and in resource folders stay as they are (SPEC-0275). (#614)
- The MCP tool `project_tree` returns the rows the window's project tree shows, with the folders each row stands for, and expands, collapses and selects rows and switches "Compact Middle Packages" (SPEC-0275). (#614)
- Typing in the Run… chooser (⌃⌥R) and in the run widget's list filters the rows by name, ignoring case; the typed text is shown beside the title. A folder's heading stays above the rows left of it and disappears when none is left, and "Current File" and "Edit Configurations…" are found by their text. Enter runs the highlighted row, Backspace removes the last character, and Escape first clears the text and closes the list on the second press. The digits keep picking a row while nothing is typed; after the first character a digit is part of the name (SPEC-0087). (#610)
- Running from the context (⌃⇧R) with the caret in a test of pytest, Go or Rust runs only that test, and ▶ in the gutter of these tests runs each alone, as for JUnit, Vitest and Jest. The temporary configuration is named after the test, and a Rust file with tests runs them from the context (SPEC-0045). (#611)
- The test results get Rerun Failed Tests, which runs only the tests that failed in the last run with each runner's own selection and says why when it cannot, sorting by name or duration, Expand All and Collapse All, and a history of the last 10 runs of each configuration. The history keeps only names, outcomes and durations, in the user's settings folder. The top node is named after the file instead of "pytest". The MCP tool `run_configuration` takes `failed_only` (SPEC-0088). (#611)
- Quick fixes (⌥↩) in Python files where pyright offers none: at an unused import "Remove unused import" and "Optimize imports", at a local variable that is never read "Remove assignment target" and, when the value cannot do anything, "Remove statement", and at a name a function uses but nothing defines "Create parameter". IDECraft finds the places itself, also without a language server, and shows no extra highlighting. The MCP tool `fix_inspection` applies them, choosing one by `title` (SPEC-0098). (#602)
- Run configurations can be grouped in folders: a configuration with a Folder in the Edit Configurations dialog (the key `folder` in `.idecraft/run.toml`) is listed under that folder's heading in the dialog, in the run widget's list and in the Run… chooser (⌃⌥R); configurations without a folder come first, and Move Up and Move Down work within a folder (SPEC-0327, SPEC-0047). (#599)
- A run configuration runs once at a time unless "Allow multiple instances" is set in its form (`allow_multiple = true`). Starting one that is already running asks with Stop and Rerun and Cancel instead of stopping it silently; with the option a further instance starts beside it in a Run tab of its own, titled for example `web (2)`. Rerun in a Run tab restarts that tab's run as before. The MCP tool `run_configuration` refuses a second start, stops the running instance first with `if_running = "stop_and_rerun"`, and reports `running` and `second_start` in its dry run (SPEC-0047). (#599)
- Before launch takes three kinds of tasks beside other configurations: Build (the project's build steps as in Build Project, and a package's script named `build`), Run external tool (a program with arguments and a working directory) and Open browser (a URL opened with the system's opener once the configuration has started). They are written as `before_launch` in `.idecraft/run.toml`, edited as lines of the form's "Before-launch tasks" field, accepted by the MCP tool `run_configuration_edit` and shown as steps by `run_configuration`. Open browser opens only `http` and `https` URLs and `.html` pages of the project (`file://${workspace}/…`); every other URL scheme is refused. None of the tasks runs and no page is opened in an untrusted project (SPEC-0047, SPEC-0327, SPEC-0278). (#599)
- Inline (⌥⌘N) works in Python files, whose language servers offer no inline refactoring: with the caret on a local variable of a function, at its assignment or at a read, IDECraft replaces every read by the assigned expression, in parentheses where the operators around it need them, and removes the assignment, as one undo step. It refuses and says why in the status bar where the program could then behave differently: a value with a call that is read more than once or not right after the assignment, a name the value reads that is assigned again before a read, a variable used in a nested function or a `lambda`, a module-level name, a parameter. Inlining a function is not supported yet. The MCP tools `code_actions` (`refactoring: "inline"`) and `apply_code_action` (`Inline variable`) do the same, also without a language server (SPEC-0330). (#592)
- Extract Constant (⌥⌘C) works in Python files: a selected expression made of literals, of constants the module binds once above, and of a few built-in functions such as `len` and `max` becomes a line `NAME = …` at module level before the surrounding top-level statement, and the name popup opens at the new name, for example `APPLICATION_JSON` for `"application/json"` and `CONSTANT` for `60 * 60`. An expression whose value could differ from one evaluation to the next is refused with the reason: a parameter or local name, a list, dict or set, any other call. The MCP tools `code_actions` (`refactoring: "extract_constant"`) and `apply_code_action` (`Extract constant`) do the same (SPEC-0330). (#592)
- Optimize Imports (⌃⌥O and the MCP tool `optimize_imports`) works in JavaScript, TypeScript, Vue and Svelte files: the file's language server removes the unused imports and sorts and combines the rest, on the editor's unsaved text and as one undo step that keeps every caret on its text. The status bar says what happened, for example `Removed 2 unused imports and sorted the imports (language server)`. ESLint and Prettier of the project are not run by this action; without a language server the status bar names the one to install and nothing changes (SPEC-0123). (#582)
- Reformat Code (⌥⌘L) and the MCP tool `format_file` format SQL files with a formatter of IDECraft's own: every clause starts a line, joins are indented under `from`, `and` and `or` are aligned under `where` and `having`, every row after `values` and every column of `create table` gets its line with the column types aligned, and operators and commas get their spaces. Only whitespace changes: keyword case, comments and strings stay as written, statements other than queries, `insert`, `update`, `delete`, `create table` and `create view` are left as they are, and a file that cannot be read without doubt, for example with a string that never ends, is refused with the line and left unchanged. A selection is not formatted alone (SPEC-0043, SPEC-0075). (#635)
- Reformat Code (⌥⌘L) and the MCP tool `format_file` format Markdown files in a project without Prettier: a blank line is put before and after every heading and the columns of tables are aligned. Code blocks, front matter and HTML are passed over, and no other text changes (SPEC-0043, SPEC-0075). (#635)
- Agents can change the line breakpoints of a debug session while it goes on: the MCP tool `debug_breakpoints` lists every file's breakpoints as the debug adapter has them now, with the line it moved them to and why one is not bound, and replaces a file's breakpoints while the program is stopped or still running. `debug_start` with `saved_breakpoints: true` starts with the workspace's saved breakpoints as the window's Debug action does, switched-off ones left out, and a breakpoint given with `enabled: false` is not set (SPEC-0127). (#646)
- The MCP tool `debug_start` debugs Python scripts with debugpy and the project's selected interpreter; before, agents could only attach to a Python program that already ran. `debug_resume` with the action `wait` waits for the next stop of a program that still ran when the last wait ended, without pausing it. `debug_attach` takes exception and method breakpoints as `debug_start` does (SPEC-0054, SPEC-0147). (#646)
- The MCP tools `describe_table` and `table_ddl` take a `schema`, as `list_tables` does: a table or view of another schema, or of a SQLite database attached with `ATTACH … AS name`, is described and shown as SQL, where before it could only be listed. A name missing in that schema is an error that names the schema (SPEC-0089). (#671)
- Folding: Expand Recursively (⌥⌘=) and Collapse Recursively (⌥⌘-) open or fold the region at the caret with everything inside it; after Collapse Recursively the regions inside are still folded when the outer one is opened. Expand All to Level 1–5 (⌥⌘* on the number pad, then the digit) leaves the file's regions open down to that nesting level and folds the deeper ones, and Expand to Level 1–5 (⌘*, then the digit) does the same inside the region at the caret. Find Action lists them under Folding (SPEC-0083). (#658)
- The editor carries out more of the actions its keymap binds: ⌃M moves the caret to the matching bracket, ⌃L scrolls the caret's line to the middle of the view, Previous Method and Next Method (⌃⇧↑, ⌃⇧↓) move to the nearest method or function name, Last Edit Location (⇧⌘⌫) walks back through the places where the file was edited and Next Edit Location (Find Action, no key) forward again, and Move Element Left and Right (⌥⇧⌘←, ⌥⇧⌘→) exchange an argument, a parameter or an item of a list with its neighbour. The MCP tool `editor_keystrokes` presses them, and `editor_action` has `move_element_left` and `move_element_right` (SPEC-0056, SPEC-0057, SPEC-0071). (#658)

### Changed
- Find Action lists the bookmark actions under Bookmarks, the name of their submenu, instead of Navigate (SPEC-0124). (#683)
- The keys that insert a suggestion from the completion list (Enter, and Tab to replace the rest of the name) and the keys of Search Everywhere that switch its tabs (Tab, ⇧Tab) and open the selected item (Enter) are keymap actions: Settings › Keymap lists them as Insert Suggestion, Replace with Suggestion, Next Tab, Previous Tab and Open Selected Item, and other keys can be given to them. With the bundled keymaps the keys work as before (SPEC-0072, SPEC-0067). (#679)
- HTTP client: a request from a request file is sent with `Accept-Encoding: gzip, deflate` unless it sets `Accept-Encoding` itself or has a `Range` header. A request that needs the body exactly as the server stores it says `Accept-Encoding: identity` (SPEC-0046). (#673)
- HTTP client: a redirect to another host, port or scheme is followed without the request's `Authorization`, `Proxy-Authorization`, `Cookie` and `Host` headers, a redirect from https to http is not followed, and neither is one to an address that is not http or https. Output says what was kept back or not followed. Before, the credentials of a request went wherever a redirect pointed (SPEC-0046). (#667)
- HTTP client: response handler scripts (`> {% … %}`) and response targets (`>> file`) in a request file are left out and named in Output; IDECraft does not run scripts from request files and does not write responses to files. Before, their text was sent to the server as the request body (SPEC-0046). (#667)
- The agent log `.idecraft/agent-log.jsonl` records the URL of a request without its user information and with `{{name}}` in place of values from `http-client.private.env.json` (SPEC-0053, SPEC-0102). (#667)
- Text in one of the 16 terminal colours is readable in every theme: where a colour of the theme does not reach a contrast of 4.5 : 1 on the terminal's background (black and bright black on the dark themes, bright yellow and bright white on the light ones, ten of sixteen in IDECraft Dark), it is drawn in a variant moved towards the text colour. Coloured cell backgrounds, text on them, the 256 colours and direct colours stay as the program sends them (SPEC-0060, IMP-0402). (#656)
- A theme never leaves a view without a colour: a colour its files lack or spell wrongly is taken from the parent theme, else derived from the theme's own background, text and accent, so a light theme gets no dark default. Each case is written once per run to `theme.log` in the log folder (SPEC-0060). (#656)
- A relative file of a SQLite or DuckDB connection is looked for in the project folder, not in the folder IDECraft was started in, so `path = "data/shop.db"` in `.idecraft/connections.toml` opens the same file for everyone who has the project (SPEC-0008). (#650)
- The storage tables SQLite creates for full-text (FTS5) and R-Tree tables are no longer listed as tables of the database; the virtual table itself is, with the columns a `SELECT *` returns (SPEC-0013). (#650)
- Testing or opening a SQLite connection reads the file at once and says what is wrong in words: the file is not a SQLite database, another program is writing to it, the file or its folder cannot be read, or the path is a folder. SQLite's own result code follows in brackets (SPEC-0108, SPEC-0011). (#650)
- Reformat Code and the MCP tool `format_file` lay out two places of an SQL file differently: a join starts under the table name of its `from` line, nine spaces in with the indentation of four, also in a subquery, where it was indented by one level; and the column list of `create table` opens with its parenthesis on a line of its own (SPEC-0043, SPEC-0075). (#643)
- Reformat Code and the MCP tool `format_file` do more in a Markdown file of a project without Prettier: one blank line is put after a heading underlined with `=` or `-`, before and after a table and a fenced code block, and between two lists with different markers, as before around `#` headings. The row under a table's header is filled with dashes without spaces (`|------|-----:|`), and several spaces between the words of a paragraph become one. Code spans, link targets, tags, trailing spaces, list items, block quotes and code blocks keep their spaces. The formatter checks its result and leaves the file unchanged with a message if more than whitespace would change (SPEC-0043, SPEC-0075). (#643)
- Text pasted into the terminal no longer carries control characters other than tabs and line ends. An escape character in the clipboard could end the bracketed paste early, so that the rest ran as typed commands (SPEC-0062). (#642)
- Output shown in the terminal cannot make it keep data without limit: an operating system command of more than 64 KiB is dropped, a window title is cut at 1 024 characters, a hyperlink address of more than 2 083 bytes is plain text, and a cell keeps at most 16 combining marks. Queries whose answer a program could choose — the window title, colours, the clipboard, settings — are never answered, and output cannot write the clipboard (SPEC-0038). (#642)
- The menu bar reads File, Edit, View, Navigate, Code, Refactor, Build, Run, Tools, Git, Window, Help: Git now comes after Tools. Editor Tabs, Hide Active Tool Window and Hide All Tool Windows moved from the View menu to the Window menu, and Find Action shows them there (SPEC-0124). (#638)
- The File Structure popup, the Structure tool window and the MCP tool `document_symbols` show an HTML file nested as the document is: `head` with its children, `body` with its children and theirs, in the order of the document. Each element is named with its id and classes, such as `main#prices.card` or `button.button.primary`, and a link, image or script has its address beside it. The list used to be flat, with tag names only, and needed the HTML language server (SPEC-0079). (#636)
- Reformat Code and the editor indent SCSS and Less files with two spaces, as JSON and YAML; CSS keeps four. Settings › Editor › Code Style has rows for SCSS and Less, which followed the CSS row before. The MCP tool `format_file` takes its indentation from the file's `.editorconfig`, then from Code Style for the language, where it used four spaces for every language; `tab_size` and `insert_spaces` still override both (SPEC-0043, SPEC-0150). (#635)
- Reformat Code puts no blank lines around `head` and `body` of an HTML file and closes an empty XML element with `/>` without a space before it (SPEC-0043). (#635)
- The Endpoints tool window and the MCP tool `endpoints` list a mapping with several HTTP methods as one row that names them all (`POST|PUT`) instead of one row per method, keep the slash at the end of a Spring, FastAPI or Flask path (`/api/products/` for `@PostMapping("/")`), and show no method for a mapping that names none instead of `ANY`. The methods of REST client interfaces (`@RegisterRestClient`, Micronaut `@Client`, `@FeignClient`) are listed again, marked "client"; Generate Request leaves them alone and uses the first method of every other row. `endpoints` gains `methods` (the list, empty for a mapping without a method) and `kind` (`server` or `client`); `method` now holds the methods joined with `|` and still `ANY` for none, and `request` is null for a client row (SPEC-0103). (#634)
- The MCP tool `code_actions` lists only the actions that can be applied at the position. A language server such as typescript-language-server also offers refactorings that do not apply there, for example "Convert default export to named export" or "Extract to typedef" at any position of a TypeScript file; they were listed between the others. With the new parameter `applicable_only` set to false they are listed after the applicable ones, each with the server's reason in `disabled`. The context actions list (⌥↩) in the window shows them greyed after the applicable ones as before (SPEC-0041). (#610)
- The File Structure popup, the Structure tool window and the MCP tool `document_symbols` show a JavaScript or TypeScript file the way they show a Python file: the local variables of a function are no longer listed, only the functions and classes declared inside it. Each function and method carries its parameters with the types the source states and its return type, for example `messy (a: number, b?, ...rest: string[])` and `area (): number`; a field, an interface property and a variable carry their annotated type. An arrow function assigned to a constant, such as `const lam = (q: number) => q + 1`, is listed as a function. Types the compiler infers are not shown (SPEC-0079). (#585)
- The MCP tool `format_file` formats a file with the project's own Prettier when Reformat Code (⌥⌘L) in the window would: a whole file of a trusted project that has Prettier installed. It used to ask the language server in every case, which gave a TypeScript file four spaces and no semicolons where the window gave Prettier's layout. With a range, without Prettier or in safe mode the language server formats as before. Every answer now names what formatted in `formatter` and `formatter_path`. `prettier_file` is unchanged (SPEC-0123, SPEC-0043). (#585)
- Find in Files in a remote project searches only the project's own files, as it does in a local project: virtual environments such as `.venv`, installed dependencies, build output and files Git ignores are left out on the host, and the line in the head says how many folders and files were not searched. The toggle "Libraries and ignored files" is now shown for remote projects and searches them; a folder named in the Directory scope and the files of the Open Files scope are searched whatever they are. Replace in Files stays unavailable for remote projects (SPEC-0029, SPEC-0066, SPEC-0318). (#577)
- Inspect Code over the whole project inspects only the project's own files and says in one line under the results what it left out, for example `2 folders and 1 file not inspected (libraries and ignored files)`. The current file or its folder is inspected whatever it is. The MCP tool `inspect_code` now answers with an object: the findings are under `findings`, where they used to be the whole answer, and `not_inspected` holds that line; a file or folder named as `path` is inspected whatever it is (SPEC-0098). (#577)
- The Endpoints tool window and the MCP tool `endpoints` list only the routes of the project's own files: routes declared in a virtual environment, in installed dependencies, in build output or in a file Git ignores no longer appear. Test sources under `src/test/` stay out as before (SPEC-0103). (#577)
- Move (F6) and the MCP tool `move_file` update references only in the project's own files: an include or import in a virtual environment such as `.venv`, in installed dependencies, in build output or in a file Git ignores is no longer rewritten. The file being moved and the target folder are taken as named. The status bar says how many files were left unchanged; `move_file` lists them as `outside_project` with the reason, and `include_outside` changes the ones named by index (SPEC-0114). (#600)
- Renaming a table, view or column from the Database tool window or with the MCP tool `rename_sql_object` changes only the project's own SQL files. A `.sql` file in a virtual environment, in build output or ignored by Git is listed after the others, unchecked, with the reason; a click includes it. `rename_sql_object` lists these files as `outside_project`, and `include_outside` changes the ones named by index (SPEC-0019, SPEC-0128). (#600)
- The Spring tool window, the bean problems in the editor and the MCP tool `spring_beans` read only the project's own files: a bean class or an `application.properties` in installed dependencies, in build output or in a file Git ignores no longer adds beans, candidates or keys (SPEC-0115). (#600)
- The inspection "Unused declaration" and the MCP tool `reference_index` no longer count a use in a virtual environment, in installed dependencies or in build output: a method that only a copy under `build` or a package in `.venv` names is now reported as unused. A use in a generated source that Git ignores still counts, and unused declarations are reported only for the project's own files (SPEC-0316). (#600)
- Plugins with the permission to read the project get only the project's own files from `list_files`: virtual environments, installed dependencies, build output and files Git ignores are no longer listed (SPEC-0156). (#600)
- Search Everywhere (Files and All) and Go to File list only the project's own files, as Find in Files and Rename do: virtual environments such as `.venv`, installed dependencies, build output and files Git ignores are left out, and a line under the results says how many folders and files were not listed. "Include non-project items" lists them; files open in an editor or opened recently are found in any case. Classes, symbols and text are searched as before. The MCP tool `search_everywhere` takes `include_non_project` and returns `not_listed` (SPEC-0031, SPEC-0067). (#573)
- Extract Method in Python files writes the types it knows for certain on the new function: `def extracted(items: list[Item], argv: list[str]):` where it used to write `def extracted(items, argv):`. A parameter keeps the annotation it has in the surrounding function, a variable the one of its annotated assignment, and pyright or basedpyright supplies the rest, the return type included, on the unsaved text. A type is written only when the file already has a name for every part of it: IDECraft adds no import, writes no unknown or partly unknown type, and leaves such a parameter without a type. Without a language server the annotations of the file are used alone (SPEC-0330). (#571)
- Extract Constant (⌥⌘C) in Java files proposes a name that says what the value is: the constant is named after the parameter the selected value is passed to, after the variable or field it initialises, or after the method that returns it, for example `UNIT_PRICE_CENTS` for `25` in `new Item("A-1", "Bolt", 3, 25)` where it used to be `_25`. The name popup opens with that name and the MCP tool `apply_code_action` reports it as `new_name`. Extract Variable (⌥⌘V) does the same where the language server would only write a single letter, for example `unitPriceCents` instead of `i` (SPEC-0122). (#595)
- Inline (⌥⌘N) on a Java method asks what to inline instead of applying one variant at once: all usages and remove the method, all usages and keep the method, or, with the caret on a call, this usage only. The MCP tool `code_actions` with `inline` lists the same variants and `apply_code_action` takes their titles. A method declared in another file is inlined as before, without a choice (SPEC-0122). (#595)
- A breakpoint on uncaught exceptions stops a Python program once for an exception nobody catches; it stopped twice, once for each of debugpy's two filters for such exceptions. When a program stops on an exception, the MCP debugging tools name it in the reason, for example `exception: ValueError: boom`, as the Debug window does (SPEC-0146). (#646)
- The MCP tool `debug_inspect` writes its expression to the agent log before it runs, as `debug_evaluate` does: inspecting a value evaluates the expression in the debugged program (SPEC-0054). (#646)

### Fixed
- Java quick fixes are found also on a busy computer: IDECraft waits for jdtls's exact list of problems only when the first list names them by their line alone, and long enough for a slow server. Before, the fix of a type error, such as "Wrap using 'String.valueOf()'", could be missing (SPEC-0076). (#691)
- Remote projects: Disconnect in the connection widget now always holds. Before, on a busy computer a reconnection round that was already running could set the widget back to *Connected* although the connection was broken (SPEC-0317). (#691)
- PHP problems are shown also on a busy computer: IDECraft takes the list intelephense publishes after checking the file against its index, not the quick one before it, which could be empty, and not one published while it indexes (SPEC-0042). (#691)
- Kotlin files are highlighted completely right after opening: IDECraft waits until kotlin-language-server has compiled the file before it asks for highlighting, usage counts and parameter hints. Before, a question asked too early, for example on a busy computer, got only the declarations, without calls, properties read through a receiver or names in string templates, and no uses from other files, until the next change (SPEC-0042). (#691)
- Shortcuts with Shift and a digit run from the keyboard: ⌃⇧0 to ⌃⇧9 (Toggle Bookmark 0 to 9) and ⇧⌘8 (Column Selection Mode) did nothing, on every keyboard layout, because a key event carries the character the layout types there (`!`, `@`, on a German layout `"`, `§`) and not the digit. The digit's shortcut now runs on a US layout and, on macOS, on every layout the toolkit describes, German and French among them; Settings › Keymap records such a shortcut as the digit's. On Linux and Windows a layout other than the US one is not covered yet. Other shortcuts resolve as before (SPEC-0028). (#683)
- A SQLite view that cannot be read, because it names a dropped table or column, says so in the Database tool window: its row reads `cannot be read:` with the database's message, and it has no arrow to expand, where a click showed an open arrow with nothing below. The MCP tools `list_tables` and `describe_table` return the message as `unreadable`, and `object_doc` has it as a line (SPEC-0013, SPEC-0089). (#682)
- A unique partial index of a SQLite table is no longer taken for a key of the table: editing data does not use it to identify a row, Copy Table does not turn it into a unique constraint, and the diagram does not mark its columns as unique (SPEC-0013). (#682)
- Running a SQL script no longer cuts a trigger, procedure or function at the `;` inside its body: a SQLite `CREATE TRIGGER … BEGIN …; …; END`, a MySQL or MariaDB procedure, function, trigger or event with `BEGIN … END`, `IF … END IF`, loops and `CASE`, and a PostgreSQL or DuckDB function with `BEGIN ATOMIC` run as one statement, while `IF(…)` and `REPEAT(…)` stay functions. On SQL Server a `CREATE` or `ALTER` of a procedure, function, trigger or view runs to the next `GO` (SPEC-0005). (#671)
- The SQL inspections no longer report the hidden columns of a SQLite virtual table as unknown, such as `rank` and the table's own name in `select title from docs where docs match 'x' order by rank` on an FTS5 table. The MCP tool `describe_table` lists them as `hidden_columns` (SPEC-0015). (#671)
- HTTP client: redirect locations such as `../path`, `//host/path` and `?query` are resolved as RFC 3986 says; the `#fragment` of a URL is no longer sent to the server; a POST, PUT or PATCH without a body sends `Content-Length: 0`; a redirect loop ends with a note after five redirects (SPEC-0046). (#667)
- HTTP client: a request whose header or URL contains a line break, which a variable of an environment file can bring in, is refused instead of being sent as extra header lines (SPEC-0046). (#667)
- HTTP client: a response with a content coding is described as "N bytes, content coding gzip, not decoded" instead of as binary data, text in ISO-8859-1 is shown as text, and a request that runs into its timeout says "timed out" (SPEC-0046, SPEC-0096). (#667)
- PHP: with intelephense 1.12 and older, and whenever intelephense starts again for a project it has indexed before, questions are answered at once instead of after a two-minute wait for an indexing it does not report (SPEC-0042). (#659)
- Switching Sync with OS off in Settings › Appearance shows the theme chosen without it again at once. Before, the theme of the system's appearance stayed on screen and the next start showed another one (SPEC-0131). (#656)
- One value of the wrong kind in `settings.toml`, for example a text where a number belongs, no longer resets every setting to its default and gets the defaults written over the file by the next change; only that setting falls back (SPEC-0129). (#656)
- Warnings, notes and status labels are readable in the light themes: warning text in dialogs and the ▲ of the inspection widget were a light amber on white in Light and Islands Light, and status badges of connectors a light grey. Status text now reaches 4.5 : 1 on tool windows and popups in every theme, problem marks 3 : 1 (SPEC-0060). (#656)
- The shortcut text in tooltips of IDECraft Dark reaches a contrast of 4.5 : 1 (was 4.17) (SPEC-0060). (#656)
- ⌃⌥E (Ctrl+Alt+E) switches Search in Selection of the find bar, and the filter menu shows the key beside the entry. The action had no key in either bundled keymap: it was to take the key only where no other action had it, and the keymap gives that key to the reference's name of the same command (SPEC-0028, SPEC-0065). (#654)
- A program the debug adapter cannot start, for example a Go program that does not build, fails at once with the adapter's message and what the compiler wrote; before, the Debug window and `debug_start` waited 30 seconds and reported a timeout (SPEC-0039). (#652)
- A SQLite database in WAL mode that lies in a read-only folder can be read: IDECraft opens it as an unchanging file instead of failing with "attempt to write a readonly database", and creates no file next to it (SPEC-0011). (#650)
- One view over a table that was dropped no longer makes the whole SQLite schema unreadable: the tables and the other views are listed, the broken view without columns (SPEC-0013). (#650)
- In a SQLite schema a column name with a comma is one name in indexes and foreign keys, an index on an expression shows the expression instead of nothing, and a foreign key written without columns (`REFERENCES parent`) names the parent's primary key (SPEC-0013). (#650)
- Generated SQL for SQLite (`generate_ddl` and the schema comparison) puts a default that is an expression, such as `(strftime('%s', 'now'))`, back into brackets, so the statement runs (SPEC-0018). (#650)
- The project tree shows the source, test, resource and output folders of a Maven or Gradle module whose build file lies in a sub-folder, also when the project folder itself has none, and joins its packages to one row. IDECraft reads these build files in the background from the project's own files only, without running Maven or Gradle (SPEC-0048, SPEC-0275). (#648)
- A breakpoint condition the debugger cannot evaluate no longer passes without a word. In a Python program a condition with a misspelt variable was skipped silently at every hit and any other failing condition never stopped; now the error stands in the Debug console and the program stops at that hit. In a Java program a failing condition stopped at every hit and a failing log message wrote nothing, with no explanation; java-debug's messages for both now appear in the Debug console (SPEC-0039). (#646)
- After attaching to a running JVM, breakpoint conditions, log messages and Evaluate Expression work: java-debug refused every evaluation because the project was not named to it, so a conditional breakpoint stopped every time and a logging breakpoint logged nothing. IDECraft now names the project of the sources that have breakpoints, or the only project of the workspace (SPEC-0147). (#646)
- The MCP tool `debug_start` reported the breakpoints of a Node.js program as not bound although the program stopped at them, and never showed the line js-debug had moved a breakpoint to: it now returns the breakpoints as the adapter has them once the program has stopped (SPEC-0127). (#646)
- Shell scripts: the structure, Go to Declaration and completion of a file whose text in the editor is not saved yet come from the editor's text from the first question on. bash-language-server reads the project's saved files once it has started and used to answer from the saved content of the file opened first (SPEC-0042). (#640)
- Resizing the terminal while a full-screen program such as `vim` or `less` was open left the shell's screen at the old size when the program ended: lines were cut or too long. The shell's screen now follows every resize, and its rows that no longer fit go to the scrollback (SPEC-0038). (#642)
- The terminal misread some colour and style sequences: a curly underline (`4:3`) also turned the text italic, `4:0` reset every attribute, an underline colour (`58;5;n`, `58;2;r;g;b`) switched on bold, underline or inverse, and a true colour with a colour space field (`38:2::r:g:b`) got the wrong colour (SPEC-0038). (#642)
- A window title that contains a semicolon is no longer cut at the semicolon (SPEC-0038). (#642)
- Reformat Code and the MCP tool `format_file` indent a JavaScript or TypeScript file of a project without Prettier with the indentation asked for. A badly formatted file could come out with the indentation its first lines happened to have, for example six spaces (SPEC-0043). (#635)
- IDECraft never lets rustup download a toolchain because a project's `rust-toolchain.toml` names one that is not installed: it says that the toolchain is missing and how to install it. When rust-analyzer is missing from the toolchain a project uses, the message names that toolchain and the command that adds the component to it, and the MCP tool `language_servers` answers for its workspace folder (SPEC-0042). (#632)
- Completion in C and C++ files lists the members of a class or struct with their kinds and types right after a file is opened. Asked before clangd had parsed the file, it offered the words of the file instead, for example `print` and `include` after `shape.` (SPEC-0042). (#632)
- PHP files answer on the first question after intelephense starts: quick documentation, completion, declarations, usages, parameter information and problems came back empty until the server had indexed the project, without a message. IDECraft now waits for the indexing (SPEC-0042). (#632)
- CSS, SCSS and Less files show their problems, such as an unknown property or an empty rule, with the server's quick fixes. The CSS language server reported nothing because its question for its settings went unanswered (SPEC-0042). (#632)
- The MCP tool `file_diagnostics` returns the compiler's errors for a Rust file. It answered with rust-analyzer's first, mostly empty list and did not wait for the `cargo check` that the server runs after loading the project (SPEC-0042). (#632)
- A feature that a language server lacks says so in words, for example "intelephense does not offer renaming" or "rust-analyzer does not offer a type hierarchy", instead of "server error -32601: Unhandled method" or "nothing to rename here" (SPEC-0023). (#632)
- A stylesheet no longer shows "1 usage" at every rule: the CSS language server lists a rule among its own usages, and IDECraft no longer counts that place (SPEC-0292). (#632)
- Resolving a merge conflict in a binary file no longer replaces the file with an empty one. A binary file, a file that is not UTF-8 and a file one side deleted are now one conflict that takes a whole side: the merge view offers only the left and the right side for it, and Apply and the MCP tool `git_resolve_conflict` write the chosen side exactly as Git holds it. Taking the side that deleted the file removes the file instead of leaving an empty one, and a file that is not UTF-8 keeps its bytes instead of getting replacement characters. `git_conflicts` reports `binary`, `has_base`, `has_ours` and `has_theirs`, and lists a binary file with one open conflict instead of none (SPEC-0101). (#628)
- The MCP tool `git_resolve_conflict` refuses a text that still has conflict markers instead of marking the file resolved; `allow_markers` writes it for a file that holds such lines on purpose. `take: "base"` is refused for a file both sides added, where it used to write only the lines both sides share (SPEC-0101). (#628)
- Conflict markers in a file with CRLF line ends end with CRLF, as Git writes them, in `git_conflicts` and `merge_three_way`; they ended with LF, which gave the file mixed line ends (SPEC-0037). (#628)
- Quick fixes (⌥↩) in Java files offer jdtls's fixes for unused code: at a local variable that is never read "Remove 'unused' and all assignments" and "Remove 'unused', keep assignments with side effects", at an unused private field or method its removal, at an unused import "Remove unused import", and at a type error such as `String text = 5;` "Change type of 'text' to 'int'" also when asked right after the file was opened. IDECraft used to send jdtls the first list of problems, from its build, whose places do not match the opened text, and got only "Ignore compiler problem(s)" and "Add @SuppressWarnings". Unused code is shown as a weak (grey) warning. The MCP tool `code_actions` lists the same fixes. jdtls has no "Wrap using String.valueOf()", and an unused local variable in a method with a compile error is not reported until the error is fixed (SPEC-0076). (#626)
- Reformat Code (⌥⌘L) and the MCP tool `format_file` format JSON, CSS, SCSS, Less and HTML files in a project without Prettier, the whole file or a selection. The language servers of these files format only when asked to at their start, which IDECraft did not do, so the answer was "the language server cannot format a file" (SPEC-0043). (#623)
- Reformat Code (⌥⌘L) never ends without a word, and `format_file` answers in a sentence that says what is missing and what to do. A file of unknown type used to do nothing in the window; a shell script was reported as already formatted when `shfmt`, which bash-language-server formats with, is not installed; a Scala file of a project without `.scalafmt.conf` failed with a protocol error. Now the status bar names the case: no formatter for the file type or for SQL, a language server without a formatter (Markdown with marksman, Groovy), a server that formats whole files only when a selection exists (Go, Rust, TOML, YAML, Svelte), the missing `shfmt` with the way to install it, the missing `.scalafmt.conf`, or what the server itself said or asked instead of formatting. Where the project's Prettier would format the file, the sentence says so (SPEC-0043, SPEC-0075). (#623)
- Reformat Code (⌥⌘L) in a CSS, SCSS, Less or HTML file that is already formatted says "Already formatted." instead of reporting a change that changes nothing and leaving an empty undo step (SPEC-0043). (#623)
- A Rust project whose toolchain differs from rustup's default gets its language server: whether the toolchain has rust-analyzer is checked in the project folder, not in the folder IDECraft was started from. A project whose toolchain lacks the component is told so with the command that adds it, instead of "the language server stopped" (SPEC-0042). (#623)
- The Endpoints tool window and the MCP tool `endpoints` read the forms of mapping annotations the frameworks document. A mapping with several paths or several request methods (`@PutMapping(value = {"/{id}", "/update/{id}"})`, `method = {RequestMethod.POST, RequestMethod.PUT}`) gives one row for each, and a class with several paths lists its endpoints under each. A mapping written over several lines, or on the line of its method, is read with its path and handler; `produces`, `consumes` and `params` are no longer taken for a path. A Spring `@Controller` class keeps the prefix of its `@RequestMapping`. JAX-RS paths start with the project's `@ApplicationPath`, Micronaut's `uri`, `uris`, `@Head`, `@Options` and `@Trace` are read, and generated requests use `quarkus.http.port`. The interfaces of HTTP clients (`@RegisterRestClient`, Micronaut `@Client`, `@FeignClient`) are no longer listed as endpoints of the application (SPEC-0103). (#622)
- The bean model of Spring projects (warnings in the editor, the Spring tool window, Go to Bean, the MCP tool `spring_beans`) no longer reports "No bean of type …" for beans the framework provides: a class with a composed annotation that carries a stereotype, a Spring Data repository interface, a `@ConfigurationProperties` class, a `@FeignClient` interface, and a `@Bean` method in a component class. Two beans of one type that each have a `@Profile` or a condition are not called ambiguous, a `@ConditionalOnMissingBean` bean gives way to another one, and beans of the test sources are candidates only for the tests. A `@Bean` is named by `name` or its value, not by `destroyMethod`, and `@Qualifier` finds its aliases (SPEC-0115). (#622)
- Configuration keys of `@Value` are checked the way the frameworks bind them: a key in kebab case finds its camel-case spelling in the file (`shop.max-items` finds `shop.maxItems`), keys of YAML lists carry their index (`providers[0].url`), only YAML keys with a value count, a continued line of a `.properties` file is no key, and `random.*`, JVM system properties such as `user.home` and names in the form of environment variables are not reported as undefined (SPEC-0115). (#622)
- In Jakarta EE, Quarkus and Micronaut projects a resource method with `@Produces(MediaType…)` is no longer listed as a bean named after the method or the media type, and its parameters are no longer checked as injection points. Qualifier annotations the project declares pick their bean, producer fields declare beans, and `@ConfigMapping` interfaces, REST client interfaces, Micronaut `@ConfigurationProperties` classes and declarative clients count as beans. A `@ConfigProperty` of an `Optional` type needs no value, and a key defined for one profile (`%dev.key`) counts as defined (SPEC-0134). (#622)
- In the ER diagram ⇧⌘0 fits the diagram on every keyboard layout. On a German layout, where ⇧0 types `=`, it zoomed in instead, from 100 % to 125 %; zooming in is ⌘+ there (SPEC-0111). (#618)
- Include Destructive Changes after a schema comparison brings the Schema Diff tab to the front and gives the Services window the keyboard, so Enter includes and Escape cancels from wherever the action was called; before, the keys went to the editor and Enter typed a line break. Enter and Escape answer the data-loss question only while the Schema Diff tab is shown (SPEC-0110). (#618)
- Settings › Keymap: ⇧⌫ on a shortcut row restores the bundled shortcuts also while the search holds text, once the row was chosen with a click, ↑/↓ or Enter. It used to take a letter off the search, so on a Mac keyboard the restore after searching for an action needed fn⇧⌫. ⌫ alone still edits the search (SPEC-0105). (#617)
- Inline variable is offered in TypeScript and JavaScript files with the caret on a use of the variable, in the context actions list (⌥↩) and by the MCP tools `code_actions` and `apply_code_action`. It used to be greyed there with "Could not find variable to inline." and worked only at the declaration, because the request to the language server did not say that the actions were asked for explicitly (SPEC-0041). (#610)
- A refactoring shortcut or ⌥↩ pressed while the language server is still loading the project no longer ends without a list and without a message. The status bar says from the keystroke what is asked, in front of the problem at the caret, and names a server that is still loading, for example `Inline… (jdtls is still loading the project)`. A loading server's empty answer is not taken as final: Inline (⌥⌘N) and the extractions say `jdtls is still loading the project; Inline is asked again when it is ready.` and repeat the question once by themselves when the server is ready within 45 seconds, as long as the caret and the text have not changed; otherwise, and for ⌥↩ and Refactor This (⌃T), the line is `jdtls is still loading the project; try again when it is ready.` (SPEC-0095). (#613)
- Security: on a disk that ignores upper and lower case, the default on macOS and Windows, a path in another spelling such as `Node_Modules/x.js`, `.VENV/lib/x.py` or `.GIT/config` no longer counts as one of the project's own files. Rename, Find and Replace in Files, Move, the SQL rename, Inspect Code, Endpoints, Search Everywhere and the plugin API now judge a path by the names it has on disk, and the names of version control data, IDE data, virtual environments, installed dependencies and build output match in any case on every platform. On such a disk the ignore rules of Git match whatever the case, as Git itself reads them there. On a disk that keeps case apart, a folder of your own named `Build`, `Out`, `Dist`, `Target` or `Pods` is now left out like `build`; an action started on that folder still works on it (SPEC-0148). (#609)
- Security: plugins no longer get the text of a file they are not allowed to read just because you open it. The inspections, status widgets and completion of plugins do not run by themselves on a file whose name commonly holds secrets, such as `.env` or `server.pem`, or on a file that is not one of the project's own, such as one in `node_modules` or one Git ignores; tool windows and run configuration types of plugins are not told its name. A plugin action you pick on such a file asks first, naming the file and the plugin, with "Cancel" as the default. The MCP tools `run_plugin_action` and `plugin_inspections` refuse such a file unless the call passes `allow_secret_file: true`. A confirmed or allowed call is written to `file-audit.jsonl` in the plugins folder, without file contents (SPEC-0156). (#609)
- Security: a command suggested by a plugin no longer starts in a folder that a symbolic link leads to, which could lie outside the project. Such a suggestion is left out of the Run dialog with the reason, and a link put in the folder's place after you confirmed or always allowed the command stops it from starting. Run configurations of your own `run.toml` are not affected (SPEC-0276). (#609)
- Security: `read_file` of the plugin API reads a file from the handle it checked. A symbolic link or another file put at the path between the check and the read is refused and logged as "changed between the check and the read" (SPEC-0156). (#609)
- Security: a plugin with the permission to read the project can no longer read every file below the project folder by naming it. `read_file` gives only the project's own files, as `list_files` lists them: not a file Git ignores, not the data in `.git` or `.idecraft`, not installed dependencies or build output, nothing behind a symbolic link or outside the project. Files whose names commonly hold secrets, such as `.env`, `*.pem`, `*.key`, `id_rsa`, `.npmrc` and `credentials.json`, are refused even when Git tracks them; there is no setting to allow them. A file a plugin asks to open follows the same rule, which also closes a way to have a file outside the project opened with `..`. Every refusal is written to `file-audit.jsonl` in the plugins folder with plugin, path and reason and without file contents, and the MCP tool `plugins` returns the last 200 as `file_refusals` (SPEC-0156). (#606)
- Inline (⌥⌘N) and the other refactoring shortcuts no longer leave "Inline…" in the status bar when the language server does not answer: after 45 seconds IDECraft stops waiting, changes nothing and says so, for example `Inline failed: jdtls: no answer within 45 s`. Finding the Inline Method variants of a Java method now takes at most 15 seconds; when the server needs longer to list the usages, its own Inline Method is applied as before. The name Extract Constant proposes in Java waits at most 5 seconds for the server and then keeps the server's name (SPEC-0095, SPEC-0122). (#604)
- The usage counts at the lines of a TypeScript or JavaScript file no longer count the methods that implement or override a method: `area()` of an interface implemented three times and called once reads "1 usage · 3 implementations" instead of "4 usages". The count now comes from the same place as the list of Find Usages, so both always agree (SPEC-0320). (#597)
- After Optimize Imports (⌃⌥O) and other actions in a JavaScript or TypeScript file the status bar keeps the action's summary instead of replacing it at once with an ESLint message, and ESLint's note that it does not check a file ("File ignored because no matching configuration was supplied.") is no longer shown as a problem (SPEC-0123, SPEC-0070). (#591)
- Extract Variable, Extract Function and the other refactorings of typescript-language-server indent new code like the file around it, for example by two spaces instead of four (SPEC-0095). (#591)
- Find Usages (⌥F7) on a method of a TypeScript or JavaScript interface or class no longer lists the methods that implement or override it: on `area()` of an interface it lists the call, as other IDEs do, instead of the call and three declarations. The kind of each usage now comes from the code itself: calls, reads, writes, imports, type usages and declarations; before, a method declaration counted as a call. Rename still renames every place (SPEC-0293). (#588)
- Extract Variable (⌥⌘V) works in TypeScript and JavaScript files. With typescript-language-server it uses the server's "Extract to constant in enclosing scope", which IDECraft did not recognise as a variable, so `x>3` in `if(x>3) return x` was refused. With TypeScript 7's own server, which offers no extraction, IDECraft writes `const condition = x>3;` itself and opens the name popup, and refuses with a reason where moving the expression would change what the program does (SPEC-0095, SPEC-0320). (#586)
- Find in Files, Replace in Files and the text occurrences of a rename now include files that Git tracks although a `.gitignore` rule or `.git/info/exclude` matches them, such as a file added with `git add -f`. Untracked files there stay out, and a tracked file in a virtual environment or in installed dependencies is still not searched. IDECraft reads Git's index itself and starts no `git` process (SPEC-0148, SPEC-0029). (#567)
- Replace All and Replace in Replace in Files change exactly the matches the result list shows: the Directory scope, the Open Files scope and the comments and strings filter now hold for the replacement too, where Replace All used to replace in the whole project by search text and file mask alone. The files are searched again at the moment of replacing, so a match that is gone or has moved since the search is not replaced, and the status bar says what was left unchanged and why (SPEC-0066, SPEC-0029). (#566)

### Security

## IDECraft v0.16.0 — 2026-11-12

Stage: alpha

### Added
- Reformat Code (⌥⌘L) formats Python files, the whole file or the selection, with the formatter the project already has: ruff, else black, from the selected environment first and then from `PATH`. It runs on the editor's text in the project root, so `pyproject.toml` and `ruff.toml` apply and the result is what the project's own check accepts; nothing is downloaded or installed, and without a formatter the status bar says what to install. In safe mode only a formatter on `PATH` outside the project runs, not the project environment's. The MCP tool `format_file` does the same and names the formatter (SPEC-0329). (#548, #550)
- Optimize Imports (⌃⌥O) works in Python files: with ruff it removes unused imports and sorts the imports by the project's configuration; without ruff it removes the imports the language server marks as unused, keeps the used names of a statement such as `import os, sys`, and leaves imports inside `try` or `if` blocks, on lines with a comment and in `__init__.py` alone. The MCP tool `optimize_imports` returns the removed names, what was left and why, and the new text (SPEC-0329). (#548)
- `idecraft ui --selftest --list-groups` prints the groups of the window self-test with their step counts, without opening a window. `IDECRAFT_SELFTEST_SKIP` leaves groups out of a run, `IDECRAFT_SELFTEST_ONLY` takes a comma-separated list, and the meta group `debuggers` names every group that starts a debugger; the result line lists the skipped groups, and the run ends with the duration of each group. (#537)
- While a debug session runs, a breakpoint the debugger could not bind is drawn as a hollow ring in the gutter, and its tooltip says why; it fills once the debugger binds it, and every breakpoint is filled again when the session ends. The MCP tool `debug_start` returns `verified`, the line asked for and the reason for each breakpoint (SPEC-0127, SPEC-0091, SPEC-0132). (#524)
- JavaScript and TypeScript files show the type hierarchy (⌃H) and the gutter marks of overriding and implementing also without typescript-language-server, or when it fails: IDECraft then reads the project's files and follows their imports and re-exports. Methods, fields and accessors show what subclasses do with them, as in `1 usage · 2 implementations` or `· 1 override`; the MCP tool `usage_counts` returns the same (SPEC-0320). (#525)
- With TypeScript 7 installed, JavaScript and TypeScript files get its own language server (`tsc --lsp`), type errors included; typescript-language-server cannot run on TypeScript 7, and IDECraft now says so with the fix instead of staying without a server. A TypeScript 7 without its native program for the system is named with the command that installs it (SPEC-0042). (#533)
- Python files mark a parameter or local variable that has the name of a variable, function, class or import of the module or of an enclosing function, as a weak warning that names the outer scope and its line, for example `Parameter 'item' shadows the name 'item' of the module (line 12)`. `self`, `cls`, names starting with `_` and names declared `global` or `nonlocal` stay quiet; the inspection `python.shadows-name` can be turned off in the inspection profile, and the MCP tool `inspect_code` returns it (SPEC-0098). (#546)
- The completion list of a Python file names the class each member comes from, such as `Item` or `object`, at the right edge after the type. It appears a moment after the list opens and never holds up typing; pyright and basedpyright do not send it, so IDECraft works it out from the classes' sources and leaves it out where it cannot be sure. The MCP tool `complete_code` returns it as `origin` (SPEC-0072). (#546)
- Python files mark a method that never uses `self` as a weak warning, for example `Method 'area' does not use 'self'; it could be a static method or a function`. Methods with a decorator, special methods such as `__len__`, placeholder bodies, methods of classes with a base class or metaclass and of `Test…` classes stay quiet; the inspection `python.method-could-be-static` can be turned off in the inspection profile, and the MCP tools `inspect_code` and `file_diagnostics` return it (SPEC-0098). (#548)
- JavaScript and TypeScript files show the inferred type behind a class field without a type annotation, such as `: number` behind `count` in `count = 0`, and the value behind an enum member without an initializer, such as `Red = 0`, as inlay hints from typescript-language-server. The MCP tool `inlay_hints` returns them and marks type hints with `is_type` and enum values with `is_value` (SPEC-0291). (#554)
- The Python weak warning for a method that never uses `self` has the quick fix Make method static (⌥↩): it puts `@staticmethod` above the method and removes `self` from the parameter list. Calls through an instance, such as `shape.area()`, keep working and are not changed; the fix is not offered when the file calls the method through its class, as in `Shape.area(shape)`. The MCP tool `fix_inspection` previews and applies it (SPEC-0098). (#552)
- Extract Variable (⌥⌘V) and Extract Method (⌥⌘M) work in Python files, where the language servers offer neither: IDECraft works them out from the file itself. Extract Variable writes a line such as `qty = self.price * self.qty` above the statement and puts `qty` in place of the selected expression. Extract Method turns the selected statements, or one expression, into a method of the class or into a function above the current one; the names it reads become parameters, the names needed afterwards are returned, and `await` and a `return` on every path are kept. The new name is asked for right away. Where the change could alter what the code does, such as on the right side of `and`, in the condition of a `while`, with `yield`, or with a `return` on only some paths, nothing is changed and the status bar gives the reason. The MCP tools `code_actions` and `apply_code_action` offer both as `Extract variable` and `Extract method`, also without a language server (SPEC-0330, SPEC-0095). (#559)
- Extract Variable in Python files keeps the order in which a statement runs: with `second()` selected in `total = first() + second()` it refuses and says that `second()` would then run before `first()`. Expressions without a call, such as `self.price * self.qty`, can still be extracted after a call (SPEC-0330). (#562)

### Changed
- Find in Files and Replace in Files search only the project's own sources: virtual environments such as `.venv`, installed dependencies such as `node_modules`, build output, IDE data, folders the project excludes and files ignored by Git are left out, by the same rule as Rename. The panel says what was left out, as in `2 folders and 1 file not searched (libraries and ignored files)`. To search there on purpose, name the folder in the Directory scope or turn on the new toggle Libraries and ignored files; Replace changes files outside the project's own sources only with the toggle on and never touches version control data. The MCP tools `search_in_files` and `replace_in_files_preview` take `include_non_project` and `directory` and return `not_searched`; the preview lists files it leaves alone under `not_changed` (SPEC-0029, SPEC-0066). (#563)
- The structure of a Python file shows each function and method with its parameter list, such as `messy (a, b=2, *args, **kw)`, and no longer lists parameters and local variables below a function; module variables, class fields, nested functions and classes stay. This holds for the File Structure popup, the Structure tool window and the MCP tool `document_symbols`, which returns the parameter list as `detail` (SPEC-0079). (#548)
- The MCP tool `file_diagnostics` returns IDECraft's own inspection findings of the file after the language server's diagnostics, as the editor shows them, with `source` `IDECraft` and the inspection id as `code` (SPEC-0098). (#546)
- The MCP tool `complete_code` fills in the declaration, parameters and type of the items of a Python file without `details: true`, resolving for up to 500 ms; `details: false` turns it off (SPEC-0072). (#546)
- In the colour schemes IDECraft Dark and IDECraft Light, fields have their own colour, the purple of numbers and constants, instead of the plain text colour: Java fields, Kotlin properties, record components and SQL columns (SPEC-0027). (#527)
- Implement Methods (⌃I) in a Java class also lists the default methods of its interfaces, unchecked, and both Implement and Override Methods show each method's return type, such as `owner(): String`, when the declaring type's source is in the project. The MCP tool `override_methods` returns `return_type` (SPEC-0122). (#530)

### Fixed
- After Reformat Code, Optimize Imports, Reformat with Prettier or Fix ESLint Problems the caret and the selection stay on their text; before, a caret inside the reformatted part could end up in another function. The result is still one undo step (SPEC-0329, SPEC-0123). (#558)
- Rename (⇧F6) with "Search in comments and strings" or "Search for text occurrences" listed, and preselected, places in files that are not the project's own, such as the installed packages of a `.venv`; Enter would have rewritten them. Text occurrences are now searched only in the project's own sources: not in virtual environments and `site-packages`, installed dependencies such as `node_modules`, build output, version control and IDE folders, folders the project excludes, or files ignored by `.gitignore`. Code usages the language server reports in such files are listed apart with the reason and stay unticked; the MCP tool `rename_symbol` returns them as `outside_project` and changes them only with `include_outside` (SPEC-0148). (#557)
- In a project room, a file that another program was still writing could be read half written, and the merge with unsaved edits then wrote over what that program wrote. The file watcher now reports a file once it has stood still for one interval, and the merge writes back only over the file it read (SPEC-0026, SPEC-0323). (#553)
- Optimize Imports in a Python project in safe mode no longer says to install ruff when the project's environment has one that waits for trust: the status bar and the MCP tool `optimize_imports` now end with `(trust the project to also sort the imports with its ruff)` (SPEC-0329). (#552)
- Python: Find Usages, the references of `find_symbol_locations` and the rename preview no longer miss the places in other files when they are the first question to a freshly started pyright or basedpyright. IDECraft now asks only after the server has listed the project's files; before, Find Usages on a class could show the usages of its own file only (SPEC-0042). (#542)
- A Java method folded to one line no longer opens when Implement Methods or Override Methods adds a method below it (SPEC-0083). (#530)
- A window on a remote host that is told a run has finished now always finds the run's notice in the list of notices; it could be missing for a moment (SPEC-0324). (#543)
- Pairing a device with `idecraft serve`: when one side declines while the other is still answering, the window now reports the rejection instead of a broken connection, and the host closes its pairing window, so the code that was used opens nothing. Before, the host could keep the window open for the same code (SPEC-0321). (#529)
- Opening a folder on an SSH host no longer fails as timed out when the host needs longer to check a large backend build: the time allowed for the checksum follows the build's size, and IDECraft computes its own build's checksum without reading the whole file into memory (SPEC-0317).
- A database connection through an SSH tunnel no longer fails as refused right after the tunnel opens on a busy machine: IDECraft waits until ssh really listens (SPEC-0108).
- When a device loses rights, the end of its session and the reason are written to the audit log before the connection closes, so the log never lags behind what the device sees (SPEC-0324).

## IDECraft v0.15.0 — 2026-11-11

Stage: alpha

### Added
- Type Hierarchy (⌃H), Method Hierarchy (⇧⌘H) and Go to Super Method (⌘U) work in Kotlin files, for functions and properties alike. They read the project's `.kt` files directly, so they need no language server and answer before the build is imported; types from libraries appear as leaves. The MCP tools `type_hierarchy`, `method_hierarchy` and `super_method` take `.kt` files (SPEC-0082) (#510).
- Implement Methods (⌃I) and Override Methods (⌃O) work in Kotlin classes, interfaces and objects: a chooser lists the functions and properties of the project's supertypes and of `kotlin.Any`, and adds the chosen ones with `override`, a `TODO()` body for abstract members and a call of the supertype's otherwise. Generate (⌘N) in a Kotlin class lists both, and the MCP tool `override_methods` takes `.kt` files (SPEC-0122, SPEC-0132) (#510).
- Kotlin files show usage counts at functions and properties, the number of inheritors at classes and interfaces, and the number of implementations or overrides at members that subtypes declare (SPEC-0292) (#510).
- Kotlin files show gutter marks at members that override or implement another, at members that are overridden or implemented, and at types with subtypes; a click leads to the other side. The MCP tool `declaration_marks` takes `.kt` files (SPEC-0320) (#510).
- Kotlin calls show the parameter name before a literal argument, as in `Cat(name: "Tom")` (SPEC-0291) (#510).
- Kotlin files mark private classes, functions and properties that the file never uses, and unused parameters of private functions, as weak warnings in the colour of unused code. Public declarations, `main`, overrides and annotated declarations are never marked (SPEC-0140) (#510).
- The import block of a Java or Kotlin file with more than one import is folded to its first line when the file opens. A click on the `…`, ⌘= or a caret in the block opens it; a file opened at an import keeps it open. Editor › General › Code Folding has a switch for it, and agents set `fold_imports` in `set_ide_settings` (SPEC-0083) (#513).
- The tab of a Java or Kotlin file, the tab list, the Switcher and the project tree show the kind of the file's primary declaration — class, interface, enum, record, annotation type or Kotlin object — instead of the language's file icon. The icon follows the text while you edit; a Kotlin file with several declarations or top-level functions keeps the Kotlin file icon (SPEC-0131) (#513).

### Changed
- The Java and Kotlin Generate list (⌘N), its field and template lists and the lists of Override Methods, Implement Methods and Delegate Methods open at the caret instead of at the top of the editor: under the caret's line, over it when there is no room below, always inside the editor. A list that is longer than the room is limited to it and scrolls with the selection and the mouse wheel (SPEC-0122). (#508)
- Typing in these lists narrows them to the rows that contain the typed text, whatever the case; Backspace widens them again and Escape first clears the text, then closes the list. In a list with check boxes Enter still takes every checked row, and the heading line says how many checked rows the text hides (SPEC-0122). (#508)
- ⌥↩ on a line that shows the hint "Import <class>? ⌥↩" adds the import at once when there is one class to import, and lists the classes when there are several, instead of opening the context actions first (SPEC-0122). (#508)
- Kotlin files colour names by their role, as Java files do: a function where it is declared and where it is called, also through a receiver as in `pet.describe()`, and a property where it is declared and where it is read. This holds before the language server answers and without one; with the server, a local `val` is no longer coloured as a property and a `val` of a constructor no longer as a plain parameter. Which roles have a colour of their own is the scheme's choice: IDECraft Dark and IDECraft Light show fields in the text colour (SPEC-0027, SPEC-0290) (#513).
- The debugger shows Kotlin objects as type and id, `Dog@568`, instead of `instance of demo.Dog(id=568)`, and Java and Kotlin collections and maps with their size, `ArrayList@566 size = 1`. A boxed Kotlin number shows its value. The id is dimmed in the Variables list; the values at the end of a line in the editor and the MCP debug tools return the same text. For Kotlin the sizes of `java.util` and `kotlin.collections` classes are read from the objects' fields, so no method of the program runs for a row (SPEC-0091, SPEC-0132) (#518).

### Fixed
- A breakpoint in a Kotlin class stops the program when the class is named unlike its file, such as `Animal` in `Animals.kt`: in member functions with an expression or a block body, in lambdas, companion objects, nested classes and anonymous objects, also in files other than the launched one. Before, the marker stood in the gutter and the program ran past it. A breakpoint the Kotlin adapter cannot reach, in a package with a part called `kotlin` or `java`, is reported as not bound and the debug console says why (SPEC-0132) (#520).
- A Kotlin program that reaches a breakpoint or its end right after its start is debugged reliably: it used to run past the breakpoint, or the session stayed "Running" for ever because the Kotlin adapter never reported the stop or the end. The program now waits before its main class until the adapter is ready, through a small Java agent that IDECraft builds once with the JDK's `javac` and `jar` and keeps in your cache folder; without these tools IDECraft still finds a stop or an end the adapter did not report (SPEC-0132) (#520).
- Resume, a step or any other debugger command given in the moment a stop appears is carried out; it could be dropped while the session was still reading the stop's values (SPEC-0132) (#520).
- A Kotlin program paused in a top-level function such as `fun main()` no longer shows a row `this = null` with "Unknown type" in the Variables list; member functions keep `this`. A `this` that the Kotlin adapter cannot describe no longer gets the text "unknown" (SPEC-0132) (#518).
- A file opened while its language server is still starting — a Kotlin or Java project importing its build — gets its semantic colours and parameter name hints once the server is ready: a question that fails or gets no answer in 30 seconds is asked again after 3, 10, 30, 60 and 120 seconds. Before, the file kept its syntax colours until the next edit (SPEC-0290, SPEC-0291) (#513).
- Kotlin parameter name hints read `Cat(name: "Tom")` instead of `Cat( name: "Tom")`: a hint right after an opening bracket or after a space gets no space before it (SPEC-0291) (#513).
- The gutter mark of an overriding member stays when Implement Members, Override Members or Generate adds a member on the lines after it, and Kotlin's gutter marks are computed again after every edit instead of at the next save (SPEC-0320) (#513).
- A method folded to one line stays folded when a member is added on the lines after it (SPEC-0083) (#513).
- The list of context actions (⌥↩) is no longer covered by the problem's description: the popup at the caret closes when the list opens, and a resting pointer opens none while the list is open (SPEC-0076) (#513).
- The status bar hint "Put the caret inside a class to generate code" goes away when the caret moves or a Generate list opens, instead of staying while the list is open (SPEC-0122, SPEC-0070). (#508)
- Files that a Git checkout, a generator or another editor writes, changes or deletes while a language server runs now reach that server, so a new Java subclass shows in the type and method hierarchies without being opened first. The changes are collected for a moment and sent together; ignored and generated folders such as `.git`, `target`, `build`, `node_modules` and virtual environments are left out (SPEC-0042). (#501)
- A window started from Finder, the Dock or `open` finds the same tools as one started from a terminal: at its start it asks your login shell once for its environment (5 s at most) and uses it for language servers, runs, debugging, terminals, build tools and package installs. Before, such a window had only the system's `PATH` and found no Python language server, `uv`, `node`, `cargo` or other tools installed in your home folder or by Homebrew. If the shell does not answer, the usual tool folders are added to `PATH` and the status bar says so. `IDECRAFT_SHELL_ENV=off` turns it off; agents read the outcome, without any variable's value, with the MCP tool `environment_source` (SPEC-0328). (#506)

## IDECraft v0.14.0 — 2026-11-10

Stage: alpha

### Added
- Run › Edit Configurations… opens a dialog to add, change, copy, reorder and delete run configurations without editing `.idecraft/run.toml` by hand: templates for a command, shell script, Node.js file, npm script, Python file, Cargo, Maven, Gradle, Go test and pytest; one form with the command line typed as in a shell, working directory, environment, run or test, before-launch configurations and timeout; problems show under their field while you type. Writing keeps the file's comments and the other configurations as they are, and is recorded in the Local History (SPEC-0327).
- Run Current File keeps up to five temporary configurations for the session under the heading "Temporary"; Save Configuration writes one to `run.toml` (SPEC-0327).
- The run widget's list and the Run… chooser end with Current File and Edit Configurations…, number their rows so a digit picks one, and debug the chosen entry while ⇧ is held. Each row offers Run, Debug and a menu with Edit…, Delete, Pin/Unpin and Save Configuration; detected configurations offer Copy to run.toml. Pinned configurations come first (SPEC-0087).
- The Run window's toolbar has Rerun (⌘R), Stop, Scroll to End, Soft-Wrap, Clear and a menu with Copy Command Line and Open Run Configuration (SPEC-0087).
- MCP tool `run_configuration_edit` adds, updates, copies, removes, moves and saves temporary run configurations with the dialog's checks; it only shows the result unless asked to write, and writing needs the `run` right (SPEC-0327).
- Settings › Editor › Font has an "Enable ligatures" checkbox, and agents switch ligatures with `ligatures` in `set_ide_settings` (SPEC-0150) (#493).
- ⌥↩ on a Python import that pyright cannot resolve offers "Install package <name>", and "Install all missing requirements (n)" when more declared dependencies are missing. A declared requirement is installed with its version constraint; common names that differ from their import are known (`yaml` installs PyYAML, `PIL` Pillow, `cv2` opencv-python, `sklearn` scikit-learn, `bs4` beautifulsoup4). The install runs in the selected virtual environment as from the Python Packages window, never into a system interpreter, and the import mark clears afterwards. Agents pass `imports` to `python_install_packages` and get the same mapping (SPEC-0117).
- Svelte and Astro files have their own file icons, and HTML template files (Handlebars, Mustache, EJS, Nunjucks, Twig, Liquid, Jinja, Pug, ERB) and MDX show the HTML and Markdown icons instead of the unknown-file icon (SPEC-0131) (#493).

### Changed
- The command line at the top of a run is quoted as a shell needs it, so copying it into a terminal runs the same program with the same arguments (SPEC-0087).
- A configuration that cannot start (a problem in `run.toml`, a program or file that is not found, a missing working directory, safe mode) says why in the status bar and in the Run window, and the list marks it with a warning sign whose hint gives the reason (SPEC-0087).
- Syntax colours follow the language's own roles: in Python, decorators, `self`/`cls`, names in `def` and docstrings; in TypeScript and JavaScript, method and function declarations, `constructor` as a keyword, calls as plain text, global objects such as `Math` and `console`, type parameters and regular expressions; in SQL, column definitions, data types and `NULL` as keywords, built-in functions, numbers and aliases. Schemes without a language's own colour show the neutral one (SPEC-0027) (#484).
- Font ligatures are off by default, so `->` shows as two characters; `ligatures = true` under `[editor]` in `settings.toml` turns them on (SPEC-0027) (#484).
- Reopen Closed Tab (⇧⌘T) puts the tab back where it was: in its former editor group if that still exists, at its former place in the row, pinned again if it was pinned; before, it came back at the end of the main group's row (SPEC-0059).

### Fixed
- Installing a Python package works in an environment made by `uv venv`, which has no pip: when the selected environment was made by uv or has no pip, the Python Packages window, the "Install package" quick fix and `python_install_packages` install with `uv pip install --python <interpreter> …` instead of `python -m pip`. Without pip and without uv nothing is started, and the message names the two remedies: `python -m ensurepip` in that environment, or installing uv. The preview of `python_install_packages` shows the command that will really run and names the `installer` (SPEC-0171, SPEC-0117) (#498).
- A failed Python install is no longer silent: the Python Packages window opens with the command and the last lines of its output, and the failure stays in the status bar, in front of the problem at the caret, until the caret moves (SPEC-0117, SPEC-0070) (#498).
- Python runs, tests and debugging use the project's selected interpreter, such as its `.venv`, instead of `python3` from `PATH`: Run Current File, the ▶ markers, test files, the suggested pytest configuration and configurations in `run.toml` that start with a bare `python` or `python3`. An interpreter given as a path stays as written, the shown command line names the interpreter used, and without any interpreter the start does not happen and says why (SPEC-0050).
- The SQL query history also lists statements run from a project `.sql` file bound to the data source, and the list closes with Escape or a click outside it (SPEC-0093).
- After Submit or Revert reloads a result, its sort order, value filters, text filter, page and view stay as they were (SPEC-0099).
- The result grid's toolbar stays on one row in a narrow window; the actions that do not fit move into a ⋮ menu at its end instead of wrapping onto a ragged second row (SPEC-0190) (#493).
- The quit, delete and discard questions drawn in the window are only as tall as their content, without an empty area below the buttons (SPEC-0261) (#493).
- A tooltip no longer stays beside the menu its button opened, such as "More" next to the Run window's ⋮ menu; pressing a control hides its tooltip (SPEC-0294) (#493).

## IDECraft v0.13.0 — 2026-11-10

Stage: alpha

### Added
- Editor tabs that do not fit scroll so the active tab is always fully visible; a sideways wheel or trackpad scroll moves the row, and a chevron at its end lists every tab of the group, hidden ones included, filtered as you type (SPEC-0059).
- Settings › Editor › Editor Tabs: placement, one scrolling row, squeezed or several rows, pinned tabs in their own row, icon, extension, folder for equal names, the ` *` mark, the path tooltip, close button position and visibility, sorting, opening at the end, a preview tab, the tab limit and its rule, and which tab becomes active after closing. Agents read and change them as `editor.tabs.*` with `ide_settings` and `set_ide_settings` (SPEC-0059).
- The tab menu offers Close Other Tabs, Close All Tabs, Close Tabs to the Left or Right, Close Unmodified Tabs, Close All but Pinned, Copy Path/Reference, the split commands, Pin Tab, Configure Editor Tabs, Run and Debug of the file, Open In, Local History, Git and Rename File. Closing several tabs asks once about the ones with unsaved changes (SPEC-0059).
- Reopen Closed Tab (⇧⌘T) brings back the last closed file at its caret; Pin Tab keeps a tab at the left end, out of reach of Close Others, Close All and the tab limit; the Switcher (⌃⇥), Show Hidden Tabs and Maximize Editor (⇧⌘') are in Find Action and View › Editor Tabs (SPEC-0059).
- Split editors nest: a split divides the focused group, any number of groups with draggable dividers, Goto Next Splitter cycles through all of them, and Unsplit All gathers every tab into one group (SPEC-0112).
- Open tabs, pins, groups and the split layout come back when the project opens again (SPEC-0059, SPEC-0112).
- MCP tool `editor_tabs` lists the groups and their tabs and activates, closes, pins, reopens, splits, moves and unsplits them; it never closes a tab with unsaved changes (SPEC-0059, SPEC-0112).
- `idecraft serve --wss <folder>` opens a project to browsers over WebSocket with TLS 1.3 and the post-quantum hybrid `X25519MLKEM768` only: authenticated before anything reaches the project, on `127.0.0.1` unless you allow the network, with origin checks and no plaintext path. It serves a connection check page, not a web client yet (SPEC-0325).
- MCP tool `web_endpoint_check` reports the TLS version, key exchange, origin checks and security headers of a running endpoint without any credential (SPEC-0325).
- First IDECraft iOS app, for the simulator only: pair with a computer running `idecraft serve --pair`, browse the project and read a file, with keys in the iOS Keychain (SPEC-0326).
- First IDECraft Android app, an APK for arm64 tried in the emulator only: pair with a computer running `idecraft serve --pair`, browse the project and read a file. Keys are encrypted with a key that never leaves the Android Keystore, and nothing goes into backups (SPEC-0326).

### Changed
- The editor keeps up to 30 tabs per group instead of 10, and a tab shows its close button only while it is active or under the pointer (SPEC-0059).
- On Linux with a desktop session, `idecraft serve --pair` and the window keep their pairing keys in the Secret Service (for example GNOME Keyring) instead of refusing to start; a locked keyring stops the start and says how to unlock it. `--key-file` still chooses the key file, and an existing key file is kept so paired devices stay paired (SPEC-0321).
- Guests of a project room no longer see participant ids, login or device names, or the host's notices; they see neutral names such as "Member". Members see the room as before (SPEC-0323).
- MCP tool `profile_processes` shows each process by its program name only; arguments, which may hold secrets, are no longer passed to agents (SPEC-0251).
- The browser profile for debugging pages in Chrome (cookies, logins and cache of whatever you sign into while debugging) is kept per project in IDECraft's cache folder, readable only by you, instead of `.idecraft/browser-profile` inside the project, where it could be committed. An existing profile there is moved out once when possible; otherwise the debug console says it is still there and why (SPEC-0133).

### Fixed
- `.tsx` and `.jsx` files open as React documents in the TypeScript language server, so JSX is no longer reported as hundreds of syntax errors (for example 145 in a fresh Vite React `App.tsx`).
- Resting the mouse on a symbol now shows its documentation, in every language with a language server; before, documentation came only with F1. A problem under the pointer still shows the problem instead (SPEC-0077).
- Quarkus projects are labelled Quarkus, not Jakarta EE: findings read "Quarkus: …" and the tool window title names Quarkus. IDECraft now also reads `pom.xml` and the Gradle files, because a generated Quarkus project imports only CDI and MicroProfile in its code (SPEC-0134).
- Problems asked for once in a `.vue` file, for example through MCP `get_diagnostics`, now include type errors; before, only the first, often empty, part of the server's answer was used (SPEC-0141).
- Hovering the first letter of a name in a Vue template, such as `msg` in `{{ msg }}`, shows the name's type instead of an internal variable of the Vue server (SPEC-0141).
- Rerun of a page being debugged in Chrome restarts the page session instead of ending with "the debug adapter ended" (SPEC-0133).
- Stop now closes the Chrome that IDECraft started for debugging a page. js-debug and that browser also end when IDECraft quits or crashes during a debug session, instead of staying behind (SPEC-0133, SPEC-0263).
- Connecting right after pairing no longer fails with a "changed key, treat it as an attack" message: the host now confirms that it has stored the device and its rights before the window, `idecraft device pair` or the phone pin it, and the phone no longer retries for 30 seconds (SPEC-0321, SPEC-0326).
- A Kubernetes port forward that fails shows kubectl's own reason, such as a pod that does not exist, instead of only "kubectl ended" (SPEC-0119).
- Opening a crafted SQLite database with a mismatched `-wal` file can no longer return stale process memory: the bundled SQLite is now 3.54.1 (RUSTSEC-2026-0459).
- Undoing a rename or other refactoring across files after one of the files changed no longer takes it back in the current file alone, which left the other files using the new name. The refactoring stays as it is, and the status bar names the changed file and says to undo that change first or to restore from Local History (SPEC-0193).
- After renaming a public Java class whose open file was renamed with it, ⌘Z and ⇧⌘Z now take the rename back and redo it in every file, and saving the file works under its new name; before, undo did nothing (SPEC-0148, SPEC-0193).
- `mongodb+srv` connections now resolve with Hickory DNS 0.26, which fixes a CPU exhaustion in DNS message encoding (RUSTSEC-2026-0119).
- Refactor This (⌃T) now lists Rename on a name and Extract Variable and Extract Method next to what the language server offers, instead of saying that clangd cannot refactor anything (SPEC-0095).
- After Extract Variable or Extract Method, the name field opens right below the new name and stays open when you switch to another app and back (SPEC-0095).
- The status bar no longer keeps an old message: Escape in the name field says the name was kept, and ⌘Z after a refactoring says what it took back, for example "Undone: Rename placeholder to flaeche" (SPEC-0095, SPEC-0193).
- ⌘Q and Quit IDECraft with a program or a debug session running, or with unsaved files, now ask in the window instead of doing nothing; Escape keeps everything open. The question is drawn by IDECraft, so it also appears when the system sheet did not, for example with Stage Manager (SPEC-0261).
- Quitting no longer hangs: once you choose to quit, or IDECraft gets `SIGTERM`, it ends within 5 seconds, with running programs stopped, even with several windows and debug sessions open (SPEC-0261, SPEC-0262).
- Closing a remote project window with unsaved files asks in the window, so the question can no longer stay hidden and keep the window open (SPEC-0317).

## IDECraft v0.12.0 — 2026-11-09

Stage: alpha

### Added
- Use a project on this machine from another paired device: `idecraft serve --pair <folder>` serves it, `idecraft device pair` and `device call` work from another computer, and notifications arrive with `notice.list` (SPEC-0324).
- A paired device connects directly in the local network or through SSH as `paired://alias@ssh`, without opening a local port; the connection stays end-to-end encrypted (SPEC-0324).
- `idecraft serve --pair --qr` pairs with a QR code and a 256-bit secret; the device checks the host's key before any digits are shown (SPEC-0324).
- `idecraft serve --rights`, `--device-log` and `--access-off` change a device's rights, show what it did and close all remote access; taking a right away ends its sessions within a second (SPEC-0324).
- MCP tools `device_list`, `device_log`, `device_restrict`, `device_revoke`, `remote_access_status`, `remote_access_off` and `remote_pair_add_path`; no tool can confirm digits, widen rights or open the network (SPEC-0324).
- Remote projects open in Docker and Podman containers, Kubernetes pods and WSL distributions: type `docker://web /app` in Remote Development (SPEC-0321).
- `idecraft serve --pair` opens a folder on a machine without SSH over an encrypted, paired channel that listens on `127.0.0.1` unless you allow the network; pairing compares six digits on both sides (SPEC-0321).
- `idecraft serve --devices` and `--revoke` list and revoke paired devices; a revoked device's session ends within a second (SPEC-0321).
- A headless `idecraft-serve` backend without any windowing toolkit, chosen to match the host's system and processor (SPEC-0321).
- MCP tools `remote_host_probe`, `remote_hosts_paired`, `remote_pair_start` and `remote_pair_forget`; confirming a pairing stays with the user (SPEC-0321).
- Remote projects debug on the host: the debug adapter runs there through the session, with breakpoints, stepping, variables and hot swap as for a local project, and no debug port on this computer (SPEC-0322).
- Attach to Process in a remote project attaches to the host's processes and debug ports, and to `docker:` containers and `pod:` Kubernetes pods the host reaches, with source mapping (SPEC-0322).
- MCP tools `remote_debug_start` and `remote_debug_attach` debug on the host of a remote project (SPEC-0322).
- A project on `idecraft serve` can have a shared room: every change, from typing to refactorings, file operations, changes from outside and agents, is ordered once and no conflict question appears (SPEC-0323).
- Rooms have roles from viewer to admin, links that hand out a role, undo that takes back only your own work, and a server-side history with named versions and restoring next to Git; this is the server half, the window comes later (SPEC-0323).
- MCP tools `room_create`, `room_status`, `room_join`, `room_share`, `room_links`, `room_revoke_link`, `room_set_role`, `room_apply`, `room_undo`, `room_history`, `room_version` and `room_restore` (SPEC-0323).

### Changed
- A paired device is bound to one project: `idecraft serve --pair` now needs a folder, and every request of a device is in the log (SPEC-0324).
- Go debugging on a remote Unix host uses a private Unix socket, so other users of that host cannot reach Delve (SPEC-0322).
- Java debugging, locally and on hosts, no longer opens a port to the network: the debug server listens on a private socket, and the wait for the launched program is on the loopback address only (SPEC-0322).
- Port forwarding refuses the port of a running debug adapter (SPEC-0322).

### Fixed
- When the debugger pauses in a remote project, the editor now highlights the current line and moves the caret there, opening the file if needed (SPEC-0322).
- The call stack of a remote project no longer folds the project's own frames as library frames (SPEC-0322).
- The project tree and Copy Path of a remote project show the folder on the host instead of a local stand-in folder; Reveal says the file is on the host (SPEC-0317).
- Connecting to a backend older than the window, even with the same version number, now stops with what to rebuild or update instead of failing later with `method not found` (SPEC-0321).

## IDECraft v0.11.0 — 2026-11-09

Stage: alpha

### Added
- Generate in Java asks which fields to use and which template, such as fluent accessors, `instanceof` in `equals` or a `StringBuilder` in `toString` (SPEC-0122).
- Delegate Methods in the Code menu forwards a field's methods from the class (SPEC-0122).
- Java shows a hint with the class to import when the caret is on a name that lacks its import (SPEC-0122).
- Java shows the parameter name before the only argument of a constructor (SPEC-0291).
- Java files show usage counts at members, inheritors at types and gutter marks for what a method overrides or implements (SPEC-0292, SPEC-0320).
- Remote projects merge, rebase, rename and delete branches from the Branches popup on the host, and the Git log's path filter works there (SPEC-0318).
- Remote projects run Fetch, Pull, Push, Rollback, Stash and the Git log's commit actions on the host, with the host's own SSH keys and credential helpers; a missing credential is reported, never asked for (SPEC-0318).
- Find in Files in a remote project applies the comments and strings filter on the host, and Search Everywhere previews file and symbol hits from the host (SPEC-0318).
- The Services window of a remote project has a Ports tab to forward the host's ports and stop forwards (SPEC-0318).
- JavaScript and TypeScript show parameter names before literal arguments and the inferred types of variables and return values in the editor (SPEC-0291).
- Vitest and Jest files show a run marker at each `describe`, `it` and `test`, which runs that test alone (SPEC-0045).
- Alt+Enter on an ESLint finding offers the fix for that rule and for the whole file (SPEC-0123).
- Type Hierarchy works in JavaScript and TypeScript, across files and through renamed imports (SPEC-0320).
- JavaScript and TypeScript show usage counts at functions, variables and members, `no usages` for unused ones and the number of inheritors at classes and interfaces, and gutter marks for what overrides or implements what (SPEC-0320).
- Extract Field, Extract Interface, Extract Superclass and Pull Members Up in the Refactor menu for JavaScript and TypeScript, each one undo step and refusing with the reason when the result would not work (SPEC-0320).

### Changed
- Reformat Code in a trusted project with Prettier formats the whole file with the project's Prettier (SPEC-0123).

### Fixed
- Debug and Run save modified files first, so a breakpoint stops at the line you see (SPEC-0087).
- A multi-line value in the debugger's Variables list stays on one row (SPEC-0091).
- A problem card under the pointer no longer covers the Alt+Enter list or other popups (SPEC-0294).
- The Settings search types what the input method commits (SPEC-0105).
- A long path no longer runs past the edge of the connection dialog (SPEC-0108).
- Find Usages and parameter info in TypeScript no longer come back empty right after a file opens, while the project is still loading (SPEC-0042).
- A change made on a remote project's host always reaches the open editor; before, a file listing running at that moment could leave the editor on the old text until the next change.
- After a network break a remote project no longer loses file tree and other background events that were overtaken by edits.
- Stopping a run, local or on a remote host, now asks the program to end and only kills what still runs after 3 seconds; it reports the exit code of the signal.
- The Commit window no longer lists the local history below `.idecraft/history` as unversioned files.
- Search Everywhere, Go to File and Recent Files show a remote project's files with their path on the host.
- UI automation sessions of agents that went away end after 60 seconds without a call, and the end is logged.

## IDECraft v0.10.0 — 2026-11-07

Stage: alpha

### Added
- A UI driver for agents and scripts: `ui_snapshot`, `ui_find`, `ui_act`, `ui_expect`, `ui_trace`, `ui_driver_status` and `ui_driver_stop` read the window's controls by role, name or test id, wait until they are ready and press keys in the window (typing text into the editor and fields follows once they describe themselves to the driver); `idecraft drive` does the same from a shell and runs UI scripts. It is off until you switch on "Allow agents and scripts to operate the window" in Settings › AI Assistant, needs the new `ui` right plus the right of each action's effect, refuses what is reserved for you (trust, rights, Settings, secret fields, Paste), never shows secret values, marks the window while it runs and stops on Esc, the Stop button, Tools › Stop UI Automation or `idecraft drive stop`. Clicks and screenshots come later (Experimental) (#425).
- A remote project's Terminal tool window opens shells on the host, named after the host; a tab shows "(Reconnecting)" during a network break and goes on afterwards without repeating or losing output, and typing from the break is sent then (Experimental) (#423).
- Run configurations of a remote project are the host's: Run, Stop and the Run tool window with both output streams and the test tree work on host runs, ▶ markers and Ctrl+Shift+R run on the host, and a run reattaches after a break (Experimental) (#423).
- Find in Files, Search Everywhere and Go to File search a remote project's host, with the matches highlighted and opened at their place (Experimental) (#423).
- The Commit tool window commits on a remote project's host, the Git tool window shows the host's history and commit details, and the Branches popup checks out and creates branches there; the status bar shows the host branch (Experimental) (#423).
- A port that a program opens on a remote project's host is offered in a banner with Forward; Ports… in the connection menu lists ports and forwards with Open in Browser and Stop Forwarding; debug ports are never forwarded and database ports only after a warning (Experimental) (#423).
- An untrusted host project shows the safe-mode banner with Trust Project…; until then nothing of it runs on the host (Experimental) (#423).
- Rename, context actions with Alt+Enter, parameter info, semantic colours and IDECraft's inspections of remote files come from the host (Experimental) (#423).
- `remote_projects` lists the host terminals, runs and forwards of a remote project's window, and `terminal_read` and `run_output` read its tabs with `host` and `folder` (Experimental) (#423).
- Override Methods (⌃O) and Implement Methods (⌃I) in Java list the methods by type, preselect the abstract ones and add the chosen ones; agents get it through `override_methods` (#418).
- Type Hierarchy (⌃H), Method Hierarchy (⇧⌘H) and Go to Super Method (⌘U) for Java; agents get them through `type_hierarchy`, `method_hierarchy` and `super_method` (#418).
- Surround With in Java wraps the selected statements in if, else, while, for, try/catch, try/finally, synchronized, braces and more, keeping a variable used later outside; agents get it through `surround_with` (#418).
- Java projects that use Lombok are understood in trusted projects, with the Lombok jar from the local Maven or Gradle cache; nothing is downloaded (#418).
- In a remote project, the host's language servers check the open files as you type: problems, completion, quick documentation and Go to Declaration work in remote files, and the gutter shows changes against the host's Git HEAD (Experimental) (#416).
- `idecraft serve` runs language servers, Find in Files and Search Everywhere, Git, terminals, run configurations with test results, and debug adapters on the host for the remote project's window and agents; nothing of the project runs on the window's computer (Experimental) (#416).
- Ports that programs of a remote project open on the host are reported and can be forwarded; a forward listens on 127.0.0.1 only, debug ports are never forwarded and database ports only after a warning; agents get `remote_ports`, `remote_port_forward` (with the new `ports` right) and `remote_port_close` (Experimental) (#416).
- `remote_backend_call` runs any IDECraft tool on an open remote project's host through its session, with the host project's own agent rights (Experimental) (#416).
- Result grids filter a column by its values with check boxes and counts over all loaded rows, and show a result as a tree or as a plain-text table; `run_sql` takes `value_filter`, `values_of` and `view` (#414).
- The value view of the result grid's side panel edits the selected cell, also over several lines (#414).
- The SQL console bar switches between Auto and Manual transactions with Commit and Rollback, cancels the running statement and lists the connection's query history; agents get `cancel_sql` and `sql_history` (#414).
- Database connections can go through an SSH tunnel over the system `ssh`, with keys and agent only, strict host keys, the post-quantum key exchange and the local end on 127.0.0.1 (#414).
- Database connections take CA, client certificate and key files and the SSL mode `verify-ca` (#414).
- The connection dialog has General, SSH/SSL and Options pages with auto-commit, startup script, connect and query time limits, keep-alive, a schema filter, colour, comment, a URL field and the built-in driver's name; `save_connection` takes the same settings (#414).
- F1 or Ctrl+J in the Database tool window shows a table's, column's or connection's documentation at once, and the tool window's toolbar opens a console, a table's data, the documentation, the schema filter and Collapse All; agents get `object_doc` (#414).
- Remote Development… in the project popup and in File opens a folder on an SSH host as a remote project in a window of its own, with the recent remote projects listed first (Experimental) (#412).
- A remote project's window shows the host in its title and status bar, lists the host folder in the project tree, and edits and saves the host's files without a local copy (Experimental) (#412).
- After a network break a remote project reconnects by itself after 1, 2, 4, 8, 16 and then every 30 seconds; typing goes on meanwhile and a save waits, shown as pending (Experimental) (#412).
- Opening a remote project after IDECraft closed unexpectedly offers to restore its unsaved files (Experimental) (#412).
- The MCP tools `remote_projects`, `remote_documents`, `remote_project_reconnect` and `remote_project_close` also act on remote projects open in a window; `remote_project_open` opens one there (Experimental) (#412).
- SQL completion offers ready join clauses from foreign keys after `JOIN`, such as `warehouse w on m.warehouse_id = w.id`, and opens by itself after `FROM` or `JOIN` (#409).
- Result grids choose the page size (10 to 1000 rows or all), show rows transposed and resize a column by dragging its header edge (#409).
- The table data editor's transaction menu sets the isolation level of the transactions it opens (#409).
- Typing in the Database tool window searches the visible tree, and Show DDL opens a table's or view's definition; agents get it through `table_ddl` (#409).
- PostgreSQL connections list their sequences in the Database tool window (#409).
- Test Connection shows the server version, driver, round trip and whether TLS is used, with a copy link; `test_connection` returns the same (#409).
- `idecraft serve <folder> --stdio` runs IDECraft's backend for a project folder and speaks the session protocol on standard input and output; documents, file events and sessions live on the backend, a broken connection is resumed with `idecraft serve --attach` without losing an edit (Experimental, no window yet) (#410).
- MCP tools `remote_project_open`, `remote_projects`, `remote_project_reconnect`, `remote_project_close` and `remote_documents` open a folder on an SSH host as a remote project with an uploaded, SHA-256-checked backend; real opens need the `ssh` and `run` rights (Experimental) (#410).
- The dependency analyzer lists every library of the module with the paths that bring it in; typing narrows the list (#404).
- The dependency diagram is drawn over the editor with zoom, fit and layout, and exports Mermaid, SVG or PNG (#404).
- Build tasks can run before or after a sync of the build files (Execute Before Sync, Execute After Sync) (#404).

### Changed
- Generate (⌘N) in Java offers only the entries that apply to the class (#418).
- SSH jump hosts (`ProxyJump`, `-J`) need the post-quantum key exchange too: for remote hosts, terminals, database tunnels, Docker, Compose and Git, every hop gets the same SSH options, and a hop without such an exchange is named in the refusal (#419).
- A `ProxyCommand` from the SSH configuration is refused, because IDECraft cannot hold it to the post-quantum key exchange; Settings › Version Control can allow it, with a warning and a log line for each use (#419).
- `idecraft serve` runs untrusted host projects in safe mode: run configurations and Git hooks run only after the project is trusted on the host (#416).
- Git over SSH to Azure DevOps works again with its strongest classical key exchange behind the post-quantum ones, with a visible warning; the setting `git.ssh.allowClassicKexForAzureDevOps` switches it off (#415).
- New database connections check the server's certificate and host name (`verify-full`) by default, TLS is never older than 1.2, and client key files that others can read are refused (#414).
- The query history never keeps statements that carry a password (#414).
- SSH connections require a post-quantum key exchange (ML-KEM or sntrup761 hybrid): remote hosts, remote projects, the SSH terminal, Docker and Compose over SSH and Git over SSH refuse a host that offers none, and a local `ssh` without one, with a message saying what to update (#413).
- Numeric columns in result grids are aligned right, and table candidates in SQL completion name their schema (#409).
- The wordmark ships under the project's licences, MIT OR Apache-2.0, like the symbol and the app icon.
- Build Project runs in its own Run tab "Build Project" and keeps the run configuration chosen in the run widget (#404).
- A library source opened with Go to Declaration is read-only, shows no false errors and names its sources archive in the status line (#404).
- The thread list shows a Java thread in `Thread.sleep` as SLEEPING, and Escape closes the list (#407).
- View as offers only the views that fit the value, writes Hex in capitals, and the values after the lines in the editor follow the chosen view (#407).
- Reload Changed Classes refuses while the editor shows errors in a changed source and names the files and their error counts (#407).
- The debug console's side bar uses the platform's arrow, soft-wrap, scroll and delete icons (#407).
- The Breakpoints dialog names each breakpoint by file and line first, with the folder after it, and marks enabled ones in red (#407).
- Services has its stripe button from the start, like the reference IDE's (#407).

### Fixed
- A remote project's window no longer shows this computer's safe-mode banner; only the host's trust counts there (Experimental) (#426).
- The Git tool window of a remote project always shows the host's history, also when the window's own folder is read later (Experimental) (#426).
- Forwarding a database port of a remote project's host preselects Cancel in the warning, so Enter alone forwards nothing; the Ports list shows a forward's loopback address in full (Experimental) (#426).
- Running a configuration of a remote project's host no longer leaves "Running … on <host>" in the status bar after it ended (Experimental) (#426).
- UI driver errors name their code once instead of twice (Experimental) (#426).
- A remote project's project tree shows files created, renamed or deleted on the host: the window subscribes to the host's file events when it opens and after a new backend (Experimental) (#420).
- Go to Declaration in a remote file opens a target in another remote file at its place instead of saying the file does not exist (Experimental) (#420).
- The quick-fix menu no longer lists the same fix twice (#418).
- Go to Implementation choosers in Java name the type and package of every row, also when the language server sends no symbols in time (#418).
- The AI Assistant settings no longer block the window while the system asks for keychain access: the API key is checked and stored in the background (#419).
- Saving or removing a connection no longer blocks the window while the system asks for keychain access, and the window is drawn again when it becomes active (#414).
- Debug on a Maven test task attaches to Surefire's forked test JVM and stops at breakpoints in the tests (#404).
- Check marks in the build task menu no longer shift their label (#404).
- Long details in the Execute field's suggestions are cut inside the list (#404).
- A jump into a file that was not open scrolls the target line into view in a short editor (#404).
- The project tree follows linking and unlinking a build file at once (#404).
- The Java language server no longer writes Eclipse project files into Maven and Gradle projects (#404).
- Debugging Java while the file is open in the editor no longer hangs for two minutes before the start: the debugger's language server keeps its own data folder (#407).
- Reload Changed Classes loads a change saved during a Java debug session instead of reporting that no class changed (#407).
- Object texts, views, code fragments and thread states work from the first stop of a Java debug session, also while the project is still being imported (#407).
- A Java source created just before debugging is compiled before the program starts, and a folder without a build file finds its main class (#407).
- The thread dump names JDK frames by their class file instead of an internal address (#407).
- After choosing a colour for Mark Object, Enter still gives the mark (#407).
- The More tool windows popup lines up icons, titles and notes, and closes with Escape (#407).
- The key hints in the Containers window's header no longer run under its buttons (#407).

## IDECraft v0.9.0 — 2026-11-06

Stage: alpha

### Added
- Step Out of Code Block (⌃⌥⇧F10), Resume All Threads, Pause All Threads and Get Thread Dump in the Debug window's ⋮ menu; Force Return and Throw Exception say why the debugger cannot do them (#402).
- The thread list shows each Java thread's state and group (#402).
- A right click on a variable adds Inspect, Show Referring Objects (Python), View as (hex, binary, character, string, elements, entries), renderers per type, filters for static, synthetic and null values, and Add Field Watchpoint (#402).
- Mark Object takes a colour (#402).
- The expression field evaluates code fragments of several lines, also ones the reference IDE refuses (#402).
- Saving a Java file during a debug session builds it, and Reload Changed Classes (⌃⌥⇧F9) loads the change into the running program (#402).
- The debug console has a side bar with Up/Down the Stack Trace, Soft-Wrap, Scroll to the End and Clear All, and an input line that runs commands in the paused program (#402).
- Breakpoints can stop all threads, one thread or none, log a message and the stack, remove themselves after the first hit, wait for another breakpoint and filter by instance, class and caller; the Breakpoints dialog groups them by kind (#402).
- Field watchpoints and class filters for exception breakpoints in Java (#402).
- MCP tools `debug_threads`, `debug_inspect`, `debug_hot_swap`, `debug_field_watch` and `debug_renderers`; `debug_resume` steps out of a code block or resumes every thread, `debug_pause` pauses every thread, `debug_evaluate` runs fragments and console commands, `set_breakpoint` and `set_special_breakpoints` take the new options (#402).
- The build tools window shows Maven profiles with checkboxes, the lifecycle, plugins with their goals, repositories and nested modules, and Gradle tasks by group (#399).
- The build tools window adds an Execute field, offline mode, skip tests, expand and collapse, and a task menu with Run, Create Run Configuration and Copy Command Line (#399).
- A badge over a changed build file syncs the project with ⇧⌘I; comment and whitespace edits do not raise it (#399).
- Missing artifacts and broken build files appear as problems in the build tools window and open at the line (#399).
- The project tree marks module, source, test, resource and excluded folders with their own icons (#399).
- MCP tool `build_tool_options` sets offline mode, skip tests and profiles; `dependency_tree` lists task groups and missing artifacts (#399).
- Smart Step Into (⇧F7) lists the calls on the paused line and steps into the chosen one (#401).
- Reset Frame runs the selected frame again where the debug adapter supports it, such as Java (#401).
- Force Step Over (⌥⇧F8) and Force Run to Cursor (⌥⌘F9) skip the breakpoints on the way (#401).
- The Debug window's ⋮ menu offers the further stepping actions and Show Execution Point (⌥F10) (#401).
- The expression field of the Debug window completes names and members while the program is paused (#401).
- A right click on a variable offers Set Value, Copy Value, Copy Name, Evaluate, Add to Watches and Mark Object; a right click on a frame offers Reset Frame and Copy Stack (#401).
- Mark Object labels an object, and the label shows wherever the object appears in the variables (#401).
- MCP tools `debug_step_targets`, `debug_reset_frame` and `debug_completions`; `debug_resume` steps into a chosen call or over without breakpoints, `debug_run_to_line` can ignore breakpoints (#401).
- The build tools window downloads sources and documentation of Maven and Gradle libraries; Go to Declaration opens a library class from its sources archive (#400).
- A dependency analyzer in the build tools window lists version conflicts with every path to each version, and a diagram button writes the tree as Mermaid text (#400).
- Build files can be linked and modules unlinked by hand in the build tools window (#400).
- The task menu adds Debug, Execute Before Build, Execute After Build, Execute Before Run and Assign Shortcut; Build Project (⌘F9) runs the Before and After Build tasks (#400).
- The Execute field suggests phases, goals, tasks, options and profiles; Tab completes (#400).
- MCP tools `build_command_suggestions`, `dependency_analysis`, `library_sources`, `build_tool_links` and `build_task` (#400).

### Changed
- A tool window replaces the one shown in the same place, also at the bottom, instead of stacking below it; ⌥-click on a stripe button opens the window in the other half of its side without moving it (#403).
- The stripes start like the reference IDE's: Project, Commit and Structure on the left, Git, Problems, Terminal and Services at the bottom, AI Chat, Database and Build on the right; Plugins, Endpoints, Spring, Python Packages, Containers, Profiler and Remote Host open from the "…" button until you add them to the sidebar. Layouts you arranged yourself stay as they are (#403).
- External Libraries lists the resolved transitive libraries of Maven and Gradle with the JDK path (#399).
- Build tasks run as `<module> [<task>]` and test tasks open the test tree (#399).
- Java objects with their own `toString()` show that text in every row of the variables, not only for `this` (#401).
- Maven resolution keeps entries left out for a conflict, so the analyzer can show them (#400).

### Fixed
- Gradle tasks of sub-projects run from the build root (#399).
- ⌃R and ⌃D with "Current File" in the run widget run and debug the file in the editor instead of asking for run configurations (#401).
- The text of `this` in a Java stop no longer goes missing when the debugger stops before the project is imported (#401).

## IDECraft v0.8.0 — 2026-11-06

Stage: alpha

### Added
- Text editor: Extend Selection follows the syntax tree, Smart Home jumps within the indentation, Backspace deletes back to the indentation, Move Statement moves whole statements, and Paste from History picks an earlier clipboard entry (#379).
- Text editor: block comments and Markdown comments, joining lines removes one-line braces, and the navigation bar popup opens at the status line with icons (#379).
- Java inspections: rules for redundant casts, fields that may be final, unused parameters and null dereferences, plus suppression via `//noinspection` and `@SuppressWarnings` (#383).
- Inspection quick fixes: the ⌥↩ submenu offers fix all in file, suppress for statement, method, class or all inspections, disable, disable highlighting while keeping the fix, settings and "Run inspection on…", with previews of the fixes; ⌥⇧↩ applies the first fix (#383, #384).
- Problem hover: the popup shows the first fix and "More actions…", and a second ⌘F1 adds the inspection's description (#383).
- Error stripe and problem indicator: one mark per problem line with click and tooltip, weak warnings counted with ↑↓ arrows, and a per-file highlighting level (none, syntax, essential, all) chosen in a popup at the indicator, which shows how many problems are hidden (#383, #384).
- Problems tool window: the File tab shows a count and a file heading with errors first, an editor preview of the selected problem, a toolbar for grouping, sorting, filters and quick fixes, and a Project Errors tab that includes files that are not open (#383, #384).
- Inspect Code: a scope dialog, results grouped by inspection with a description pane, fixes and "Suppress" from the results, and a project-wide unused-declaration inspection for Java backed by a reference index (#383, #384).
- Settings › Editor › Inspections: edit the project's inspection profile, stored in the `.idea/inspectionProfiles` format (#383).
- Tool windows: one shared header for every tool window with title, content tabs, the window's own buttons, an Options menu (⋮: move to another side, hide) and Hide (#380, #381, #385).
- Tool windows: split placements (Left, Bottom and Right halves), view modes Dock Pinned, Dock Unpinned, Undock, Float and Window, "Remove from Sidebar", and a "…" stripe button listing every tool window; placements, modes and frames are kept in `.idecraft/tool-windows.json` (#387).
- Tool windows: resize by dragging, stretch and maximize, with sizes saved (#385).
- Structure tool window on the left bottom side, opened with ⌘7 (#387).
- Project view: a view chooser (Project / Project Files) and top-level nodes External Libraries and Scratches and Consoles (#380).
- Main toolbar: Debug, Search Everywhere and Settings buttons, a "Current File" entry, and a ⋮ menu with Profile, Profile Memory and Run/Debug Current File (#380, #381, #385).
- Python completion: types and signatures from pyright, call parentheses with the caret placed after argument-less calls and parameter info after accepting, Python postfix and live templates, standard-library auto-imports, and collapsed overloads (#389).
- Git log: a context menu on commits (including Compare with Local, Show Repository at Revision, Fixup… / Squash Into…, Push All up to Here… and Checkout/Branch pages), where disabled entries say why and a hard reset stashes local changes first (#391, #394).
- Git log: right-aligned branch and tag labels with a local and remote branch sharing one label, a `*` mark and "committed by" when the committer differs from the author, and a branches pane with "HEAD (Current Branch)", ahead/behind counters and an action bar (#391).
- Interactive rebase dialog: shows the selected commit's files, details and a diff with syntax colors and changed words, opening at the first change, with F7/⇧F7 (#391, #394).
- Branch popup: Update, Commit and Push actions, Checkout Tag or Revision, Recent, folders by prefix, tracking hints, tags and a submenu per branch (Compare with, Show Diff with Working Tree, Push…), plus an offer to delete the branch after a merge (#392, #394).
- Favorite branches: mark branches with a star in the branch popup and the Git log branches pane (click or Space), favorites sort first, Show Only Favorites filters the log pane, and `main`/`master` start as favorites; marks are kept per repository in a machine-local file (#395).
- VCS operations popup with numbered entries 1–9 and 0, and a Git submenu in the editor with the file actions (#392, #393).
- Stash dialog with message history, Keep index and untracked files (#392).
- Update Info popup after an update, and reset to upstream (#392).
- Push dialog: shows the files of each commit (#392).
- Code authors: the editor shows the Git author of a declaration, controlled by the `code_authors` IDE setting (#393).
- Change markers: a click on a gutter marker opens a change bar with the old lines (#393, #394).
- Diff viewer: opens as a tab with syntax colors, highlighted changed words, a unified view and Compare with Branch; the second editor view gets the same decorations (#393, #394).
- Search Everywhere adds Classes and Text tabs, a preview, a filter, a calculator, `name:line` and an Include non-project items toggle (#396).
- Recent Files lists tool windows and can show edited files only; Recent Locations opens with ⇧⌘E (#396).
- The find bar adds a filter for selection, comments and strings, a ⋮ menu, multi-line queries, history, preserve case, exclude and a replacement preview in the replace row (#396).
- Find in Files adds a Project, Directory or Open Files scope, a preview, pinning and a comment and string filter (#396).
- MCP tools `search_everywhere` and `search_in_files` accept classes, text options, `directory` and `context` (#396).
- MCP tools: `paste_history`, `inspection_profile`, `suppress_inspection`, `highlighting_level`, `problem_preview`, `reference_index`, `git_commit_action`, `git_branch_action`, `git_branch_favorite`, `code_authors` and `git_line_change`; `tool_windows` reports headers, stripes and frames and can resize, move, split, change mode, remove and restore windows; `fix_inspection`, `inspect_code`, `git_branches`, `git_stash`, `git_pull`, `git_outgoing`, `git_diff`, `themes` and `editor_keystrokes` take new options (#379, #380, #381, #383, #384, #385, #387, #391, #392, #393, #394, #395).

### Changed
- Text editor: word stops at punctuation and line ends, repeated deletes undo as one step, Tab without a selection, paste adjusts indentation, `{` is closed on Enter, and the caret lands on a duplicated Java declaration (#379).
- Main window look: island margins and gaps, a 32 px status bar, full-width bottom windows, default tool window sizes of a third of the window, gapless stripe buttons with a gray highlight when unfocused, and revised metrics for the toolbar, status bar, tree indent, tabs, menus and compact mode (#380, #385).
- Find, Find in Files, Endpoints, Spring, AI Chat, Python Packages, Containers, Profiler and Remote Host now open as tool windows with a stripe button, Options and Hide (#387).
- Inlay hints: no parameter-name hints for meaningless names in collection factories and varargs calls such as `List.of(1, 2, 3)` (#381).
- Python completion: case-insensitive sorting, the list stays open after `.`, and the list is re-requested when the typed name no longer fits (#389).
- Commit tool window: toolbar buttons use icons (#392).
- Search Everywhere matches at word starts, ranks recent files first and shows symbol parameters and containers (#396).
- The find bar marks matches in the scrollbar and keeps matches readable on field names (#396).

### Fixed
- Icons: red and blue were swapped in SVG icons (#383).
- Diagnostics: unused code is gray again, problems no longer appear twice from the language server and the built-in inspections, and problems inside folded text get a wavy line (#383).
- Search Everywhere: double Shift no longer opens after ⌘⇧← followed by a capital letter (#389).
- Window controls: the minimize and zoom buttons are spaced correctly next to the close button (#387).
- Git times and dates: summer commits were shown one hour early, and annotations now use the regional date format instead of ISO (#390).
- Git merge and update: the smart-merge question appears when the merge itself also conflicts, the merge view's Apply/Close buttons are no longer pushed out by a side window, the tab no longer shows `*` after Apply, and remote-tracking merges use Git's message (#390).
- Git window: long status messages no longer cover the breadcrumbs, the current branch's commits are tinted, and the branch widget and commit list follow changes made outside the IDE without a focus change (#390).
- Push dialog: ⌘A stays inside the dialog, and "(new)" appears only for branches the remote lacks (#392).
- Git popups and windows: ⌘T, ⇧⌘K and the shortcuts in the VCS and branch popups work, Unstash selects the newest stash, submenus stay inside the window, F4/⌘↓ work in the Commit window, and the HEAD row shows no counters (#394).
- Hover cards and tooltips no longer stay over open menus, Git popups or the change bar (#393, #394).
- Second editor view: counts the same problems and switches to the compact problem indicator at once (#393, #394).

## IDECraft v0.7.0 — 2026-11-05

Stage: alpha

### Added
- Find tool window: ⌥F7 opens Find Usages results in a tool window with a usage tree, preview, toolbar (rerun, stop, previous/next, expand/collapse, grouping) and ⌥⌘↓/⌥⌘↑ stepping; the search is bounded with a deadline and can be stopped, falls back to marked text matches when the server is slow, and groups by usage kind, module, package, file, class and method; ⌥⌘F7 keeps the popup (#327, #375, #376).
- Completion list: kind icons, highlighted typed prefix, signature and right-aligned type, ordering by the server's ranking, a documentation panel beside the list, and a hint line; Tab replaces the rest of the identifier, and rows stay on one line inside the window (#311, #313, #342).
- Code completion: snippets with tab stops, server live templates and postfix templates, additional edits such as auto-import (Java, TypeScript, Python), varargs overloads and exact names ranked first (#377).
- Smart type completion (⌃⇧Space): items filtered by the expected type, name suggestions at template placeholders, TypeScript signatures and types for visible rows, a template icon; MCP tools `smart_complete_code` and `suggest_names`, and `complete_code` with details (#378).
- Semantic highlighting: colors from the language server layered over syntax colors, with a switch in Editor › General and MCP tool `semantic_tokens` (#314).
- Parameter name hints: gray parameter names before call arguments, left out for self-describing and lone arguments, with a settings switch and MCP tool `inlay_hints` (#320, `135f8ad0`).
- Usage counts: type declarations show their number of usages at the end of the line, optionally on a row above, refreshed on open and save; MCP tool `usage_counts` (#323, #335, `ee69a9d9`).
- Code folding: one-line Java methods are folded when a file opens and keep their colors while folded; `folding_ranges` reports the placeholder text (#322, #335, `6eb09238`).
- Problem indicator: the editor's top right shows a check mark or the error and warning counts and opens the Problems tool window on click; the status bar no longer repeats the counts (#318).
- Status-bar path: the breadcrumbs end at the definitions enclosing the caret, e.g. `Inventory › main()` (#319).
- Empty editor area: lists ways to open files with the shortcuts of the keymap in use, or the Navigation Bar while the project tree is shown; files dropped from Finder open in tabs, and ⌘↑ opens a navigation popup of the active file's folder (#317, #338).
- Editor context menu: Run/Debug entries name the Java class or test method, with ⌃⇧R/⌃⇧D on macOS; new Column Selection Mode, Folding, Analyze, Generate, Run Configurations, Open In (Finder, Terminal) and Compare with Clipboard; Cut and Copy are left out without a selection (#312, #315).
- Quick Documentation: jdtls links show only their text, Javadoc tags become labelled sections, inline code is marked, Java signatures are shown one parameter per line with their owner, and garbled jdtls Javadoc is rendered from the source when available (#321, #375, #376, #378).
- Java navigation: ⌘B on a declaration shows its usages, a jump into a folded method opens it, the ⌥⌘B chooser names class, package and module, File Structure gets filters for inherited members, anonymous classes and lambdas plus a filter field, ⌥⌘F7 leaves out the declaration, and the call hierarchy docks right with every level open (#375, #376).
- Tooltips: toolbar, tool-window, tab, gutter and status-bar controls show tooltips with the action name and its shortcut; MCP tool `ui_tooltips` (#353).
- Debugger variables: inline values in the editor include the fields of `this`, `this` shows its `toString()` text, the fields the method uses are listed at the top, the thread sits in a selector, and runs of library frames fold into one row (#333, #336, #339, #348, #358).
- Debugger toolbar: Rerun (⌘R in the Debug window), Pause, Run to Cursor, View Breakpoints and Mute Breakpoints, with muted breakpoints drawn gray (#344).
- Git log tool window: a commit graph, the current branch marked at its commit, dates and times in the regional format, no preselected commit, commits of all branches and tags, and automatic refresh after Git operations and outside ref changes (#289, #334).
- Git log tool window: a branches pane that filters the log by branch, and a filter bar for branch, user, date and paths with regex and case switches (⌥R/⌥C); MCP `git_log` takes the same filters and returns parents (#337, #343).
- Commit tool window: toolbar with refresh, rollback, diff and grouping by directory or module, an Unversioned Files group, Amend last commit, Commit and Push…, an Author option, and ⌘K to show it; MCP `git_commit` takes `amend` and `author`, new MCP tool `git_rollback` (#293, #340).
- Database connector catalog: database systems as declarative definitions with Supported/Beta status and a searchable, grouped system list in the connection dialog; DuckDB as a new embedded system; TimescaleDB, TiDB, YugabyteDB and CockroachDB marked Supported after live tests; further systems listed as Beta, some not connectable yet; MCP tool `list_connectors` (#352, #361, #365).
- Database connector sharing: import definitions from a file or https URL with a review of every query they run, export `.idcconnector` files, share through a prefilled issue, and export connections without secrets; MCP tools `validate_connector`, `import_connector`, `export_connector`, `export_connection` (#357).
- Database problem reports: a local report for a failing database system with credentials and data masked, to copy or open as an issue in the browser; nothing is sent by IDECraft; MCP tool `database_problem_report` (#355).
- MongoDB and Redis: store profiles, consoles, a browser tree with paged reads, read-only and agent-right checks with confirmation for destructive commands, export to JSON/JSONL/CSV, and stores in the Database tool window; MCP tools `list_stores`, `save_store`, `browse_store`, `run_store_command`, `export_store_result`; console, value views and editing in the window are still open (#356, #369).
- WASM connector plugins: network access limited to the host and port of the picked connection, with a warning dialog, per-plugin grants for users and agents, and a local audit log; MCP tools `grant_plugin_network`, `revoke_plugin_network`, `plugin_network` (#366).
- File formats: IDECraft settings files share a versioned envelope with migration of older files; run configurations, keymaps, themes, sources and settings can be previewed, imported, exported and shared as `.idc…` files without secrets; `idecraft open <file>` and macOS document types; MCP tools `import_file` and `export_file` (#360).
- AI chat context: attach terminal selections, the last command or last lines, run output, failed tests, problems and the Git diff to the chat with secrets masked, share a terminal tab, and insert shell blocks into the terminal; MCP tools `terminal_read` and `run_output` (#367, #370).
- About IDECraft: the application menu shows version and platform with a Copy button (#287).

### Changed
- Find Action: menu actions are titled with their menu label, more actions have readable titles, and typed words also match in another order (#287, #293).
- Keyboard: ⌃` works on German layouts (#293).
- Language servers: requests rejected as content modified or server cancelled are asked again a few times (#341).
- Local history: keeps at most 1,000 entries per file and compacts automatically, with stable revision ids (#294).
- Dependencies: MongoDB connections use rustls, and the Redis client moves to 1.x with the previous timeouts kept (#359).

### Fixed
- Quitting: ⌘Q, the menu, `idecraft quit` and MCP `quit_ide` ask about unsaved files and running programs in every window, save as requested and end run-configuration processes (#279).
- Local history: memory no longer grows over long sessions because the log is no longer read in full on every call (#294).
- SQL rename: renaming a column also renames it inside its table's `CREATE TABLE`, and files follow renamed derived constraint and index names (#286).
- Database dialogs: the export dialog and data-loss question fit the window and answer to Enter/Escape, Compare Schemas always asks for the target, ER boxes fit their text, and a missing PostgreSQL password is named (#290).
- Database tools: schema diff no longer re-creates unaffected views, running a statement closes completion, SQL files keep their data source after a restart, data-editor and plan columns keep their text, and refreshing a connection drops cached schemas (#290, #292, #296).
- Database connections: Redis picked from the system list is saved as a store (#369).
- Git push: lightweight tags are pushed, rejected pushes name the reason and what to do, and Enter in the target field pushes (#289).
- Git rebase and merge: the interactive rebase dialog handles Enter, Tab and focus after a row click and names its base commit; an open merge view closes after Continue or Abort (#291).
- Refactoring: renaming an extracted name covers every use, Change Signature finds qualified Java calls, moving a Rust module keeps the crate building, renaming a public Java class renames its file (with undo), and refactorings are labelled in each file's local history (#288, #301, #302, #303).
- Editor: Unselect Occurrence removes the latest caret after typing, Enter inside the indentation keeps the whitespace, Generate inserts code at the caret, and SCSS and Less are colored like CSS (#287, #305, #307, #316).
- Java: projects without a build file get inferred source roots, and jdtls data is kept per project and renewed when the roots change (#310, #332).
- Ruby and Python: ⌘B jumps once instead of offering duplicate targets, hover links show their text, and the Python server restarts after a pip install so new imports resolve (#297, #304).
- Split editors and settings: split tabs show the modified mark and the editor menu, Find Action no longer confuses Split with Split and Move, settings text fields handle Enter/Escape/Tab, list keys stop at the ends, Keymap rows show action titles, and Recent Files leaves out deleted files (#293, #298).
- Run, debug, terminal and profiler: terminal split to the right and ⌘V paste, Java exception and method breakpoints, breakpoints kept on reload, Add to Watches and Run to Cursor in the editor menu while paused, closure scopes, log order, leaks with file and line for C, exit codes for container shells, and clearer plugin errors (#295).

## IDECraft v0.6.0 — 2026-11-04

Stage: alpha

### Added
- Themes: IDECraft Dark and IDECraft Light themes with matching editor schemes in the brand colors, with every text pair checked for at least 4.5:1 contrast; the earlier themes stay selectable, and the MCP tool `themes` reports which theme is brand, chosen and default (#258).
- App icon: the app shows the IDECraft icon on macOS, and Linux windows carry the app id `idecraft` (#258).
- Context menus: right-click menus on the project tree (New, Copy Path/Reference, Rename, Delete, Reveal in Finder, Open in Terminal, Local History, Git), the editor text (context actions, clipboard, Go To, Find Usages, Refactor, Reformat Code, Run/Debug, Local History, Git) and the database tree, with keyboard navigation and shortcuts from the keymap (#263).
- Secondary click: the right button, a two-finger click and Control-click open the project tree, editor and database tree menus as well as the existing tab and stripe menus (#263).
- Files: create, rename and delete files and folders from the project tree, ⌘N and File › New…; invalid or existing names are refused with the reason, Delete names what goes with a folder, deleted files keep a Local History revision, and MCP tools `create_file`, `rename_file` and `delete_file` (dry run by default) use the same code (#263).
- Project tree clipboard: cut, copy and paste files and folders with ⌘X/⌘C/⌘V or the context menu; paste proposes a free name on a clash and never overwrites, refuses unsafe moves with the reason, open tabs follow moved files, and Local History records the move; MCP tool `copy_file`, and `move_file` now moves folders (#269, #273).
- Project tree multi-selection: select several items with ⇧-click, ⌘-click, ⇧↑/⇧↓ and ⌘A, then cut, copy, paste, delete or copy their paths together; pasting several items checks all of them first and writes nothing if one fails, and MCP `copy_file`, `move_file` and `delete_file` accept `paths` (#273).
- Java and Kotlin paste: pasting a cut `.java` or `.kt` file into another folder moves it like F6, and the package line follows the new folder; for Kotlin, references are not updated (#273).
- Annotate with Git Blame: a blame column left of the line numbers with date, author and age colors, a hover card with the full commit, click to open the commit in the Git log, a column menu, and live mapping of edits to "not committed"; available from the editor, tab, gutter and project tree menus, Git › Current File and Find Action, also in the second editor of a split (#270, #273).
- Keyboard Diagnostics (Help › Diagnostics): a panel that shows each keystroke as received, the keymap stroke, the action that ran and the focus, logged to `~/Library/Logs/IDECraft/keyboard-diagnostics.log` without typed characters; MCP tool `keyboard_diagnostics` reads it back (#261).
- Plugin run configurations: plugins with the new `suggest-commands` permission can suggest run configurations, which appear in the Run dialog under "From plugin"; the first start shows the exact command for confirmation (Run Once or Always Allow in This Workspace), commands run without a shell, and MCP tools `plugin_run_configurations`, `run_plugin_configuration` (dry run by default) and `revoke_plugin_run_permission` (#267).
- Project trust and safe mode: opening an untrusted project asks first and names what would run; safe mode runs none of the project's code (no build scripts, imports, run configurations, tests or project tooling) while editing works; a banner, a Trusted Locations settings page, `idecraft trust status|add|list|remove`, `--trust` for `idecraft ui|mcp`, and MCP tools `project_trust`, `trust_project` and `revoke_project_trust` (#268).
- Agent rights: new rights `write` (workspace files) and `vcs-write` (commit, branch, merge, stash, rebase, pull, push and similar), checked only in the step that changes something; dry runs need no right (#274).
- Permission question: when an HTTP MCP client lacks a right or a database permission, the window asks in a native alert that names the client, right, action and scope, with Deny, Allow Once and Always options; other clients get a refusal that explains how to grant the right (#274).
- Quitting from outside: MCP tool `quit_ide` reports unsaved files and running work and quits only with an explicit save or discard choice under the new `quit` right, and `idecraft quit [--save-all|--discard|--force]` ends a running window (#274).
- Dialogs without the window: MCP tool `dialog_decisions` lists every modal dialog with the tool that answers it or the reason the answer is reserved for the user, and `idecraft call <folder> <tool> [<json>]` runs one MCP tool from a shell with the same rights and safe mode (#272).
- `idecraft launch [folder]`: opens the folder, else the most recent project, else asks in the system folder chooser; the Linux desktop entry now uses it (#272).
- Problem marks: tabs and project tree rows of files with errors get a wavy error underline, and in the tree so does every folder above them, including for files that are not open (#276).
- Unselect Occurrence (⌃⇧G): removes the most recently added caret and makes the previous one primary, or clears a single selection; also in the Edit menu, Find Action and MCP `editor_keystrokes` (#273).
- Rename after extract: after Extract Variable, Constant or Method, the rename popup opens on the new name, and MCP `apply_code_action` returns `new_name` (#278).
- Database: Tools › Database › Export Data… in the main menu (#249).
- Local History: the editor tab context menu has Local History › Show History, and "Show History" ranks first in Search Everywhere and Find Action (#259).

### Changed
- Brand colors: IDECraft Dark is the default for new installs and for sync with the OS (saved choices are kept), and accent, link, focus, error and success colors in buttons, checkboxes, field borders and the SQL run arrow come from the theme palette (#258).
- Tool windows: an activation shortcut now moves the focus into a shown tool window that does not have it, and only a second press hides it; Escape returns to the editor (#259).
- Trees: the project, database, test, build tools and hierarchy trees share one click and keyboard behavior (arrow click toggles, double click opens, arrow keys, Home/End, ⌘↓/F4, numpad +/−) (#263).
- Refactoring shortcuts: at a bare caret, Extract Variable and Extract Method widen to the surrounding expressions and apply a single match or list several, and when the server refuses, the status bar says which server refused and what to select; MCP `code_actions` gains `refactoring` (#260).
- Delete confirmation in the project tree is now a native alert that VoiceOver can read (#272).
- MCP `git_blame`: takes `start_line`/`end_line`, blames the open editor buffer, reports untracked files as an error, and returns an added but uncommitted file as one uncommitted range (#270).
- Unavailable actions: the status bar names the action's title and shortcut (#259).
- Missing language servers: the status bar names the server and its install hint once per language, and ⌘B gives that message or the server's error instead of "No language server answered" (#278).
- State files such as recent projects, settings, theme, keymap, tool window layout and terminal tabs are written atomically, and SIGTERM, SIGINT and SIGHUP take the normal quit path (#249).
- Packaging: `scripts/bundle-macos.sh` builds an ad-hoc signed `IDECraft.app` from the binary (experimental, not notarized) (#272).

### Fixed
- Quitting with ⌘Q no longer drops unsaved editor text silently: with unsaved files a native alert names them and offers Save All and Quit, Quit Without Saving or Cancel (#249).
- Helper processes such as language servers now end with IDECraft, even when they ignore the exit request (#249).
- Search Everywhere now finds ten main menu actions it missed before (#249).
- Database errors: MySQL and MariaDB syntax errors and multi-line SQL Server errors now report their position (#249).
- Status bar: the Python interpreter widget follows the active tab instead of showing for every file in a project with Python files (#276).
- Popups: the ▶ run-marker menu, Run…, Go to Line, Recent Files, Search Everywhere, File Structure, Show Usages, Branches, Themes, Quick Doc and other popups close on a click outside or when the window becomes inactive (#278).
- Java in single files: ⌘B with the caret right after a name asks about that name, and JDK classes such as `String` resolve so the status bar names the library class instead of "Cannot find" (#278).
- Completion list: takes ↑/↓/Enter only while its editor has the focus and closes when a tool window is activated (#259).
- Replace in Files on disk keeps the old text in Local History (#259).
- MCP `python_select_interpreter` accepts the system interpreters that `python_environments` lists (#248).

## IDECraft v0.5.0 — 2026-11-03

Stage: alpha

### Added
- Settings: a Font page sets one editor font family for editors, terminal, consoles and diffs; Editor › Code Style sets the right margin (drawn in the editor) and per-language indents and tabs, with `.editorconfig` still taking precedence; Version Control sets the update method, force push and protected branches, and the push dialog and MCP `git_push` refuse force pushes to protected branches (#200).
- Editor: column selection mode (⇧⌘8, Edit › Column Selection Mode) makes ⇧-arrows and mouse drags select rectangles, shown as "Column" in the status bar (#201).
- Compact mode: View › Compact Mode and Settings › Appearance use the themes' compact row and tab values and a 32 px main toolbar; MCP `set_ide_settings` takes `compact_mode` (#220).
- Tool windows: move any tool window to the left, bottom or right from its stripe button, hide all and bring them back with ⇧⌘F12, hide the tool window bars, and keep the layout per project; MCP tool `tool_windows` (#228).
- Split editors: move a tab to the other split group without reloading the file (#228).
- Code actions: lazily computed actions are resolved before preview and apply, and F1 in the ⌥↩ popup previews the selected action (#241).
- Refactorings: a rename, Change Signature or code action across open and closed files is one undo step with redo and local-history labels; MCP tool `undo_refactoring` (#241).
- Grammar and file checks: Code › Update Copyright… applies copyright profiles; `.properties` files get duplicate-key and trailing-space checks with ⌥↩ fixes; comments, Markdown and text are checked for repeated words and a/an; MCP tools `update_copyright`, `properties_file`, `check_grammar` (#205).
- Typo check: download, choose and remove one of five English Hunspell dictionaries in Settings › Editor › Natural Languages, and save words to a project dictionary that editor, Inspect Code and MCP honor; MCP tools `spelling_dictionaries`, `project_dictionary` (#209, #215).
- Resource bundles: properties files of a bundle report keys missing in other locales, and a resource bundle editor shows all locales in one dialog and saves only the edited lines; MCP tool `resource_bundle` with `set` and `remove` (#215, #242).
- AI Assistant: chat answers stream in and stop with Escape; optional inline completion (off by default) shows a suggestion as gray text at the caret, also mid-line before closing brackets, with Tab to accept and ⌥] / ⌥[ (plus alternative keys for non-US layouts) to cycle suggestions (#207, #214, #215).
- AI Assistant: chat, Explain Code and inline completion can run through a signed-in Claude Code, Codex or Gemini CLI subscription, used as a plain chat without tools; sign-in opens the program's login in a terminal tab (#212).
- Plugins: new `edit` actions change the current editor in one undo step, and plugins with the `project-read` permission and a user grant can list and read project files (#206).
- Plugins: `inspect` actions report findings with quick fixes in the editor, and extension points add completion items, file types with basic highlighting and comment prefix, status bar widgets and sections in a new Plugins tool window (#221, #242).
- Plugins: Settings › Plugins shows a plugin's contributions and permissions before install, update, reinstall or downgrade, and keeps a grant only while the new version still asks for it; MCP tools `plugin_inspections`, `inspect_plugin_file`, `plugin_file_type` (#221, #242).
- Terminal: web addresses, file paths with line and column, Python tracebacks and OSC 8 hyperlinks are underlined on hover and open with ⌘-click; relative paths resolve against the shell's current folder; MCP `terminal_render` returns `links` and `reported_dir` (#203, #213).
- Terminal sessions: tabs keep stable names, can be renamed and split right or down, close when the shell ends, and are restored on the next start; SSH and remote-run tabs stay open when their program ends (#247, `0bac6a52`).
- Terminal: ⌘F searches the scrollback, and zsh and bash prompt marks (OSC 133) show command status in a gutter and jump with ⌘↑ / ⌘↓, without changing user shell files; MCP tools `terminal_command` and `terminal_sessions` (#247).
- Python: pyright and basedpyright use the selected interpreter and follow interpreter changes without a restart; MCP tool `python_language_server` (#229).
- Python Packages: search the Python package index by name, list versions, and install with the project's tool (uv, Poetry or pip), showing the command first; MCP tools `python_search_packages`, `python_package_info` (#229).
- Ruby: Ruby runtimes come from rbenv, rvm, chruby, asdf, mise and PATH with the version the project requests, and a language server locked in the bundle starts through `bundle exec`; MCP tool `ruby_environment` (#230).
- Highlighting: Ruby and PHP files are highlighted, and `<script>` and `<style>` blocks in Vue, Svelte and HTML files use their own language's colors (#230, #232).
- JavaScript and TypeScript: debug `npm`, `pnpm`, `yarn` and `bun` scripts, run or debug them from markers in `package.json`, and run or debug `.ts` files with Node's type stripping; MCP tool `package_scripts` and `npm_script` in `debug_start` (#232).
- Debugger: breakpoint conditions, hit counts and logpoints work with debug adapters that cannot evaluate them (such as Kotlin's), evaluated by IDECraft for simple expressions, and the Debug window shows the debug console (#231).
- Debugger: Pause, Run to Cursor (⌥F9) and Set Value (F2); MCP tools `debug_pause`, `debug_run_to_line`, `debug_set_variable` (#241).
- SQL editor: consoles and `.sql` files bind to a data source with a toolbar showing connection and schema; ⌘↩ with several statements asks for the statement at the caret or the whole script, and time and row count follow each statement (#237).
- SQL editor: inspections run inline with closest-name fixes, UPDATE and DELETE without WHERE ask for confirmation naming table and row count, and completion offers other schemas after the project's own tables; MCP tools `list_schemas`, `sql_console`, `sql_file_data_source`, and `run_sql` refuses unsafe changes without `confirm_unsafe` (#237).
- SQL refactorings: ⇧F6 renames tables, columns, views, indexes and routines, ⌘F6 changes a column's type with per-dialect statements, ⌥↩ on `*` expands the column list, and renames reach other project SQL files in their own dialect with derived constraint and index names; MCP tools `sql_refactorings_at`, `change_column_type` (#202, #219, #235).
- Database window: lists all non-system schemas, and shows an error row with Retry instead of an empty node (#237).
- Table data editor: F4 or a double-click opens a table in the Services window with server-side WHERE/ORDER BY and paging, Auto/Manual transactions, a DML preview and a record/value side panel; result tabs can be pinned and closed (#238).
- Data export: "Copy as" with 10 formats and one header setting, rectangular selection and an export dialog with live preview (#238).
- Copy table: F5 copies a table with its keys, constraints and defaults in one transaction; MCP tools `read_table_data`, `copy_table` (#238).
- ER diagram: views, zoom, fit, dragging boxes, layout, and local SVG, PNG and PlantUML exports (#235).
- Schema comparison: views are compared, migration statements are ordered by dependency, destructive statements are left unselected until confirmed, and migration scripts are transactional (#235).
- MCP over HTTP: the running window serves MCP on 127.0.0.1 with a per-start token and Host/Origin checks (setting `mcp.http`), and `read_file` and the new `open_documents` see unsaved buffers (#239).
- Containers: open a shell in a Docker container (without the Docker CLI) or a Kubernetes pod, open published ports, forward pod ports on 127.0.0.1, manage Docker Compose services, and switch between engines from contexts, Lima and `ssh://`; MCP tools `docker_exec`, `kubernetes_exec`, `kubernetes_port_forward`, `docker_compose` (#245).
- Profiler: memory profiles (Python tracemalloc, macOS leaks, Valgrind Massif), attaching to running processes for CPU samples or a heap snapshot, and Linux perf and Gradle runs under JFR, with the Linux parts tested on fixtures only; MCP tools `profile_processes`, `profile_attach` (#243).
- Remote host: run an IDECraft backend on an SSH host, search and open its project files, create, rename and delete remote entries, and see host-side symbols, problems and run configurations; MCP tools `remote_backend_start`, `remote_backend_call`, `remote_backend_stop`, `remote_create`, `remote_rename`, `remote_delete` (#208, #243).
- Git merges: ⌘↩ in the branch popup merges and stops on conflicts, the merge view opens by itself, Resolve Simple merges non-overlapping word changes, and applying the last file finishes the merge, cherry-pick or rebase (#246).
- Git branch widget: shows ahead/behind counts or a stopped merge or rebase, and the branch popup then starts with Continue, Abort and Skip (#246).
- Git commits: commit hooks run as in `git commit --only`, a failing hook keeps message and files and shows its output, and a "Run Git hooks" checkbox skips the verify hooks; smart checkout and merge move changes in the way into a named stash and restore them; matching MCP options on `git_commit`, `git_switch_branch`, `git_merge`, `git_rebase` and `git_resolve_conflict` (#246).

### Changed
- Look: trees, editor tabs and popup menus take their row, tab and menu metrics from the theme, with pill or underline tabs per theme; MCP `themes` returns the metrics (#204).
- Performance: large files no longer block the editor, with background parsing above 1 MiB and no syntax tree above 8 MiB (a 50 MB SQL dump opened in about 40 ms instead of 7.3 s in the measurements), and symbol search keeps unchanged files' definitions between queries (#251).
- Spelling: SQL `--` comments are now checked as prose (#251).
- Developer tooling: performance budgets are measured on every local CI run and nightly for the window, and fuzz and soak tests run via `scripts/fuzz.sh` and `scripts/soak.sh` (#250, #251).

### Fixed
- Layout: stacked bottom tool windows no longer cover the status bar, and the debug watch hint no longer overlaps typed text (#236).
- Robustness: oversized `Content-Length` headers no longer abort the language-server and debug-adapter readers, a lone carriage return no longer crashes the three-way merge (also through MCP `merge_three_way`), and malformed MySQL plans and TAP reports no longer crash or exhaust memory (#250).
- Typo check: Hunspell prefix and suffix rules are applied, so word forms are no longer missing (#209).
- Terminal: SGR underline is drawn (#203).
- Database: the PostgreSQL DDL export creates sequences for serial columns first (#219).
- Quick fixes: ⌥↩ works in files without a language when IDECraft has fixes for them (#205).

## IDECraft v0.4.0 — 2026-11-02

Stage: alpha

### Added
- Profiler: Profile Selected runs the chosen run configuration under a CPU profiler with nothing to install (native programs under macOS `sample`, Python under the interpreter's own cProfile, `java` configurations under JDK Flight Recorder on JDK 17+), and the new Profiler tool window shows a call tree, hot spots and a flame graph, with Enter jumping to the source (#166, #183).
- Remote Host tool window: browse folders on another machine through the system `ssh` with the user's own keys and config, edit files as local copies that upload on save (warning first if the host's copy changed), and open an SSH terminal in the folder shown; passwords are never asked for or stored, and unknown or changed host keys are refused (#167).
- Java and Kotlin run markers: a gutter ▶ next to `main` and JUnit test classes and methods opens Run / Debug, and a single test method can run alone with Maven or Gradle, also with ⌃⇧R inside the method (#168).
- Optimize Imports (⌃⌥O) for Java and Kotlin: removes unused, duplicate, `java.lang` and same-package imports and sorts the rest as one undo step, without creating wildcard imports (#168).
- Generate (⌘N): constructors, getters/setters, `equals()`/`hashCode()` and `toString()` for Java classes, and secondary constructor, `equals()`/`hashCode()` and `toString()` for Kotlin classes, skipping methods that already exist (#168, #179).
- Kotlin run and debug: Kotlin files in Gradle and Maven modules run after a build, and debugging them uses the Kotlin debug adapter with the module's breakpoints (#179).
- Menu bar: the macOS menu bar is now named IDECraft and offers File, Edit, View, Navigate, Code, Refactor, Run, Git, Tools and Help menus listing only actions IDECraft carries out, with shortcuts taken from the active keymap (#169).
- ESLint and Prettier: the project's own ESLint reports errors and warnings as editor underlines while typing and on save, Fix ESLint Problems applies `eslint --fix`, and Reformat with Prettier (⌥⇧⌘P) formats the file, each as one undo step and with nothing downloaded (#170).
- Java inspections: 13 syntax-based checks (such as unused imports, locals and private members, empty `if`, self-assignment and `equals` without `hashCode`) plus seven type-aware checks (such as string comparison with `==`, ignored results and integer division), with safe quick fixes listed first under ⌥↩ (#172, #186).
- Kotlin inspections: six type-aware checks (ignored results, identity equality, array equality and `toString`, incompatible `equals`, integer division) with quick fixes under ⌥↩ (#187).
- Settings › Plugins: lists installed plugins with version, actions and broken state, installs a plugin from disk after checking it, enables or disables a plugin with Enter, and removes one with Delete pressed twice (#173).
- Breakpoints dialog (⇧⌘F8): lists all breakpoints of the workspace with Enabled, Condition, Pass count and Log message, distinct gutter marks for conditional, logging and disabled breakpoints, and changes sent to a running session at once (#174).
- Exception and method breakpoints: the Breakpoints dialog sets stops on caught or uncaught exceptions (optionally by type) and on method entry, mapped to what each debug adapter supports, with unsupported options reported in the debug output (#196).
- Attach to Process (⌥⇧F5): lists the user's own processes with their runtime, puts processes with an open debug port first, attaches the debugger to a native, Python, Node.js or Java process or to a `host:port`, and detaches on Stop while the program keeps running (#197).
- Database tool window: ⇧F6 renames a table or column with a preview of the `ALTER TABLE` statement and the affected places in the workspace's SQL files, changing the files only after the statement succeeds; read-only connections are refused (#175).
- Settings pages: Editor › General (trailing spaces and final line break on save), Editor › Font (size and line spacing), Build Tools (JDKs, Maven/Gradle), Languages & Frameworks and Tools › Terminal (shell) (#176).
- Column selection with the mouse: ⌥-click and drag selects a rectangle with one selection per line, and typing acts on all lines (#177).
- Appearance: Islands Light theme and a "Sync with OS" option that follows the macOS light or dark appearance live with a preferred theme for each (#178).
- File icons for Python, Kotlin, Swift, Docker, `.gitignore`, Vue, GraphQL, HTTP, Jupyter, Terraform, Perl, Rust, Go, Ruby and PHP files (#178).
- Browser debugging: run configurations can have a URL that Run opens in the default browser and Debug opens in Chrome with a separate profile in the workspace, ⌃⇧R / ⌃⇧D open or debug the current HTML file, and detected web frameworks (such as Next.js, Nuxt, Angular, SvelteKit, Vue and React) get suggested dev-server and browser-debug configurations (#180).
- Bean model for Jakarta EE, Quarkus and Micronaut: bean classes, producers, named and alternative beans, and configuration properties checked against `application.properties`/`yml`, with findings labelled by framework (#181).
- Oracle: connection profiles in the connection dialog, PL/SQL block splitting, Oracle literals and keywords, and connections through the user's own Oracle Instant Client loaded at runtime (not shipped), with Test Connection, catalog, Explain Plan and read-only profiles (#182, #192).
- EditorConfig: `.editorconfig` files set indentation and tab width in the editor and trailing-whitespace, final-newline and line-ending handling on save, overriding the editor settings per file and reporting values that are not understood (#184).
- AI Assistant (off by default): Settings › Tools › AI Assistant connects to an OpenAI-compatible endpoint of the user's choice with provider templates (OpenAI, Anthropic, Google, local Ollama) and a fetched model list, keeps the API key in the system keychain, and the AI Chat tool window shows attached code before sending; Explain Code sends the selection or file (#185, #191).
- Vue, Svelte and Angular: `.vue` and `.svelte` files open as languages (HTML highlighting for now), and the Vue, Svelte and Angular language servers provide outline, hover, definition and, for Vue, completion (#190).
- Git Update Project and Push dialogs: Update chooses merge or rebase (rebase with autostash, conflicts stop with Continue/Abort), and Push gains a target branch field, Push tags (⌥T) and force push with lease only (⌥F) (#194).
- Git interactive rebase: from the Git log (⌥I) or Git › Interactively Rebase…, set pick, reword, squash, fixup or drop per commit and reorder commits, with the list validated before Git runs; ⌘D in the stash popup shows a stash's changes file by file (#195).
- Rename (⇧F6): options to also rename the name in comments and strings and in text files such as Markdown, XML, YAML, JSON and TOML, with a preview where single places can be excluded (#198).
- Build Tools window: Maven and Gradle modules show their transitive dependencies resolved by the build tool, with scopes or classpath configurations and version conflicts marked, cached until a build file changes (#199).
- MCP tools: `profile_run`, `profile_last`, `remote_hosts`, `remote_list`, `remote_read`, `remote_write`, `remote_exec` (with a new agent right `ssh`), `run_markers`, `optimize_imports`, `generate_code`, `eslint_file`, `prettier_file`, `fix_inspection`, `saved_breakpoints`, `set_breakpoint`, `set_special_breakpoints`, `ide_settings`, `set_ide_settings`, `preview_column_edit`, `editorconfig`, `ai_assistant` (read-only), `debug_processes` and `debug_attach` (#166, #167, #168, #170, #172, #174, #176, #177, #184, #185, #196, #197).
- MCP tool options: `rename_sql_object` can apply renames, `rename_symbol` searches comments, strings and text occurrences, `dependency_tree` can resolve dependencies, `git_pull` takes `rebase`, `git_push` takes `target` and `tags`, `git_rebase` runs interactively, `git_stash` can show a stash, `debug_start` takes exception and function breakpoints, `plugins` lists disabled plugins, `spring_beans` reports the framework, and the SQL tools accept Oracle (#173, #175, #181, #182, #194, #195, #196, #198, #199).

### Changed
- Replace in Files: reworked layout with placeholder fields, labelled Match case / Words / Regex toggles, Tab between fields and empty-state hints (#165).
- Dialogs: buttons, text fields and popups in the connection, breakpoint, rename and settings dialogs use consistent sizes (#178).

### Fixed
- Debugger and database result grid: the debug expression field and the result grid filter field were drawn with no height and could not be clicked or typed into (#165).
- Debugger: evaluation errors, also for watches, show one readable line instead of the debugger's raw output (#165).
- Intention list (⌥↩): a late answer to an earlier request no longer replaces a newer list, and the list no longer stays invisible and swallows Enter when the caret line is scrolled out of view (#172).
- Debug adapters: duplicate stops are discarded on resume, slow launches get more time, and adapters run in their own process group so no adapter process stays behind after a session (#179, #180).
- Read-only SQL Server connections: a `BEGIN` statement was treated as a read; it now counts as a schema change unless it starts a transaction (#192).

## IDECraft v0.3.0 — 2026-11-01

Stage: alpha

### Added
- Languages: detection, language servers and syntax highlighting for XML, YAML, Markdown, TOML, Shell, Dockerfile, Groovy, Scala, SCSS, Less, Swift, Lua and R, including well-known file names such as `Dockerfile.*`, `Jenkinsfile` and `.zshrc` (#103).
- Kotlin: syntax highlighting and kotlin-language-server support for outline, hover and definition (#132).
- Language server pool: language servers stay running per workspace, so repeated requests answer faster and diagnostics update while typing, without saving; quitting the IDE or ending the MCP session shuts the servers down (#115).
- Code completion: the list opens by itself shortly after typing an identifier or a member access (`.`, `->`, `::`), but not inside comments or strings (#116).
- Run widget and Run tool window: choose a configuration in the toolbar (⌃⌥R), run it with ⌃R and stop it with ⌘F2; output streams per configuration tab with the exit code at the end (#104).
- Run configurations: configurations detected from Cargo, npm, Go, Maven, Gradle and Python build files appear in the run widget and chooser after those of `run.toml`, so a fresh project can run at once (#122, #131).
- Run the current file: ⌃⇧R runs and ⌃⇧D debugs the class or file in the editor (Java, Kotlin, Python, JavaScript, Go, Rust, and test files with Vitest, Jest, pytest, go test, Maven or Gradle) as a temporary configuration (#131, #134).
- Test results: test configurations show a results tree with suites, tests, durations, a summary line and a "Show Passed" toggle; the tree appears when the run ends and reads JUnit, Jest/Vitest JSON and `go test -json` reports, ignoring report files left by earlier runs (#105, #131, #134).
- Debugger: set breakpoints with a click on the line number or ⌘F8, start debugging with ⌃D, and step, resume and stop from the Debug tool window (⌘5) with call stack, variables and console; native programs debug through lldb-dap (#118).
- Debugger: debug Python scripts through debugpy, Node.js scripts through js-debug, and Java programs through jdtls with the java-debug plugin (#121, #131, #135).
- Debugger: evaluate expressions (⌥F8), add watches, switch threads, see variable values inline in the editor, and keep breakpoints across restarts (#123, #136).
- Replace in Files: ⇧⌘R replaces the selected match or all matches, with regex groups; open files change as one undo step, closed files get a local history revision (#119).
- Problems tool window (⌘6): File and Project tabs list problems with counts, follow diagnostics while typing, and jump to a problem with Enter (#120).
- Inspections: IDECraft's own inspections (empty catch, string `==` in Java, bare `except:`, coercing `==` in JS/TS, merge conflict markers) show in the editor, and Inspect Code runs them over the project into a new Inspection tab; MCP tool `inspect_code` (#133).
- Refactoring shortcuts: Extract Variable (⌥⌘V), Extract Constant (⌥⌘C), Extract Method (⌥⌘M), Inline (⌥⌘N) and Refactor This (⌃T) apply the matching language-server refactorings (#127).
- Change Signature: ⌘F6 edits a function's parameter list and rewrites the declaration and its calls; calls that do not fit are left unchanged and listed; MCP tool `change_signature` (#158).
- Move file: F6 moves the active file into another workspace folder and updates references through the language server plus relative C/C++ includes and JS/TS imports; MCP tool `move_file` (#159).
- Split editors: Split Right and Split Down open a second editor group showing the same document with shared text, undo history and saved state; at most two groups (#157).
- Project widget: a popup with Open… and up to 25 recent projects; each project opens in its own window, and an already open project comes to the front; MCP tool `recent_projects` (#126).
- Settings dialog (⌘,): an Appearance page to choose the theme and a Keymap page to search, record, remove and restore shortcuts, saved as a user keymap; MCP tool `set_shortcut` (#147).
- Themes: Quick Switch Scheme (⌃`) switches between Islands Dark, Dark and Light at run time and remembers the choice; MCP tool `themes` (#143).
- Terminal: several tabs, each with its own shell, opened with ⌘T and closed with ⌘W (#144).
- Terminal: mouse reporting for programs that ask for it, wheel scrolling through the scrollback, and selection by drag, double click or triple click with ⌘C to copy; `terminal_render` reports the mouse mode (#163).
- Database tool window: browse connections, tables, views, columns, keys and indexes; add, edit, test and remove connections in a dialog that stores passwords in the system keychain; MCP tools `save_connection`, `remove_connection` and `test_connection` (#106, #150).
- SQL console: ⌘↩ in a `.sql` file runs the statement at the caret or the selection, results appear as grids in the Services tool window (⌘8), and completion offers tables, columns and keywords from the schema (#125).
- Result grid: sort by columns, filter rows and page through results by 500 rows, also through `run_sql`; edit cells, add and delete rows, then submit in one transaction or revert (#137, #149).
- Database: query plans (Explain Plan, Explain Analyze) and schema comparison with a migration script in the Services window, and an ER diagram of a connection or table (⌥⇧⌘U) (#155, #156).
- Database: MariaDB and SQL Server dialects, also in the connection dialog; SQL Server is covered by unit tests only so far (#161).
- HTTP client: ⌘↩ in a `.http` or `.rest` file sends the request at the caret with its variables and environments from `http-client.env.json`, and shows the response in the Services window (#128, #139).
- Merge conflicts: a three-column view (Yours, Result, Theirs) resolves conflicts per change or for the whole file, naming the rebased branch as "Yours" during a rebase; MCP tools `git_conflicts` and `git_resolve_conflict` (#140, #154).
- Git: stash, unstash, cherry-pick from the Git log and rebase from the branch popup, with Continue and Abort; MCP tools `git_stash`, `git_cherry_pick` and `git_rebase` (#148).
- Git: a VCS operations popup (⌃V), a Push dialog listing outgoing commits, and Fetch and Update Project in the background; MCP tool `git_outgoing` (#151).
- Branch popup: a "+ New Branch…" entry creates and checks out a branch (#117).
- Build Tools tool window: tasks and dependency trees per module for Cargo, npm, Maven, Gradle, Go and pytest, with tasks runnable from the list; MCP tool `dependency_tree` (#138).
- Endpoints tool window: lists routes of Spring, JAX-RS, Micronaut, NestJS, FastAPI, Flask and Express projects, jumps to them and generates HTTP requests; MCP tool `endpoints` (#141).
- Spring: beans, injection points and configuration keys from the project, with warnings for missing or ambiguous beans and undefined `@Value` keys, Go to Bean and a Spring tool window; MCP tool `spring_beans` (#160).
- Python: choose the interpreter from the status bar, create a `.venv`, and manage packages in a Python Packages tool window; MCP tools `python_select_interpreter`, `python_create_venv` and `python_install_packages` (#162).
- Docker and Kubernetes: a Containers tool window lists containers, images, workloads and services with logs and start, stop, restart and remove actions; MCP tools `docker_status`, `docker_container`, `kubernetes_status` and `kubernetes_workload` (#164).
- Plugins: sandboxed WebAssembly plugins whose actions appear in Search Everywhere and replace the editor selection; MCP tools `plugins` and `run_plugin_action` (#142).

### Changed
- Code completion: ⌥Esc also starts completion on macOS, for keyboards where ⌃Space switches the input source (#107).
- Find bar: framed search and replace fields with placeholders and a separator line (#109).
- Search Everywhere and branch popup: theme popup colors, full-width rows with icons, and right-aligned hints that stay readable on the selection (#110, #117).
- Commit tool window: the commit message is a plain multi-line field without line numbers (#113).

### Fixed
- Status bar: the problem under the caret is no longer hidden by the save note after ⌘S (#108).
- Gutter change marks: removing the final newline shows a deletion after the last line instead of marking the last line modified, and CRLF and LF lines compare equal (#112).
- Undo: consecutive typing is undone as one step instead of one character at a time (#114).
- Branch popup: creating a branch works in repositories without a configured Git user name and email (#117).

## IDECraft v0.2.0 — 2026-10-31

Stage: alpha

Alpha from this version: the desktop window opens, edits and saves files for the priority
languages (Python, SQL, JavaScript, TypeScript, Java). Evidence: editor view and workbench window
(#65, #66), saving with local history (#78), syntax highlighting for all five (#27), the window
self-test and the hand-test rounds 1 and 2 of 2026-10-31.

### Added
- Desktop window: `idecraft ui [folder]` opens the first IDECraft workbench window on GPUI (macOS), with a project tree, editor tabs and editors; `idecraft edit <file>` opens a single file, and `idecraft spike-scroll` / `idecraft spike-editor` measure scrolling and typing latency in a 100 000-line file (#63, #65, #66).
- Editor view: gutter with line numbers, syntax colors, multiple carets and selections, mouse selection (click, ⇧-click, double and triple click, drag), input methods, the system clipboard and saving; syntax re-parsing runs in the background so typing stays responsive in large files (#65).
- Project tree and tabs: lazily loaded tree with folders first and common build and tool folders hidden; new tabs open to the right of the active one, at most 10 tabs with modified tabs kept, duplicate names shown with their parent folder (#66).
- Window look: New UI dark theme and editor color scheme, an Islands-style layout with rounded panels, the bundled JetBrains Mono editor font, file-type, folder and chevron icons, and hover effects in the tree and tabs (#67, #68, #69, #70).
- Window layout: main toolbar with project and branch widgets, a tool window stripe, a "Project" header, and a status bar with breadcrumbs, `line:column`, line ending, encoding and indentation (#70).
- Terminal tool window: ⌥F12 opens the user's shell in the project folder under the editor, with 256-color and true-color output, bold and inverse text, application cursor keys and bracketed paste (#38, #39, #71).
- Commit tool window: ⌘0 lists *Changes* and *Unversioned Files* with status colors, tracked changes checked by default, a message field and commit with the button or ⌘↩; files with unsaved editor changes are listed and saved before committing (#72, #99).
- File status colors in the project tree and tabs, and change markers for added, modified and deleted lines in the editor gutter, updated in the background while typing (#72).
- Diff viewer: side-by-side diff of HEAD and the working copy, opened by double-click or ⌘D in the Commit window, with F7 / ⇧F7 to step through differences (#97).
- Git log tool window: ⌘9 opens the Git tool window with a Log tab listing commits from HEAD with branch and tag labels, filtering by subject, author, e-mail or hash, and the selected commit's details and changed files, each viewable in the diff viewer; no commit graph or branches pane yet (#102).
- Branch popup: a click on the toolbar's branch widget lists local and remote branches with a fuzzy filter, checks out a branch or a remote-tracking branch, or creates a new branch at HEAD (#79).
- Find bar: ⌘F searches the current file while typing with match case, whole words and regex options and a match counter; ⌘R adds a replace row with Replace and Replace All, each one undo step (#73, #74).
- Find in Files panel: ⇧⌘F searches the workspace in the background with options and a file mask, lists matches per file and opens a match with Enter or double click (#75).
- Search Everywhere popup: double Shift, Go to File (⇧⌘O), Go to Class/Symbol (⌘O, ⌥⌘O) and Go to Action (⇧⌘A), with tabs, grouped results and actions that run by name (#77, #99).
- Go to Line (⌘L) with `line:column` input, and Recent Files (⌘E) with a fuzzy filter, kept per workspace (#80).
- Problems in the editor: language server diagnostics are drawn as wavy underlines after opening and saving, counted in the status bar, and F2 / ⇧F2 jump between them; ⌘F1 shows the message at the caret (#81, #89).
- Navigation: Go to Declaration (⌘B, ⌘-click), Go to Implementation (⌥⌘B) and Go to Type Declaration (⇧⌘B) through the language server, with a chooser popup for several targets and Back/Forward (⌘[ ⌘]) over the places left by jumps (#82, #93).
- Code completion: ⌃Space shows language server completions for the unsaved text, narrowing while typing; Enter or Tab inserts, including snippet tab stops (#83).
- Find Usages popup: ⌥F7 and ⌥⌘F7 list the references of the symbol at the caret with their line text; Enter or click jumps there (#84).
- Rename: ⇧F6 renames a symbol through the language server; open files change as one undo step each, other files are checked and then written (#85).
- Reformat Code: ⌥⌘L formats the file or the selection through the language server as one undo step (#86).
- Context actions: ⌥↩ lists the language server's quick fixes and refactorings at the caret or for the selection, with bulb icons, disabled actions grayed with their reason, and speed search (#87).
- Quick Documentation: F1 shows the documentation of the symbol at the caret, rendered from Markdown with code in the editor font (#88).
- File Structure popup: ⌘F12 lists the file's symbols as a filterable tree with symbol icons and opens on the symbol around the caret (#90).
- Parameter Info: ⌘P shows the signatures of the call around the caret with the current parameter in bold; it also opens by itself one second after typing `(` (#91, #92).
- Call hierarchy: ⌃⌥H opens the Hierarchy tool window with the callers or callees of the function at the caret, expandable by keyboard, closable with × or ⇧Esc; MCP tool `call_hierarchy` (#94, #95, #99).
- Code folding in the editor: fold markers in the gutter, a `…` placeholder for folded regions, and ⌘- / ⌘= / ⇧⌘- / ⇧⌘= to collapse and expand; carets and jumps onto hidden lines unfold them (#30, #96).
- Local History view: `LocalHistory.ShowHistory` lists a file's earlier revisions with their age, compares each with the current text in the diff viewer and reverts as one undo step (#99).
- Saving and changes on disk: saving records local history, refuses the first save over a file another program changed, and unmodified editors reload files that changed on disk (#78).
- Editing actions: duplicate, delete, move and join lines, line comments, indent and unindent, smart Enter, auto-closing brackets and quotes, and matching brackets, all working on every caret as one undo step (#25, #61).
- Keymaps: the reference IDE's default and macOS keymaps (from its open sources) drive 64 editor actions, including selection stages, smart Home, whole-line copy and cut, toggle case and undo/redo; shortcuts with no action also work on a German keyboard layout (⌘ö / ⌘ä) (#28, #64, #94).
- Syntax highlighting with Tree-sitter for Python, JavaScript/JSX, TypeScript/TSX, Java, Rust, Go, C, C++, SQL, JSON, HTML and CSS, updated incrementally on edits (#27, #99).
- Language servers: clangd, rust-analyzer, pyright, typescript-language-server, gopls, intelephense, jdtls and the HTML/CSS/JSON servers are found automatically, with install hints for every missing or unusable candidate; servers that load the workspace first are asked only once they are ready (#23, #43, #98, #101).
- Local history: file versions independent of Git under `.idecraft/history`, with labels, undoable restore and pruning after 30 days; machine-local state in `.idecraft/` is kept out of Git by a generated `.gitignore` (#45, #80).
- MCP server: `idecraft mcp <dir>` serves workspace tools over stdio, starting with `workspace_info`, `list_files`, `read_file`, `detect_language` and `split_sql_statements` (#1).
- Database connections: connection profiles for PostgreSQL, MySQL and SQLite in `.idecraft/connections.toml`, with passwords only in the OS credential store; MCP tool `list_connections` (#6, #7).
- Database sessions: PostgreSQL, MySQL and SQLite drivers run SQL scripts with one result per statement, error positions and read-only sessions, and TLS modes from disable to verify-full without silent downgrade (#9, #10, #11, #16).
- Database access for agents: MCP tool `run_sql` classifies every statement and runs it only with the connection's explicit AI permissions (read-schema, read-data, modify-data, modify-schema; read-only by default) (#12).
- Database schema tools: introspection of tables, columns, keys and indexes, schema-aware SQL completion and SQL inspections (unknown tables and columns, UPDATE/DELETE without WHERE); MCP tools `list_tables`, `describe_table`, `complete_sql` and `inspect_sql` (#13, #14, #15).
- Database data editing and export: preview and apply cell updates, inserts and deletes in one transaction with conflict detection, and export as CSV, TSV, JSON, Markdown or SQL `INSERT`s; MCP tools `edit_table_data` and `export_data` (#17, #21).
- Database schema changes: compare two schemas and generate migration DDL with data-loss flags, rename tables and columns across SQL references, query plans with hints for all three databases, and ER diagrams as Mermaid or Graphviz DOT; MCP tools `compare_schemas`, `generate_ddl`, `rename_sql_object`, `explain_sql` and `er_diagram` (#18, #19, #20, #22).
- Git operations: status, history, diffs, blame, branches, commit of selected files, branch creation and switching, merge with in-memory conflict detection, a three-way merge model, and remotes with fetch, pull and push; MCP tools `git_status`, `git_log`, `git_diff`, `git_show`, `git_blame`, `git_branches`, `git_commit`, `git_create_branch`, `git_switch_branch`, `git_merge`, `merge_three_way`, `git_remotes`, `git_fetch`, `git_pull` and `git_push`, with dry runs by default for changing operations (#32, #33, #34, #35, #36, #37, #59, #97, #102).
- Code insight for agents: language server diagnostics, hover, definitions, references, completion, symbols, signature help, rename, code actions and formatting; MCP tools `file_diagnostics`, `hover_symbol`, `find_symbol_locations`, `complete_code`, `document_symbols`, `signature_help`, `rename_symbol`, `code_actions`, `apply_code_action`, `format_file` and `language_servers` (#23, #24, #41, #42, #43, #44, #91, #93).
- Editor tools for agents: MCP tools `preview_multi_caret_edit`, `editor_action`, `editor_keystrokes`, `highlight_file`, `folding_ranges`, `keymap_lookup`, `search_everywhere`, `search_in_files`, `replace_in_files_preview`, `file_changes`, `local_history` and `restore_local_revision`, none of which write files unasked (#25, #26, #27, #28, #29, #30, #31, #45, #61, #64).
- Debugger: Debug Adapter Protocol client for lldb-dap with breakpoints, conditional breakpoints, hit counts, logpoints, stepping, stack, variables and evaluation, reporting breakpoints that do not bind and accepting source maps; MCP tools `debug_adapters`, `debug_start`, `debug_resume`, `debug_evaluate`, `debug_variables` and `debug_stop` (#40, #47, #56, #60).
- Run configurations in `.idecraft/run.toml` with before-launch chains and timeouts, test reports from JUnit XML, TAP and cargo test output, and `.http` request files; MCP tools `run_configurations`, `parse_test_report`, `http_requests` and `terminal_render` (#38, #46, #48, #49).
- Agent permissions: agents may run programs, send HTTP requests, debug and use Git remotes only with a per-workspace grant stored outside the project; every real action is logged in `.idecraft/agent-log.jsonl`; MCP tools `run_configuration`, `run_command`, `send_http_request` and `agent_permissions` (#55, #56, #59).
- Project model: reads Cargo, npm, Python, Maven, Gradle and Go build files, including Maven parents, Gradle version catalogs and resolved versions from lock files, plus the reference IDE's `.idea` project files read-only; MCP tools `project_model` and `idea_project` (#50, #51, #62).
- Runtime detection: Python interpreters and virtual environments, Node.js runtimes and package managers, and JDKs are found without starting them and checked against the project's declared versions; MCP tools `python_environments`, `node_environment` and `java_environment` (#52, #53, #54).

### Changed
- Project name: rust-ide-lab is now IDECraft, with a brand identity (symbol, avatar, social preview), design system and a new README (#2).
- Rename to idecraft: the binary is now `idecraft`, crates are `idecraft-*`, workspace settings live in `.idecraft/` instead of `.ridelab/`, and the MCP server identifies as `idecraft` with the title IDECraft (#4).

### Fixed
- Keymaps: ⌘C, ⌘V, ⌘Z and other shortcuts the macOS keymap inherits from the default keymap now resolve (#64).
- Language features: Rust files get hover, ⌘B and the other language features once rust-analyzer has loaded the workspace, instead of empty answers (#98).
- Reformat Code and other language server edits on open files no longer fail with "the file changed since the preview" (#86).
- Context actions: ⌥↩ at the start of a line offers fixes for the problems on that line (#94).
- Local history: saves are recorded when the workspace is reached through a symbolic link (#99).

## IDECraft v0.1.0 — 2026-10-30

Stage: pre-alpha

### Added
- Workspace: `ridelab open <directory>` opens a folder without a window, lists the project files and loads the workspace settings (`81d6c6f9`).
- Layered settings: defaults, user and workspace, the most specific wins (`81d6c6f9`).
- Text buffer library with Unicode-safe editing and grouped undo/redo (`81d6c6f9`).
- Language detection by file name for 14 languages (`81d6c6f9`).
- SQL script splitting for PostgreSQL, MySQL and SQLite (`81d6c6f9`).
