### Reasons of the cockpit, problems of the Memory and Knowledge files, refusals of Change Sets (SPEC-0369 behaviour 14)

said-cockpit-no-tests-folder = no settings folder is known, so there is no test history
said-cockpit-no-test-run = no test run of this project finished in the period
said-cockpit-no-builds = Ferris IDEA keeps no record of builds yet; the test runs (tile tests) and a configured CI are the later sources
said-cockpit-no-coverage = no readable coverage report: looked for { $a }
said-cockpit-no-lock = no Cargo.lock or package-lock.json with registry packages at the project's root
said-cockpit-no-advisories-in = no local copy of advisories in { $a }; Ferris IDEA does not download one in this version (put OSV JSON records there)
said-cockpit-no-advisories = no local copy of advisories; Ferris IDEA does not download one in this version (put OSV JSON records there)
said-cockpit-no-git = the project is not in a Git repository
said-cockpit-no-branches = the repository has no branches
said-cockpit-no-commits = the main branch has no commits
said-cockpit-tags-unread = the tags could not be read: { $a }
said-cockpit-few-deployments = fewer than two deployments (tags matching { $a }) up to as_of
said-cockpit-no-queries-folder = no settings folder is known, so there is no query history
said-cockpit-no-connection = No database connection in this project
said-cockpit-no-statement = No statement in the period
said-cockpit-no-tickets-folder = no settings folder is known, so there is no ticket store
said-cockpit-no-tickets = the ticket store has no item up to as_of
said-cockpit-no-sessions-folder = no settings folder is known, so there is no session history
said-cockpit-no-session = no agent session of this project started in the period
said-cockpit-no-service = no connected service: connect a GitHub repository in the cockpit's settings (off by default)
said-cockpit-no-cache = no cache folder is known for the snapshot
said-cockpit-not-fetched = { $a } has not been fetched up to as_of; Refresh fetches it

said-memory-inside-workspace = { $a }: lies inside the workspace and is not used
said-memory-entry-left-out = { $a }: entry { $b } is left out: { $c }
said-memory-graph-left-out = memory entry { $a } left out: { $b }
said-memory-node-left-out = { $a }: node { $b } is left out: { $c }
said-memory-edge-left-out = { $a }: edge { $b } is left out: { $c }
said-memory-other-workspace = { $a }: belongs to the workspace { $b }
said-memory-too-large = { $a }: holds more than { $b } nodes or { $c } edges

said-cs-conflict = conflict: { $a }; nothing was written
said-cs-edited = { $a } changed since the edit was proposed
said-cs-written = { $a } changed since the set wrote it
said-cs-rejected-hunk = { $a }: hunk { $b } was rejected
said-cs-not-in-set = { $a } is not in the set
said-cs-not-applied = { $a } is not an applied file of the set
said-cs-unknown = no change set `{ $a }`
said-cs-elsewhere = change set { $a } was begun in { $b }, not in this workspace; nothing was done
said-cs-differs = conflict: { $a } differ from HEAD in the workspace; commit or set aside those changes, then integrate { $b } again; nothing was made
said-java-why-matches = matches the project's Java { $a }
said-java-why-newer = is the closest newer JDK for the project's Java { $a }
said-java-why-path = java on PATH
said-java-why-newest = newest installed JDK
