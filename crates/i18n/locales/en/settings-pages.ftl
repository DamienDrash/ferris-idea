### What stands on the pages of the settings (SPEC-0105). The frame around them is settings.ftl.

## A search that finds nothing
settings-miss = No setting matches “{ $query }”
settings-miss-actions = Search Actions for “{ $query }”
settings-miss-similar = Similar words:

## The values on the page Editor Tabs
settings-tabs-top = Top
settings-tabs-none = None
settings-tabs-scroll = One row, scrolling
settings-tabs-squeeze = One row, squeezed
settings-tabs-wrap = Multiple rows
settings-tabs-right = Right
settings-tabs-left = Left
settings-tabs-close-none = None
settings-tabs-every = Every tab
settings-tabs-active = Active and hovered tab
settings-tabs-close-unchanged = Close unchanged
settings-tabs-close-unused = Close unused (saved first)
settings-tabs-recent = Most recently opened
settings-tabs-to-left = The tab on the left
settings-tabs-to-right = The tab on the right

## The page of the rights agents have in every project (SPEC-0388 behaviour 54)
settings-page-rights = Permissions & Access

## The names of the pages and of their groups in the page list
settings-page-appearance = Appearance
settings-page-system-settings = System Settings
settings-page-notifications = Notifications
settings-page-advanced-settings = Advanced Settings
settings-page-keymap = Keymap
settings-page-general = General
settings-page-font = Font
settings-page-editor-tabs = Editor Tabs
settings-page-code-style = Code Style
settings-page-natural-languages = Natural Languages
settings-page-grammar-and-style = Grammar and Style
settings-page-inspections = Inspections
settings-page-plugins = Plugins
settings-page-version-control = Version Control
settings-page-build-tools = Build Tools
settings-page-dev-containers = Dev Containers
settings-page-trusted-locations = Trusted Locations
settings-page-languages-frameworks = Languages & Frameworks
settings-page-terminal = Terminal
settings-page-ai-assistant = AI Assistant
settings-group-appearance-behavior = Appearance & Behavior
settings-group-editor = Editor
settings-group-build-execution-deployment = Build, Execution, Deployment
settings-group-tools = Tools


## Where the settings of a page are kept: the bar above the page. File names stay as they are
settings-scope-all = IDE · settings.toml, the same for every project
settings-scope-keymap = IDE · keymaps/FerrisIDEA.toml
settings-scope-plugins = IDE · plugins folder
settings-scope-trusted = IDE · trusted-projects.toml
settings-scope-dev-containers = IDE · devcontainer-hardening.json (per project) and devcontainer-features.json, never in the project
settings-scope-grammar = IDE · settings.toml for the scope; the rules are kept in the project's inspection profile
settings-scope-inspections = Project · .idea/inspectionProfiles/Project_Default.xml, shared with the project's files
settings-scope-found = Read from this project and this machine; nothing is stored here
settings-scope-code-style = IDE · settings.toml, the same for every project; a project's .editorconfig comes first


## Headings and buttons of the pages; the search finds a page by them too
settings-part-on-save = On Save
settings-part-code-insight = Code Insight
settings-part-code-folding = Code Folding
settings-part-disabled-intentions = Disabled Intentions
settings-part-indentation = Indentation
settings-part-installed = Installed
settings-part-install-plugin-from-disk = Install Plugin from Disk…
settings-part-chat = Chat
settings-part-open-ai-compatible-api = OpenAI-compatible API
settings-part-inline-completion = Inline completion
settings-part-agents = Agents
settings-part-sessions-and-agents = Sessions and agents
settings-part-automation = Automation
settings-part-attachments = Attachments
settings-part-checked = Checked
settings-part-comments = Comments
settings-part-documentation = Documentation
settings-part-string-literals = String literals


## The page list and its signs
settings-page-of-project = project
settings-page-of-project-name = Settings of this project
settings-page-modified = Modified


## What macOS takes a shortcut for. $keys is the shortcut, $what one of the sentences below
settings-macos-takes = { $keys } is taken by macOS ({ $what })
settings-macos-the-previous-input-source = the previous input source
settings-macos-the-next-input-source = the next input source
settings-macos-spotlight = Spotlight
settings-macos-a-finder-search-window = a Finder search window
settings-macos-switching-applications = switching applications
settings-macos-screenshots = screenshots
settings-macos-mission-control = Mission Control
settings-macos-the-application-s-windows = the application's windows
settings-macos-moving-between-spaces = moving between spaces

## Answers in the line below a page
settings-is-on = { $name } is now on
settings-is-off = { $name } is now off
settings-severity-changed = Severity of { $name } changed
settings-rules-need-project = The rules belong to a project: open one first
settings-inspection-reset = { $name } reset to its default
settings-inspection-not-saved = Cannot write the inspection profile: { $why }
settings-not-a-number = “{ $text }” is not a number
settings-set-back =
    { $n ->
        [one] { $n } setting of { $page } set back to when Settings opened
       *[other] { $n } settings of { $page } set back to when Settings opened
    }
settings-shell-now = New terminals start { $shell }
settings-shell-system = New terminals start $SHELL


## AI Assistant: the fields and the stored key. $account names the entry of the keychain
settings-field-apply = Apply
settings-field-revert = Revert
settings-field-not-applied = not applied
settings-models-none = { $note }; the endpoint lists no models
settings-models = { $note }; models: { $models }
settings-models-more = { $note }; models: { $models } and { $more } more
settings-models-failed = { $note }; no model list: { $why }
settings-sign-in-where = Sign in is for Codex and Gemini CLI in Chat uses
settings-not-installed = { $program } is not installed; { $hint }
settings-completion-key-chat = Inline completion asks { $model } at { $endpoint } (key: the chat's).
settings-completion-key-own = Inline completion asks { $model } at { $endpoint } (key: stored for that host).
settings-completion-key-checking = Inline completion asks { $model } at { $endpoint } (key: checking the keychain…).
settings-completion-key-none = Inline completion asks { $model } at { $endpoint } (no key: fine for a local server).
settings-completion-as-chat = Inline completion uses the chat's model and endpoint; name a completion model or endpoint to use another.
settings-completion-chat-model = the chat's model
settings-completion-chat-endpoint = the chat's endpoint
settings-request-chat = Chat
settings-request-fim = Fill in the middle
settings-request-hint = Fill in the middle sends the code before and after the caret to /completions
settings-ai-billing = API use is billed by the provider, separately from a chat subscription.
settings-tab-accepts = Tab accepts


## Natural Languages, Grammar and Style
settings-dict-used = { $name } is used for typos
settings-dict-built-in-used = { $name } is built in and used for typos
settings-dict-downloading = Downloading { $name } from the LibreOffice project ({ $size } KB)…
settings-dict-downloaded = { $name } downloaded, checked and used for typos
settings-dict-failed = Not downloaded: { $why }
settings-dict-nothing-to-remove = { $name } is built in; nothing to remove
settings-dict-copy-removed = The downloaded copy of { $name } removed; the built-in one stays
settings-dict-removed = { $name } removed
settings-dict-download-first = Press Enter to download { $name } first
settings-dict-all-used = Used for typos: { $names }
settings-dict-state-loading = downloading…
settings-dict-state-built-in-used = built in, used
settings-dict-state-used = used
settings-dict-state-downloaded = downloaded
settings-dict-state-built-in = built in
settings-dict-head = Grammar in comments, Markdown and text: repeated words and a/an. Typos with English word lists; English (United States) and English (United Kingdom) are built in:
settings-dict-help = Enter uses only the selected dictionary, downloading it first unless it is built in; Space adds it to the ones used or takes it away; Delete removes a downloaded one. The built-in ones come from SCOWL; the others are Hunspell dictionaries of the LibreOffice project, checked by size and SHA-256 and kept in { $folder }.
settings-folder = the settings folder
settings-grammar-head = Where grammar and spelling are checked: commit messages, then per file type its comments, documentation and string literals; the writing rules below are those of the project's inspection profile.
settings-grammar-help = Space or Enter turns the selected switch over; Left and Right choose a column of a file type; open editors follow at once


## Inspections
settings-level-error = Error
settings-level-warning = Warning
settings-level-weak = Weak Warning
settings-level-weak-short = Weak
settings-level-fix-only = No highlighting, only fix
settings-level-fix-only-short = Fix only
settings-level = Severity:
settings-on = on
settings-off = off
settings-reset-one = Reset
settings-inspections-profile = Profile: Project Default · stored in project (.idea/inspectionProfiles)
settings-inspections-help = Space: on or off · Enter: severity · Delete: reset · Page Up/Down: scroll the description · typing filters


## Build Tools, Languages & Frameworks: what was found. Lines that begin with two spaces stand below a heading
settings-found-no-project = No project
settings-found-no-jdk = none found (JAVA_HOME, /Library/Java, SDKMAN, PATH)
settings-found-no-javac = { $jdk } (no javac)
settings-found-chosen = Chosen: { $why }
settings-found-tools = Build tools
settings-found-wrapper = { $tool }: the project's ./{ $wrapper }
settings-found-path = { $tool }: from PATH
settings-found-missing = { $tool }: not installed
settings-found-used = { $line } (used by this project)
settings-found-built-in = { $language }: built in (Ferris IDEA)
settings-found-no-server = { $language }: missing — { $hint }
settings-found-unknown-server = no server known


## Editor › General, Font, Editor Tabs, Version Control, Terminal
settings-tabs-help = Enter or Space switches, Left and Right change the value; every group follows at once
settings-arrows-always = always
settings-arrows-hover = on hover
settings-editor-help = Enter or Space switches the selected option; on a disabled intention it turns it on again
settings-font-preview = Preview
settings-font-help = Left/Right or −/+ change the selected value, Enter in a field applies it; editors follow at once
settings-update-merge = Merge
settings-update-rebase = Rebase
settings-update-hint = Enter switches
settings-shell-help = Empty: { $shell }. Enter or leaving the field saves, Esc restores; new terminals use it.


## Names for screen readers
settings-area-page = Page
settings-area-pages = Pages
settings-area-focus = Focus

## The last change in the status line. $label is the setting, $new and $old its values in words
settings-change = { $label } is now { $new } (was { $old })
settings-change-more = { $change } and { $n } more
settings-reset-ask =
    { $n ->
        [one] Reset { $n } setting of { $page } to its default?
       *[other] Reset { $n } settings of { $page } to their defaults?
    }
settings-reset-done =
    { $n ->
        [one] { $n } setting of { $page } reset to its default
       *[other] { $n } settings of { $page } reset to their defaults
    }
settings-saved-in = { $change }, saved in { $file }
settings-not-saved = Settings not saved: { $why }
settings-undone = Undone: { $change }


## Names and values only the status line says
settings-named-dark-theme = Theme while the system is dark
settings-named-light-theme = Theme while the system is light
settings-named-focus-line = Focused area in the status bar
settings-named-success-notes = Success messages in the status bar
settings-named-zoom = Interface zoom
settings-named-dictionary = Spelling dictionary
settings-named-plan-mode = On the plan, Claude Code runs
settings-named-plan-sessions = Claude sessions at once on the plan
settings-named-claude-program = Claude Code program
settings-named-an-api = an API
settings-named-empty = empty
settings-named-indent-tabs = tabs, { $n } wide
settings-named-indent-spaces =
    { $n ->
        [one] { $n } space
       *[other] { $n } spaces
    }
settings-named-grammar = Grammar of { $kind }, { $what }
settings-named-intention = Intention “{ $name }”


## AI Assistant: the agents' budget and limits. Amounts come with their sign
settings-agents-off = AI features are off.
settings-agents-no-folder = no settings folder is known, so no agent is configured
settings-budget-spent = { $spent } of { $cap } spent
settings-budget-no-cap = { $spent } spent, no cap
settings-budget-unpriced =
    { $n ->
        [one] { $spent }, plus { $n } turn whose price was not reported
       *[other] { $spent }, plus { $n } turns whose price was not reported
    }
settings-budget-holds = { $spent }; the budget counts as used up until the configuration is read once without a budget
settings-budget-all = All agents
settings-budget-each = Each conductor
settings-budget-each-unused = { $cap } each; no conductor started an agent yet
settings-budget-refusal = Last refusal
settings-budget-refused = { $when }, { $what } of { $agent }: { $why }
settings-limit-rate = Rate limit
settings-limit-rate-each = { $n } changes per minute for each MCP client
settings-limit-calls = { $n } tool calls
settings-limit-files = { $n } files
settings-limit-seconds = { $n } s running time
settings-limit-session = Each session
settings-limit-share = { $spent } of a { $share } share of `{ $caller }` spent
settings-limit-used = { $calls } tool calls, { $files } files, { $seconds } s


## AI Assistant: what the chat and inline completion use
settings-uses-claude-plan = Claude — your plan
settings-uses-codex = ChatGPT — your plan (Codex)
settings-uses-gemini = Gemini — your Google account
settings-uses-nothing = Not set up
settings-uses-api-open = OpenAI-compatible API…
settings-uses-same = Same as chat
settings-uses-other = Other endpoint…
settings-uses-program = Inline completion uses the chat's program
settings-uses-chat-api = The chat's API is used: Same as chat
settings-uses-switch-first = Switch Claude to your plan first
settings-uses-switch-where = Switch Claude to your plan first: Claude › Connect with, below.
settings-uses-switch-link = Claude › Connect with
settings-service-local = Local (Ollama)
settings-service-other = Other URL
settings-service-filled = { $name }: endpoint { $url }; enter the model and API key, then Apply or Enter
settings-service-enter = Other URL: enter the endpoint, then Apply or Enter
settings-login-checking = Checking the sign-in…
settings-login-in = Signed in.
settings-login-out = Not signed in.
settings-login-unknown = The sign-in shows at the first question.
settings-login-missing = { $program } is not installed: { $hint }
settings-uses-fields-unused = Endpoint, Model and API key are not used by the chat.


## AI Assistant: how Claude is connected
settings-claude-checking = Checking Claude Code…
settings-claude-unchecked-line = Not checked yet.
settings-claude-unchecked = Not checked yet
settings-claude-agent-name = Claude Agent
settings-claude-install = Anthropic's ways to install Claude Code ({ $page }). Open in terminal types the command into a new terminal tab; read it and press Return to run it.


## System Settings, Notifications, Advanced Settings
settings-quit-help-key = ⌘Q and the menu ask first also with nothing unsaved; agents and scripts are not asked
settings-quit-help = the menu asks first also with nothing unsaved; agents and scripts are not asked
settings-reopen-help = off: Ferris IDEA asks for a folder when it starts without one
settings-save-help = saves the window's modified files as Save All does; off by default
settings-value-not-saved = Not saved: { $why }
settings-system-note = A project always opens in a window of its own; an open project's window comes to the front.
settings-option-help = Enter or Space switches the selected option
settings-notes-help = Failures are always kept, whatever this says. The status bar shows every note.
settings-advanced-search = Search advanced settings
settings-advanced-modified-only = Show modified only
settings-advanced-none = No advanced setting matches the search.
settings-advanced-key = { $key } · default { $value }
settings-advanced-key-modified = { $key } · default { $value } · modified
settings-advanced-empty = (empty)
settings-advanced-help = Enter or Space switches, Left and Right change a number, Enter on a text puts it in the field (Enter there saves). Delete resets the selected setting.


## settings.toml changed outside this window. $keys are the names in that file
settings-outside-more = { $keys } and { $n } more
settings-outside-taken = Taken over from settings.toml: { $keys }
