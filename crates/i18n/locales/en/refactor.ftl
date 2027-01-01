### Refactorings that change several files: rename, change signature, move, undo of a group (SPEC-0148, SPEC-0193).

refactor-renaming = Renaming to { $name }…
refactor-rename-nothing = Nothing to rename here.
refactor-rename-failed = Rename failed: { $why }
refactor-rename-cancelled = Rename cancelled.
refactor-renamed = Renamed { $old } to { $new } in { $n } file(s).
refactor-renamed-extra =
    { $n ->
        [one] 1 occurrence is in comments, strings or text files.
       *[other] { $n } occurrences are in comments, strings or text files.
    }
refactor-renamed-file = The file is now { $file }.
refactor-signature-reading = Reading the signature…
refactor-signature-changing = Changing the signature…
refactor-signature-refused = Change Signature: { $why }
refactor-signature-failed = Change Signature failed: { $why }
refactor-move-save-first = Save the file before moving it
refactor-moving = Moving to { $folder }…
refactor-move-failed = Move: { $why }
refactor-move-no-target = no target folder
refactor-move-outside = { $folder } lies outside the project
refactor-moved = Moved to { $path }
refactor-schema-not-read = Could not read the schema of { $name }
refactor-cannot-undo = Cannot undo { $name }: { $file } changed since. Undo that change first, or restore from Local History.
refactor-cannot-redo = Cannot redo { $name }: { $file } changed since. Redo that change first, or restore from Local History.
refactor-undone = Undone: { $name } ({ $n } files)
refactor-redone = Redone: { $name } ({ $n } files)
refactor-undo-failed = Undo { $name }: writing failed: { $why }
refactor-redo-failed = Redo { $name }: writing failed: { $why }
