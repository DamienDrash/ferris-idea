### Find in Files and Replace in Files

e4-find-in = In
e4-find-project = Project
e4-find-directory = Directory
e4-find-open-files = Open Files
e4-find-folder-hint = Folder, relative to the project
e4-find-libraries = Libraries and ignored files
e4-find-title-replace = Replace in Files
e4-find-title = Find in Files
e4-find-label = Find
e4-find-hint = Text to find in all files of the project
e4-find-case = Match case
e4-find-words = Words
e4-find-regex = Regex
e4-find-mask-hint = Files, e.g. *.cpp
e4-find-replace = Replace
e4-find-replace-all = Replace All
e4-find-replacement-hint = Replacement text
e4-find-replace-note = Replace changes the selected match, Replace All every match. Open files change in the editor (unsaved, ⌘Z undoes it), closed files are written to disk.
e4-find-type = Type what to find; the matches appear here, grouped by file. Tab moves between the fields, ↑↓ and Enter open a match.
e4-find-no-matches = No matches in the project
e4-find-matches =
    { $matches ->
        [one] { $matches }{ $plus } match
       *[other] { $matches }{ $plus } matches
    }
e4-find-summary =
    { $found } in { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
e4-find-left =
    { $n ->
        [one] { $n } file
       *[other] { $n } files
    } not changed: not the project's own sources
e4-find-left-why =
    { $n ->
        [one] { $n } file
       *[other] { $n } files
    } not changed: not the project's own sources ({ $why })
e4-own-outside = outside the project folder
e4-own-link = behind a symbolic link
e4-own-vcs = version control data
e4-own-ide = IDE data
e4-own-venv = in a virtual environment
e4-own-deps = in installed dependencies
e4-own-build = build output
e4-own-excluded = in a folder the project excludes
e4-own-ignored = ignored by .gitignore
