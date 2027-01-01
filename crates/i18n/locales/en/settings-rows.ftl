### The names of the settings on their pages (SPEC-0388 behaviour 7). `.said` is the name in the status line, where the page is not in view.


## System Settings, Notifications
settings-system-confirm-quit = Confirm before quitting
settings-system-reopen-last-project = Reopen the last project at start-up
settings-system-save-on-frame-deactivation = Save files when the window loses the focus
settings-notifications-log-info = Keep informational notes in the Notifications tool window


## Editor › General
settings-editor-strip-trailing-spaces =
    Remove trailing spaces on save (not on the caret line)
    .said = Remove trailing spaces on save
settings-editor-ensure-line-break-at-end = Ensure every saved file ends with a line break
settings-editor-semantic-highlighting = Semantic highlighting from the language server
settings-editor-parameter-hints = Show parameter name hints
settings-editor-usage-counts = Show usages of declarations
settings-editor-usage-counts-above =
    Show usages above the declaration (else at the line end)
    .said = Show usages above the declaration
settings-editor-code-authors = Show code author
settings-editor-highlight-usages-at-caret = Highlight usages of the symbol at the caret
settings-editor-fold-one-line-methods = Fold one-line methods when a file opens
settings-editor-fold-imports = Fold the imports of Java and Kotlin files when a file opens
settings-editor-config-values = Show configuration values in place of { "$" }{ "{" }…{ "}" } placeholders
settings-editor-folding-arrows = Show code folding arrows
settings-editor-folding-arrows-now = Show code folding arrows: { $when }


## Editor › Font
settings-editor-font-family = Font
settings-editor-font-size =
    Size
    .said = Font size
settings-editor-line-spacing = Line spacing
settings-editor-ligatures = Enable ligatures


## Editor › Editor Tabs
settings-editor-tabs-placement = Tab placement
settings-editor-tabs-rows = Tabs that do not fit
settings-editor-tabs-pinned-row = Pinned tabs in a separate row
settings-editor-tabs-show-icon = Show file icon
settings-editor-tabs-show-extension = Show file extension
settings-editor-tabs-show-folder-for-equal-names = Show the folder for equal names
settings-editor-tabs-mark-modified = Mark modified tabs with *
settings-editor-tabs-path-tooltip = Show the full path on hover
settings-editor-tabs-close-button = Close button position
settings-editor-tabs-close-button-on-all = Close button on
settings-editor-tabs-sort-alphabetically = Sort tabs alphabetically
settings-editor-tabs-open-at-end = Open new tabs at the end
settings-editor-tabs-preview-tab =
    Preview tab (single click in the project tree)
    .said = Preview tab
settings-editor-tabs-limit = Tab limit
settings-editor-tabs-limit-rule = When the limit is reached
settings-editor-tabs-activate-on-close = When the active tab closes, activate


## Code Style, Grammar and Style
settings-code-style-right-margin = Hard wrap at
settings-code-style-show-right-margin = Show the right margin in the editor
settings-editor-grammar-commit-messages = Commit messages


## Version Control, Terminal
settings-vcs-update-method = Update method
settings-vcs-protected-branches = Protected branches
settings-terminal-shell = Shell path


## AI Assistant
settings-ai-enabled = Use AI features
settings-ai-claude-backend = Connect with
settings-ai-subscription = Chat uses
settings-ai-model = Model
settings-ai-service = Service
settings-ai-api-key = API key
settings-ai-inline-completion = Suggest code at the caret
settings-ai-completion-api = Request style
settings-ai-completion-model = Completion model
settings-ai-completion-uses = Completion uses
settings-ai-sessions-notify-needs-me = Notify when a session needs me
settings-ai-sessions-notify-turn-end = Notify when a turn ends
settings-ai-sessions-no-sign-of-life-secs = Show No sign of life after
settings-ai-terminal-lines = Terminal lines to attach


## Advanced Settings; `.hint` is the sentence below the name
settings-project-view-compact-middle-packages =
    Compact middle packages in the project tree
    .hint = A package of a source folder that holds only one sub-package shares its row with it.
settings-ai-attachment-chars =
    Largest chat attachment
    .hint = How many characters of code or output one attachment to the AI chat may carry.
settings-advanced-text-value = Text value
