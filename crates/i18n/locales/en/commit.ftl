### The Commit tool window (SPEC-0063, SPEC-0230).

## The list
commit-changes = Changes
commit-unversioned = Unversioned Files
commit-no-changes = No changes
commit-files =
    { $n ->
        [one] 1 file
       *[other] { $n } files
    }
commit-files-ticked = { $ticked } of { $n } files ticked
commit-group-directory = Directory
commit-group-module = Module

## The message and its options
commit-message = Commit message
commit-amend = Amend last commit
commit-hooks = Run Git hooks
commit-author = Author
commit-author-form = Name <email>

## The buttons
commit-do = Commit
commit-do-amend = Amend Commit
commit-doing = Committing…
commit-and-push = Commit and Push…

## What the window says
commit-check-one = Check at least one file to commit it
commit-nothing-to-roll-back = No changes to roll back
commit-rolled-back = Rolled back { $n } file(s)
commit-blocked = Commit blocked by { $hook } hook ({ $status })
commit-done = Committed { $n } file(s): { $summary }
commit-done-amended = Amended { $n } file(s): { $summary }
