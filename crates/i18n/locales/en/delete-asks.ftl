### The question before files are deleted (SPEC-0275 behaviours 6 and 25).
### protected: bundled texts only

delete-asks-title = Delete
delete-asks-cancel = Cancel
delete-asks-kept = Deleted files stay in Local History.
delete-asks-file = Delete file "{ $name }"?
delete-asks-empty-folder = Delete empty folder "{ $name }"?
delete-asks-folder =
    Delete folder "{ $name }" with { $files ->
        [one] 1 file
       *[other] { $files } files
    } and { $dirs ->
        [one] 1 folder
       *[other] { $dirs } folders
    }?
delete-asks-items =
    Delete { $n } items: { $files ->
        [one] 1 file
       *[other] { $files } files
    } and { $dirs ->
        [one] 1 folder
       *[other] { $dirs } folders
    }?
## Safe Delete: the list of usages, its first two rows and what was done (SPEC-0095 behaviour 15)
delete-asks-anyway = Delete anyway
delete-asks-usages =
    { $n ->
        [one] Safe Delete { $name }: 1 usage
       *[other] Safe Delete { $name }: { $n } usages
    }
delete-asks-occurrences =
    { $n ->
        [one] Safe Delete { $name }: 1 text occurrence
       *[other] Safe Delete { $name }: { $n } text occurrences
    }
delete-asks-mentions =
    { $n ->
        [one] Safe Delete { $name }: 1 mention
       *[other] Safe Delete { $name }: { $n } mentions
    }
