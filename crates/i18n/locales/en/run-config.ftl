### The dialog Run/Debug Configurations (SPEC-0327). The signs ⌥ ⌘ ⌫ are keys; the window writes them
### as Alt and Ctrl where the system does.

run-config-title = Run/Debug Configurations
run-config-select-first = Select a configuration to run
run-config-remote = The configurations of a remote project are kept on its host; they are shown read-only here.

## The list
run-config-back = ‹ Configurations
run-config-back-name = Configurations
run-config-templates = Templates
run-config-add = Add ⌘N
run-config-remove = Remove ⌫
run-config-copy = Copy ⌘D
run-config-up = Move Up ⌥↑
run-config-down = Move Down ⌥↓
run-config-new-folder = New Folder
run-config-edit-templates = Edit templates per type…
run-config-edit-templates-name = Edit templates per type
run-config-no-configurations = No run configurations
run-config-add-first = Add Configuration…
run-config-add-new = Add New Configuration
run-config-empty = empty
run-config-folder-of = Folder { $name }
run-config-template-name = Template { $kind }

## A folder
run-config-folder-empty = No configuration is in this folder yet. It is written to run.toml with its first configuration: select a configuration and choose the folder under Folder.
run-config-folder-members = In this folder: { $names }
run-config-folder-remove = Remove Folder
run-config-folder-remove-hint = Its configurations stay; they are listed without a folder.
run-config-no-folder = No folder

## A template
run-config-template-of = Template: { $kind }
run-config-template-about = A new configuration of this type starts as a copy of this template. Configurations that exist are not changed. Stored in .ferris-idea/run.toml.
run-config-interpreter-hint = in place of `{ $program }`; empty for `{ $program }`
run-config-options-hint = placed right after the program, quoted as in a shell

## The form
run-config-choose = Select a configuration, or add one with ⌘N
run-config-detected = Detected from the build files: Copy (⌘D) makes an editable configuration.
run-config-temporary = Temporary: kept for this session only.
run-config-save-temporary = Save Configuration
run-config-kind = Kind
run-config-kind-run = Run
run-config-kind-test = Test
run-config-instances = Instances
run-config-single = One at a time
run-config-multiple = Allow multiple instances
run-config-name = Name
run-config-command = Command line
run-config-command-hint = the program and its arguments, quoted as in a shell: node main.js "two words"
run-config-cwd = Working directory
run-config-cwd-hint = relative to the workspace; ${"{"}workspace{"}"} is allowed
run-config-environment = Environment
run-config-environment-hint = one NAME=value per line
run-config-report = Report format
run-config-report-hint = libtest, tap or junit
run-config-report-file = Report file
run-config-report-file-hint = JUnit file written by the tool, relative to the workspace
run-config-timeout = Timeout (seconds)
run-config-timeout-hint = empty for 600
run-config-folder = Folder
run-config-folder-hint = groups the configuration in the lists; empty for none
run-config-tasks = Before-launch tasks
run-config-tasks-hint = one per line, run in this order after the configurations above: build · tool [cwd=folder] command line · browser [wait=port] URL (opened after the start; with wait= once that local port answers)
run-config-interpreter = Interpreter
run-config-options = Options
run-config-folder-name = Folder name
run-config-before = Before launch
run-config-before-add = Add before-launch task
run-config-task-build = Build
run-config-task-tool = Run external tool…
run-config-task-browser = Open browser…

## Questions
## What the status bar says
run-config-problem = Run configurations: { $why }
run-config-none-yet = No run configurations: add [[run]] entries to { $file }
run-config-gone = the configuration no longer exists
run-config-pin-not-kept = Could not keep the pin: { $why }
run-config-saved-file = Saved { $file }
run-config-deleted-temporary = Deleted the temporary configuration { $name }
run-config-deleted = Deleted { $name } from { $file }
run-config-not-deleted = Could not delete { $name }: { $why }
run-config-saved = Saved { $name } to { $file }
run-config-not-saved = Could not save { $name }: { $why }
run-config-copied = Copied { $name } to { $file }
run-config-not-copied = Could not copy { $name }: { $why }
