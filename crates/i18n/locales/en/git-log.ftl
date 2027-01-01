### The Git log: filters, list, details, the menu of a commit (SPEC-0086). Reset and Drop stand in git-asks.ftl.

## The filters
git-log-filter-text = Text or hash
git-log-filter-branch = Branch
git-log-filter-user = User
git-log-filter-date = Date
git-log-filter-paths = Paths
git-log-filter-set = { $filter }: { $choice }
git-log-filter-by-branch = Filter by branch
git-log-filter-by-user = Filter by user
git-log-filter-by-date = Filter by date
git-log-filter-by-paths = Filter by paths
git-log-filter-change = Click to change; × removes this filter
git-log-filter-many-paths = { $n } paths
git-log-filter-all = All
git-log-filter-day = Last 24 hours
git-log-filter-week = Last 7 days
git-log-filter-month = Last 30 days
git-log-filter-year = Last 365 days
git-log-filter-add-path = Add { $path }
git-log-filter-remove-path = Remove { $path }
git-log-filter-clear = Clear
git-log-filter-type-path = Type a path, Enter adds it
git-log-filter-narrow = Type to narrow

## The list
git-log-loading = Loading…
git-log-filtering = Filtering…
git-log-bad-regex = Invalid regular expression: { $error }
git-log-none-match = No commits match the filters
git-log-none = No commits
git-log-today = Today { $clock }
git-log-yesterday = Yesterday { $clock }

## The details of a commit
git-log-select = Select a commit to see its changes and details
git-log-written = { $commit } { $author } <{ $email }> on { $date }
git-log-committed-by = committed by { $name }
git-log-parents = Parents: { $parents }

## The branches pane
git-log-new-branch-from = New branch from { $start }
git-log-filter-branches = Filter branches
git-log-current = HEAD (Current Branch)

## The menu of a commit
git-log-do-copy-revision = Copy Revision Number
git-log-do-copy-patch = Copy as Patch
git-log-do-cherry-pick = Cherry-Pick
git-log-do-checkout = Checkout Revision
git-log-do-show-repository = Show Repository at Revision
git-log-do-compare-local = Compare with Local
git-log-do-show-diff = Show Diff
git-log-do-revert = Revert Commit
git-log-do-undo = Undo Commit
git-log-do-edit-message = Edit Commit Message…
git-log-do-fixup = Fixup…
git-log-do-squash = Squash Into…
git-log-do-rebase-from-here = Interactively Rebase from Here…
git-log-do-push-up-to = Push All up to Here…
git-log-do-new-branch = New Branch…
git-log-do-new-tag = New Tag…
git-log-do-go-to-child = Go to Child Commit
git-log-do-go-to-parent = Go to Parent Commit
git-log-branch = Branch '{ $branch }'
git-log-checkout = Checkout
git-log-checkout-at = Checkout at { $commit }
git-log-revision = Revision '{ $commit }'

## Why an entry of the menu cannot be chosen
git-log-why-not-on-branch = the commit is not on the current branch
git-log-why-pushed = the commit is pushed already; rewriting it would change published history
git-log-why-merges-after = merge commits follow it on the branch; interactive rebase keeps only linear history
git-log-why-merge = it is a merge commit
git-log-why-root = the first commit has no parent
git-log-why-already-there = the commit is already on the current branch
git-log-why-no-branch-to-reset = HEAD is detached: there is no branch to reset
git-log-why-already-here = the current branch already points at this commit
git-log-why-only-latest = only the latest commit of the current branch can be undone
git-log-why-pushed-revert = the commit is pushed already; revert it instead
git-log-why-no-branch-to-push = HEAD is detached: there is no branch to push
git-log-why-pushed-already = the commit is pushed already
git-log-why-no-child = no listed commit is a child of it

## Naming a branch or a tag
git-log-rename = Rename { $branch }
git-log-new-branch-at = New branch at { $commit }
git-log-new-tag-at = New tag at { $commit }
git-log-branch-name = Name of the branch
git-log-tag-name = Name of the tag
git-log-name-keys = Enter creates · Escape goes back
git-log-bad-branch = "{ $name }" is not a valid branch name
git-log-bad-tag = "{ $name }" is not a valid tag name
git-log-branch-exists = the branch { $name } already exists
git-log-tag-exists = the tag { $name } already exists

## What a screen reader hears
git-log-commits = Commits
git-log-files = Changed files
git-log-details = Details of the commit
git-log-remove-this = Remove: { $filter }
git-log-file-added = added
git-log-file-deleted = deleted
git-log-file-modified = modified
git-log-file-renamed = renamed
git-log-file-type = type changed
git-log-file-conflict = in conflict
