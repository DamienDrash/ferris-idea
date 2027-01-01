### The answer after a delete in the Project tree, with its way back (SPEC-0275 behaviour 51).

delete-done = { $name } deleted.
delete-done-items = { $count } items deleted.
delete-bring-back = Bring Back
delete-back = { $name } is back.
delete-back-items = { $count } items are back.
delete-gone = Nothing brought back: the last file operation is not a delete that can be taken back.
delete-row = deleted
delete-row-name = { $name }, deleted
delete-row-bring-back = Bring Back { $name }
delete-not-back = { $name } was not brought back: { $why }.
delete-not-back-occupied = Nothing brought back: something else is at { $path } now. It was left as it is.
delete-not-back-folder = { $name } was not brought back: its folder { $folder } is no longer there.
## Safe Delete (SPEC-0095 behaviour 15)
delete-safe-needs = Safe Delete needs a declaration in the editor or a file in the Project tree
delete-safe-no-language = Safe Delete needs a language server: Ferris IDEA knows no language for { $name }
delete-safe-remote = Safe Delete is not available for a remote document
delete-safe-looking = Safe Delete: looking for usages of `{ $name }`…
delete-safe-mentions = Safe Delete: looking for mentions of { $name }…
delete-safe-mentions-many = Safe Delete: looking for mentions of { $n } items…
delete-items = { $n } items
delete-safe-changed = The file changed since the search; nothing was deleted, run Safe Delete again
delete-safe-done = Deleted { $kind } `{ $name }`; { $key } brings it back
delete-safe-done-in = Deleted { $kind } `{ $name }` in { $file }; Local History has the old text
delete-safe-left =
    { $n ->
        [one] { $done }; 1 usage left behind
       *[other] { $done }; { $n } usages left behind
    }
