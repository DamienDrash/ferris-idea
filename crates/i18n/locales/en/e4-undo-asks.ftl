### The question before a file operation is taken back, and what a delete keeps
### protected: bundled texts only

e4-ask-undo-one =
    { $kind ->
        [new-folder] Undo New Folder "{ $name }"?
        [new-file] Undo New File "{ $name }"?
        [rename] Undo Rename "{ $name }"?
        [move] Undo Move "{ $name }"?
        [copy] Undo Copy "{ $name }"?
       *[other] Undo Delete "{ $name }"?
    }
e4-ask-undo-to =
    { $kind ->
        [new-folder] Undo New Folder "{ $old }" to "{ $name }"?
        [new-file] Undo New File "{ $old }" to "{ $name }"?
        [rename] Undo Rename "{ $old }" to "{ $name }"?
        [move] Undo Move "{ $old }" to "{ $name }"?
        [copy] Undo Copy "{ $old }" to "{ $name }"?
       *[other] Undo Delete "{ $old }" to "{ $name }"?
    }
e4-ask-undo-many =
    { $kind ->
        [new-folder] Undo New Folder of { $n } items?
        [new-file] Undo New File of { $n } items?
        [rename] Undo Rename of { $n } items?
        [move] Undo Move of { $n } items?
        [copy] Undo Copy of { $n } items?
       *[other] Undo Delete of { $n } items?
    }
e4-ask-redo-one =
    { $kind ->
        [new-folder] Redo New Folder "{ $name }"?
        [new-file] Redo New File "{ $name }"?
        [rename] Redo Rename "{ $name }"?
        [move] Redo Move "{ $name }"?
        [copy] Redo Copy "{ $name }"?
       *[other] Redo Delete "{ $name }"?
    }
e4-ask-redo-to =
    { $kind ->
        [new-folder] Redo New Folder "{ $old }" to "{ $name }"?
        [new-file] Redo New File "{ $old }" to "{ $name }"?
        [rename] Redo Rename "{ $old }" to "{ $name }"?
        [move] Redo Move "{ $old }" to "{ $name }"?
        [copy] Redo Copy "{ $old }" to "{ $name }"?
       *[other] Redo Delete "{ $old }" to "{ $name }"?
    }
e4-ask-redo-many =
    { $kind ->
        [new-folder] Redo New Folder of { $n } items?
        [new-file] Redo New File of { $n } items?
        [rename] Redo Rename of { $n } items?
        [move] Redo Move of { $n } items?
        [copy] Redo Copy of { $n } items?
       *[other] Redo Delete of { $n } items?
    }
e4-does-create-undo =
    { $form ->
        [folder] The folder is taken out of the project.
        [file] The file is taken out of the project and its tab closes.
       *[other] They are taken out of the project.
    }
e4-does-copy-undo =
    { $form ->
        [folder] The folder is taken out of the project.
        [file] The file is taken out of the project.
       *[other] They are taken out of the project.
    }
e4-does-put-back =
    { $form ->
        [folder] The folder is put back as it was.
        [file] The file is put back as it was.
       *[other] They are put back as they were.
    }
e4-does-rename-undo =
    { $form ->
        [folder] The folder gets its old name back.
        [file] The file gets its old name back.
       *[other] They get their old names back.
    }
e4-does-rename-redo =
    { $form ->
        [folder] The folder gets the new name again.
        [file] The file gets the new name again.
       *[other] They get the new names again.
    }
e4-does-move-undo =
    { $form ->
        [folder] The folder goes back to where it was.
        [file] The file goes back to where it was.
       *[other] They go back to where they were.
    }
e4-does-move-redo =
    { $form ->
        [folder] The folder is moved again.
        [file] The file is moved again.
       *[other] They are moved again.
    }
e4-does-delete-undo =
    { $form ->
        [folder] The folder is put back where it was, with its content.
        [file] The file is put back where it was, with its content.
       *[other] They are put back where they were, with their content.
    }
e4-does-delete-redo =
    { $form ->
        [folder] The folder is deleted again and stays kept for Undo.
        [file] The file is deleted again and stays kept for Undo.
       *[other] They are deleted again and stay kept for Undo.
    }
e4-and-more = and { $n } more
