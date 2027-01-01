### What the window says in its status bar after an action, and the lists of actions at the caret.

says-explain-needs-file = Explain Code needs an open file
says-copied = Copied { $value }
says-paste-empty = Nothing has been copied yet
says-paste-title = Paste from History
says-empty-folder = (empty folder)

## Package index of Python
says-index-loading = Downloading the package names of the index (once a week)…
says-index-not-searched = Cannot search the package index: { $why }
says-index-unknown = { $name } is not on the package index
says-index-not-loaded = Cannot load { $name }: { $why }

## ESLint and Prettier
says-no-eslint = No ESLint in this project: add eslint and a configuration (eslint.config.js) to the package
says-no-prettier = No Prettier in this project: add prettier to the package's devDependencies
says-eslint-fixing = Fixing ESLint problems…
says-prettier-formatting = Formatting with Prettier…
says-file-changed-meanwhile = The file changed meanwhile; nothing was applied
says-eslint-nothing = No fixable ESLint problems
says-eslint-fixed = Fixed ESLint problems
says-prettier-formatted = Reformatted with Prettier

## Reformat Code
says-formatting = Reformatting…
says-already-formatted = Already formatted
says-format-text-changed = The text changed while reformatting; nothing was changed.
says-formatted =
    { $n ->
        [one] Reformatted: 1 change
       *[other] Reformatted: { $n } changes
    }
says-format-file-closed = The file was closed.
says-format-failed = Reformat failed: { $why }
says-own-format-whole-files = Ferris IDEA's { $language } formatter formats whole files only, not a selection: reformat without a selection
says-own-format-failed = Reformat failed: Ferris IDEA's { $language } formatter changed nothing: { $why }
says-own-formatted = Reformatted with Ferris IDEA's { $language } formatter.

## Optimize Imports
says-imports-languages = Optimize Imports works in Java, Kotlin, Python, JavaScript, TypeScript, Vue, Svelte and Rust files
says-imports-already = Imports are already optimized
says-imports-sorted = Imports sorted
says-imports-removed =
    { $n ->
        [one] Removed 1 import
       *[other] Removed { $n } imports
    }

## Running from the gutter
says-run-not-in-workspace = Only files of the workspace can be run
says-run-nothing = Nothing to run in this file
says-run-needs-build-file = These tests run through Maven or Gradle: open the project with its build file
says-run-config = Run '{ $name }'
says-debug-config = Debug '{ $name }'

## Generate
says-generate-title = Generate
says-generate-in = Generate in { $class }
says-generate-no-methods = No methods to generate in this struct
says-generate-languages = Generate works in Java and Kotlin classes and Rust structs
says-generate-needs-class = Put the caret inside a class to generate code
says-generated = Generated { $what }

## Spring
says-spring-no-model = No Spring bean model yet
says-spring-nothing = No bean or property here
says-spring-candidates = { $n } candidates: { $places }

## Database and HTTP
says-schema-read = Schema read again; SQL editors use it now
says-choose-connection = Choose a connection in the Database tool window
says-http-environment = HTTP environment: { $name }
says-http-no-environment = No HTTP environment

## Files, Local History and patches
says-no-merge-conflicts = No merge conflicts
says-conflict-resolved = { $file } resolved
says-history-none = No local history for this file yet.
says-history-remote-folder = Local History of a folder is not available yet in a project on another computer
says-history-not-in-project = This folder is not in the project
says-history-no-deleted = No deleted files in the local history of { $name }
says-history-restored = Restored { $path }
says-history-reverted = Reverted to the chosen revision.
says-patch-empty = No differences to put in a patch
says-patch-copied = Patch copied to the clipboard
says-not-saved-focus = Not saved when the window lost the focus: { $file }
says-not-saved-focus-more = Not saved when the window lost the focus: { $file } and { $n } more
says-database-file = { $name } is a database: Enter or a double click adds it as a data source
says-not-opened = { $path } was not opened: { $why }
says-cannot-open = Cannot open { $path }: { $why }
says-tab-not-saved = { $path } could not be saved and stays open

## Copyright notice
says-copyright-no-profile = No copyright profile: add .ferris-idea/copyright.txt or .idea/copyright/
says-copyright-current = The copyright notice is up to date
says-copyright-updated = Copyright notice updated
says-copyright-files =
    { $updated ->
        [one] Copyright notice updated in 1 file
       *[other] Copyright notice updated in { $updated } files
    }, { $current ->
        [one] 1 file up to date
       *[other] { $current } files up to date
    }
says-copyright-files-failed =
    { $updated ->
        [one] Copyright notice updated in 1 file
       *[other] Copyright notice updated in { $updated } files
    }, { $current ->
        [one] 1 file up to date
       *[other] { $current } files up to date
    }; not written: { $failed }

## Occurrences, replacing in files, call hierarchy
says-occurrences-replaced =
    { $n ->
        [one] 1 occurrence replaced
       *[other] { $n } occurrences replaced
    }
says-replace-remote = Replace in Files is not available for a remote project yet
says-replace-closed = { $file } (closed meanwhile)
says-replace-changed = { $file } (changed meanwhile)
says-replace-not-written = { $file } (could not write: { $why })
says-replace-gone = Nothing replaced: the match is no longer there, the file changed since the search
says-replaced-one-file =
    { $n ->
        [one] Replaced 1 occurrence in 1 file
       *[other] Replaced { $n } occurrences in 1 file
    }
says-replaced-files =
    { $n ->
        [one] Replaced 1 occurrence in { $files } files
       *[other] Replaced { $n } occurrences in { $files } files
    }
says-replace-not-changed = not changed: { $files }
says-calls-building = Building the call hierarchy…
says-calls-no-function = No function at the caret.
says-calls-failed = Call hierarchy failed: { $why }

## Settings, theme, keymap
says-settings-not-saved = Settings not saved: { $why }
says-theme-not-saved = Theme not saved: { $why }
says-keymap-not-saved = Keymap not saved: { $why }
says-claude-not-installed = Claude Code is not installed; { $hint }
says-claude-no-link = Claude Code will not see Ferris IDEA: { $why }
says-claude-no-folder = no settings folder is known for the session files
says-open-folder = Open
says-about-version = Version { $version }
says-about-platform = { $arch } on { $os }

## Keyboard diagnostics
says-keys-on = Keyboard diagnostics on: press the keys; rows go to { $path }
says-keys-on-no-log = Keyboard diagnostics on (no log folder: HOME is not set)
says-keys-off = Keyboard diagnostics off
says-keys-not-written = Keyboard diagnostics: cannot write { $path }: { $why }
says-keys-title = Keyboard diagnostics · { $layout } · run Keyboard Diagnostics again to stop
says-keys-empty = Press the keys to check; each one gets a row.

## The preview beside an entry of the intentions list
says-fix-selected-interpreter = the selected interpreter
says-fix-install = pip install { $packages } into { $into }
says-fix-learn = Saves the word to the project dictionary
says-fix-ignore = Not reported again in this project ({ $file })
says-fix-disable = Turns the rule off in the project's inspection profile
says-fix-imports = Runs Optimize Imports on the file
says-fix-options = Press → for the options
says-fix-host-file =
    { $n ->
        [one] { $file } (1 edit)
       *[other] { $file } ({ $n } edits)
    }
says-fix-host = Changes on the host: { $files }
says-refactoring-file-closed = { $title }: the file is no longer open.
says-refactoring-done = { $title }: done.
says-refactoring-failed = { $title } failed: { $why }
## Interactive rebase
says-rebase-from-log = Interactive rebase: start from a commit in the Git log (⌥I)
says-rebase-no-upstream = the branch has no upstream; start from a commit in the Git log (⌥I)
says-rebase-nothing = Interactive rebase: no commits since the base
says-rebase-failed = Interactive rebase: { $why }
