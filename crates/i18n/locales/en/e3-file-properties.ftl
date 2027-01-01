### The file encoding, line separators and read-only state of a file

e3-encoding-title = File Encoding
e3-separators-title = Line Separators
e3-no-file = No file: open a file or select one in the Project tree
e3-properties-remote = File properties are not available for remote project files
e3-bom-add = Add BOM
e3-bom-remove = Remove BOM
e3-why-outside = it is outside the project
e3-why-missing = it cannot be read ({ $why })
e3-why-folder = it is a folder
e3-why-large = it is larger than { $size } MiB
e3-why-binary = it is not a text file
e3-why-read-only = it is read-only
e3-why-unsaved = its unsaved changes could not be saved, so it stays writable
e3-encoding-not-changed = The encoding of { $name } is not changed: { $why }
e3-encoding-already = { $name } already is { $to }
e3-unreadable = { $name } cannot be read: { $why }
e3-encoding-set = { $name } is read and saved as { $to } from now on
e3-not-reloaded = { $name } was not reloaded in { $to }: { $why }
e3-reloaded = { $name } was reloaded in { $to }
e3-converted = { $name } was converted to { $to }
e3-not-converted = { $name } was not converted to { $to }: { $why }
e3-bom-not-added = No byte order mark was added to { $name }: { $why }
e3-bom-not-removed = No byte order mark was removed from { $name }: { $why }
e3-separators-already = { $file } already has { $name } line separators
e3-separators-not-changed = Line separators of { $file } were not changed: { $why }
e3-separators-already-had = { $count } already had them
e3-refused = { $count } refused ({ $file }: { $why })
e3-now-read-only = { $file } is now read-only
e3-now-writable = { $file } is now writable
e3-not-changed = { $file } was not changed: { $why }
e3-count-read-only = { $count } now read-only
e3-count-writable = { $count } now writable
e3-characters-written =
    { $n ->
        [one] { $said }: { $n } character was written as ?
       *[other] { $said }: { $n } characters were written as ?
    }
e3-separators-changed =
    { $n ->
        [one] Line separators changed to { $name }: { $n } line break in { $file }
       *[other] Line separators changed to { $name }: { $n } line breaks in { $file }
    }
e3-separators-changed-many = Line separators changed to { $name } in { $changed } of { $all } files
e3-read-only-many = { $all } files: { $parts }
e3-folders-left-out =
    { $n ->
        [one] the folder { $first } was left out: select files
       *[other] { $n } folders were left out: select files
    }
