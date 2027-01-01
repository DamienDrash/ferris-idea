### Settings › Appearance & Behavior › Appearance (SPEC-0131, SPEC-0337, SPEC-0369).

settings-appearance-theme = Theme
settings-appearance-sync-with-os = Sync with OS
settings-appearance-sync-themes = dark: { $dark } · light: { $light }
settings-appearance-compact-mode = Compact mode
settings-appearance-compact-mode-hint = lower rows and toolbar, as the theme's compact values set them
settings-appearance-startup-animation = Startup animation
settings-appearance-startup-animation-hint = while { -product } starts; Reduce Motion shows the logo still
settings-appearance-button-names = Button Names
settings-appearance-button-names-hint = names and keys under the icons of the side bars, words beside Save, Run, Debug and Stop
settings-appearance-previews = Preview beside the code
settings-appearance-previews-hint = the button in the top bar, its keys and its menu entries for Markdown, JSON, CSV and SVG; off: every file opens as code
settings-appearance-sync-note = With Sync with OS, choosing a theme makes it the one for its kind
settings-appearance-editor-scheme = Editor color scheme
settings-appearance-editor-scheme-hint = ←/→ or Enter chooses; editors, consoles and diffs follow, the window keeps the theme
settings-appearance-scheme-same-as-theme = Same as theme

## The window's language (SPEC-0369 behaviour 8). $name is the language's own name.

settings-appearance-language = Language
settings-appearance-language-hint = ←/→ or Enter chooses; translated texts switch at once
settings-appearance-language-scope = The window is translated, but some texts are still in English, such as parts of error messages and what programs and servers report
settings-appearance-language-system = System ({ $name })
settings-appearance-language-share = { $name } · { $share } % of the prepared texts translated
settings-appearance-language-review = { $name } · { $share } % of the prepared texts translated, needs review
settings-appearance-language-override = { $value } is set in the environment variable FERRIS_IDEA_LANG and is used instead of this setting

## The frame of the dialog (SPEC-0388 behaviours 1, 1a).

settings-title = Settings
settings-search = Search settings
settings-reset-page = Reset Page…
settings-close = Close
dialog-close-first = Close the dialog first

## Buttons of the dialogs that had none before (SPEC-0275 behaviour 28e).

dialog-attach = Attach
dialog-do-refactor = Do Refactor
dialog-stash = Stash

## Settings › Appearance & Behavior › Keymap (SPEC-0105 behaviours 4, 18, 19). $keys is a shortcut, $action an action's name.

settings-keymap-change = Change…
settings-keymap-restore = Restore
settings-keymap-recording = Press the shortcut (Escape cancels)
settings-keymap-press = Press a key…
settings-keymap-added = { $keys } added to { $action }
settings-keymap-added-shared = { $keys } added to { $action }; also used by { $others }
settings-keymap-taken = ; macOS takes it itself ({ $what }), so it will not arrive
settings-keymap-restored = { $action }: bundled shortcuts restored
settings-keymap-removed = { $action }: shortcuts removed
settings-keymap-help = Change… or Enter adds a shortcut · Remove or Delete takes all away · Restore or Shift+Delete brings the bundled ones back · ←/→ go to the buttons

## Settings › Editor › Code Style and numbers with − and + (SPEC-0150 behaviour 2).

settings-decrease = Decrease { $field }
settings-increase = Increase { $field }
settings-style-columns = columns
settings-style-spaces = Spaces
settings-style-tabs = Tabs
settings-style-width = Indentation of { $language }
settings-style-tab-width = tab { $n }
settings-style-help = − and + or Left/Right change the number, Space or Enter switches tabs and spaces. An .editorconfig wins over these for its files; Reformat Code and Tab use them.

## A text or number typed into a field and not saved yet (SPEC-0388 behaviour 17). $field is the label.

settings-unsaved = ● not applied
settings-unsaved-name = { $field } not applied

settings-agents-cap-offered = Time limit for agents without a window was offered

settings-mcp-http-failed = On, but not running: { $reason }. Switch it off and on again to try once more.

# The last change of a switch in the status line (SPEC-0388 behaviour 18). $setting is its label.
settings-switch-now-on = { $setting } is now on (was off)
settings-switch-now-off = { $setting } is now off (was on)
