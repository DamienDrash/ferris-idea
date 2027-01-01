//! What other crates hand to the window as a finished English sentence, said in the window's
//! language where it is drawn (SPEC-0369 behaviour 14). The crates keep their English for MCP,
//! the log and scripts; a sentence that is not in a table stays as it is, so what a server, a
//! program or the file system says keeps its own words.

use ferris_idea_i18n::{Arg, message, message_with};

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-ai-*
const AI: &[(&str, &str)] = &[
    (
        "the AI Assistant is off; switch it on in Settings › Tools › AI Assistant",
        "said-ai-off",
    ),
    (
        "no endpoint and model set in Settings › Tools › AI Assistant",
        "said-ai-no-endpoint",
    ),
    ("endpoint `{}`: {}", "said-ai-endpoint"),
    ("the endpoint answered {}: {}", "said-ai-status"),
    ("unexpected answer: {}", "said-ai-answer"),
    (
        "Claude is set to use the API key (Settings › Tools › AI Assistant › Claude), and no Anthropic API key is set up. Set up the Anthropic API, switch Claude to My Claude plan, or open Claude Code in the Terminal. Nothing was sent.",
        "said-ai-claude-plan",
    ),
    (
        "Inline completion never uses your Claude plan: it would start Claude Code at every pause in typing. Set a completion endpoint with its own key, or use Claude through the API key.",
        "said-ai-completion-note",
    ),
    (
        "Runs Claude Code installed on this computer, signed in with your own Claude account. Use counts against your plan's limits, which Anthropic sets and may change. Ferris IDEA never sees your sign-in.",
        "said-ai-plan-note",
    ),
    (
        "not signed in to {}: run `{}` (Settings › Tools › AI Assistant, Sign in)",
        "said-ai-not-signed-in",
    ),
    ("{} failed: {}", "said-ai-failed"),
    ("{} is not installed; {}", "said-ai-not-installed"),
    ("Claude Code is not installed.", "said-ai-claude-missing"),
    (
        "Claude Code at {} is not used: {}.",
        "said-ai-claude-unsafe",
    ),
    ("Claude Code {} is older than {}.", "said-ai-claude-old"),
    (
        "Claude Code's version could not be read.",
        "said-ai-claude-version",
    ),
    ("Claude Code is not signed in.", "said-ai-claude-signed-out"),
    (
        "Claude Code did not use your sign-in for this run: it used {}.",
        "said-ai-claude-used",
    ),
    (
        "Claude Code did not use your sign-in for this run.",
        "said-ai-claude-unused",
    ),
    ("Claude Code's sign-in has ended.", "said-ai-claude-ended"),
    (
        "Your plan's {} limit is reached until {}.",
        "said-ai-claude-limit",
    ),
    ("{} plan sessions are running.", "said-ai-claude-sessions"),
    (
        "Ferris IDEA's tools did not connect to Claude Code.",
        "said-ai-claude-bridge",
    ),
    (
        "Claude Code {} answered in a form Ferris IDEA does not know.",
        "said-ai-claude-protocol",
    ),
    (
        "Claude Code did not answer for 5 minutes.",
        "said-ai-claude-silent",
    ),
    (
        "Claude Code did not answer after its start.",
        "said-ai-claude-no-start",
    ),
    ("Claude Code stopped (exit {}).", "said-ai-claude-stopped"),
    ("Stopped.", "said-ai-stopped"),
    ("Install Claude Code…", "said-ai-install"),
    ("Choose program…", "said-ai-choose-program"),
    ("Update in terminal", "said-ai-update-terminal"),
    ("Check again", "said-ai-check-again"),
    ("Sign in…", "said-ai-sign-in"),
    ("Continue for this session", "said-ai-this-session"),
    ("Use the API key instead", "said-ai-api-key"),
    ("Show", "said-ai-show"),
    ("Retry", "said-ai-retry"),
    ("Show log", "said-ai-show-log"),
    ("Stop", "said-ai-stop"),
    ("Review changes", "said-ai-review"),
    (
        "Claude Code {} is too old. Version {} or newer is needed.",
        "said-ai-setup-old",
    ),
    (
        "The Claude Code found is not used: it failed a safety check.",
        "said-ai-setup-unsafe",
    ),
    (
        "Signed in with your Claude plan ({}).",
        "said-ai-plan-named",
    ),
    ("Signed in with your Claude plan.", "said-ai-plan-signed"),
    ("Ready.", "said-ai-ready"),
    ("Needs its own sign-in token.", "said-ai-needs-token"),
    ("Its sign-in token no longer works.", "said-ai-token-dead"),
    (
        "Ready, with a sign-in token for this project.",
        "said-ai-ready-token",
    ),
    ("Uses the Console account.", "said-ai-console"),
    (
        "A plan sign-in is stored but Claude Code did not find it.",
        "said-ai-not-found",
    ),
    (
        "Claude Code is installed but not signed in.",
        "said-ai-installed-only",
    ),
    ("Needs an Anthropic API key.", "said-ai-needs-key"),
    ("Not used: chat uses {}.", "said-ai-not-used"),
    ("Sign in first.", "said-ai-sign-in-first"),
    ("Needs your Claude plan.", "said-ai-needs-plan"),
    ("Claude — your plan", "said-ai-uses-plan"),
    ("Claude — Anthropic API key", "said-ai-uses-key"),
    ("ChatGPT — your plan (Codex)", "said-ai-uses-codex"),
    ("Gemini — your Google account", "said-ai-uses-gemini"),
    ("OpenAI-compatible API", "said-ai-uses-api"),
    ("Not set up", "said-ai-uses-none"),
    ("AI features are off", "said-ai-blocked-off"),
    (
        "Claude Code is not installed — Install…",
        "said-ai-blocked-install",
    ),
    ("Not signed in — Sign in…", "said-ai-blocked-sign-in"),
    ("Needs a sign-in token — Connect…", "said-ai-blocked-token"),
    ("Needs your Claude plan — Set up…", "said-ai-blocked-plan"),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-data-*
const DATA: &[(&str, &str)] = &[
    ("invalid connection URL: {}", "said-data-url"),
    (
        "connection URLs must not contain a password; store it in the system keychain instead",
        "said-data-password-in-url",
    ),
    (
        "connection `{}`: name must not be empty",
        "said-data-name-empty",
    ),
    (
        "connection `{}`: system belongs to another dialect",
        "said-data-system-dialect",
    ),
    (
        "connection `{}`: path must not be empty",
        "said-data-path-empty",
    ),
    (
        "connection `{}`: host is required",
        "said-data-host-required",
    ),
    (
        "connection `{}`: port must be between 1 and 65535",
        "said-data-port-range",
    ),
    (
        "connection `{}`: ssh tunnels are available for PostgreSQL, MySQL and MariaDB",
        "said-data-ssh-dialect",
    ),
    (
        "connection `{}`: ssh host must be a host name or alias (no spaces, not starting with `-`)",
        "said-data-ssh-host",
    ),
    (
        "connection `{}`: ssh user must be a plain user name",
        "said-data-ssh-user",
    ),
    (
        "connection `{}`: ssh port must be between 1 and 65535",
        "said-data-ssh-port",
    ),
    (
        "connection `{}`: tls files are available for PostgreSQL, MySQL and MariaDB, a CA file for SQL Server",
        "said-data-tls-kinds",
    ),
    (
        "connection `{}`: tls files need an SSL mode other than disable",
        "said-data-tls-mode",
    ),
    (
        "connection `{}`: ca file is only checked with SSL mode verify-ca or verify-full",
        "said-data-ca-mode",
    ),
    (
        "connection `{}`: key file is required with a PEM client certificate (or use a .p12 bundle)",
        "said-data-key-required",
    ),
    (
        "connection `{}`: key file is part of the .p12 bundle; leave it empty",
        "said-data-key-bundle",
    ),
    (
        "connection `{}`: cert file is required with a key file",
        "said-data-cert-required",
    ),
    (
        "connection `{}`: cert file must be a PKCS#12 bundle (.p12 or .pfx) for MySQL and MariaDB",
        "said-data-cert-p12",
    ),
    (
        "connection `{}`: connect timeout must be between 1 and 86400 seconds",
        "said-data-connect-timeout",
    ),
    (
        "connection `{}`: query timeout must be between 1 and 86400 seconds",
        "said-data-query-timeout",
    ),
    (
        "connection `{}`: keep-alive must be between 1 and 86400 seconds",
        "said-data-keep-alive",
    ),
    (
        "connection `{}`: schemas must not contain an empty pattern",
        "said-data-schemas-empty",
    ),
    (
        "connection `{}`: name is used by another connection",
        "said-data-name-used",
    ),
    (
        "connection `{}`: id is used by another connection",
        "said-data-id-used",
    ),
    (
        "connection `{}`: password missing in keychain entry {}/{}",
        "said-data-keychain",
    ),
    ("connection `{}`: SSL mode `{}`: {}", "said-data-ssl-mode"),
    ("connection `{}`: SSH tunnel: {}", "said-data-tunnel"),
    ("connection `{}`: startup script: {}", "said-data-startup"),
    ("connection `{}` ({}): {}", "said-data-connect"),
    (
        "unknown database system `{}`; import its definition",
        "said-data-unknown-system",
    ),
    (
        "connection `{}` is not a {} connection",
        "said-data-wrong-dialect",
    ),
    (
        "`{}` is a {}, only tables can be edited",
        "said-data-not-a-table",
    ),
    (
        "`{}` has no primary key and no unique index over NOT NULL columns, so rows cannot be identified",
        "said-data-no-key",
    ),
    ("`{}` has no column `{}`", "said-data-table-no-column"),
    (
        "the row has no value for key column `{}`",
        "said-data-missing-key",
    ),
    (
        "an inserted row needs at least one value",
        "said-data-empty-insert",
    ),
    (
        "expected exactly one statement, got {}",
        "said-data-one-statement",
    ),
    (
        "SQLite reports no costs or measurements; only the plan (without analyze) is available",
        "said-data-sqlite-plan",
    ),
    (
        "Oracle: measured plans need DBMS_XPLAN.DISPLAY_CURSOR and rights on V$ views; only the plan (without analyze) is available",
        "said-data-oracle-plan",
    ),
    (
        "`{}` does not start a statement; select a whole statement or put the caret in one",
        "said-data-not-statement",
    ),
    (
        "schema-changing statements are not run for measuring; explain them without analyze",
        "said-data-analyze-schema",
    ),
    (
        "{} has no measured plans; only the plan (without analyze) is available",
        "said-data-no-measured",
    ),
    ("could not read the plan: {}", "said-data-plan-parse"),
    ("unknown table `{}`", "said-data-unknown-table"),
    ("`{}` already exists", "said-data-exists"),
    ("the new name is empty", "said-data-new-name-empty"),
    ("unknown index `{}`", "said-data-unknown-index"),
    ("`{}` is not a column type", "said-data-bad-type"),
    (
        "`{}` must not contain `;`: it would end the statement",
        "said-data-semicolon",
    ),
    (
        "`{}` must not contain a comment (`--` or `/*`)",
        "said-data-comment",
    ),
    (
        "`{}` has an unclosed quote or parenthesis",
        "said-data-unbalanced",
    ),
    ("credential store ({}/{}): {}", "said-data-cred-store"),
    (
        "sql-insert and sql-update need a table name",
        "said-data-need-table-name",
    ),
    ("the definition has problems: {}", "said-data-definition"),
    (
        "a system called {} already exists; confirm replacing it",
        "said-data-system-exists",
    ),
    ("invalid store URL: {}", "said-data-store-url"),
    ("store `{}`: {}", "said-data-store"),
    (
        "connection `{}` is read-only: {} changes data",
        "said-data-read-only",
    ),
    (
        "connection `{}`: {} needs the `{}` right",
        "said-data-right",
    ),
    (
        "the connection to the server was lost before it answered; the change may or may not have been made, so read the data again before you repeat it",
        "said-data-lost-write",
    ),
    (
        "the connection to the server was lost before it answered; run the command again",
        "said-data-lost-read",
    ),
    (
        "the server cannot be reached; the command was not sent, nothing was changed",
        "said-data-unreachable",
    ),
    (
        "stopped waiting; the server may still have carried the command out",
        "said-data-gave-up",
    ),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-engine-*
const ENGINE: &[(&str, &str)] = &[
    (
        "no channel into the workspace: {}",
        "said-engine-no-channel",
    ),
    (
        "cannot reach Docker at {}: {}",
        "said-engine-docker-unreachable",
    ),
    ("Docker answered {}: {}", "said-engine-docker-status"),
    (
        "unexpected answer from Docker: {}",
        "said-engine-docker-answer",
    ),
    (
        "kubectl is not installed (https://kubernetes.io/docs/tasks/tools/)",
        "said-engine-kubectl-missing",
    ),
    (
        "unexpected output from kubectl: {}",
        "said-engine-kubectl-output",
    ),
    (
        "this project already accepts devices on {}",
        "said-engine-already-accepts",
    ),
    (
        "this project is shared; stop sharing it before you pair a device of your own",
        "said-engine-shared-first",
    ),
    (
        "{} is not an address of this machine; pick one of its addresses",
        "said-engine-not-address",
    ),
    (
        "{} is already a host in {}; choose another alias",
        "said-engine-host-exists",
    ),
    (
        "{} comes from ~/.ssh/config, which Ferris IDEA never changes; edit that file yourself",
        "said-engine-host-config",
    ),
    (
        "{} is not one of Ferris IDEA's hosts",
        "said-engine-host-unknown",
    ),
    (
        "Ferris IDEA's host list is not available: no settings folder (set HOME or FERRIS_IDEA_CONFIG_DIR)",
        "said-engine-host-no-list",
    ),
    (
        "Ferris IDEA's host list could not be written: {}",
        "said-engine-host-unwritten",
    ),
    (
        "only a project of this computer is shared from its window; {} is not one",
        "said-engine-share-local",
    ),
    ("this project is not shared", "said-engine-share-not"),
    (
        "somebody is being let in right now; finish that first",
        "said-engine-share-busy",
    ),
    ("{}: cannot reach the host: {}", "said-engine-unreachable"),
    ("{}: no answer within {} s", "said-engine-timeout"),
    (
        "conflict: {} changed on the host since it was read (expected stamp {}, host stamp {}); nothing was written",
        "said-engine-conflict",
    ),
    (
        "{}: login refused. Ferris IDEA uses your SSH keys and agent only; add a key (`ssh-add`) or an IdentityFile in ~/.ssh/config",
        "said-engine-login-refused",
    ),
    ("ssh: {}", "said-engine-ssh"),
    // What stands around an SSH error, and why a remote project is disconnected.
    ("SSH tunnel: {}", "said-engine-tunnel"),
    ("no free local port: {}", "said-engine-no-port"),
    (
        "disconnected by the user; Reconnect connects again",
        "said-engine-disconnected",
    ),
    (
        "the host kept the session for its reattach period; Reconnect starts a new backend and keeps every unsaved edit",
        "said-engine-reattach-over",
    ),
    ("reconnecting to {}", "said-engine-reconnecting"),
    (
        "{} is busy reconnecting; try again in a moment",
        "said-engine-busy",
    ),
    ("kubectl: {}", "said-engine-kubectl"),
    (
        "{} connects through the WebAssembly plugin `{}`; use Test Connection or the MCP tool test_connection",
        "said-engine-through-plugin",
    ),
    (
        "the dev container cannot start: {}",
        "said-engine-devcontainer-start",
    ),
    ("the image build failed: {}", "said-engine-image-build"),
    ("a feature cannot be installed: {}", "said-engine-feature"),
    (
        "the workspace cannot start: {}",
        "said-engine-workspace-start",
    ),
    (
        "{} exists but is not this workspace's; remove or rename it",
        "said-engine-not-this-workspace",
    ),
    ("{} failed with exit code {}", "said-engine-exit-code"),
    (
        "port {} of the workspace does not answer: {}",
        "said-engine-port-silent",
    ),
    (
        "the workspace has {} connections open already",
        "said-engine-connections-open",
    ),
    (
        "the build context is larger than 512 MiB; list large folders in .dockerignore",
        "said-engine-context-large",
    ),
    (
        "the path {} is too long for the build context",
        "said-engine-path-long",
    ),
    ("{} is larger than 1 MiB", "said-engine-file-large"),
    ("{} does not hold an object", "said-engine-no-object"),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-queue-*
const QUEUE: &[(&str, &str)] = &[
    ("a queued message needs text or a chip", "said-queue-empty"),
    ("a queued message has at most {} chips", "said-queue-chips"),
    ("The queue is full ({})", "said-queue-full"),
    ("no queued message {}", "said-queue-missing"),
    (
        "no removed queued message to put back",
        "said-queue-nothing-back",
    ),
    ("no session {}", "said-queue-no-session"),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-tickets-*
const TICKETS: &[(&str, &str)] = &[
    (
        "a name has 1 to {} characters without control characters: `{}`",
        "said-tickets-name-length",
    ),
    (
        "`{}` is neither `person:<name>` nor `agent:<name>`",
        "said-tickets-person-agent",
    ),
    (
        "`{}` has 1 to {} characters, not {}",
        "said-tickets-field-chars",
    ),
    (
        "`{}` is one line without control characters",
        "said-tickets-field-line",
    ),
    ("`{}` has {} to {} bytes", "said-tickets-field-bytes"),
    (
        "a label has 1 to {} characters without white space: `{}`",
        "said-tickets-label",
    ),
    (
        "a `commit` link is 7 to 64 hexadecimal digits: `{}`",
        "said-tickets-commit-link",
    ),
    (
        "a `ticket` link names an item by its id: `{}`",
        "said-tickets-ticket-link",
    ),
    ("`{}` is no address", "said-tickets-no-address"),
    ("at most {} labels", "said-tickets-labels-max"),
    ("at most {} criteria", "said-tickets-criteria-max"),
    ("at most {} links", "said-tickets-links-max"),
    ("no item with the id `{}`", "said-tickets-no-id"),
    ("no item with the key `{}`", "said-tickets-no-key"),
    (
        "`{}` names {} items: {}; give more characters",
        "said-tickets-many-keys",
    ),
    (
        "an item cannot depend on itself",
        "said-tickets-self-depend",
    ),
    (
        "`depends_on` names no item of the store: `{}`",
        "said-tickets-no-depend",
    ),
    (
        "an item cannot be its own parent",
        "said-tickets-own-parent",
    ),
    (
        "`parent` names no item of the store: `{}`",
        "said-tickets-no-parent",
    ),
    (
        "the parents would form a cycle",
        "said-tickets-parent-cycle",
    ),
    (
        "the dependencies would form a cycle: {}",
        "said-tickets-cycle",
    ),
    (
        "the dependencies would form a cycle across projects: {} (SPEC-0373 behaviour 9)",
        "said-tickets-cycle-across",
    ),
    (
        "`iteration` names no iteration of the store: `{}`",
        "said-tickets-no-iteration",
    ),
    (
        "`{}` cannot go to `{}`; it can go to: {}",
        "said-tickets-cannot-go",
    ),
    (
        "`assigned` needs an assignee",
        "said-tickets-needs-assignee",
    ),
    (
        "`done` needs every acceptance criterion met; not met: {}",
        "said-tickets-criteria-open",
    ),
    (
        "{} waits for {}; finish them or remove the dependencies first (SPEC-0359 behaviour 5)",
        "said-tickets-waits",
    ),
    ("an item `{}` exists already", "said-tickets-item-exists"),
    ("the item `{}` is gone", "said-tickets-item-gone"),
    (
        "an attachment's name has 1 to {} letters, digits, `.`, `-`, `_` or spaces and does not start with `.`: `{}`",
        "said-tickets-file-name",
    ),
    (
        "an item has at most {} attachments",
        "said-tickets-files-max",
    ),
    (
        "{} has an attachment `{}` already; an attachment never changes, choose another name",
        "said-tickets-file-exists",
    ),
    ("Folder not found", "said-tickets-folder"),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-window-*
const WINDOW: &[(&str, &str)] = &[
    (
        "System notifications need Ferris IDEA started as the app (Ferris IDEA.app); this run has no app bundle.",
        "said-window-no-bundle",
    ),
    (
        "macOS asks once whether Ferris IDEA may notify you, when the first notification is due.",
        "said-window-not-asked",
    ),
    (
        "Notifications for Ferris IDEA are turned off in System Settings › Notifications.",
        "said-window-denied",
    ),
    (
        "macOS reported an unknown notification permission ({}).",
        "said-window-unknown-permission",
    ),
    (
        "macOS could not show notifications ({}).",
        "said-window-notify-failed",
    ),
    (
        "no cockpit source is registered in this build",
        "said-window-no-cockpit",
    ),
    (
        "no change-set source is registered in this build",
        "said-window-no-change-sets",
    ),
    // Refusals of a remote project, which are the answers of an MCP tool too.
    // i18n-id: d2-ssh-absolute d2-ssh-no-settings
    (
        "the folder must be an absolute path on the host",
        "d2-ssh-absolute",
    ),
    (
        "no settings folder for remote projects",
        "d2-ssh-no-settings",
    ),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-lang-*
const LANGUAGE: &[(&str, &str)] = &[
    ("no usable language server for {}", "said-lang-none"),
    ("No {} language server: {}", "said-lang-none-of"),
    ("{}: {} not found (install: {})", "said-lang-missing-for"),
    ("{} not found (install: {})", "said-lang-missing"),
    (
        "could not start language server `{}`: {}",
        "said-lang-no-start",
    ),
    (
        "the language server did not answer within {} s",
        "said-lang-silent",
    ),
    ("the language server stopped", "said-lang-stopped"),
    ("the language server stopped: {}", "said-lang-stopped-why"),
    (
        "{} (TypeScript 7 brings its own language server)",
        "said-lang-install-ts",
    ),
    (
        "install clangd (Xcode command line tools, `brew install llvm` or the distribution's clangd package)",
        "said-lang-install-clangd",
    ),
    (
        "build {} and put a `groovy-language-server` start script on the PATH",
        "said-lang-install-groovy",
    ),
    (
        "install Eclipse JDT Language Server (`brew install jdtls` or the distribution's package; needs the JDK it was built for)",
        "said-lang-install-jdtls",
    ),
    (
        "npm install -g @taplo/cli (or cargo install taplo-cli --features lsp)",
        "said-lang-install-taplo",
    ),
    (
        "install Xcode or the Swift toolchain (swift.org), which bring sourcekit-lsp",
        "said-lang-install-swift",
    ),
    ("download {} from {}", "said-lang-install-download"),
    (
        "download the lemminx binary from the vscode-xml releases (github.com/redhat-developer/vscode-xml)",
        "said-lang-install-lemminx",
    ),
    (
        r#"install R and the languageserver package (install.packages("languageserver"))"#,
        "said-lang-install-r",
    ),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-python-*
const PYTHON: &[(&str, &str)] = &[
    ("chosen in the settings", "said-python-settings"),
    (
        "active virtual environment (VIRTUAL_ENV)",
        "said-python-venv-active",
    ),
    (
        "virtual environment in the project",
        "said-python-venv-project",
    ),
    (".python-version asks for {}", "said-python-version-file"),
    (
        "active conda environment (CONDA_PREFIX)",
        "said-python-conda",
    ),
    ("first interpreter on PATH", "said-python-path"),
    ("newest pyenv version", "said-python-pyenv"),
    (
        "the selected interpreter ({}) does not satisfy requires-python {}",
        "said-python-too-old",
    ),
    (
        "the version of the selected interpreter is only known after starting it",
        "said-python-version-later",
    ),
    (
        "the selected interpreter is not an environment; installed packages are not checked",
        "said-python-no-env",
    ),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-cockpit-*
const COCKPIT: &[(&str, &str)] = &[
    (
        "no settings folder is known, so there is no test history",
        "said-cockpit-no-tests-folder",
    ),
    (
        "no test run of this project finished in the period",
        "said-cockpit-no-test-run",
    ),
    (
        "Ferris IDEA keeps no record of builds yet; the test runs (tile tests) and a configured CI are the later sources",
        "said-cockpit-no-builds",
    ),
    (
        "no readable coverage report: looked for {}",
        "said-cockpit-no-coverage",
    ),
    (
        "no Cargo.lock or package-lock.json with registry packages at the project's root",
        "said-cockpit-no-lock",
    ),
    (
        "no local copy of advisories in {}; Ferris IDEA does not download one in this version (put OSV JSON records there)",
        "said-cockpit-no-advisories-in",
    ),
    (
        "no local copy of advisories; Ferris IDEA does not download one in this version (put OSV JSON records there)",
        "said-cockpit-no-advisories",
    ),
    (
        "the project is not in a Git repository",
        "said-cockpit-no-git",
    ),
    ("the repository has no branches", "said-cockpit-no-branches"),
    ("the main branch has no commits", "said-cockpit-no-commits"),
    ("the tags could not be read: {}", "said-cockpit-tags-unread"),
    (
        "fewer than two deployments (tags matching {}) up to as_of",
        "said-cockpit-few-deployments",
    ),
    (
        "no settings folder is known, so there is no query history",
        "said-cockpit-no-queries-folder",
    ),
    (
        "No database connection in this project",
        "said-cockpit-no-connection",
    ),
    ("No statement in the period", "said-cockpit-no-statement"),
    (
        "no settings folder is known, so there is no ticket store",
        "said-cockpit-no-tickets-folder",
    ),
    (
        "the ticket store has no item up to as_of",
        "said-cockpit-no-tickets",
    ),
    (
        "no settings folder is known, so there is no session history",
        "said-cockpit-no-sessions-folder",
    ),
    (
        "no agent session of this project started in the period",
        "said-cockpit-no-session",
    ),
    (
        "no connected service: connect a GitHub repository in the cockpit's settings (off by default)",
        "said-cockpit-no-service",
    ),
    (
        "no cache folder is known for the snapshot",
        "said-cockpit-no-cache",
    ),
    (
        "{} has not been fetched up to as_of; Refresh fetches it",
        "said-cockpit-not-fetched",
    ),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-memory-*
const MEMORY: &[(&str, &str)] = &[
    (
        "{}: lies inside the workspace and is not used",
        "said-memory-inside-workspace",
    ),
    ("{}: entry {} is left out: {}", "said-memory-entry-left-out"),
    ("memory entry {} left out: {}", "said-memory-graph-left-out"),
    ("{}: node {} is left out: {}", "said-memory-node-left-out"),
    ("{}: edge {} is left out: {}", "said-memory-edge-left-out"),
    (
        "{}: belongs to the workspace {}",
        "said-memory-other-workspace",
    ),
    (
        "{}: holds more than {} nodes or {} edges",
        "said-memory-too-large",
    ),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-cs-*
const CHANGE_SETS: &[(&str, &str)] = &[
    ("conflict: {}; nothing was written", "said-cs-conflict"),
    ("{} changed since the edit was proposed", "said-cs-edited"),
    ("{} changed since the set wrote it", "said-cs-written"),
    ("{}: hunk {} was rejected", "said-cs-rejected-hunk"),
    ("{} is not in the set", "said-cs-not-in-set"),
    (
        "{} is not an applied file of the set",
        "said-cs-not-applied",
    ),
    ("no change set `{}`", "said-cs-unknown"),
    (
        "change set {} was begun in {}, not in this workspace; nothing was done",
        "said-cs-elsewhere",
    ),
    (
        "conflict: {} differ from HEAD in the workspace; commit or set aside those changes, then integrate {} again; nothing was made",
        "said-cs-differs",
    ),
];
// not-shown-to-here

// not-shown-from: the sentences of the crate, compared; shown are the messages
// i18n-id: said-java-why-*
// "chosen in the settings" is a sentence of the Python table already.
const JAVA: &[(&str, &str)] = &[
    ("matches the project's Java {}", "said-java-why-matches"),
    (
        "is the closest newer JDK for the project's Java {}",
        "said-java-why-newer",
    ),
    ("java on PATH", "said-java-why-path"),
    ("newest installed JDK", "said-java-why-newest"),
];
// i18n-id: said-host-*
// A remote host's backend (`session`, `host`) refuses with these.
const HOST: &[(&str, &str)] = &[
    ("no run configuration {}", "said-host-no-run-config"),
    (
        "the host project is not in a Git repository",
        "said-host-no-git",
    ),
    (
        "the repository has no working tree",
        "said-host-no-work-tree",
    ),
    (
        "the session has no connection now",
        "said-host-no-connection",
    ),
    ("no workspace", "said-host-no-workspace"),
    ("the backend is ending", "said-host-ending"),
    ("nothing to run at {}", "said-host-nothing-to-run"),
    ("{} cannot be debugged", "said-host-no-debug"),
    (
        "a page cannot be debugged on the host: it has no browser for this window",
        "said-host-no-browser",
    ),
    ("save the text first", "said-host-save-first"),
    (
        "this session belongs to another device",
        "said-host-other-device",
    ),
    ("{} is not a folder", "said-host-not-folder"),
];
// not-shown-to-here

/// Every table.
const TABLES: &[&[(&str, &str)]] = &[
    AI,
    CHANGE_SETS,
    COCKPIT,
    DATA,
    ENGINE,
    HOST,
    JAVA,
    LANGUAGE,
    MEMORY,
    PYTHON,
    QUEUE,
    TICKETS,
    WINDOW,
];

/// The values where `pattern`, with `{}` for each, is `text`.
pub(crate) fn parts<'a>(pattern: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let mut literals = pattern.split("{}");
    let mut rest = text.strip_prefix(literals.next()?)?;
    let mut literals = literals.peekable();
    let mut found = Vec::new();
    while let Some(literal) = literals.next() {
        if literals.peek().is_none() {
            found.push(rest.strip_suffix(literal)?);
            return Some(found);
        }
        let at = rest.find(literal)?;
        found.push(&rest[..at]);
        rest = &rest[at + literal.len()..];
    }
    rest.is_empty().then_some(found)
}

/// The message of `english` and its values: of all sentences that fit, the one that says most.
fn found(english: &str) -> Option<(&'static str, Vec<&str>)> {
    TABLES
        .iter()
        .flat_map(|table| table.iter())
        .filter_map(|(pattern, id)| {
            let values = parts(pattern, english)?;
            Some((pattern.len() - 2 * values.len(), *id, values))
        })
        .max_by_key(|(literal, ..)| *literal)
        .map(|(_, id, values)| (id, values))
}

/// `english`, a sentence of another crate, in the window's language.
pub(crate) fn said(english: &str) -> String {
    // The security sentences have protected messages of their own.
    if let Some(text) = crate::remote_words::said(english) {
        return text;
    }
    let Some((id, values)) = found(english) else {
        return english.to_owned();
    };
    // A value can be a sentence of a crate itself.
    let values: Vec<String> = values.into_iter().map(said).collect();
    let args: Vec<(&str, Arg<'_>)> = ["a", "b", "c"]
        .into_iter()
        .zip(&values)
        .map(|(name, value)| (name, Arg::from(value)))
        .collect();
    if args.is_empty() {
        message(id)
    } else {
        message_with(id, &args)
    }
}

/// Why a layout action was refused, in the window's language; the MCP tool keeps the English.
pub(crate) fn layout_error(e: &ferris_idea_ui::window_layouts::LayoutError) -> String {
    use ferris_idea_ui::window_layouts::{LayoutError, MAX_LAYOUTS, MAX_NAME};
    match e {
        LayoutError::Empty => ferris_idea_i18n::t!("f2-layout-empty"),
        LayoutError::TooLong => ferris_idea_i18n::t!("f2-layout-long", max = MAX_NAME),
        LayoutError::Separator => ferris_idea_i18n::t!("f2-layout-separator"),
        LayoutError::Control => ferris_idea_i18n::t!("f2-layout-control"),
        LayoutError::Reserved => ferris_idea_i18n::t!("f2-layout-reserved"),
        LayoutError::Taken(name) => ferris_idea_i18n::t!("f2-layout-taken", name = name.as_str()),
        LayoutError::Unknown(name) => {
            ferris_idea_i18n::t!("f2-layout-unknown", name = name.as_str())
        }
        LayoutError::DefaultLayout => ferris_idea_i18n::t!("f2-layout-default"),
        LayoutError::Selected(name) => {
            ferris_idea_i18n::t!("f2-layout-selected", name = name.as_str())
        }
        LayoutError::Full => ferris_idea_i18n::t!("f2-layout-full", max = MAX_LAYOUTS),
    }
}

/// Why the layouts file could not be used, in the window's language.
pub(crate) fn layout_problem(problem: &ferris_idea_ui::window_layouts::Problem) -> String {
    use ferris_idea_ui::window_layouts::{LAYOUTS_VERSION, Problem};
    match problem {
        Problem::Newer(found) => ferris_idea_i18n::t!(
            "f2-layout-newer",
            found = found.to_string(),
            read = LAYOUTS_VERSION.to_string()
        ),
        Problem::Broken(why) => ferris_idea_i18n::t!("f2-layout-broken", why = why.as_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each sentence has its message, and in English the message is the sentence.
    #[test]
    fn the_english_message_is_the_sentence() {
        for (pattern, id) in TABLES.iter().flat_map(|table| table.iter()) {
            let mut english = (*pattern).to_owned();
            for value in ["x", "y", "z"] {
                english = english.replacen("{}", value, 1);
            }
            assert_eq!(said(&english), english, "{id}");
            assert_eq!(
                found(&english).map(|(found, _)| found),
                Some(*id),
                "{english}"
            );
        }
    }

    /// What the languages crate and the change-set call say has a sentence in a table.
    #[test]
    fn what_a_missing_server_says_is_known() {
        use ferris_idea_languages::lsp::LspError;
        let start = LspError::Start {
            command: "x".into(),
            message: "y".into(),
        };
        for e in [
            start,
            LspError::NoServer("typescript: x not found (install: y)".into()),
            LspError::Timeout("textDocument/definition".into(), 10),
            LspError::Closed(String::new()),
            LspError::Closed("why".into()),
        ] {
            assert!(found(&e.to_string()).is_some(), "{e}");
        }
        assert!(found("typescript: x not found (install: y)").is_some());
        let none = crate::change_sets_model::NO_SOURCE;
        assert!(found(none).is_some(), "{none}");
    }

    /// The crates' own values have a sentence in a table: a changed one is seen here.
    #[test]
    fn what_the_ai_crate_says_is_known() {
        use ferris_idea_ai::AiError;
        use ferris_idea_ai::claude_plan::Reason;
        let mut said_by_the_crate: Vec<String> = [
            AiError::Disabled,
            AiError::NotConfigured,
            AiError::ClaudePlan,
            AiError::ClaudePlanCompletion,
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        said_by_the_crate.extend(
            [
                Reason::NotInstalled,
                Reason::VersionUnreadable,
                Reason::NotSignedIn,
                Reason::SignedOut,
                Reason::SessionLimit(2),
                Reason::BridgeFailed,
                Reason::NoAnswer,
                Reason::NoFirstAnswer,
                Reason::Cancelled,
            ]
            .iter()
            .map(Reason::sentence),
        );
        for sentence in said_by_the_crate {
            assert!(found(&sentence).is_some(), "{sentence}");
        }
    }

    /// SPEC-0369 behaviour 14: a failure of a container engine, a cluster or a remote host is said
    /// in every language, with the names and the other program's words in it.
    #[test]
    fn every_engine_sentence_is_said_in_every_language_with_its_values() {
        for tag in ["de", "zh-CN", "bg"] {
            let catalogue = ferris_idea_i18n::Catalog::new(tag);
            for (pattern, id) in ENGINE {
                let values = ["Vaaa", "Vbbb", "Vccc"];
                let args: Vec<(&str, Arg<'_>)> = ["a", "b", "c"]
                    .into_iter()
                    .zip(values)
                    .take(pattern.matches("{}").count())
                    .map(|(name, value)| (name, Arg::from(value)))
                    .collect();
                let shown = catalogue.format(id, &args);
                for (_, value) in &args.iter().zip(values).collect::<Vec<_>>() {
                    assert!(shown.contains(value), "{id} {tag}: {shown}");
                }
                // A program's own name in front may be all there is.
                if !matches!(*pattern, "ssh: {}" | "kubectl: {}") {
                    let mut english = (*pattern).to_owned();
                    for value in values {
                        english = english.replacen("{}", value, 1);
                    }
                    assert_ne!(shown, english, "{id} {tag}");
                }
            }
        }
    }

    /// SPEC-0369 behaviour 14: the cockpit's reasons, the problems of the Memory and Knowledge
    /// files, the refusals of Change Sets and those of a remote host are said in every language, with their values.
    #[test]
    fn reasons_and_problems_are_said_in_every_language_with_their_values() {
        for tag in ["de", "zh-CN", "bg"] {
            let catalogue = ferris_idea_i18n::Catalog::new(tag);
            for (pattern, id) in [COCKPIT, MEMORY, CHANGE_SETS, HOST].concat() {
                let values = ["Vaaa", "Vbbb", "Vccc"];
                let args: Vec<(&str, Arg<'_>)> = ["a", "b", "c"]
                    .into_iter()
                    .zip(values)
                    .take(pattern.matches("{}").count())
                    .map(|(name, value)| (name, Arg::from(value)))
                    .collect();
                let mut english = pattern.to_owned();
                for value in values {
                    english = english.replacen("{}", value, 1);
                }
                let shown = catalogue.format(id, &args);
                assert_ne!(shown, english, "{id} {tag}");
                for value in &values[..args.len()] {
                    assert!(shown.contains(value), "{id} {tag}: {shown}");
                }
            }
        }
    }

    /// A list of conflicts of one file is said whole, the file's own sentence too.
    #[test]
    fn a_refusal_with_a_reason_inside_keeps_the_english_words_in_english() {
        let english = "conflict: a.rs changed since the set wrote it; nothing was written";
        assert_eq!(said(english), english);
    }
}
