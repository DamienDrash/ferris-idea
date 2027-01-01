### Fixed parts of the project window: its title, the line that says where the keyboard is, the Share button.

## This computer as the host of a project, in the window title and in Remote Development
frame-this-computer = This Computer

## The line in the status bar that says where the keyboard is
frame-focus = Focus: { $area }
frame-focus-next = { $key } next area
frame-focus-hide = { $key } hides
frame-focus-escape = Escape editor
frame-area-toolbar = Toolbar
frame-area-safe-mode = Safe mode
frame-area-left-bar = Left side bar
frame-area-right-bar = Right side bar
frame-area-editor = Editor
frame-area-status = Status bar

## The button that opens the project room
frame-share = Share
frame-share-tip = Share this project: start a room, make links, see who is here
## The empty editor: the ways to open something, each with its keys beside it
frame-empty-project = Project View
frame-empty-file = Go to File
frame-empty-nav-bar = Navigation Bar
frame-empty-double = Double { $key }
frame-empty-drop = Drop files here to open them

## The project tree: its views and the entries that are no files of the project
frame-tree-project-files = Project Files
frame-tree-choose-view = Choose View
frame-tree-libraries = External Libraries
frame-tree-extras = Scratches and Consoles
frame-tree-scratches = Scratches
frame-tree-consoles = Database Consoles

## The right end of the status bar
frame-status-column = Column
frame-status-overwrite = Overwrite
frame-status-tab = Tab
frame-status-spaces =
    { $n ->
        [one] 1 space
       *[other] { $n } spaces
    }

## The list of tool windows
frame-not-in-sidebar = not in sidebar
frame-terminal-local = Local
