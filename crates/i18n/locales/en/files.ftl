### Files and folders in the Project tree: the name fields, Paste, Move and what went wrong (SPEC-0275).

## The name field: its titles
files-new-file = New File
files-new-directory = New Directory
files-new-sql = New SQL File
files-new-http = New HTTP Request
files-new-java = New Java Class
files-new-kotlin = New Kotlin File
files-new-python = New Python File
files-new-typescript = New TypeScript File
files-new-javascript = New JavaScript File
files-interface = Extract Interface
files-superclass = Extract Superclass
files-link = Link Build File
files-new-layout = Save Current Layout as New
files-rename-layout = Rename Layout { $name }
files-run-maven = Execute Maven Goal in { $module }
files-run-gradle = Execute Gradle Task in { $module }
files-run-command = Execute Command in { $module }
files-rename = Rename { $name }

## The name field: what Enter does
files-enter-directory = Enter creates it; a/b creates both folders
files-enter-new = Enter creates it and opens it in the editor
files-enter-rename = Enter renames it
files-enter-copy = Enter copies it; an existing name is never overwritten
files-enter-move = Enter moves it; an existing name is never overwritten
files-enter-command = Enter runs it in the module with the window's options (offline, skip tests, profiles); Tab completes
files-enter-members = Enter chooses the members
files-enter-layout = Enter saves the arrangement of the tool windows
files-enter-rename-layout = Enter renames the layout
files-enter-link = Enter links it: pom.xml, build.gradle[.kts] or settings.gradle[.kts], also in an ignored folder

## What the status bar says
files-on-host = { $path } is on the host, not on this computer
files-project-on-host = The project is on the host, not on this computer
files-no-manager = Cannot open the file manager: { $why }
files-save-first = Save the open file first; it has changes
files-fixed-node = This node is not a file or folder of the project
files-not-the-root = The project folder itself cannot be cut or copied
files-nothing-to-paste = Nothing to paste: Cut or Copy a file in the project tree first
files-moving = Moving { $name } to { $folder }…
files-moving-to-root = Moving { $name } to the project folder…
files-moving-many = Moving { $n } files to { $folder }…
files-moving-many-to-root = Moving { $n } files to the project folder…
files-not-moved = Move: { $why }
files-moved = Moved { $from } to { $to }
files-copied = Copied { $from } to { $to }
files-deleted-but = Deleted { $name }: { $why }
files-deleted-many-but = Deleted { $n } items: { $why }
files-deleted-on-host = Deleted { $name } on the host
files-deleted-many-on-host = Deleted { $n } items on the host
files-one-to-rename = Select one file or folder to rename it
files-one-to-move = Select one file or folder to move it

## Why a file operation was refused
files-no-name = Enter a name
files-exists = { $name } already exists
files-outside = { $path } is not inside the project
files-is-root = The project folder itself cannot be renamed, moved or deleted
files-missing = { $path } does not exist
files-into-itself = "{ $name }" cannot be pasted into itself or a folder inside it
files-bad-name = Invalid name: { $why }
files-bad-dots = Invalid name: `.` and `..` are not names
files-bad-space = Invalid name: starts or ends with a space
files-bad-long = Invalid name: longer than 255 bytes
files-bad-slash = Invalid name: starts or ends with `/`
files-bad-character = Invalid name: contains { $character }
files-bad-class = Invalid name: { $name } is not a class name
