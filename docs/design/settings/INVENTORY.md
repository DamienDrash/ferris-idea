# Settings: inventory

What the Settings dialog holds, what a person would look for, and what the dialog's search finds.
This is the input for reviewers (roadmap item M25.1). It states facts only: no judgement, no
proposal.

Two states of the code appear here:

- **Read** (23 December 2026): `main` at `3c9f2c77e` together with the branches `m25-3-settings-close`
  (`806e0fc3a`) and `m25-3-overlays-close` (`99d6bb141`), which were about to land. Everything not
  marked "measured" comes from this state. Line numbers are its line numbers; paths are relative to
  `crates/`. `view` is `workbench/src/settings_view.rs`, `view/` the folder
  `workbench/src/settings_view/`, `model` is `workbench/src/settings_model.rs`, `ide_settings` is
  `core/src/ide_settings.rs`. Nothing was built or run for this state.
- **Measured** (21 December 2026, `main` at `9a2357dc8`): the search and the dialog of that day were
  run by an ignored macOS window test, `settings_inventory` (commit `5f46cb195`, not part of
  `main`). The test stopped before its end; see [Not measured](#not-measured). Since then the
  dialog's keys, its answer to a search without a hit and its ways out have changed. None of that
  was measured.

## Counts

| What | Number |
|---|---|
| Pages in the tree | 20, under 4 group headings; 5 pages stand without a group |
| Settings with one value | 75 |
| Lists and tables on the pages | 10 |
| Pages without a setting | 2 (Build Tools, Languages & Frameworks) |
| Pages with exactly one setting or list | 7 (Notifications, Trusted Locations, Keymap, Inspections, Natural Languages, Plugins, Terminal) |
| Most settings on one page | AI Assistant 19, Editor Tabs 16, General 12 |
| Settings that take effect at the next start only | 2 (Startup animation, Reopen the last project at start-up) |
| Settings that take effect for new terminals only | 1 (Shell path) |
| Settings found to have no effect | 0 by reading (see [Settings without effect](#settings-without-effect)) |
| Values in `settings.toml` that no control of the dialog sets directly | 7 |

The ten lists and tables are trusted locations, shortcuts, disabled intentions, indentation per
language (18), inspections (55), dictionaries (5), grammar per file type (32), writing
rules (5), plugins, and feature registries. The Theme list holds 19 themes (`ui/src/theme.rs:108`).

## How the dialog works

- Pages are listed in one tree with group headings; there are no sub-pages (model:57, model:281).
- It is opened as "Settings…" (action `ShowSettings`), by a page title in Find Action, and in the
  Welcome window from the gear menu (All Settings, Keymap, Plugins).
- A change applies and is saved at once. There is no OK, Apply or Cancel for the dialog. Two
  buttons stand in a page's header only when they have something to do: "Revert changes" returns the
  page to how it was when the dialog opened, "Restore defaults" sets it back to its defaults.
- Exceptions: the AI Assistant's text fields each have Apply and Revert; its section "Sessions and
  agents" is a draft with its own Apply and Revert (view/ai_sessions_section.rs); number fields, the
  shell path, protected branches and text values of Advanced Settings apply on Enter.
- A line above each page says where the page is stored (model:316).
- The search takes the typed text as **one** piece, ignoring case. A page stays if the piece occurs
  in its title, in a hand-written word list, or in one of its known labels (model:360). Exceptions:
  Inspections matches each word separately. Keymap is listed only when an action's id, title or
  shortcut matches; a text that is part of its title or word list shows every action (model:563).
- After each letter the dialog moves to the first page left that is not Keymap, else to Keymap if an
  action matches (view, `after_query`).
- When nothing matches, the page reads "No setting matches “…”", with up to three similar words,
  "Clear Search" and, with a project open, "Search Actions for “…”". The page list then shows all
  pages (view/search_miss.rs).
- The labels the search knows are kept in a list beside the pages (model:163). The word lists
  (model:107) and labels are English.
- Find Action lists the pages by title only, not the settings on them (workbench_view.rs:8173).

### Keys

- Tab and Shift+Tab move between the search, the page list, the rows of the page (when it has rows),
  the header buttons and the close button; they do not change the page (view/key_zones.rs).
- In the search, Enter or ↓ gives the keys to the first row that matches and does not press it.
  Other keys of the search do not reach a row.
- In the page list ↑/↓ change the page; Enter or → gives the keys to the page.
- On a page ↑/↓ choose a row; Space or Enter switches or opens it. The part that has the keys has an
  outline.

### Ways out of the dialog

| Way | What happens | Source |
|---|---|---|
| Close button in the title row (28 × 28 px) | closes | view/close_button.rs |
| Escape | closes, but first ends what is open inside: the sign-in sheet, a plugin under review, the recording of a shortcut, a text field, an open list, the question before removing a key; with text in the search it clears the text; on the Keymap list, or on a row while the search holds text, it goes back to the search | view, `on_key` |
| Click or wheel beside the dialog | nothing; the dialog stays | workbench/src/modal_layer.rs |
| "Search Actions for “…”" after a miss | closes and opens Find Action with the text | workbench_view.rs:8578 ff. |
| "Find Agents on This Computer…", "Edit Agent Configuration" | closes and opens the chat's search for agents, or the file | workbench_view.rs:8578 ff. |
| A sign-in that runs in the Terminal | closes and opens a terminal | workbench_view.rs:8578 ff. |
| Connecting the Claude agent | a sheet opens over Settings, which stays | workbench_view.rs:8578 ff. |
| Quit, close the project | work while the dialog is open | workbench/src/workbench_dialogs.rs:90 |

Keys pressed while the focus is outside the dialog are given back to it. Actions of the window below
are refused while it is open; window actions, the editor font size, Compact mode and the emergency
stops still run (workbench_dialogs.rs:90). In the Welcome window a sign-in that needs a terminal
shows a note instead (welcome_view.rs).

## Pages and settings

Scope: every page belongs to the application and is stored in `settings.toml` in the user's settings
folder, except where the table says otherwise. "Help" is a sentence beside the setting; a line at
the foot of the page that explains only keys is not counted. "Effect" is empty when the setting
applies at once.

### 1. Appearance & Behavior › Appearance

| Setting | Control | Default | Help | Effect | Source |
|---|---|---|---|---|---|
| Theme | list, one of several | the Ferris IDEA theme | no | | view:4298 |
| Editor color scheme | stepped choice (6) | Same as theme | yes | | view/general_pages.rs:86 |
| Sync with OS | switch | off | yes | | view:4298 |
| Compact mode | switch | off | yes | | view:4298 |
| Startup animation | switch | on | yes | next start (`app/src/workbench.rs:125`) | view:4298 |
| Language | stepped choice | System | yes | | view/language_row.rs:21 |

This is the only page whose labels are translated (`i18n/locales/*/settings.ftl`).

### 2. Appearance & Behavior › System Settings

| Setting | Control | Default | Help | Effect | Source |
|---|---|---|---|---|---|
| Confirm before quitting | switch | off | yes | | view/general_pages.rs:42 |
| Reopen the last project at start-up | switch | on | yes | next start (`app/src/workbench.rs:120`) | view/general_pages.rs:53 |
| Save files when the window loses the focus | switch | off | yes | | view/general_pages.rs:58 |

### 3. Appearance & Behavior › Notifications

| Setting | Control | Default | Help | Effect | Source |
|---|---|---|---|---|---|
| Keep informational notes in the Notifications tool window | switch | on | yes | | view/general_pages.rs:320 |

### 4. Appearance & Behavior › Trusted Locations

A list of trusted projects and folders, empty at first, stored in `trusted-projects.toml`. Delete
removes the selected one. The page has no control to add one; a project is trusted from the question
shown when it is opened (view:4036).

### 5. Keymap (no group)

All actions with their shortcuts, stored in `keymaps/FerrisIDEA.toml`. Enter records a shortcut,
Delete removes one, Shift+Delete restores the default (view:4374). Shortcuts that macOS takes for
itself carry a note (model:524).

### 6. Editor › General

| Setting | Control | Default | Help | Effect | Source |
|---|---|---|---|---|---|
| Remove trailing spaces on save (not on the caret line) | switch | off | no | | view:3375 |
| Ensure every saved file ends with a line break | switch | off | no | | view:3454 |
| Semantic highlighting from the language server | switch | on | no | | view:3383 |
| Show parameter name hints | switch | on | no | | view:3386 |
| Show usages of declarations | switch | on | no | | view:3387 |
| Show usages above the declaration (else at the line end) | switch | off | no | | view:3389 |
| Show code author | switch | on | no | | view:3392 |
| Highlight usages of the symbol at the caret | switch | on | no | | view:3395 |
| Fold one-line methods when a file opens | switch | on | no | files opened later | view:3399 |
| Fold the imports of Java and Kotlin files when a file opens | switch | on | no | files opened later | view:3404 |
| Show configuration values in place of ${…} placeholders | switch | on | no | | view:3409 |
| Show code folding arrows: on hover / always | switch whose label changes | on hover | no | | view:3370 |
| Disabled Intentions | list, shown only when it has entries | empty | footer | | view:3454 |

Headings on the page: On Save, Code Insight, Code Folding.

### 7. Editor › Font

| Setting | Control | Default | Help | Effect | Source |
|---|---|---|---|---|---|
| Font | list of installed families | JetBrains Mono | no | | view:3476 |
| Size | number field with − and + (8–40, no unit shown) | 13 | no | | view:3570 |
| Line spacing | number field with − and + (1.0–2.0) | 1.2 | no | | view:3577 |
| Enable ligatures | switch | off | no | | view:3588 |

The page also has an editable preview text, which is not a setting.

### 8. Editor › Editor Tabs

All rows come from model:1135 and are drawn at view:3321. None has a help sentence. Defaults:
ide_settings:307.

| Setting | Control | Default | Effect |
|---|---|---|---|
| Tab placement | stepped choice (Top, None) | Top | |
| Tabs that do not fit | stepped choice (3) | One row, scrolling | |
| Pinned tabs in a separate row | switch | off | |
| Show file icon | switch | on | |
| Show file extension | switch | on | |
| Show the folder for equal names | switch | on | |
| Mark modified tabs with * | switch | on | |
| Show the full path on hover | switch | on | |
| Close button position | stepped choice (3) | Right | |
| Close button on | stepped choice (2) | Active and hovered tab | |
| Sort tabs alphabetically | switch | off | |
| Open new tabs at the end | switch | off | |
| Preview tab (single click in the project tree) | switch | off | |
| Tab limit | stepped number (1–100) | 30 | |
| When the limit is reached | stepped choice (2) | Close unchanged | |
| When the active tab closes, activate | stepped choice (3) | Most recently opened | |

### 9. Editor › Code Style

| Setting | Control | Default | Help | Effect | Source |
|---|---|---|---|---|---|
| Hard wrap at | number, changed by Left and Right only (40–400 columns) | 120 | "Left/Right" | | view:3882 |
| Show the right margin in the editor | switch | on | no | | view:3889 |
| Indentation, one row for each of 18 languages | keys only: Left and Right the width, Space or Enter tabs or spaces | 4 spaces; Go tabs; JSON, YAML, Ruby, SCSS, Less 2 spaces | footer | | view:3898 |

A project's `.editorconfig` comes before this page.

### 10. Editor › Inspections

Scope: **project** (`.idea/inspectionProfiles/Project_Default.xml`, shared with the project's
files). One row per inspection with a switch, a severity (Error, Warning, Weak Warning, No
highlighting) and Reset; a description beside the list (view:3622).

### 11. Editor › Natural Languages

One row per dictionary with a switch (view:3828). English (United States) and English (United
Kingdom) are built in; the others are downloaded when switched on.

### 12. Editor › Grammar and Style

Rows from model:454, drawn at view:3758:

- Commit messages: switch, on.
- Per file type four switches: Checked (on), Comments (on), Documentation (on), String literals
  (off).
- The writing rules. Scope: **project**; they are kept in the inspection profile and need an open
  project, while the rows above belong to the application.

### 13. Plugins (no group)

A list of installed plugins with switch, permissions, network grants and removal, and the button
"Install Plugin from Disk…" (view:4465). Stored in the plugins folder.

### 14. Version Control (no group)

| Setting | Control | Default | Help | Effect | Source |
|---|---|---|---|---|---|
| Update method | row switched by Enter or a click (Merge, Rebase) | Merge | "Enter switches" | | view:3936 |
| Allow force push (with lease) | switch | on | no | | view:3951 |
| Protected branches | text field | `master, main` | yes | | view:3966 |
| Allow a classical SSH key exchange for Azure DevOps | switch | on | yes | | view:3989 |
| Allow a ProxyCommand from the SSH configuration | switch | off | yes, a warning when on | | view:4003 |

### 15. Build, Execution, Deployment › Build Tools

No setting. Lines of text: JDKs found, which one is used and why, Maven and Gradle (view:3065).

### 16. Build, Execution, Deployment › Dev Containers

Scope: the two switches hold for the **open project** but are stored in the user's settings folder
(`devcontainer-hardening.json`); the registries hold for the application
(`devcontainer-features.json`).

| Setting | Control | Default | Help | Source |
|---|---|---|---|---|
| Debugger: add SYS_PTRACE for this project | switch | off | yes | view/devcontainers_page.rs:163 |
| sudo: leave out no-new-privileges for this project | switch | off | yes | view/devcontainers_page.rs:176 |
| Feature registries | list, field and Add | empty | yes | view/devcontainers_page.rs:186 |

### 17. Languages & Frameworks (no group)

No setting. One line per language: the server in use, "built in", or how to install one (view:3132).

### 18. Tools › Terminal

| Setting | Control | Default | Help | Effect | Source |
|---|---|---|---|---|---|
| Shell path | text field | empty, which means `$SHELL` | yes | new terminals (`workbench/src/terminal_view.rs:229`) | view:4273 |

### 19. Tools › AI Assistant

| Section | Setting | Control | Default | Help | Source |
|---|---|---|---|---|---|
| — | Use AI features | switch | off | yes | view:4173 |
| Claude | Connect with | two segments (My Claude plan, Anthropic API key), with a confirmation at the first change | Anthropic API key | status line | view/claude_plan_section.rs:264 |
| Chat | Chat uses | drop-down list | not set up | per entry | view/chat_uses_section.rs:326 |
| Chat | Model | text field with Apply | empty | no | view:4905 |
| OpenAI-compatible API ¹ | Service | drop-down list (OpenAI, Google, Local (Ollama), Other URL) | not set up | no | view/chat_uses_section.rs:506 |
| OpenAI-compatible API ¹ | Endpoint | text field with Apply | empty | no | view:4904 |
| OpenAI-compatible API ¹ | API key | masked field, kept in the keychain | none | billing note | view:4906 |
| Inline completion | Suggest code at the caret | switch | off | "Tab accepts" | view:4206 |
| Inline completion | Request style | two segments (Chat, Fill in the middle) | Chat | yes | view:4153 |
| Inline completion | Completion uses | drop-down list (3) | Same as chat | note | view/completion_uses_section.rs:133 |
| Inline completion | Completion model | text field with Apply | empty | note | view:4907 |
| Inline completion | Completion endpoint ¹ | text field with Apply | empty | note | view:4908 |
| Sessions and agents | Notify when a session needs me | switch, draft | on | no | view/ai_sessions_section.rs:164 |
| Sessions and agents | Notify when a turn ends | switch, draft | off | no | view/ai_sessions_section.rs:174 |
| Sessions and agents | Approve with the keyboard | three segments, draft | Pointer only | yes | view/ai_sessions_section.rs:189 |
| Sessions and agents | Show No sign of life after | − and +, draft (15–600 s) | 30 s | no | view/ai_sessions_section.rs:216 |
| Automation | Serve MCP to local agents over HTTP | switch | off | yes | view:4225 |
| Automation | Allow agents and scripts to operate the window | switch | off | yes | view:4238 |
| Automation | Terminal lines to attach | number, changed by Left and Right only, steps of 50 | 200 | yes | view:4249 |

¹ Shown only while the choice above needs it.

The section "Agents" has no setting: it lists the agents and their limits as text and has the
buttons "Find Agents on This Computer…" and "Edit Agent Configuration", which opens a file
(view/agents_section.rs:193).

### 20. Advanced Settings (no group)

Each row shows label, key, value, default and a sentence (`core/src/advanced_settings.rs`). The page
has a search field of its own and "Show modified only".

| Setting | Key | Control | Default |
|---|---|---|---|
| Compact middle packages in the project tree | `project_view.compact_middle_packages` | switch | on |
| Largest chat attachment | `ai.attachment_chars` | number (1000–200000 characters) | 24000 |
| Address for database problem reports | `database.report_url` | text | empty |

## Settings without effect

Read: none found. Three settings had no effect on 21 December; each has a reader now:

- **Preview tab (single click in the project tree)**, off by default
  (workbench_view.rs, `preview_from_tree`).
- **Notify when a session needs me** and **Notify when a turn ends**
  (workbench/src/ai_chat_view/needs_you.rs:123).

That a setting has a reader was read in the code; its effect was not tried.

## Settings outside the dialog

### In `settings.toml` without a control of their own

| Key | Default | Where it is changed |
|---|---|---|
| `appearance.ide_zoom` | 100 % (50–200) | View › Appearance › Zoom IDE |
| `appearance.dark_theme`, `appearance.light_theme` | Ferris IDEA Dark, Ferris IDEA Light | by choosing a theme while Sync with OS is on; the page shows both names |
| `ai.claude_program` | empty | the file |
| `ai.claude_plan_max_sessions` | 0, which means 2 | the file |
| `ai.claude_plan_mode` | chat | the file |
| `code_style.indents.<language>.tab` | as the indent | the file; the page keeps it equal to the indent |

`ai.claude_plan_confirmed` is also in the file; it records an answer and is not counted.

### Other files in the settings folder

| File | Holds | A way in the window |
|---|---|---|
| `agent-permissions.toml` | the 21 rights agents can have per workspace, and their database rights per connection (`core/src/permissions.rs:20`) | none in Settings; a question at the first refused call of an agent connected over HTTP has "Always for This Workspace" |
| `agent-host.toml` | the agents, their limits and budgets | "Edit Agent Configuration" opens the file |
| `agent-schedule.toml` | scheduled agents | none found; MCP tools of the scheduler write it |
| `agent-watch.toml` | the watchdog for agents | none found; an MCP tool writes it |
| `merge-queue.toml` | the opt-in of the merge queue | none found |
| `providers.toml`, `claude-agent-token.toml` | AI providers and their assignment | AI Assistant, in part |
| `cockpit.toml` | what the Cockpit shows | Cockpit window, Customize (workbench/src/workbench_cockpit.rs:99) |
| `memory.toml` | what agents remember | Memory window: entries can be changed and removed (workbench/src/memory_model.rs:228) |
| `ticket-boards.toml` | ticket board settings | Tickets window (workbench/src/workbench_tickets.rs:190) |
| `tickets.toml`, `trackers.toml`, `team.toml` | ticket store, outside trackers, the ticket team | none found; `trackers.toml` and `team.toml` belong to MCP tools |
| `hybrid-mode.json` | hybrid mode | Change Sets window |
| `window-layouts.json` | tool window layouts | Window › Layouts |

### In the project

| File | Holds | Where it is changed |
|---|---|---|
| `.ferris-idea/connections.toml`, `stores.toml` | database connections with their options | the connection dialog (General, SSH/SSL, Options) |
| `.ferris-idea/run.toml` | run configurations | Run › Edit Configurations… |
| `.ferris-idea/python.toml` | Python interpreter | Tools › Python › Select Interpreter… |
| `.ferris-idea/sql-files.toml` | data source and dialect of a SQL file | Tools › Database › Choose Data Source |
| `.ferris-idea/highlighting.json` | highlighting level per file | the editor |
| `.ferris-idea/file-types.toml`, `grammar-ignore.toml`, `entry-points.toml` | file types, ignored words and rules, entry points | file menu and ⌥↩ menu |
| `.ferris-idea/check-gates.toml` | checks before agent work is taken over | none found; the file, and an MCP tool reads it |
| `.ferris-idea/settings.toml` | project settings for `ferris-idea open` | the file; the window does not read it (SPEC-0002 v2 behaviour 7) |
| `.editorconfig` | indentation, margin, save actions | the file |
| `http-client.env.json`, `http-client.private.env.json` | HTTP client environments | the file |

"None found" means: no code in the window program (`workbench/src`, `app/src`) that writes the file.

`~/.ssh/config` supplies hosts; hosts of one's own are added in the Remote Host window.

### Over MCP

`ide_settings` reads all settings; `set_ide_settings` changes them with a preview first;
`ai_settings_sessions` holds the section "Sessions and agents"; `set_shortcut` changes the keymap.
Agents cannot switch on MCP over HTTP, operating the window, or the AI endpoint and key
(`mcp/src/settings_tools.rs`). No setting was found that exists over MCP alone.

## Fifteen tasks

Steps are read from the source, not walked, counted from the open window; opening Settings is one
step. The words are guesses of what a person types. The two columns of words were **measured on 21
December at `9a2357dc8`**. "→ Keymap" meant then: no page was found and Keymap was shown, mostly
with an empty list. By reading, the words match the same pages today, except that such a case now
shows either the "No setting matches" page or Keymap with matching actions; which of the two was not
determined per word.

| # | Task | Shortest path | Typed words that show the right page at once | Typed words that do not |
|---|---|---|---|---|
| 1 | Larger editor font | Settings, Font, change Size: 3 steps | `font size`, `zoom` | `bigger font` → Keymap, `text size` → Keymap |
| 2 | Change a shortcut | Settings, Keymap, type the action's name, Enter (to the list), Enter (record), press the keys: 6 steps | `shortcut`, `keyboard shortcuts`, `hotkey`, `key binding` | — |
| 3 | Choose the AI provider | Settings, AI Assistant, Use AI features on, open Chat uses, choose: 5 steps; an API also needs Service, Model and API key | `claude` | `ai provider` → Keymap, `provider` → Keymap, `gemini` → Keymap, `codex` → Keymap |
| 4 | Add a database driver option | Not in Settings. Database window, +, page Options of the connection dialog, Save; it has a startup script, time limits and schemas, and shows the driver as text | — | `database` → Advanced Settings, `driver` → Keymap, `jdbc` → Keymap, `data source` → Keymap |
| 5 | Switch the theme | Settings, Appearance (the page shown first), choose: 2 to 3 steps; also gear button, Theme… | `theme`, `dark` | `dark mode` → Keymap, `colors` → Keymap |
| 6 | Set up a remote host | Not in Settings. Tools, Remote Host, Add Host…, fill in five fields | — | `remote` → Keymap, `remote host` → Keymap, `ssh` → Version Control, `server` → General |
| 7 | Allow an agent more | No control in Settings. Edit `agent-permissions.toml`, or answer "Always for This Workspace" when an agent connected over HTTP is refused | — | `permission` → Keymap, `agent permissions` → Keymap, `agent` → AI Assistant, `allow` → Version Control, `mcp` → AI Assistant |
| 8 | Format on save | No such setting. The nearest are the two On Save switches of the General page | — | `format on save` → Keymap, `on save` → General, `format` → Notifications, `reformat` → Keymap |
| 9 | Choose the JDK of the project | No control. Build Tools shows which JDK is used and why | — | `jdk` → Build Tools, `java version` → Keymap, `sdk` → Build Tools, `java home` → Keymap |
| 10 | Use another shell in the terminal | Settings, Terminal, type the path, Enter, open a new terminal: 5 steps | `shell`, `zsh`, `terminal` | `default shell` → Keymap |
| 11 | Turn AI suggestions at the caret on | Settings, AI Assistant, Use AI features on, Suggest code at the caret on: 4 steps when a provider is set up | `completion` | `autocomplete` → Keymap, `ai completion` → Keymap, `suggestions` → Keymap, `copilot` → Keymap |
| 12 | Tabs or spaces, and how wide | Settings, Code Style, select the language, Space or Left/Right: 4 steps | `indent` | `tab size` → Keymap, `tabs or spaces` → Keymap, `tab width` → Keymap |
| 13 | Wrap long lines | No setting for wrapping on screen was found. Hard wrap at sets the margin; the user guide says lines are not wrapped | — | `wrap` → Code Style, `word wrap` → Keymap, `soft wrap` → Keymap, `line length` → Keymap |
| 14 | Silence a warning | Settings, Inspections, select, switch off: 4 steps; needs an open project | `warning`, `unused` | `warnings` → Keymap, `disable inspection` → Keymap |
| 15 | Change the language of the interface | Settings, Appearance, Language: 3 steps | not measured in the dialog | `language` (measured with the search function): the pages left are General, Inspections, Natural Languages and Languages & Frameworks, not Appearance |

The keymap has about 622 actions: the union of the action ids of the two bundled keymap files, of
those the product adds and of `UNBOUND_ACTIONS` (computed from the files, not read from the running
program; actions of plugins not counted).

Measured on 21 December: 59 words of 14 tasks. 16 of the 34 words for the tasks that have a page led to
that page. For 32 of the 59 words the dialog of that day showed the Keymap page with an empty list,
which is what it did when nothing was found. That included all four words of task 2: Keymap is the
right page there, but no action's name contains the word. By reading, `shortcut` and `key binding`
now list every action, since they are part of the page's word list; `keyboard shortcuts` and
`hotkey` are not.

Why some words landed elsewhere: `format` occurs in "in**format**ional notes" (Notifications),
`server` in "Semantic highlighting from the language server" (General), `database` in "Address for
database problem reports" (Advanced Settings), `ssh` in Version Control's word list and labels.

### Labels on the pages that the search does not find (measured on 21 December)

Each was typed whole. "Nothing" means the Keymap page alone was left, which today is the "No setting
matches" page unless an action matches. The lists of known labels are unchanged since (read).

| Page | Label | Pages left |
|---|---|---|
| Appearance | Language | General, Inspections, Natural Languages, Languages & Frameworks |
| General | Highlight usages of the symbol at the caret | nothing |
| General | Show code folding arrows | nothing |
| General | Disabled Intentions | nothing |
| Font | Preview | Editor Tabs |
| AI Assistant | Completion model | nothing |
| AI Assistant | Completion endpoint | nothing |
| AI Assistant | Fill in the middle | nothing |
| AI Assistant | Codex | nothing |
| AI Assistant | Gemini CLI | nothing |
| AI Assistant | Sessions and agents | nothing |
| AI Assistant | Notify when a session needs me | nothing |
| AI Assistant | Notify when a turn ends | nothing |
| AI Assistant | Approve with the keyboard | nothing |
| AI Assistant | Show No sign of life after | nothing |
| Grammar and Style | Checked; 30 of 32 file types | nothing or another page |
| Natural Languages | all 5 dictionaries, such as English (United States) | nothing |

All labels in the model's own list were found.

### Not measured

- The run of 21 December stopped at task 15: after `disable inspection` had been typed and deleted,
  the dialog did not hold `language` alone. The cause is not known. The dialog's handling of keys has
  been rewritten since; the test was not run again.
- So there is no measured result for: task 15 in the dialog, 26 further search words, and the number
  of selectable rows on System Settings (by reading it is now 3, as many as are drawn).
- Nothing of the state read on 23 December was measured: the search's miss page, the keys, the close
  button, the ways out, the three settings that have a reader now.
- No task was walked in the window, and no steps were counted by hand. Nothing here says anything
  about a screen reader, contrast or how the pages look.

## Observed facts

Read, unless marked as measured. In no order of weight.

- The search needs the words in the order of the label: `font size` finds the page, `text size` and
  `bigger font` find nothing (measured).
- `warning` finds Inspections, `warnings` finds nothing (today the miss page offers similar words); `dark` finds Appearance, `dark mode` does not
  (measured).
- Notifications and Terminal hold one setting each; Build Tools and Languages & Frameworks none; AI
  Assistant 19 in seven sections, from the chat's provider to serving MCP and operating the window.
- The page titled General is in the group Editor; the title does not name the editor.
- "Hard wrap at" sets the line drawn as "right margin" by the row under it.
- Size on the Font page has no unit shown; Hard wrap at says columns, No sign of life says s.
- Hard wrap at, Indentation and Terminal lines to attach change by keys only.
- Most pages apply at once; AI Assistant has Apply per field and a draft section on the same page.
- Terms without an explanation on the page: LSP server behind "language server", "with lease", MCP,
  Fill in the middle, compact middle packages, ligatures. Explained in part: SYS_PTRACE,
  no-new-privileges, ProxyCommand.
- Notices are set in two places: Notifications, and AI Assistant › Sessions and agents.
- The size of the whole interface is in the View menu, the size of the editor font in Settings; typing
  `zoom` shows the Font page (measured).
- The 21 agent rights have no row in the dialog.
- Inspections and the writing rules are stored in the project, most other settings in the user's
  folder; Grammar and Style holds both kinds on one page.
- Labels of the Appearance page are translated, those of the other pages are not.
