### File operations: their names, why undo was refused, and encodings

e4-step-one =
    { $kind ->
        [new-folder] New Folder { $name }
        [new-file] New File { $name }
        [rename] Rename { $name }
        [move] Move { $name }
        [copy] Copy { $name }
       *[other] Delete { $name }
    }
e4-step-many =
    { $kind ->
        [new-folder] New Folder { $n } items
        [new-file] New File { $n } items
        [rename] Rename { $n } items
        [move] Move { $n } items
        [copy] Copy { $n } items
       *[other] Delete { $n } items
    }
e4-step-rename = Rename { $old } to { $name }
e4-step-move = Move { $name } to { $dir }
e4-step-move-root = Move { $name } to the project folder
e4-undo-changed = { $path } was changed since the operation; nothing was touched
e4-undo-exists = { $path } already exists; nothing was touched
e4-undo-gone = { $path } is no longer there; nothing was touched
e4-undo-store-changed = the kept copy of { $path } was changed in the undo store; nothing was touched
e4-undo-store-gone = the kept copy of { $path } is gone from the undo store
e4-undo-no-store = the undo store ({ $dir }) is not a folder inside the project
e4-enc-marked = its bytes start with the byte order mark of { $charset }
e4-enc-needs-mark = { $charset } needs its byte order mark, which the file does not have
e4-enc-not-valid = its bytes are not valid { $charset }
e4-enc-no-mark = { $charset } has no byte order mark
e4-enc-always-mark = { $charset } always has its byte order mark
e4-enc-has-mark = the file already has a byte order mark
e4-enc-lacks-mark = the file has no byte order mark
