### What the debugger says when it does not start, and in the status bar (SPEC-0091, SPEC-0127).

## No debugger for the program
debug-note-cannot = Cannot debug: { $why }
debug-note-cannot-language = Cannot debug { $language }: { $why }
debug-note-cannot-attach = Cannot attach: { $why }
debug-note-cannot-attach-language = Cannot attach { $language }: { $why }
debug-note-no-lldb = lldb-dap is not installed
debug-note-no-java = the java-debug plugin is not installed (com.microsoft.java.debug.plugin jar in ~/.local/opt/java-debug)
debug-note-no-node = node or js-debug is missing (unpack the js-debug release into ~/.local/opt or set FERRIS_IDEA_JS_DEBUG)
debug-note-no-kotlin = kotlin-debug-adapter is missing (unpack its release into ~/.local/opt or set FERRIS_IDEA_KOTLIN_DEBUG)
debug-note-no-go = Delve is not installed (go install github.com/go-delve/delve/cmd/dlv@latest, or set FERRIS_IDEA_DLV)
debug-note-developer-mode = this Mac needs Developer Mode (`sudo DevToolsSecurity -enable`)

## A session that did not begin
debug-note-attach-failed = cannot attach to { $target }: { $why }
debug-note-no-profile-folder = no folder for the browser profile (no home folder)
debug-note-browser-closing = the browser of the previous session of this project is still closing
debug-note-profile-folder = the browser profile folder: { $why }
debug-note-build-failed = the build failed; nothing was debugged
debug-note-build-not-started = the build could not start: { $why }
debug-note-nothing-to-attach = nothing to attach to
debug-note-pages = pages are not attached to; debug the page's run configuration

## While it runs
debug-note-exception = exception: { $info }
debug-note-hidden-frames =
    { $n ->
        [one] 1 hidden frame
       *[other] { $n } hidden frames
    }
debug-note-not-paused = Cannot evaluate: the program is not paused
debug-note-nothing-to-evaluate = Nothing to evaluate at the caret
debug-note-breakpoints-none = No breakpoints to remove
debug-note-breakpoints-none-file = No breakpoints in this file to remove
debug-note-breakpoints-removed =
    { $n ->
        [one] 1 breakpoint removed
       *[other] { $n } breakpoints removed
    }
debug-note-breakpoints-removed-file =
    { $n ->
        [one] 1 breakpoint removed in this file
       *[other] { $n } breakpoints removed in this file
    }
