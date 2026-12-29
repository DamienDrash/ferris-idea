### The merge view (SPEC-0101).

merge-title = Merge Conflicts
merge-result = Result

## The two sides
merge-yours-branch = Yours ({ $branch })
merge-yours-rebased = Yours (rebased)
merge-yours-head = Yours (HEAD)
merge-theirs = Theirs
merge-theirs-rebase = Theirs (rebase target)

## The buttons
merge-resolve-simple = Resolve Simple
merge-accept-left = Accept Left
merge-accept-right = Accept Right
merge-take-left = Take the left side of region { $n }
merge-take-right = Take the right side of region { $n }
merge-ignore-left = Ignore the left side of region { $n }
merge-ignore-right = Ignore the right side of region { $n }

## What the header says
merge-no-simple = No simple conflicts
merge-simple-resolved =
    { $n ->
        [one] 1 simple conflict resolved
       *[other] { $n } simple conflicts resolved
    }
merge-no-next = No change after this one
merge-no-previous = No change before this one
merge-still-open =
    { $n ->
        [one] 1 conflict still open
       *[other] { $n } conflicts still open
    }
merge-take-first = Take a side or edit the result first
merge-all-resolved = All conflicts resolved
merge-open-of = { $open } of { $all } conflicts open
merge-changes =
    { $n ->
        [one] 1 change
       *[other] { $n } changes
    }
merge-changes-ignored =
    { $n ->
        [one] 1 change ({ $ignored } ignored)
       *[other] { $n } changes ({ $ignored } ignored)
    }

## Questions
merge-ask-close =
    { $n ->
        [one] Choices or edits of 1 file are not applied. Close and discard them?
       *[other] Choices or edits of { $n } files are not applied. Close and discard them?
    }
merge-ask-close-yes = Discard and Close (D)
merge-ask-markers = The result still has conflict markers (<<<<<<<, =======, >>>>>>>). Apply it as it is?
merge-ask-markers-yes = Apply Anyway (A)
merge-ask-no = Keep Resolving
