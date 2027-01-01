### The Debug tool window, its console lines and starting a debug session (SPEC-0091, SPEC-0110).

debug-attaching = Attaching to { $target }…
debug-eval-hint = Evaluate ({ $eval }) · Watch ({ $watch })
debug-evaluate-not-paused = Cannot evaluate: the program is not paused
debug-set-not-paused = Cannot set: the program is not paused
debug-finished = Process finished with exit code { $code }
debug-stopped = Debugging stopped
debug-detached = Detached; the program goes on running
debug-cannot-show = (cannot show: { $error })
debug-code-changed-line = Code changed: Reload Changed Classes loads it into the program
debug-no-class-changed = Reload Changed Classes: no class changed
debug-reloaded =
    { $n ->
        [one] Reloaded { $n } class: { $names }
       *[other] Reloaded { $n } classes: { $names }
    }
debug-reload-failed = Reload Changed Classes failed: { $error }
debug-watchpoint-failed = Field Watchpoint: { $error }
debug-cannot-debug = Cannot debug: { $error }
debug-file-errors =
    { $n ->
        [one] { $name } ({ $n } error)
       *[other] { $name } ({ $n } errors)
    }
debug-fix-errors = Reload Changed Classes: fix the errors first: { $files }
debug-referring = Referring to { $name }
debug-inspect = Inspect { $name }
debug-run-not-paused = Cannot run: the program is not paused
debug-starting = Starting…
debug-running = Running
debug-paused = Paused ({ $reason })
debug-console-name = Debug console
debug-mark-as = Mark as
debug-set-to = Set to
debug-show-as = Show { $kind } as
debug-no-frames = No frames
debug-frames-when-paused = Frames appear when the program is paused
debug-tab-variables = Threads & Variables
debug-tab-console = Console
debug-code-changed = Code changed: { $names }
debug-reload-classes = Reload Changed Classes
debug-no-group = (no group)

## Starting a session
debug-folder-failed = { $name }: the folder `{ $folder }` { $why }
debug-no-chrome = Cannot debug in a browser: Chrome or Chromium is not installed (or set FERRIS_IDEA_CHROME)
debug-field-watchpoint-on = Field watchpoint on { $field }
debug-not-in-workspace = { $file } is not in the workspace

## Why a session does not start
debug-no-variables = the frame has no variables
debug-resumed-by = resumed by { $who }
