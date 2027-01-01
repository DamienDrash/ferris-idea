### Git operations in the status bar: stash, rebase, merge, fetch, push, update (SPEC-0106, SPEC-0109, SPEC-0144)

git-files-more = { $shown } +{ $count } more
git-note-restored = local changes restored from the smart checkout stash
git-note-waits-rebase = local changes put aside in the stash "{ $stash }" until the rebase is finished
git-note-waits-merge = local changes put aside in the stash "{ $stash }" until the merge is finished
git-note-kept = local changes kept in the stash "{ $stash }": they conflict
git-note-saved = local changes saved first: { $files }
git-checked-out-in = checked out { $branch }
git-host-continue = { $report }; continue in a terminal on the host
git-checked-out = Checked out { $branch }
git-checked-out-unsaved = Checked out { $branch }; unsaved text came along: { $files }
git-checkout-failed = Checkout failed: { $why }
git-both-here = Both versions: here and '{ $branch }'
git-switch-unsaved = Not switched: { $files } could not be saved
git-created-tag = Created tag { $name } at { $short }
git-created-branch = Created branch { $name } at { $short }
git-new-tag-failed = New tag failed: { $why }
git-new-branch-failed = New branch failed: { $why }
git-commit-choose = Choose the files for "{ $message }" and commit
git-fixup-failed = Fixup… failed: { $why }
git-squash-failed = Squash Into… failed: { $why }
git-copied-revision = Copied revision { $short }
git-copied-patch = Copied { $short } as a patch
git-patch-failed = Copy as Patch failed: { $why }
git-no-file-changed = { $short } changes no file
git-show-diff-failed = Show Diff failed: { $why }
git-files-at = Files at { $short }
git-rebase-empty = Interactive rebase: no commits since the base
git-vault-unused = vault not used: { $why }
git-vault-outcome = { $report } · vault: { $outcome }
git-favourite = { $name } marked as favourite
git-unfavourite = { $name } unmarked as favourite
git-favourite-failed = Could not save favourites: { $why }
git-copied-branch = Copied branch name { $branch }
git-no-branch = HEAD is not on a branch
git-no-update-yet = No update in this session yet
git-open-file-first = Open a file of the repository first
git-added = Added { $path } to Git
git-add-failed = Add failed: { $why }
git-rollback-failed = Rollback failed: { $why }
git-rollback-nothing = No changes to roll back
git-rolled-back =
    { $n ->
        [one] Rolled back { $n } file
       *[other] Rolled back { $n } files
    }
git-deleted-by-update = { $path } was deleted by the update
git-why-error = git reported an error
git-why-no-answer = no answer to it
git-why-credentials-host = the remote needs credentials; set up an SSH key or a credential helper on { $host }
