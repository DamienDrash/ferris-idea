### The names of the settings that lower a protection or let others in (SPEC-0105 behaviour 17). Only the person changes them.
### protected: bundled texts only

settings-vcs-allow-force-push = Allow force push (with lease)
settings-git-ssh-allow-classic-kex-for-azure-dev-ops = Allow a classical SSH key exchange for Azure DevOps
settings-ssh-allow-own-proxy-command = Allow a ProxyCommand from the SSH configuration
settings-containers-debugger = Debugger: add SYS_PTRACE for this project
settings-containers-sudo = sudo: leave out no-new-privileges for this project
settings-containers-registries = Feature registries
settings-ai-endpoint = Endpoint
settings-ai-completion-endpoint = Completion endpoint
settings-ai-sessions-keyboard-approval = Approve with the keyboard
settings-mcp-http = Serve MCP to local agents over HTTP
settings-ui-driver-external = Allow agents and scripts to operate the window
settings-database-report-url =
    Address for database problem reports
    .hint = Empty for Ferris IDEA's issue template, off for copying the report only, else an https address with {"{"}title{"}"} and {"{"}body{"}"}.

## What the settings above mean, beside them
settings-force-push-help = Comma-separated, * matches any text. Protected branches are never force pushed, from the Push dialog or through MCP. Enter or leaving the field saves, Esc restores.
settings-classic-kex-help = Git over SSH needs a post-quantum key exchange. Azure DevOps offers none yet; with this on, Git to ssh.dev.azure.com and vs-ssh.visualstudio.com also accepts its strongest classical one and warns. HTTPS with a token avoids it.
settings-proxy-on = Warning: a ProxyCommand runs a program Ferris IDEA cannot hold to the post-quantum key exchange; its hops may be classical. Each use is logged in ssh-proxy-command.log. ProxyJump needs no exception.
settings-proxy-off = Off: hosts whose SSH configuration runs its own ProxyCommand are refused. ProxyJump works and every jump host gets the post-quantum key exchange (ADR-0025).
settings-ai-help = Chat, Explain Code, inline completion and agents. While this is off, nothing is sent to an AI service and no agent starts.
settings-mcp-help = 127.0.0.1 only, with a token per start; address and token in mcp-http/ of the settings folder
settings-window-help = With the right "Operate the window" in the project; marked while it happens; Esc or Stop ends it and switches this off.
settings-terminal-help = Terminals are read only when you attach or share a tab.


## Where questions go after the fields of AI Assistant were applied
settings-goes-claude-key = Claude uses the API key; questions go to { $endpoint }
settings-goes-claude-nowhere = Claude uses the API key; nothing is sent from AI Chat without the Anthropic API
settings-goes-to = Questions go to { $endpoint }
settings-goes-nowhere = No endpoint: nothing can be sent


## Removing the stored key
settings-key-ask = Remove the API key for { $account } from the keychain?
settings-key-ask-remove = Remove
settings-key-ask-cancel = Cancel


## Trusted Locations
settings-trust-unread = The trust file cannot be read: { $why }
settings-trust-by-switch = This project is trusted: safe mode is off in this process
settings-trust-by-environment = This project is trusted: { $variable }
settings-trust-by-session = This project is trusted: trusted for this session: { $path }
settings-trust-by-project = This project is trusted: trusted project { $path }
settings-trust-by-folder = This project is trusted: trusted folder { $path }
settings-trust-none = This project is in safe mode: nothing of it runs until you trust it
settings-trust-environment = { $variable } trusts projects for this session
settings-trust-removed = { $path } removed: its projects open in safe mode
settings-trust-head = Projects in these locations may run their code: build scripts, build-tool sync, run configurations, tests and tasks.
settings-trust-help = Delete removes the selected location; its projects open in safe mode
settings-trust-empty = No trusted locations.
settings-trust-kind-project = project
settings-trust-kind-folder = folder and its projects


## Plugins: installing one and what it may do
settings-plugin-no-folder = No settings folder for plugins
settings-plugin-failed = Not installed: { $why }
settings-plugin-none-installed = Nothing installed
settings-plugin-prompt = Install Plugin
settings-plugin-install = Install { $plugin }
settings-plugin-update = Update { $plugin } { $from } → { $to }
settings-plugin-reinstall = Reinstall { $plugin }
settings-plugin-downgrade = Downgrade { $plugin } { $from } → { $to }
settings-plugin-replace = Replace { $old } with { $plugin }
settings-plugin-installed = Installed { $plugin }
settings-plugin-updated = Updated { $plugin } { $from } → { $to }
settings-plugin-reinstalled = Reinstalled { $plugin }
settings-plugin-downgraded = Downgraded { $plugin } { $from } → { $to }
settings-plugin-replaced = Replaced { $old } with { $plugin }
settings-plugin-contributes = Contributes: { $what }
settings-plugin-contributes-nothing = Contributes: nothing
settings-plugin-asks-nothing = Asks for no permissions
settings-plugin-asks = Permissions (Space or click to grant at install):
settings-plugin-grant = { $right } (grant)
settings-plugin-granted = { $right } (granted)
settings-plugin-not-granted = { $right } (not granted)
settings-plugin-disabled = disabled
settings-plugin-cancel = Cancel
settings-plugin-confirm = Install
settings-plugin-no-permissions = { $file } asks for no permissions
settings-plugin-rights-granted = { $file } granted: { $what }
settings-plugin-rights-withdrawn = { $file } withdrawn: { $what }
settings-plugin-no-network = { $file } has no network grants
settings-plugin-network-revoked =
    { $n ->
        [one] { $file }: { $n } network grant revoked
       *[other] { $file }: { $n } network grants revoked
    }
settings-plugin-network-you = network: { $host } (you, { $date })
settings-plugin-network-agents = network: { $host } (agents, { $date })
settings-plugin-tls = TLS upgrade: { $protocols } (request sent by Ferris IDEA)
settings-plugin-removed = { $file } removed
settings-plugin-by-program = Keys sent by a program do not install a plugin
settings-plugin-list-help = Enter enables or disables · Space grants or withdraws its permissions · ⇧Delete revokes network grants · Delete twice removes · ⌘O installs
settings-plugin-list-empty = No plugins installed.
settings-plugin-list-no-folder = no settings folder
settings-plugin-reads = reads the project
settings-plugin-suggests = suggests commands to run
settings-plugin-connects = connects to the host and port of a connection you pick
settings-plugin-actions =
    { $n ->
        [one] { $n } action
       *[other] { $n } actions
    }
settings-plugin-completion = completion
settings-plugin-inspections = inspections
settings-plugin-status-bar = status bar
settings-plugin-tool-window = tool window
settings-plugin-run-configurations = run configurations
settings-plugin-database-connector = database connector
settings-plugin-file-types = file types: { $types }
settings-token-sheet = Connect the Claude Agent

## Dev Containers
settings-containers-no-project = Open a project to set its switches
settings-containers-no-folder = No settings folder outside the project: nothing can be stored
settings-containers-kept = Kept in { $folder }
settings-containers-full = Full hardening for this project
settings-containers-loosened = Loosened for this project: { $what }
settings-containers-removed = { $entry } removed: its features are refused again
settings-containers-not-added = Not added: { $why }
settings-containers-already = { $entry } is listed already
settings-containers-added = { $entry } added: pinned features from it can be installed
settings-containers-head = Your own settings for dev containers, kept in your settings folder and never in the project. Agents read them through devcontainer_plan but cannot change them.
settings-containers-debugger-on = On: processes in this project's container may trace each other; every start and plan says so.
settings-containers-debugger-off = Off: debuggers that attach to running processes do not work in the container.
settings-containers-sudo-on = On: programs in this project's container may raise their privileges with sudo; every start and plan says so.
settings-containers-sudo-off = Off: nothing in the container can gain privileges; lifecycle commands that need root run as root.
settings-containers-registries-help = A feature is installed only when its registry path is listed here and its digest is pinned. Delete removes the selected entry.
settings-containers-registries-none = No registries: every feature is refused.
settings-containers-registry-name = Registry to allow
settings-containers-add = Add


## AI Assistant: Claude, its sign-in token, and who approves by keyboard
settings-claude-now-plan = Claude: My Claude plan — Claude Code runs with your own sign-in
settings-claude-now-key = Claude: API key — Claude Code is never started for an answer
settings-claude-no-token = The Claude Agent has no sign-in token for this project.
settings-claude-token-stays = The sign-in token was not removed: { $why }
settings-claude-plan-note = Runs Claude Code installed on this computer, signed in with your own Claude account. Use counts against your plan's limits, which Anthropic sets and may change. Ferris IDEA never sees your sign-in.
settings-claude-use-plan = Use my Claude plan
settings-claude-keep-key = Keep the API key
settings-never-the-plan = Inline completion never uses your Claude plan. Choose an API to switch it on.
settings-approve-pointer = Pointer only
settings-approve-space-twice = Space twice
settings-approve-system-check = System check
settings-approve-help = Pointer only: Allow once and Sign in need a click. Space twice: Space arms a focused Allow once after a second, a second Space within 2 seconds allows; Enter never does. System check: Space opens the system's own check (Touch ID, Windows Hello, polkit).
settings-approve-no-system = System check is not offered: { $why }


## The emergency stop of agents
settings-stop = Emergency stop
settings-stop-holds-since = Holds since { $when }; Tools › Resume Agents lifts it
settings-stop-holds = Holds
settings-stop-not-set = Not set


## settings.toml changed outside this window. $keys are the names in that file
settings-outside-held = Not taken over, because it lowers security: { $keys }. Set it in Settings, or restart, to use it
settings-outside-unread = settings.toml cannot be read: { $why }. No change of a setting is saved until it is repaired

## Version Control: the protected branches after a change
settings-branches-none = No branch is protected now
settings-branches-now = Protected branches: { $names }
settings-part-claude = Claude
settings-part-my-claude-plan = My Claude plan
settings-part-anthropic-api-key = Anthropic API key
settings-claude-api-key = API key
settings-revert = Revert changes
settings-undo = Undo
settings-undo-name = Undo: { $change }
settings-reset-keep = Keep
settings-reset-now = Reset
# Closing while AI fields are not applied (SPEC-0138 v11 behaviour 13h).
settings-close-ask = Not applied yet: { $fields }. Close anyway?
settings-close-stay = Keep Editing
settings-close-discard = Discard
settings-close-apply = Apply and Close
settings-uses-claude-key = Claude — Anthropic API key
settings-key-stored-name = API key stored in the keychain
settings-key-stored-for = in the keychain for { $account }
settings-key-replace = Replace
settings-key-remove = Remove…
settings-key-removing = Removing the key… (if the system asks for keychain access, allow it)
settings-key-removed = Key removed
settings-key-not-removed = Key not removed: { $why }
settings-key-storing = Storing the key… (if the system asks for keychain access, allow it)
settings-key-storing-too = { $note }; storing the API key in the keychain… (if the system asks for keychain access, allow it)
settings-key-stored = Key stored in the keychain
settings-key-not-stored = Key not stored: { $why }
settings-key-stored-too = { $note }; API key stored in the keychain
settings-key-not-stored-too = { $note }; API key not stored: { $why }
settings-agents-closing = When a window with working agents closes
settings-agents-closing-ask = Ask
settings-agents-closing-keep = Keep running
settings-agents-closing-stop = Stop
