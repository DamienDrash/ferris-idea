### The branch popup (SPEC-0068 behaviour 39).

branches-filter = Filter branches
## The headings
branches-recent = Recent
branches-local = Local
branches-remote = Remote
branches-tags = Tags
branches-tags-count = Tags ({ $n })
branches-rebase-waits = Rebase in progress
branches-cherry-pick-waits = Cherry-pick in progress
branches-merge-waits = Merge in progress

## A waiting operation, in the popup and on the branch button
branches-continue-rebase = Continue Rebase
branches-continue-cherry-pick = Continue Cherry-pick
branches-continue-merge = Continue Merge
branches-skip = Skip Commit
branches-rebasing = Rebasing { $branch }
branches-merging = Merging { $branch }
branches-cherry-picking = Cherry-picking

## The rows
branches-checkout-revision = Checkout Tag or Revision…
branches-gone = { $upstream } (gone)
branches-current = current
branches-clear = Clear
branches-keys = ↩ Checkout · → More · ⌥↩ Rebase onto · ⌘↩ Merge into current

## What can be done with a branch or a tag
branches-checkout = Checkout
branches-new = New Branch…
branches-new-from = New Branch from '{ $branch }'…
branches-rename = Rename…
branches-checkout-rebase = Checkout and Rebase onto '{ $current }'
branches-rebase-onto = Rebase '{ $current }' onto '{ $branch }'
branches-merge-into = Merge '{ $branch }' into '{ $current }'
branches-compare = Compare with '{ $current }'
branches-diff-tree = Show Diff with Working Tree
branches-favorite = Mark as Favorite
branches-unfavorite = Unmark as Favorite

## Typing a name
branches-name-new = Name of the new branch, then Enter
branches-name-new-from = Name of the new branch from '{ $from }', then Enter
branches-name-rename = New name of '{ $old }', then Enter
branches-name-revision = Tag, branch or commit to check out, then Enter
branches-do-new = New Branch '{ $name }'
branches-do-new-from = New Branch '{ $name }' from '{ $from }'
branches-do-rename = Rename '{ $old }' to '{ $name }'
branches-do-revision = Checkout '{ $name }' (detached HEAD)

## What a screen reader hears
branches-title = Branches
branches-more = More about { $name }
branches-is-favorite = favorite
branches-ahead = { $n } ahead
branches-behind = { $n } behind
