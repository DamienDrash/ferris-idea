### The Problems tool window, its inspections and the counts at the editor (SPEC-0070, SPEC-0098).

## The dialog that asks where to look
problems-scope-copyright = Update Copyright: scope
problems-scope-one = Run '{ $name }' on: scope
problems-scope-inspect = Inspect Code: scope
problems-profile = Profile:
problems-profile-default = Project Default
problems-configure = Configure…
problems-run = Run
problems-analyze = Analyze

## The window
problems-none-in-file = No problems in this file
problems-none-in-project = No errors found in the project
problems-project-errors = Project Errors
problems-attach = Attach to Chat
problems-select-preview = Select a problem to preview
problems-results = Results
problems-results-count = Results: { $n }
problems-results-profile = Project Default profile · { $count }
problems-count =
    { $n ->
        [one] 1 problem
       *[other] { $n } problems
    }
problems-fix-all = Fix all '{ $name }' problems
problems-suppress = Suppress
problems-select-inspection = Select an inspection to see its description
problems-inspecting = Inspecting code…
problems-nothing-found = No problems found (run Code | Inspect Code)
problems-rerun = Rerun

## What the status bar says
problems-clipboard-empty = The clipboard holds no text to compare
problems-not-written = Cannot write { $path }: { $why }
problems-suppressed = Suppressed for the statement
problems-fixed = Fixed
problems-nothing-to-change = Nothing to change
problems-fixed-files =
    { $n ->
        [one] Fixed in 1 file
       *[other] Fixed in { $n } files
    }

## The counts at the editor
problems-hidden =
    { $n ->
        [one] 1 problem hidden by the level
       *[other] { $n } problems hidden by the level
    }
problems-errors =
    { $n ->
        [one] 1 error
       *[other] { $n } errors
    }
problems-warnings =
    { $n ->
        [one] 1 warning
       *[other] { $n } warnings
    }
problems-weak-warnings =
    { $n ->
        [one] 1 weak warning
       *[other] { $n } weak warnings
    }
problems-none = No problems
