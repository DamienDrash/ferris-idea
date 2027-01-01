### The TODO tool window (SPEC-0369).
todo-scanning = Scanning the project for TODO items…
todo-remote = TODO items are not available for remote projects.
todo-no-file = No file is open in the editor.
todo-not-open = The TODO tool window is not open
todo-all = All
todo-project = Project
todo-current-file = Current File
todo-items =
    { $n ->
        [one] 1 item
       *[other] { $n } items
    }
todo-totals =
    { $items } in { $n ->
        [one] { $n } file
       *[other] { $n } files
    }
todo-none = No TODO items found.
todo-none-for = No TODO items found for the pattern { $pattern }.
todo-cut = The list is cut at { $max } items; there may be more.
todo-not-read =
    { $n ->
        [one] 1 file not read (binary, too large or unreadable).
       *[other] { $n } files not read (binary, too large or unreadable).
    }
todo-not-checked =
    { $n ->
        [one] 1 file with a match not checked: no known comment syntax.
       *[other] { $n } files with a match not checked: no known comment syntax.
    }
