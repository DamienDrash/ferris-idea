# Settings: findings

Five reviews of the Settings dialog, made apart from each other: information structure, operation
(mouse alone, keyboard alone), accessibility, texts, and a developer's daily work. This list joins
them. It is read with the [inventory](INVENTORY.md). It holds findings, no designs.

- **State:** commit `99d6bb141`. Evidence lines are its lines, relative to `crates/`. `view` is
  `workbench/src/settings_view.rs`, `view/` the folder `workbench/src/settings_view/`, `model` is
  `workbench/src/settings_model.rs`.
- **Basis:** "read" is from the source; nothing was built, run or walked for this list. "Measured 21
  December" is the older dialog of that day. "Assumed" and "computed" say what was not seen.
- **Checked:** the evidence of every finding rated "blocks" was looked up again in the source. The
  evidence of the other findings is as the reviews gave it.
- **Marks:** *Repair now* is a fault. *Question for the drafts* is open for the redesign drafts.
  *With the screen-reader work* belongs to the toolkit change of ADR-0019.

## The fifteen tasks

Steps are those of the operation review, read from the source. Opening Settings is one step, typing a
word or value is one; repeated presses count once unless said.

| # | Task | Mouse alone | Steps | Keyboard alone | Steps |
|---|---|---|---|---|---|
| 1 | Larger editor font | yes | 3 | yes | 5 |
| 2 | Change a shortcut | **no** | — | yes | 5 to add, 6 to replace |
| 3 | Choose the AI provider | yes | 5 (an API needs more) | partly: not the Claude plan the first time | 8 |
| 4 | Database driver option | not in Settings | — | not in Settings; elsewhere needs a click | — |
| 5 | Switch the theme | yes | 2 | yes | 3 |
| 6 | Set up a remote host | not in Settings | — | not in Settings | — |
| 7 | Allow an agent more | no control | — | no control | — |
| 8 | Format on save | no such setting | — | no such setting | — |
| 9 | Choose the JDK | no control | — | no control | — |
| 10 | Another shell | partly: the path cannot be applied | — | yes | 5 |
| 11 | AI suggestions on | yes | 4 | yes | 4 (AI features already on) |
| 12 | Tabs or spaces, width | **no** | — | yes | 5, plus presses down the list |
| 13 | Wrap long lines | no such setting; margin: **no** | — | no such setting; margin: yes | 4 (margin) |
| 14 | Silence a warning | yes | 3 | yes | 4 to 5 |
| 15 | Interface language | yes | 3, clicking repeatedly | yes | 3, with up to 23 presses |

## Blocks

### 1. Agent rights cannot be seen, given or withdrawn in Settings

- Found by: structure, operation, texts, daily work (4)
- Place: AI Assistant, Agents and Automation (task 7)
- What happens: No row holds the 21 rights. "Allow agents and scripts to operate the window" names the right "ui" per project without saying where it is given. A lasting grant made with "Always for This Workspace" is shown and withdrawn nowhere in Settings.
- Whom it hurts: Anyone who wants to widen, check or take back what an agent may do.
- Severity: blocks
- Evidence: `view:4236-4245`; `mcp/src/window.rs:125` (read)
- Mark: **Question for the drafts**

### 2. The JDK is shown but cannot be chosen

- Found by: structure, operation, texts, daily work (4)
- Place: Build Tools (task 9)
- What happens: The page lists the JDKs with filled and empty circles and a "Chosen:" line, all plain text. It offers no choice and does not say what decides it (project files such as `.java-version` and `.sdkmanrc`, or `JAVA_HOME`).
- Whom it hurts: Java developers whose project got the wrong JDK.
- Severity: blocks
- Evidence: `view:3065-3100`, `view:4030`; `core/src/java.rs:278-290`, `:400` (read)
- Mark: **Question for the drafts**

### 3. Tasks that have no setting here, and no pointer elsewhere

- Found by: structure, operation, daily work (3)
- Place: Search; tasks 4, 6, 8, 13
- What happens: Remote hosts and database driver options live in other windows. Format on save and wrapping of long lines in the editor do not exist. `ssh` leads to Version Control, `database` to an address for problem reports, `wrap` to a margin.
- Whom it hurts: People who cannot tell "elsewhere" from "does not exist".
- Severity: blocks (operation: inside Settings; daily work: for 8 and 13) / slows or misleads (structure; daily work: for 4 and 6)
- Evidence: `model:143-145`, `model:360-377`; `core/src/advanced_settings.rs:125` (read; search words measured 21 December)
- Mark: **Question for the drafts**

### 4. "My Claude plan" cannot be confirmed by keyboard

- Found by: operation, accessibility (2)
- Place: AI Assistant, Connect with (task 3)
- What happens: Enter opens the question "Use my Claude plan / Keep the API key". Both answers take a click only. Enter again asks again; Escape closes Settings. "Claude — your plan" stays blocked until it is answered.
- Whom it hurts: Keyboard and switch users choosing the plan for the first time.
- Severity: blocks
- Evidence: `view/claude_plan_section.rs:69-80`, `:302-343`; `view:2386`; `view/chat_uses_section.rs:69-72` (read)
- Mark: **Repair now**

### 5. "Sessions and agents" is outside the keyboard order

- Found by: operation, accessibility (2)
- Place: AI Assistant
- What happens: The arrow keys skip both notices, "Approve with the keyboard", the seconds, Apply and Revert, and Tab has no stop there. The setting that permits approval by keyboard needs a pointer.
- Whom it hurts: People who do not use a mouse.
- Severity: blocks
- Evidence: `view/chat_uses_section.rs:192-208`; `view/key_zones.rs:142-153`; `view/ai_sessions_section.rs:167-177` (read)
- Mark: **Repair now**

### 6. Buttons and fields that only a click reaches

- Found by: operation, accessibility (2)
- Place: AI Assistant, Advanced Settings, Dev Containers
- What happens: No key reaches, inside the dialog: Install, Sign in, Connect, Check again, Find Agents, Edit Agent Configuration; the Advanced Settings search field and "Show modified only"; the registry field and Add.
- Whom it hurts: Keyboard users signing in, finding agents or allowing a registry.
- Severity: blocks (accessibility: for the filter only slows, since the main search filters too)
- Evidence: `view/claude_plan_section.rs:401-453`; `view/agents_section.rs:190-208`; `view/general_pages.rs:392-420`; `view/devcontainers_page.rs:221-262` (read)
- Mark: **Repair now**

### 7. Shortcuts cannot be changed by mouse

- Found by: operation (1)
- Place: Keymap, every row (task 2)
- What happens: A click only selects. Record, remove and restore exist as Enter, Delete and Shift+Delete; there is no button and no double-click.
- Whom it hurts: Mouse users.
- Severity: blocks
- Evidence: `view:4422-4432`, `view:4454-4463` (read)
- Mark: **Repair now**

### 8. Indentation, Hard wrap at and Terminal lines to attach cannot be changed by mouse

- Found by: operation (1)
- Place: Code Style, AI Assistant (tasks 12, 13)
- What happens: Hard wrap at has no click handler. The 18 language rows and Terminal lines to attach are only selected by a click.
- Whom it hurts: Mouse users setting tabs, width or margin.
- Severity: blocks
- Evidence: `view:3881-3884`, `view:3914-3919`, `view:4255-4258` (read)
- Mark: **Repair now**

### 9. Entries cannot be removed, and some plugin rights not changed, by mouse

- Found by: operation (1)
- Place: Trusted Locations, Dev Containers, Plugins, Natural Languages
- What happens: Removing needs Delete. Granting an installed plugin's permissions needs Space, revoking its network grants Shift+Delete. None has a button.
- Whom it hurts: Mouse users withdrawing trust or a right.
- Severity: blocks
- Evidence: `view:4074-4077`, `view:4587-4593`, `view:2861-2871`; `view/devcontainers_page.rs:215-218` (read)
- Mark: **Repair now**

### 10. A plugin's permissions cannot be granted one by one with keys

- Found by: accessibility (1)
- Place: Plugins, review before installing
- What happens: Space switches all requested permissions together; granting only one needs a click.
- Whom it hurts: Keyboard users, who grant everything or nothing.
- Severity: blocks
- Evidence: `view:2604`, `view:1930-1950` (read)
- Mark: **Repair now**

### 11. A change made elsewhere is overwritten

- Found by: daily work (1)
- Place: All pages stored in `settings.toml`
- What happens: The dialog keeps its own copy of the settings and saves the whole copy at the next change. A hand edit of the file, an agent's change or a change in a second project window can be undone without a word. An open window takes over only a few values (dictionaries, grammar scope, a theme chosen over MCP).
- Whom it hurts: Anyone who edits the file, uses an agent or has two projects open.
- Severity: blocks (file or agent) / slows or misleads (second window)
- Evidence: `view:559-575`; `workbench/src/appearance.rs:41-53`, `:248-282`; `workbench/src/workbench_spelling_watch.rs:17-31`; `mcp/src/settings_tools.rs:180` (read; not reproduced, the two-window case is inferred)
- Mark: **Repair now**

### 12. "Edit Agent Configuration" can close Settings and open nothing

- Found by: daily work (1)
- Place: AI Assistant, Agents
- What happens: When the file does not exist yet the dialog closes and only the status bar says so.
- Whom it hurts: Someone setting up agents for the first time.
- Severity: blocks
- Evidence: `workbench/src/workbench_view.rs:8684-8691` (read)
- Mark: **Repair now**

### 13. MCP over HTTP can look on while it is not running

- Found by: daily work (1)
- Place: AI Assistant, Automation
- What happens: If the server cannot start, the reason goes to the program's error output only. The switch stays on; the page shows neither state nor address.
- Whom it hurts: Someone connecting an outside agent who gets "connection refused".
- Severity: blocks (when the start fails)
- Evidence: `app/src/mcp_http.rs:489-502`; `view:4224-4232` (read)
- Mark: **Repair now**

### 14. No screen reader gets anything from the dialog

- Found by: accessibility (1)
- Place: Whole dialog, all tasks
- What happens: The operating system gets no names, roles, values or focus. The dialog's annotations are recorded only for the self-test and the UI driver.
- Whom it hurts: Blind people.
- Severity: blocks
- Evidence: `workbench/src/semantics.rs:51`, `:146`; ADR-0019 (read)
- Mark: **With the screen-reader work (ADR-0019)**

### 15. Many rows carry no annotation at all

- Found by: accessibility (1)
- Place: Themes, editor scheme, indentation, inspections, Editor Tabs, grammar, dictionaries, plugins and more
- What happens: These rows have no role, name or state, so the toolkit switch alone would leave them silent.
- Whom it hurts: Later screen reader users; UI automation today.
- Severity: blocks (once a screen reader is served)
- Evidence: `view:4298-4325`, `view:3640-3670`; `view/general_pages.rs:324-360` (read)
- Mark: **With the screen-reader work (ADR-0019)**

### 16. At 200 % zoom inspection details have almost no room

- Found by: accessibility (1)
- Place: Inspections (task 14)
- What happens: The list is fixed at 340 px. In a window 1440 px wide about 62 px remain for description, Severity and Reset; at the smallest dialog width none.
- Whom it hurts: People with low vision who enlarge the interface.
- Severity: blocks (reading; switching by key still works)
- Evidence: `view:3635-3642`; `model:727-742` (read; widths computed, clipping assumed)
- Mark: **Repair now**

### 17. Typed values cannot be applied by mouse

- Found by: operation (1)
- Place: Shell path, Protected branches, Size and Line spacing when typed, text values of Advanced Settings (task 10)
- What happens: Only Enter applies them; the AI fields have an Apply button.
- Whom it hurts: Mouse users who paste or type a value.
- Severity: blocks (Size and Line spacing still have − and +)
- Evidence: `view:2502`, `:2534`, `:2549`, `:2576`, `:4273-4287`; `view/general_pages.rs:523-542` (read)
- Mark: **Repair now**

### 18. A click on a dictionary replaces the others and may download

- Found by: operation (1)
- Place: Natural Languages
- What happens: A click means "use only this one". Using two together needs Space.
- Whom it hurts: Mouse users who want to add a language.
- Severity: slows or misleads (blocks using two by mouse)
- Evidence: `view:3862-3866`, `view:1463-1495`, `view:2871` (read)
- Mark: **Repair now**

## Slows or misleads

### 19. The search needs one exact piece of text

- Found by: structure, daily work (2)
- Place: Search (tasks 1, 3, 5, 7-12, 14)
- What happens: `tab size`, `text size`, `dark mode`, `ai provider`, `autocomplete`, `java version` and `soft wrap` match no page.
- Whom it hurts: People who do not know the label's wording.
- Severity: slows or misleads
- Evidence: `model:360-377` (read; 32 of 59 words found nothing, measured 21 December)
- Mark: **Question for the drafts**

### 20. Language is far down and, by mouse, one way only

- Found by: structure, operation (2)
- Place: Appearance, Language (task 15)
- What happens: It is the last row, below 19 themes. By keyboard it takes 23 presses from the first theme; a click only steps forward and each step switches all windows.
- Whom it hurts: Anyone changing the language.
- Severity: slows or misleads
- Evidence: `view:4299-4366`; `view/language_row.rs:14-18`, `:52-54` (read; whether it is out of sight is assumed)
- Mark: **Question for the drafts**

### 21. Typed text in Protected branches, Shell path and Size looks saved

- Found by: operation, daily work (2)
- Place: Version Control, Terminal, Font (task 10)
- What happens: Only Enter saves. Tab or Escape leaves the text standing or drops it without a "not applied" mark; closing drops it.
- Whom it hurts: Someone who adds a protected branch and believes it is protected.
- Severity: slows or misleads
- Evidence: `view:2545-2560`, `view:2573-2577`, `view:971`; `workbench/src/workbench_view.rs:8643-8651` (read)
- Mark: **Repair now**

### 22. Closing discards the AI Assistant's unapplied work

- Found by: operation, daily work (2)
- Place: AI Assistant (tasks 3, 11)
- What happens: "Sessions and agents" is a draft and text fields wait for Apply, while neighbouring rows act at once. Closing asks nothing.
- Whom it hurts: Someone who switches a notice on, closes, and waits for it.
- Severity: slows or misleads
- Evidence: `view/ai_sessions_section.rs:27-48`; `view:2860` (read)
- Mark: **Question for the drafts**

### 23. "Restore defaults" changes what the page does not show

- Found by: operation, daily work (2)
- Place: Appearance, AI Assistant (task 5)
- What happens: On Appearance it also resets the interface zoom and the language; on AI Assistant also values that only the file holds, the endpoint and the models. It asks nothing.
- Whom it hurts: Someone undoing one experiment.
- Severity: slows or misleads
- Evidence: `model:627`, `:665-669`; `view:659-675`; `core/src/ide_settings.rs:394-419` (read)
- Mark: **Question for the drafts**

### 24. "Change a shortcut" adds one

- Found by: operation, daily work (2)
- Place: Keymap (task 2)
- What happens: The old shortcut keeps working; Delete removes all of an action's shortcuts. A clash is saved at once; the note names the other action by its internal id. There is no other keymap to choose.
- Whom it hurts: Someone replacing a shortcut, or with habits from another editor.
- Severity: slows or misleads
- Evidence: `view:2397-2448`, `view:4456` (read)
- Mark: **Question for the drafts**

### 25. Answers appear at the foot of the longest page

- Found by: accessibility, texts (2)
- Place: AI Assistant (tasks 3, 11)
- What happens: Notes such as why a provider cannot be chosen are drawn after the last section. One says "Claude › Connect with, below" although that section stands above.
- Whom it hurts: Someone setting up a provider; users of magnification.
- Severity: slows or misleads
- Evidence: `view:4264`, `view:4182-4185`; `view/chat_uses_section.rs:48`, `:248-252` (read; "out of view" assumed)
- Mark: **Question for the drafts**

### 26. Grammar and spelling are split over two pages whose names do not separate them

- Found by: structure, texts (2)
- Place: Natural Languages, Grammar and Style
- What happens: `grammar` opens the spelling dictionaries first. Both pages open with a sentence about grammar.
- Whom it hurts: Writers switching checks.
- Severity: slows or misleads
- Evidence: `model:132-138`; `view:3817`, `:3837`, `:3868-3871` (read)
- Mark: **Question for the drafts**

### 27. The page header names a file instead of a plain scope

- Found by: texts, daily work (2)
- Place: All pages
- What happens: For example "IDE · settings.toml". No folder, nothing to open; the long Dev Containers line is likely cut.
- Whom it hurts: Someone asking what a change affects, or wanting the file.
- Severity: slows or misleads
- Evidence: `model:316-356`; `view/general_pages.rs:165-186` (read; the cut is assumed)
- Mark: **Question for the drafts**

### 28. Two pages only report

- Found by: structure, daily work (2)
- Place: Build Tools, Languages & Frameworks
- What happens: They look like other pages but hold no setting. A missing language server is a line of text with no button and no word on whether a restart is needed.
- Whom it hurts: Someone whose completion does not work.
- Severity: slows or misleads
- Evidence: `model:333-336`; `view:3065-3158` (read)
- Mark: **Question for the drafts**

### 29. Search then Enter lands on the wrong row, and the next key changes it

- Found by: operation (1)
- Place: Font, Code Style (tasks 1, 12)
- What happens: `font size` then Enter selects Font, so an arrow key switches the family; `indent` selects Hard wrap at. A change is saved at once.
- Whom it hurts: Keyboard users who search.
- Severity: slows or misleads
- Evidence: `view/key_zones.rs:262-292`; `view:1712-1737` (read)
- Mark: **Repair now**

### 30. Terminal: a typed path can go into the search

- Found by: operation (1)
- Place: Terminal (task 10)
- What happens: Entering the page from the list outlines the field without focusing it.
- Whom it hurts: Keyboard users.
- Severity: slows or misleads
- Evidence: `view:2723-2727` against `view/key_zones.rs:218-224` (read)
- Mark: **Repair now**

### 31. Size cannot be typed by keyboard

- Found by: operation (1)
- Place: Font (task 1)
- What happens: Enter on the row does nothing although the page says a field applies on Enter; 13 to 20 takes seven presses.
- Whom it hurts: Keyboard users.
- Severity: slows or misleads
- Evidence: `view:2339-2392`, `view:3618` (read)
- Mark: **Repair now**

### 32. A wrong number in Size vanishes without explanation

- Found by: operation (1)
- Place: Font (task 1)
- What happens: The old value returns; the message is set but the Font page does not draw it.
- Whom it hurts: Anyone typing a size.
- Severity: slows or misleads
- Evidence: `view:603-607`, `view:3557-3620` (read)
- Mark: **Repair now**

### 33. Recording a shortcut has no way out by mouse

- Found by: operation (1)
- Place: Keymap (task 2)
- What happens: Only Escape is named. A click in the search does not end recording, so the next key is saved.
- Whom it hurts: People who start recording by mistake.
- Severity: slows or misleads
- Evidence: `view:2357-2361`, `view:2610-2633`, `view:4771-4777` (read)
- Mark: **Repair now**

### 34. Removals happen at once, with no way back

- Found by: operation (1)
- Place: Keymap, Trusted Locations, Dev Containers
- What happens: One Backspace removes the entry or all shortcuts of an action; these pages have no "Revert changes".
- Whom it hurts: Anyone pressing Backspace on a row.
- Severity: slows or misleads
- Evidence: `view:1682-1703`, `view:2438-2449`; `view/devcontainers_page.rs:82-99` (read)
- Mark: **Question for the drafts**

### 35. Enter in one AI field applies all five

- Found by: operation (1)
- Place: AI Assistant (task 3)
- What happens: Half-typed values in other fields are saved too.
- Whom it hurts: Keyboard users filling in an API.
- Severity: slows or misleads
- Evidence: `view:2468-2470`, `view:753-797` (read)
- Mark: **Question for the drafts**

### 36. The language row promises a translated interface

- Found by: texts (1)
- Place: Appearance, Language (task 15)
- What happens: It reports "100 % translated", counting 72 messages; most page names and labels stay English.
- Whom it hurts: People who do not read English well.
- Severity: slows or misleads
- Evidence: `i18n/src/lib.rs`, `read_languages`; `view/general_pages.rs:188-194` (read)
- Mark: **Repair now**

### 37. A failed save is reported outside the dialog

- Found by: daily work (1)
- Place: All pages stored in `settings.toml`
- What happens: The row shows the new value; "Settings not saved" appears only in the status bar below.
- Whom it hurts: Someone with a read-only or synced settings folder.
- Severity: slows or misleads
- Evidence: `workbench/src/workbench_view.rs:8617-8626` (read)
- Mark: **Repair now**

### 38. `language` does not find the Language row

- Found by: structure (1)
- Place: Search (task 15)
- What happens: It opens Editor › General.
- Whom it hurts: Anyone who cannot read the current language well.
- Severity: slows or misleads
- Evidence: `model:109-111`, `model:165-171` (read; measured 21 December)
- Mark: **Question for the drafts**

### 39. Words open a page other than the expected one

- Found by: structure (1)
- Place: Search (tasks 8, 9)
- What happens: `format` opens Notifications ("informational"); `java` and `language server` open Editor › General.
- Whom it hurts: Developers setting up a language or formatting.
- Severity: slows or misleads
- Evidence: `model:146-190`; `view:2900` (read; `format` measured 21 December)
- Mark: **Question for the drafts**

### 40. AI Assistant holds four subjects

- Found by: structure (1)
- Place: AI Assistant (tasks 3, 7, 11)
- What happens: Provider and account, completion, agent sessions and outside access share one page of 19 settings.
- Whom it hurts: Anyone looking for one of them.
- Severity: slows or misleads
- Evidence: `view:4164-4263` (read)
- Mark: **Question for the drafts**

### 41. Choosing a provider starts below another provider's section

- Found by: structure (1)
- Place: AI Assistant (task 3)
- What happens: "Claude › Connect with" precedes "Chat uses", which decides whether Claude is used.
- Whom it hurts: Someone setting up another provider.
- Severity: slows or misleads
- Evidence: `view:4181-4199` (read)
- Mark: **Question for the drafts**

### 42. The sessions section is unknown to the search

- Found by: structure (1)
- Place: AI Assistant, Sessions and agents
- What happens: `notify` and `session` match no page; `notification` opens a page without these switches.
- Whom it hurts: Someone switching agent notices.
- Severity: slows or misleads
- Evidence: `model:155-157`, `model:208-232` (read; measured 21 December)
- Mark: **Question for the drafts**

### 43. Notices are on two pages without a pointer

- Found by: structure (1)
- Place: Notifications; AI Assistant
- What happens: Notifications holds one switch; agent notices are elsewhere.
- Whom it hurts: Someone quieting or enabling notices.
- Severity: slows or misleads
- Evidence: `model:177`; `view/ai_sessions_section.rs:164-177` (read)
- Mark: **Question for the drafts**

### 44. Saving is split over two pages

- Found by: structure (1)
- Place: System Settings; Editor › General
- What happens: When files are saved and what happens on saving do not name each other.
- Whom it hurts: Someone setting up saving.
- Severity: slows or misleads
- Evidence: `model:112-114`, `model:175-181` (read)
- Mark: **Question for the drafts**

### 45. Editor size and interface size are in different places

- Found by: structure (1)
- Place: Font; View menu (task 1)
- What happens: `zoom` opens Font; the interface zoom has no row.
- Whom it hurts: Someone who finds menus too small.
- Severity: slows or misleads
- Evidence: `model:123-125` (read)
- Mark: **Question for the drafts**

### 46. Limits for what the chat receives are split

- Found by: structure (1)
- Place: AI Assistant › Automation; Advanced Settings
- What happens: Terminal lines and the largest attachment are apart, neither under Chat.
- Whom it hurts: Someone whose attachment is cut short.
- Severity: slows or misleads
- Evidence: `view:4219-4262`; `core/src/advanced_settings.rs:104-106` (read)
- Mark: **Question for the drafts**

### 47. Scope is unclear on two mixed pages

- Found by: structure (1)
- Place: Dev Containers; Grammar and Style
- What happens: Neither is marked "project" in the page list, though writing rules change the shared project profile.
- Whom it hurts: Teams.
- Severity: slows or misleads
- Evidence: `model:321-332`; `view:3213-3214` (read)
- Mark: **Question for the drafts**

### 48. Find Action knows pages, not settings

- Found by: structure (1)
- Place: Find Action (tasks 1, 11, 12)
- What happens: A setting's label does not lead to its page.
- Whom it hurts: Keyboard users.
- Severity: slows or misleads
- Evidence: `workbench/src/workbench_view.rs:8169-8176` (read)
- Mark: **Question for the drafts**

### 49. `.editorconfig` overrides are not shown

- Found by: daily work (1)
- Place: General, Code Style (tasks 8, 12)
- What happens: The On Save switches do not mention it; Code Style does not say whether this project overrides its rows.
- Whom it hurts: People in team projects.
- Severity: slows or misleads
- Evidence: `core/src/editorconfig.rs:493-496`; `view:3375`, `view:3898-3925` (read)
- Mark: **Question for the drafts**

### 50. Git rules hold for every project

- Found by: daily work (1)
- Place: Version Control
- What happens: Update method, force push and protected branches have one value for all projects.
- Whom it hurts: Someone in teams with different rules.
- Severity: slows or misleads
- Evidence: `view:3936-3985`; `model:353` (read)
- Mark: **Question for the drafts**

### 51. Export and import of settings are not mentioned

- Found by: daily work (1)
- Place: Whole dialog
- What happens: Both exist in the File menu; no page names them.
- Whom it hurts: Someone setting up a second computer.
- Severity: slows
- Evidence: `ui/src/menus.rs:103-109` (read)
- Mark: **Question for the drafts**

### 52. "Hard wrap at" does not say what it does

- Found by: texts (1)
- Place: Code Style (tasks 12, 13)
- What happens: The next row calls the same line "the right margin"; nothing says lines are not wrapped on screen.
- Whom it hurts: Someone who wants long lines wrapped.
- Severity: slows or misleads
- Evidence: `view:3882-3889` (read)
- Mark: **Question for the drafts**

### 53. One subscription has several names

- Found by: texts (1)
- Place: AI Assistant (task 3)
- What happens: "My Claude plan", "Claude — your plan" and others, beside "Claude Code" and "Claude Agent".
- Whom it hurts: Someone matching one section to the next.
- Severity: slows or misleads
- Evidence: `view/claude_plan_section.rs:268`, `:324`; `view/chat_uses_section.rs:48` (read)
- Mark: **Question for the drafts**

### 54. Security exceptions are worded in specialist terms

- Found by: texts (1)
- Place: Version Control (ProxyCommand); Dev Containers
- What happens: Internal document numbers, "classical" hops, kernel option names and a double negative; a registry needs a "digest" the page does not explain.
- Whom it hurts: Someone deciding on an exception.
- Severity: slows or misleads
- Evidence: `view:4003-4022`; `view/devcontainers_page.rs:156-192` (read)
- Mark: **Question for the drafts**

### 55. AI and agent texts use protocol and internal words

- Found by: texts (1)
- Place: AI Assistant (tasks 7, 11)
- What happens: "Fill in the middle", "Serve MCP", "ACP agent", "conductor" and a dense paragraph on keyboard approval.
- Whom it hurts: Someone who wants suggestions, or to judge what an agent may do.
- Severity: slows or misleads
- Evidence: `view:4154-4158`, `:4225-4231`; `view/agents_section.rs:257-334`; `view/ai_sessions_section.rs:112-114` (read)
- Mark: **Question for the drafts**

### 56. Help describes keys, or is missing

- Found by: texts (1)
- Place: Keymap, Plugins, Editor Tabs, General, Version Control
- What happens: Several pages explain keys but not effects; General and "force push (with lease)" have no explanation.
- Whom it hurts: Mouse users and people unsure what an option does.
- Severity: slows or misleads
- Evidence: `view:3363`, `:3383-3409`, `:3951`, `:4456`, `:4508` (read)
- Mark: **Question for the drafts**

### 57. Muted text on a selected row is too faint

- Found by: accessibility (1)
- Place: Keymap, Inspections, Plugins, Advanced Settings (tasks 2, 14)
- What happens: 3.03:1 to 3.84:1 in six themes, needed 4.5:1; the palette test has no such pair.
- Whom it hurts: People with low vision.
- Severity: slows or misleads
- Evidence: `view:4393`, `view:3272`, `view:4572`; `workbench/src/palette.rs`, `pairs` (read; computed)
- Mark: **Repair now**

### 58. Text fields are hard to see as fields

- Found by: accessibility (1)
- Place: Terminal, Font, AI fields, Protected branches
- What happens: Border 1.11:1 to 1.5:1 in all themes but High Contrast, needed 3:1.
- Whom it hurts: People with low vision.
- Severity: slows or misleads
- Evidence: `workbench/src/metrics.rs:176-191` (read; computed)
- Mark: **Repair now**

### 59. The current entry of an open list is barely marked

- Found by: accessibility (1)
- Place: AI Assistant lists (task 3)
- What happens: Only a fill, 1.11:1 to 1.45:1.
- Whom it hurts: Sighted keyboard users with low vision.
- Severity: slows or misleads
- Evidence: `view/chat_uses_section.rs:382`, `:548`; `view/completion_uses_section.rs:185` (read; computed)
- Mark: **Repair now**

### 60. State shown by colour alone

- Found by: accessibility (1)
- Place: Grammar and Style switches; changed inspections (task 14)
- What happens: The chosen switch and a changed row differ only in text colour.
- Whom it hurts: Colour-blind and low-vision users.
- Severity: slows or misleads
- Evidence: `view:3780`, `view:3645` (read; computed)
- Mark: **Repair now**

### 61. The font list does not follow the keys

- Found by: accessibility (1)
- Place: Font
- What happens: Arrow keys change the font while the short list does not scroll to it.
- Whom it hurts: Keyboard users.
- Severity: slows or misleads
- Evidence: `view:3495-3526`, `view:1711-1722` (read)
- Mark: **Repair now**

### 62. Small click targets

- Found by: accessibility (1)
- Place: Font, Editor Tabs, Advanced Settings, Inspections (tasks 1, 14)
- What happens: Step buttons 22 × 20 px, inspection box 14 px wide, font rows 22 px.
- Whom it hurts: People with limited fine control.
- Severity: slows
- Evidence: `view:3286-3287`, `:3051-3052`, `:3648-3649`, `:3505-3507` (read)
- Mark: **Repair now**

### 63. ↓ does not follow the drawn order

- Found by: accessibility (1)
- Place: AI Assistant, Inline completion (task 11)
- What happens: From Request style to Completion uses, then back up to Completion model.
- Whom it hurts: Keyboard and magnifier users.
- Severity: slows or cosmetic
- Evidence: `view:4209-4211`; `view/chat_uses_section.rs:201` (read)
- Mark: **Repair now**

### 64. Some annotations have a wrong or unclear name

- Found by: accessibility (1)
- Place: Folding choice, "−" and "+", "Apply", shortcut recording
- What happens: Check box without a state; buttons named only by their sign; the recorded row keeps its old value.
- Whom it hurts: Later screen reader users.
- Severity: slows or misleads
- Evidence: `view/options.rs:73-81`; `view/ai_sessions_section.rs:125-133`; `view:803-812`, `:4405-4440` (read)
- Mark: **With the screen-reader work (ADR-0019)**

## Cosmetic

### 65. "General" does not say what it is general about

- Found by: structure (1)
- Place: Find Action
- What happens: The title comes without its group "Editor".
- Whom it hurts: Someone expecting program settings.
- Severity: cosmetic
- Evidence: `model:88`, `model:288` (read)
- Mark: **Question for the drafts**

### 66. Longer translated hints may not fit their row

- Found by: texts (1)
- Place: Appearance, Compact mode
- What happens: A long German hint stands in a 28 px row.
- Whom it hurts: Users of longer languages in a small window.
- Severity: cosmetic
- Evidence: `view/options.rs`, `option_row`; `model:729` (read; the overflow is assumed)
- Mark: **Question for the drafts**

### 67. "Terminals are read only when you attach or share a tab" can be misread

- Found by: texts (1)
- Place: AI Assistant
- What happens: It reads like "terminals are read-only"; the number has no unit.
- Whom it hurts: Someone checking what the AI sees.
- Severity: cosmetic
- Evidence: `view:4249-4262` (read)
- Mark: **Question for the drafts**

### 68. Startup animation does not say when it takes effect

- Found by: daily work (1)
- Place: Appearance
- What happens: It works from the next start only.
- Whom it hurts: Someone who switches it and sees nothing.
- Severity: cosmetic
- Evidence: `view:4281`; `i18n/locales/en/settings.ftl` (read)
- Mark: **Question for the drafts**

## Dropped or corrected on checking

No finding rated "blocks" was dropped: the code bears out each one. Three were narrowed:

- **JDK:** "there is no way to choose" holds for the dialog only. Project files and `JAVA_HOME` decide
  the JDK.
- **Change made elsewhere:** a few values are taken over from the file; the rest is as described.
- **Click-only controls:** "no keyboard way" holds inside the dialog; other windows were not checked.
