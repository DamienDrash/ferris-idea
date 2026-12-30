### The diff viewer: its header, the names of its two sides and its settings (SPEC-0084).

diff-previous = Previous Difference
diff-next = Next Difference
diff-count = Differences
diff-none = No differences
diff-some =
    { $n ->
        [one] 1 difference
       *[other] { $n } differences
    }
diff-side-by-side = Side-by-side
diff-unified = Unified
diff-keys = F7 / ⇧F7 next / previous · U view · Esc closes
diff-back = Back to the request

## Names of the sides, and titles of the viewer
diff-working-copy = Working copy
diff-current = Current
diff-before = Before { $time }
diff-stash-base = Base
diff-stash = Stash
diff-stash-title =
    { $n ->
        [one] { $stash }: { $message } — 1 file
       *[other] { $stash }: { $message } — { $n } files
    }
diff-clipboard = Clipboard
diff-selection = { $name } (selection)
diff-versus = { $left } vs { $right }
diff-with-worktree = Differences between { $revision } and the working tree

## What an agent changed in one turn
diff-turn-of-file = { $path } — turn { $turn }
diff-turn =
    { $n ->
        [one] Turn { $turn } — 1 file
       *[other] Turn { $turn } — { $n } files
    }
diff-turn-before = Before turn { $turn }
diff-turn-after = After turn { $turn }
diff-turn-by = Changed by { $name } in turn { $turn }
diff-turn-no-text = (binary or not recorded)

## The settings popup
diff-settings = Diff Settings
diff-settings-side-by-side = Side-by-side viewer
diff-settings-unified = Unified viewer
