### The menus (SPEC-0124). The id is the action's, so a menu, its button and its search row agree.
### The English texts are also in crates/ui/src/menus.rs, where agents and scripts read them; a test compares.

## View › Tool Windows (the others have the names of names.ftl)

menu-activate-maven-tool-window = Maven
menu-activate-gradle-tool-window = Gradle
menu-activatenpm-tool-window = npm

## File

menu-group-file = File
menu-new-element = New…
menu-new-scratch-file = New Scratch File…
menu-open-file = Open…
menu-manage-recent-projects = Recent Projects…
menu-close-project = Close Project
menu-close-all-projects = Close All Projects
menu-close-other-projects = Close Other Projects
menu-close-content = Close Tab
menu-remote-open-project = Remote Development…
menu-remote-share-project = Share Project…
menu-remote-join-by-link = Join Project by Link…
menu-room-show-history = Room History…
menu-trust-project = Trust Project…
menu-show-settings = Settings…
menu-ferris-idea-settings-plugins = Plugins…
menu-group-file-properties = File Properties
menu-change-file-encoding-action = File Encoding
menu-toggle-read-only-attribute = Toggle Read-Only Attribute
menu-group-line-separators = Line Separators
menu-convert-to-windows-line-separators = CRLF - Windows (\r\n)
menu-convert-to-unix-line-separators = LF - Unix and macOS (\n)
menu-convert-to-mac-line-separators = CR - Classic Mac OS (\r)
menu-group-manage-ide-settings = Manage IDE Settings
menu-import-settings = Import Settings…
menu-export-settings = Export Settings…
menu-group-local-history = Local History
menu-local-history-show-history = Show History
menu-save-all = Save All
menu-save-as = Save As…
menu-synchronize = Reload All from Disk
menu-force-refresh = Force Refresh

## Edit

menu-group-edit = Edit
menu-undo = Undo
menu-redo = Redo
menu-cut = Cut
menu-copy = Copy
menu-copy-reference-popup-group = Copy Path/Reference…
menu-paste = Paste
menu-paste-multiple = Paste from History…
menu-delete = Delete
menu-toggle-in-selection = Search in Selection Only
menu-group-find = Find
menu-find = Find…
menu-replace = Replace…
menu-find-next = Find Next Occurrence
menu-find-previous = Find Previous Occurrence
menu-find-in-path = Find in Files…
menu-replace-in-path = Replace in Files…
menu-group-find-usages = Find Usages
menu-find-usages = Find Usages
menu-show-usages = Show Usages
menu-find-usages-in-file = Find Usages in File
menu-highlight-usages-in-file = Highlight Usages in File
menu-editor-toggle-column-mode = Column Selection Mode
menu-select-all = Select All
menu-editor-add-caret-per-selected-line = Add Carets to Ends of Selected Lines
menu-select-next-occurrence = Add Selection for Next Occurrence
menu-unselect-previous-occurrence = Unselect Occurrence
menu-select-all-occurrences = Select All Occurrences
menu-editor-select-word = Extend Selection
menu-editor-un-select-word = Shrink Selection
menu-editor-toggle-case = Toggle Case
menu-editor-join-lines = Join Lines
menu-editor-duplicate = Duplicate Line
menu-editor-sort-lines = Sort Lines
menu-editor-reverse-lines = Reverse Lines
menu-editor-transpose = Transpose
menu-editor-delete-line = Delete Line
menu-editor-indent-selection = Indent Selection
menu-editor-unindent-selection = Unindent Line or Selection
menu-group-convert-indents = Convert Indents
menu-convert-indents-to-spaces = To Spaces
menu-convert-indents-to-tabs = To Tabs
menu-group-bookmarks = Bookmarks
menu-toggle-bookmark = Toggle Bookmark
menu-toggle-bookmark-with-mnemonic = Toggle Bookmark with Mnemonic
menu-show-bookmarks = Show Bookmarks
menu-show-type-bookmarks = Go to Mnemonic…
menu-goto-next-bookmark = Go to Next Bookmark
menu-goto-previous-bookmark = Go to Previous Bookmark

## View

menu-group-view = View
menu-group-tool-windows = Tool Windows
menu-group-appearance = Appearance
menu-view-tool-buttons = Tool Window Bars
menu-ferris-idea-focus-line = Focus Line
menu-ferris-idea-overview = Overview
menu-ferris-idea-success-notes = Success Notes
menu-ferris-idea-button-names = Button Names
menu-ferris-idea-release-held-back-text = Show Text to Screen Readers…
menu-group-zoom-ide = Zoom IDE
menu-zoom-in-ide-action = Zoom In
menu-zoom-out-ide-action = Zoom Out
menu-reset-ide-scale-action = Reset Zoom
menu-quick-implementations = Quick Definition
menu-quick-java-doc = Quick Documentation
menu-parameter-info = Parameter Info
menu-expression-type-info = Type Info
menu-editor-context-info = Context Info
menu-show-error-description = Error Description
menu-edit-source = Jump to Source
menu-recent-files = Recent Files
menu-recent-changed-files = Recently Changed Files
menu-recent-locations = Recent Locations
menu-compare-two-files = Compare With…
menu-compare-clipboard-with-selection = Compare with Clipboard
menu-quick-change-scheme = Quick Switch Scheme…
menu-toggle-compact-mode = Compact Mode
menu-ferris-idea-view-code = Code Only
menu-ferris-idea-view-split = Split: Code and Preview
menu-ferris-idea-view-preview = Preview Only
menu-editor-increase-font-size-global = Increase Font Size in All Editors
menu-editor-decrease-font-size-global = Decrease Font Size in All Editors
menu-split-vertically = Split Right
menu-split-horizontally = Split Down
menu-split-and-move-right = Split and Move Right
menu-split-and-move-down = Split and Move Down
menu-move-editor-to-opposite-tab-group = Move Tab to Opposite Group
menu-unsplit = Unsplit
menu-unsplit-all = Unsplit All
menu-next-splitter = Goto Next Splitter
menu-prev-splitter = Goto Previous Splitter
menu-next-tab = Next Tab
menu-previous-tab = Previous Tab

## Navigate

menu-group-navigate = Navigate
menu-back = Back
menu-forward = Forward
menu-search-everywhere = Search Everywhere
menu-goto-class = Class…
menu-goto-file = File…
menu-goto-symbol = Symbol…
menu-navigate-action = Action…
menu-text-search-action = Text…
menu-goto-url-action = Endpoint…
menu-goto-line = Line:Column…
menu-goto-custom-region = Custom Folding…
menu-goto-next-error = Next Highlighted Error
menu-goto-previous-error = Previous Highlighted Error
menu-jump-to-last-change = Last Edit Location
menu-jump-to-next-change = Next Edit Location
menu-group-navigate-in-file = Navigate in File
menu-method-down = Next Method
menu-method-up = Previous Method
menu-previous-occurence = Previous Occurrence
menu-next-occurence = Next Occurrence
menu-select-in = Select in Project Tree
menu-show-nav-bar = Jump to Navigation Bar
menu-goto-declaration = Declaration or Usages
menu-goto-implementation = Implementation(s)
menu-goto-type-declaration = Type Declaration
menu-goto-super-method = Super Method
menu-goto-related = Related Symbol…
menu-goto-test = Test
menu-switch-header-source = Header/Source
menu-show-file-path = File Path
menu-file-structure-popup = File Structure
menu-type-hierarchy = Type Hierarchy
menu-method-hierarchy = Method Hierarchy
menu-call-hierarchy = Call Hierarchy
menu-spring-goto-bean = Spring Bean

## Code

menu-group-code = Code
menu-code-completion = Code Completion
menu-class-name-completion = Class Name Completion
menu-insert-live-template = Insert Live Template…
menu-editor-complete-statement = Complete Current Statement
menu-show-intention-actions = Show Context Actions
menu-override-methods = Override Methods…
menu-implement-methods = Implement Methods…
menu-generate = Generate…
menu-surround-with = Surround With…
menu-surround-with-live-template = Surround with Live Template…
menu-unwrap = Unwrap/Remove…
menu-delegate-methods = Delegate Methods…
menu-comment-by-line-comment = Comment with Line Comment
menu-comment-by-block-comment = Comment with Block Comment
menu-reformat-code = Reformat Code
menu-show-reformat-file-dialog = Reformat File…
menu-update-copyright = Update Copyright…
menu-open-resource-bundle-editor = Open Resource Bundle Editor
menu-optimize-imports = Optimize Imports
menu-reformat-with-prettier-action = Reformat with Prettier
menu-javascript-linters-es-lint-fix = Fix ESLint Problems
menu-move-statement-up = Move Statement Up
menu-move-statement-down = Move Statement Down
menu-move-line-up = Move Line Up
menu-move-line-down = Move Line Down
menu-group-folding = Folding
menu-expand-region = Expand
menu-collapse-region = Collapse
menu-expand-region-recursively = Expand Recursively
menu-collapse-region-recursively = Collapse Recursively
menu-expand-all-regions = Expand All
menu-collapse-all-regions = Collapse All
menu-group-expand-to-level = Expand to Level
menu-expand-to-level1 = 1
menu-expand-to-level2 = 2
menu-expand-to-level3 = 3
menu-expand-to-level4 = 4
menu-expand-to-level5 = 5
menu-group-expand-all-to-level = Expand All to Level
menu-expand-all-to-level1 = 1
menu-expand-all-to-level2 = 2
menu-expand-all-to-level3 = 3
menu-expand-all-to-level4 = 4
menu-expand-all-to-level5 = 5
menu-expand-doc-comments = Expand Doc Comments
menu-collapse-doc-comments = Collapse Doc Comments
menu-collapse-selection = Fold Selection / Remove Region
menu-collapse-block = Fold Code Block
menu-inspect-code = Inspect Code…
menu-code-inspection-on-editor = Inspect Current File
menu-run-inspection = Run Inspection by Name…

## Refactor

menu-group-refactor = Refactor
menu-refactorings-quick-list-popup-action = Refactor This…
menu-rename-element = Rename…
menu-change-signature = Change Signature…
menu-group-extract-introduce = Extract/Introduce
menu-introduce-variable = Extract Variable…
menu-introduce-constant = Extract Constant…
menu-introduce-field = Extract Field…
menu-introduce-parameter = Introduce Parameter…
menu-extract-method = Extract Method…
menu-extract-interface = Extract Interface…
menu-extract-superclass = Extract Superclass…
menu-inline = Inline…
menu-move = Move…
menu-copy-element = Copy…
menu-safe-delete = Safe Delete…
menu-members-pull-up = Pull Members Up…

## Build

menu-group-build = Build
menu-compile-dirty = Build Project
menu-compile = Recompile
menu-external-system-project-refresh-action = Sync Build Changes

## Run

menu-group-run = Run
menu-run = Run
menu-debug = Debug
menu-choose-run-configuration = Run…
menu-choose-debug-configuration = Debug…
menu-edit-run-configurations = Edit Configurations…
menu-run-class = Run Current File
menu-debug-class = Debug Current File
menu-x-debugger-attach-to-process = Attach to Process…
menu-profiler-profile-selected = Profile
menu-profiler-profile-memory = Profile Memory
menu-profiler-attach-to-process = Attach Profiler to Process…
menu-rerun-tests = Rerun Tests
menu-stop = Stop
menu-stop-background-processes = Stop Background Processes…
menu-step-over = Step Over
menu-step-into = Step Into
menu-step-out = Step Out
menu-resume = Resume Program
menu-pause = Pause Program
menu-run-to-cursor = Run to Cursor
menu-evaluate-expression = Evaluate Expression…
menu-quick-evaluate-expression = Quick Evaluate Expression
menu-toggle-line-breakpoint = Toggle Line Breakpoint
menu-toggle-temporary-line-breakpoint = Toggle Temporary Line Breakpoint
menu-toggle-breakpoint-enabled = Toggle Breakpoint Enabled
menu-view-breakpoints = View Breakpoints…
menu-x-debugger-mute-breakpoints = Mute Breakpoints

## Tools

menu-group-tools = Tools
menu-terminal-new-tab = New Terminal Tab
menu-terminal-find = Find in Terminal
menu-terminal-split-vertically = Split Terminal Right
menu-terminal-split-horizontally = Split Terminal Down
menu-terminal-rename-session = Rename Terminal Session
menu-terminal-share-in-room = Share Terminal in Room…
menu-group-ai-assistant = AI Assistant
menu-ferris-idea-agent-inbox = Agent Inbox
menu-ferris-idea-ai-explain-code = Explain Code
menu-ferris-idea-send-to-claude-code = Send to Claude Code
menu-ferris-idea-ai-explain-terminal = Explain Terminal Output with AI
menu-ferris-idea-ai-attach-terminal-command = Attach Terminal Output to Chat
menu-ferris-idea-ai-share-terminal = Share Terminal Tab with Chat
menu-ferris-idea-ai-attach-run = Attach Run Output to Chat
menu-ferris-idea-ai-attach-problems = Attach Problems to Chat
menu-ferris-idea-ai-attach-git-diff = Attach Git Diff to Chat
menu-remote-open-terminal = SSH Terminal
menu-group-remote-access = Remote Access
menu-remote-pair-device = Pair a Device…
menu-remote-devices = Devices…
menu-remote-access-off = Turn Remote Access Off
menu-ferris-idea-stop-ui-automation = Stop UI Automation
menu-ferris-idea-stop-all-agents = Stop All Agents
menu-ferris-idea-resume-agents = Resume Agents
menu-group-http-client = HTTP Client
menu-console-execute-multiline = Send Request at Caret
menu-ferris-idea-http-run-all-requests = Run All Requests in File
menu-ferris-idea-http-clear-cookies = Clear HTTP Cookies
menu-group-database = Database
menu-ferris-idea-database-new-data-source = New Data Source…
menu-sql-explain-plan = Explain Plan
menu-sql-explain-analyze = Explain Analyze
menu-sql-compare-schemas = Compare Schemas
menu-sql-compare-objects = Compare With…
menu-database-report-problem = Report a Problem with This Database…
menu-database-export-connection = Export Connection…
menu-sql-open-migration-script = Open Migration Script
menu-sql-swap-comparison = Swap Comparison Sides
menu-sql-cancel-comparison = Cancel Schema Read
menu-sql-include-destructive-changes = Include Destructive Changes…
menu-sql-show-er-diagram = Show ER Diagram
menu-sql-export-data = Export Data…
menu-console-open = New Console
menu-sql-choose-data-source = Choose Data Source
menu-sql-ask-again-for-unsafe-changes = Ask Again for Unsafe Changes
menu-group-python = Python
menu-python-select-interpreter = Select Interpreter…
menu-python-create-virtual-env = New Virtual Environment

## Git

menu-group-git = Git
menu-checkin-project = Commit…
menu-vcs-push = Push…
menu-vcs-update-project = Update Project…
menu-git-pull = Pull…
menu-git-fetch = Fetch
menu-git-branches = Branches…
menu-git-create-new-branch = New Branch…
menu-git-stash = Stash Changes…
menu-git-unstash = Unstash Changes…
menu-git-interactive-rebase = Interactively Rebase…
menu-git-resolve-conflicts = Resolve Conflicts…
menu-git-continue = Continue
menu-git-abort = Abort
menu-git-skip = Skip Commit
menu-group-current-file = Current File
menu-annotate = Annotate with Git Blame
menu-ferris-idea-line-authors = Line Authors
menu-vcs-quick-list-popup-action = VCS Operations…

## Window

menu-group-window = Window
menu-minimize-current-window = Minimize
menu-zoom-current-window = Zoom
menu-toggle-full-screen = Toggle Full Screen
menu-restore-factory-default-layout = Default
menu-restore-default-layout = Restore Current Layout
menu-store-default-layout = Save Changes in Current Layout
menu-store-new-layout = Save Current Layout as New…
menu-group-active-tool-window = Active Tool Window
menu-hide-active-window = Hide Active Tool Window
menu-hide-all-windows = Hide All Tool Windows
menu-jump-to-last-window = Jump to Last Tool Window
menu-ferris-idea-next-area = Next Area
menu-ferris-idea-previous-area = Previous Area
menu-ferris-idea-press-answer = Press the Button of the Answer
menu-ferris-idea-dismiss-answer = Dismiss the Answer
menu-ferris-idea-file-conflict = Decide About a Changed File…
menu-ferris-idea-bring-back = Bring Back What Was Deleted
menu-close-active-tab = Close Active Tab
menu-resize-tool-window-left = Stretch to Left
menu-resize-tool-window-right = Stretch to Right
menu-resize-tool-window-up = Stretch to Top
menu-resize-tool-window-down = Stretch to Bottom
menu-maximize-tool-window = Maximize Tool Window
menu-group-editor-tabs = Editor Tabs
menu-reopen-closed-tab = Reopen Closed Tab
menu-pin-active-editor-tab = Pin Active Tab
menu-close-all-editors-but-active = Close Other Tabs
menu-close-all-editors = Close All Tabs
menu-close-all-to-the-left = Close Tabs to the Left
menu-close-all-to-the-right = Close Tabs to the Right
menu-close-all-unmodified-editors = Close Unmodified Tabs
menu-close-all-unpinned-editors = Close All but Pinned
menu-switcher = Switcher
menu-tab-list = Show Hidden Tabs
menu-maximize-editor-in-split = Maximize Editor
menu-ferris-idea-configure-editor-tabs = Configure Editor Tabs…
menu-next-project-window = Next Project Window
menu-previous-project-window = Previous Project Window
menu-next-window = Activate Next Window
menu-previous-window = Activate Previous Window

## Help

menu-group-help = Help
menu-goto-action = Find Action…
menu-group-diagnostics = Diagnostics
menu-ferris-idea-keyboard-diagnostics = Keyboard Diagnostics
menu-theme = Theme…
menu-ferris-idea-settings-keymap = Keymap…

## What the program adds to the menus. $step names the step, as "Delete a.txt".

menu-undo-step = Undo { $step }
menu-redo-step = Redo { $step }
menu-about = About { -product }
menu-services = Services
menu-quit = Quit { -product }
menu-exit = Exit

## Window › Layouts (SPEC-0333).

menu-group-layouts = Layouts
menu-layout-restore = Restore
menu-layout-save-changes = Save Changes
menu-layout-apply = Apply
menu-layout-rename = Rename…
menu-layout-delete = Delete…
## An action that does not apply where the person is
menu-not-here = { $action } is not available here

## The themes whose names are words
menu-theme-dark = Dark
menu-theme-light = Light
menu-theme-high-contrast = High Contrast
