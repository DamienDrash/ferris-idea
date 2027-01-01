### Annotations, commit history, database outcomes and copies to a host (SPEC-0063, SPEC-0340, SPEC-0191)

git-run-not-started = Not started: { $name }
git-run-no-settings = no settings folder
git-bad-regex = Invalid regular expression: { $why }
git-blame-not-committed = not committed
git-blame-no-editor = Open a file to annotate it
git-blame-uncommitted = Not committed yet
git-blame-changed = This line changed since the last commit.
git-blame-click = Click to show the commit in the Git log
git-blame-no-repository = Cannot annotate: { $file } is not in a Git repository
git-blame-untracked = Cannot annotate: { $file } is not tracked by Git
git-blame-no-version = Cannot annotate: { $file } has no committed version yet
git-blame-failed = Cannot annotate { $file }: { $why }
git-history-empty = No commit messages in the history of this project yet
git-history-no-remote = Commit Message History is not available in a remote project yet
git-history-unread = The commit message history ({ $file }) was not read: { $why }. It starts empty with the next commit
git-history-not-saved = The commit message was not added to the history ({ $file }): { $why }
git-db-copy-failed-at = Copy failed at statement { $n }: { $why } ({ $statement })
git-db-copy-failed = Copy failed: { $why }
git-db-copied = Table copied
git-db-copied-rows =
    { $n ->
        [one] Table copied: { $n } row(s)
       *[other] Table copied: { $n } row(s)
    }
git-db-plan =
    { $n ->
        [one] Plan of { $first }: { $n } step(s)
       *[other] Plan of { $first }: { $n } step(s)
    }
git-db-plan-failed = Plan of { $first }: { $why }
git-db-compared = Compared `{ $source }` with `{ $target }`: { $differences } difference(s), { $statements } statement(s)
git-db-compared-left = Compared `{ $source }` with `{ $target }`: { $differences } difference(s), { $statements } statement(s), { $left } destructive left out
git-db-next-transaction = Could not start the next transaction: { $why }
git-db-committed =
    { $n ->
        [one] { $n } change(s) committed
       *[other] { $n } change(s) committed
    }
git-db-change-failed = change { $n } failed, nothing was changed: { $why }
git-db-nothing-changed = nothing was changed: { $why }
git-db-exported = Exported `{ $name }` to { $path }
git-db-exported-with = Exported `{ $name }` to { $path } with { $file }
git-db-exported-left = Exported `{ $name }` to { $path }; left out: { $left }
git-db-exported-both = Exported `{ $name }` to { $path } with { $file }; left out: { $left }
