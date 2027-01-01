### Smaller views of the workbench

e4-bookmark-mnemonic-taken = Mnemonic { $mnemonic } taken from the bookmark at { $file }:{ $line }
e4-bundle-title = Resource Bundle '{ $name }'
e4-bundle-new-key = New key: type it and press Enter
e4-bundle-key-exists = `{ $key }` exists already
e4-bundle-missing = missing
e4-bundle-keys = Enter saves · ⌘N new key · Delete removes the key · Esc closes
e4-token-no-handle = `{ $handle }` is no vault handle (vlt_…)
e4-token-tab = Sign-in token (private)
e4-clip-title-copy = Copy { $name } to { $folder }
e4-clip-title-move = Move { $name } to { $folder }
e4-preview-javadoc = Preview: QuickJavaDoc
e4-preview-toggle = { $key } toggles preview
e4-search-for = Search for: { $query }
e4-nothing-matches = Nothing matches
e4-planning = Planning…
e4-before = Before
e4-after = After
e4-rename-code-usage = Code usage
e4-rename-comment = Comment or string
e4-rename-text = Text
e4-rename-title = Rename '{ $old }' to '{ $new }'
e4-rename-keys = Space includes or excludes · Enter renames (Do Refactor) · Escape cancels

e4-clip-copied-one = Copied { $name }: Paste into a folder copies it
e4-clip-cut-one = Cut { $name }: Paste into a folder moves it
e4-clip-copied-many =
    { $n ->
        [one] Copied { $n } item: Paste into a folder copies it
       *[other] Copied { $n } items: Paste into a folder copies them
    }
e4-clip-cut-many =
    { $n ->
        [one] Cut { $n } item: Paste into a folder moves it
       *[other] Cut { $n } items: Paste into a folder moves them
    }
e4-clip-pasted-copy =
    { $n ->
        [one] Copied { $n } item to { $folder }
       *[other] Copied { $n } items to { $folder }
    }
e4-clip-pasted-move =
    { $n ->
        [one] Moved { $n } item to { $folder }
       *[other] Moved { $n } items to { $folder }
    }
e4-rename-file-usages =
    { $n ->
        [one] { $n } usage, { $reason }
       *[other] { $n } usages, { $reason }
    }
e4-rename-summary = { $usages } code usage(s) in { $files } file(s) are renamed; { $chosen } of { $texts } occurrence(s) in comments, strings and text files are included
e4-rename-summary-outside = { $usages } code usage(s) in { $files } file(s) are renamed; { $chosen } of { $texts } occurrence(s) in comments, strings and text files are included; { $outside } of { $outsidetotal } file(s) outside the project's own sources are included
e4-searching-usages = Searching for usages of { $symbol }… { $seconds } s
e4-find-window = Find
e4-usages-of = Usages of { $symbol } ({ $count })
e4-window-minimize = Minimize
e4-window-maximize = Maximize
e4-window-restore = Restore
e4-window-close = Close
e4-settings-not-saved = Settings not saved: { $why }
e4-compare-branch = Compare with branch
e4-rolled-back = Rolled back { $what }
e4-copied-head = Copied the HEAD text of { $what }
e4-not-in-repo = The file is not in a Git repository
e4-no-committed = The file has no committed version
e4-committed-one = Committed 1 change of { $name } as { $commit }
e4-no-changes = No changes in this file
e4-no-change-after = No change after the caret
e4-no-change-before = No change before the caret
e4-open-file-first = Open a file first
e4-path-not-in-repo = { $path } is not inside a Git repository
e4-not-tracked = { $path } is not tracked by Git
e4-no-branches = No branches to compare with
e4-bar-rollback = ↶ Rollback
e4-bar-diff = Show Diff
e4-bar-copy = Copy
e4-bar-of = { $index } of { $total }
e4-bar-commit = Commit
e4-device-started = { $who } started { $name }
e4-device-cannot-show = Cannot show { $title }: { $why }
e4-device-reconnecting = Reconnecting
e4-device-terminal = Terminal ({ $who })
e4-device-terminal-opened = { $who } opened a terminal
e4-goto-no-file = Cannot open { $place }: the file does not exist.
e4-goto-looking =
    Looking for the { $kind ->
        [type] type declaration
        [impl] implementation
       *[decl] declaration
    }…
e4-goto-no-answer = The language server gave no answer: { $why }
e4-goto-library = Library source from { $archive }: read-only, not checked and not used by the build
e4-goto-not-downloaded =
    The { $kind ->
        [type] type declaration
        [impl] implementation
       *[decl] declaration
    } is in the library class { $class }; its sources are not downloaded (Download Sources in the build tools window)
e4-goto-none =
    Cannot find { $kind ->
        [type] a type declaration
        [impl] an implementation
       *[decl] a declaration
    } to go to.
e4-no-notifications = No notifications
e4-notifications = Notifications
e4-editor-no-file = the editor has no file
e4-not-renamed = Not renamed: '{ $old }' stays. Rename it again to go on with '{ $new }'.
e4-cloned = Cloned { $name }
e4-file-not-there = { $file } is not there
e4-search-everywhere = Search Everywhere
e4-settings-menu = Settings
e4-more-actions = More Actions
