### What the actions of the keymap say: in the status bar and as titles of their lists.

## The size of the text
act-font-largest = Editor font size: { $size } is the largest
act-font-smallest = Editor font size: { $size } is the smallest
act-font-size = Editor font size: { $size }
act-settings-not-saved = Settings not saved: { $why }

## Files, tabs and tool windows
act-no-file-to-show = No file is open to show
act-select-to-split = Select a file in the Project tree to open it in the right split
act-no-file-to-select = No file is open to select
act-not-in-tree = { $path } is not in the Project tree
act-reloaded = Reloaded from disk
act-saved-as = Saved as { $path }
act-not-saved = Could not save { $path }: { $why }
act-not-written = Could not write { $path }: { $why }
act-one-to-copy = Select one file or folder to copy it
act-compare-two = Select two files in the Project tree to compare them
act-not-text = { $path } cannot be read as text
act-took-left = Accepted the left side: { $title } changed
act-took-right = Accepted the right side: { $title } changed
act-took-left-unsaved = Accepted the left side: { $title } changed, not saved
act-took-right-unsaved = Accepted the right side: { $title } changed, not saved
act-tabs-of = Tabs of { $window }
act-no-last-window = No tool window had the focus yet
act-no-mnemonic = No bookmark has a mnemonic

## Scratch files
act-scratch = New Scratch File
act-scratch-text = Plain text
act-scratch-http = HTTP request
act-scratch-shell = Shell script
act-scratch-remote = Scratch files are not available in a remote project yet
act-scratch-no-folder = No settings folder to keep scratch files in
act-scratch-failed = Could not create a scratch file: { $why }
act-scratch-created = Created scratch file { $path }

## Programs and background tasks
act-eof-sent = End of input sent to the program
act-eof-closed = The program's input is already closed
act-eof-no-program = No program is running in the selected Run tab
act-stop-tasks = Stop Background Processes
act-no-tasks = No background task is running that can be stopped
act-task-clone = Cloning a repository
act-task-remote = Opening a remote project
act-task-usages = Finding usages
act-task-todo = Scanning the project for TODO items
act-task-console = Running a console statement
act-task-assistant = AI Assistant is answering
act-task-detail = { $task }: { $detail }
act-task-stopped = Stopped: { $task }
act-recompile = Recompile: { $name }
act-nothing-to-compile = Nothing to compile: the file is in no Maven, Gradle, Cargo or Go module

## The Find tool window
act-nothing-excluded = Nothing excluded in the selected row
act-nothing-to-exclude = Nothing to exclude in the selected row
act-no-usages-to-group = No Find Usages result to group
act-no-usages-to-export = No Find Usages result to export
act-exported =
    { $n ->
        [one] Exported 1 usage to { $path }
       *[other] Exported { $n } usages to { $path }
    }
act-nothing-to-show-source = Select a file or a usage to show its source
act-scope-project = Project Files
act-scope-file = This File

## Going to a definition, a test, a related file
act-looking-definition = Looking for the definition…
act-definition-remote = Quick Definition is not available for a remote document
act-no-answer = The language server gave no answer: { $why }
act-more-targets = { $n } more not shown; Go to Implementation(s) lists all
act-no-definition = Cannot find a definition to show.
act-definition-in-library = The definition is in the library class { $classes }; Quick Definition shows project files only
act-remote-test = Go to Test is not available for a remote document
act-remote-related = Go to Related is not available for a remote document
act-remote-header = Header/Source is not available for a remote document
act-not-of-project = { $name } is not a file of this project
act-choose-test = Choose test for { $file } ({ $n })
act-choose-subject = Choose test subject for { $file } ({ $n })
act-no-test = No test found for { $file }
act-no-subject = No test subject found for { $file }
act-no-test-rule = Go to Test knows no naming rule for { $file }
act-choose-related = Choose related file of { $file } ({ $n })
act-no-related = No related files found for { $file }
act-related-unknown = No related files are known for { $file }
act-choose-source = Choose source for { $file } ({ $n })
act-choose-header = Choose header for { $file } ({ $n })
act-no-header = No header found for { $file }
act-no-source = No source found for { $file }
act-no-header-source = Header/Source applies to C, C++ and Objective-C files; { $file } is none of them
act-no-declaration = `{ $kind }` has no declaration to go to
act-doc-failed = Documentation failed: { $why }
act-doc-opened = Opened { $url }
act-no-external-doc = No external documentation link for the symbol at the caret
act-type-failed = Type info failed: { $why }

## Git
act-local-branch = Select a local branch to rename it
act-no-branch = HEAD is not on a branch
act-commit-empty = The selected commit changes no files
act-commit-files = Files of { $commit }: { $subject }

## The text in the editor
act-folding = Custom Folding
act-no-folding = No custom folding regions in this file
act-unwrap = Unwrap/Remove
act-nothing-to-unwrap = Nothing to unwrap here
act-no-gutter-icons = No gutter icons on this line
act-inspect-needs-file = Inspect Current File needs a file open in the editor.
act-run-inspection = Run Inspection by Name
act-no-class-names = No class names to suggest
act-surround = Surround with Live Template
act-surround-region = region...endregion Comments
act-surround-fold = <editor-fold...> Comments
act-surrounded = Surrounded with { $template }
act-no-surround = No live templates to surround with in this file
act-no-lookup = Dump Lookup Element Weights needs an open completion list
act-weights = Weights of { $n } suggestions copied to the clipboard
act-no-emoji = Emoji & Symbols is the macOS character palette; this system has none

## Reformat File and Force Refresh
act-format-needs-file = Reformat File needs a file open in the editor
act-format-file = Reformat File: { $name }
act-format-selection = Selected text only
act-format-changed = Only changed lines (Git)
act-format-imports = Optimize imports
act-read-only = The file is read-only
act-formatting = Reformatting…
act-formatted = Reformatted
act-formatted-ranges =
    { $n ->
        [one] Reformatted 1 changed range
       *[other] Reformatted { $n } changed ranges
    }
act-already-formatted = Already formatted.
act-no-changed-lines = No changed lines to format
act-format-failed = Reformat failed: { $why }
act-format-own-failed = Reformat failed: Ferris IDEA's { $language } formatter changed nothing: { $why }
act-changed-meanwhile = The file changed meanwhile; nothing was applied
act-imports-not = imports not optimized: { $why }
act-refreshed-host = Force Refresh: the host's files were read again; their Git state comes through the session
act-refreshed =
    { $n ->
        [one] Force Refresh: 1 open file compared with the disk, Git state and run configurations read again
       *[other] Force Refresh: { $n } open files compared with the disk, Git state and run configurations read again
    }
