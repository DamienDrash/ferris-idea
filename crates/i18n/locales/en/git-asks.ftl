### Git operations that can lose work: push with force, reset, rollback, deleting a branch or a stash
### (SPEC-0109, SPEC-0144, SPEC-0150, SPEC-0106, SPEC-0068).
### protected: bundled texts only

## The Push dialog; its switch turns the push into one with force.

git-asks-push-title = Push { $branch } → { $remote }/{ $target }
git-asks-push-title-new = Push { $branch } → { $remote }/{ $target } (new)
git-asks-push-title-upto = Push { $branch } up to { $commit } → { $remote }/{ $target }
git-asks-push-title-upto-new = Push { $branch } up to { $commit } → { $remote }/{ $target } (new)
git-asks-push = Push
git-asks-push-none = No commits to push (as of the last fetch)
git-asks-push-target = Target branch
git-asks-push-tags = Push tags (⌥T)
git-asks-push-force = Force push, only if unchanged since fetch (⌥F)
git-asks-push-forced = Force Push
git-asks-push-force-off = Force push is switched off in Settings › Version Control
git-asks-push-force-protected = { $branch } is a protected branch and is never force pushed (Settings › Version Control)
git-asks-cancel = Cancel

## The dialog Update Project; its third choice gives up local commits.

git-asks-update-title = Update Project
git-asks-update-merge = Merge incoming changes into the current branch (⌥M)
git-asks-update-rebase = Rebase the current branch on top of incoming changes (⌥R)
git-asks-update-reset =
    { $n ->
        [0] Reset the current branch to its upstream (no local commits to lose) (⌥E)
        [one] Reset the current branch to its upstream, giving up 1 local commit (⌥E)
       *[other] Reset the current branch to its upstream, giving up { $n } local commits (⌥E)
    }
git-asks-update-note = Local changes are stashed and restored around a rebase or reset. Enter updates, Escape cancels.
git-asks-update = Update

## Rolling files back to the last commit.

git-asks-rollback-choose = Rollback: check the files
git-asks-rollback-one = Roll back the changes of { $file }?
git-asks-rollback-many =
    { $n ->
        [one] Roll back the changes of { $n } file?
       *[other] Roll back the changes of { $n } files?
    }
git-asks-rollback-files =
    { $n ->
        [one] Rollback 1 file
       *[other] Rollback { $n } files
    }
git-asks-rollback-lost =
    { $n ->
        [one] Roll back 1 file to the last commit? Local changes are lost.
       *[other] Roll back { $n } files to the last commit? Local changes are lost.
    }
git-asks-rollback-added = Delete local copies of added files
git-asks-rollback = Rollback
git-asks-rollback-more = { $files } and { $n } more
git-asks-rollback-unkept = Local History cannot keep the text of these files, so nothing was rolled back. If you go on, it is gone for good: { $files }
git-asks-rollback-anyway = Roll Back Anyway

## Deleting a merged branch.

git-asks-merged = Merged '{ $branch }' into '{ $into }'
git-asks-branch-keep = Keep '{ $branch }'
git-asks-branch-delete = Delete branch '{ $branch }'

## The stash popup; Delete drops the selected stash at once.

git-asks-stash-changes = Stash Changes
git-asks-stash-untracked = Stash Changes with Untracked Files
git-asks-stash-none = No stashes
git-asks-stash-keys = Stashes · Enter applies, Shift+Enter pops, ⌘D shows changes, Delete drops

## The interactive rebase; it can drop commits. The words of the actions are Git's own.

git-asks-rebase-title = Interactive Rebase onto { $base }
git-asks-rebase-no-earlier = { $commit } has no earlier commit to { $action } into
git-asks-rebase-no-message = reword of { $commit } needs a message
git-asks-rebase-message = New message
git-asks-rebase-keys = P pick · R reword · S squash · F fixup · D drop · ⌥↑/⌥↓ move · Tab files · Enter starts · Escape cancels
git-asks-rebase-start = Start Rebasing
git-asks-rebase-reading = Reading the commit…
git-asks-rebase-committer = committed by { $name }
git-asks-rebase-diff-keys = { $path } — F7/⇧F7 next/previous change, Escape closes
## In the branch popup: deleting a branch; aborting drops the conflicts solved so far.

git-asks-delete-branch = Delete
git-asks-abort-rebase = Abort Rebase
git-asks-abort-cherry-pick = Abort Cherry-pick
git-asks-abort-merge = Abort Merge
## The menu of a commit in the Git log: moving the branch to it, or taking it out of the branch.

git-asks-log-reset = Reset Current Branch to Here…
git-asks-log-reset-title = Reset { $branch } to { $commit }
git-asks-log-soft = Soft — keep the changes staged
git-asks-log-mixed = Mixed — keep the changes unstaged
git-asks-log-hard = Hard — discard the changes (stashed first)
git-asks-log-keep = Keep — keep local changes, refuse if they collide
git-asks-log-drop = Drop Commit
