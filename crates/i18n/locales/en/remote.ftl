### Remote projects and hosts: the Remote Host window, the connection, files, ports and runs on the host (SPEC-0121, SPEC-0253, SPEC-0282).

## The connection in the status bar and its menu
remote-reconnecting = Reconnecting
remote-widget-reconnecting = { $host } · Reconnecting (attempt { $n })
remote-widget-disconnected = { $host } · Disconnected
remote-widget-closed = { $host } · Closed
remote-widget-removed = { $host } · Removed from the room
remote-widget-pending = save pending
remote-tip-pending = A save waits for the connection and is carried out when it is back
remote-tip-round = Connected to { $host }, round trip { $ms } ms
remote-tip-connected = Connected to { $host }
remote-tip-reconnecting = Reconnecting to { $host }: attempt { $n } in { $next } s, the host keeps the session for { $left } more
remote-tip-disconnected = Disconnected from { $host }: { $why }
remote-tip-closed = { $host }: closed
remote-tip-edits =
    { $n ->
        [one] 1 edit waits for the host
       *[other] { $n } edits wait for the host
    }
remote-menu-reconnect = Reconnect
remote-menu-disconnect = Disconnect
remote-menu-log = Show Connection Log
remote-menu-backend = Backend Info
remote-menu-ports = Ports…
remote-reconnecting-to = Reconnecting to { $host }…
remote-disconnected = Disconnected from { $host }; typing goes on, Reconnect connects again
remote-log-empty = nothing yet
remote-log-title = Connection log — { $host }
remote-backend-title = Backend — { $host }
remote-workspace = Workspace: { $name }
remote-workspaces = Other workspaces you may open: { $names }

## Opening, saving and changing files of the project on the host
remote-no-clipboard = Cut, copy and paste of files are not available in a project on another machine yet; use Rename
remote-save-first = save { $name } first; its text is held by the backend
remote-opening-project = Opening { $folder } on { $host }: connecting, checking the backend, starting it, opening the session… Escape stops
remote-opened-project = Opened { $folder } on { $host } as a remote project
remote-pairing = Pairing with { $address }…
remote-opening-stopped = Opening stopped; whatever was started on the host is ended
remote-opening-file = Opening { $file } on { $host }…
remote-open-failed = Cannot open { $file } on { $host }: { $why }
remote-list-failed = Cannot list a folder: { $why }
remote-edits-refused = { $file }: the host does not accept your edits. What you typed is only in this window; copy it to keep it
remote-save-not-open = Could not save { $file }: the backend on { $host } does not have it open; its changes are only in this editor
remote-saving = Saving { $file } on { $host }…
remote-no-history = Not in the local history: { $why }
remote-saved = Saved on host
remote-save-failed = Could not save { $file } on { $host }: { $why }
remote-unsaved-host = Some files could not be saved on the host: { $files }
remote-unsaved = Some files could not be saved: { $files }
remote-restore-changed = { $file }: changed on the host since; saving asks first
remote-restored = Restored { $n } file(s)
remote-restored-notes = Restored; { $notes }
remote-enter-name = Enter a name
remote-enter-new-name = Enter a new name without /
remote-not-in-project = not in the project
remote-no-project = no remote project
remote-root-rename = The project folder itself cannot be renamed
remote-created = Created { $file } on { $host }
remote-renamed = Renamed { $from } to { $to } on { $host }
remote-doc-not-open = { $file } is not open on { $host } yet

## Running and debugging on the host
remote-run-unavailable = Running is not available on this backend: { $why }
remote-run-configs-failed = Run configurations: { $why }
remote-run-starting = Starting { $name } on { $host }…
remote-run-not-started = Not started on { $host }: { $why }
remote-run-not-watched = Cannot watch the run: { $why }
remote-debugging = Debugging on { $host }…
remote-debug-failed = Cannot debug on { $host }: { $why }
remote-debug-kind = Cannot debug on the host: unknown program kind
remote-processes-failed = No processes of { $host }: { $why }
remote-run-item = Run '{ $name }' on { $host }
remote-debug-item = Debug '{ $name }' on { $host }
remote-attach-no-folder = the host named no project folder
remote-attach-kind = this kind of program is not attached to
remote-attach-target = the host named no attach target
remote-attach-failed = cannot attach: { $why }

## Ports of the host
remote-port-debug = Port { $port } on { $host } is a debug port: the debugger reaches it through the session
remote-port-listening = Port { $port } on { $host } is listening
remote-port-listening-of = Port { $port } on { $host } is listening ({ $program })
remote-port-ignore = Ignore
remote-port-debug-not = Port { $port } is a debug port: the debugger reaches it through the session, it is not forwarded
remote-port-forwarding = Forwarding port { $port } of { $host }…
remote-port-reconnecting = reconnecting to { $host }
remote-port-done = Port { $port } of { $host } is forwarded to { $local }
remote-port-failed = Port { $port } not forwarded: { $why }
remote-ports-remote-only = Ports are listed for a remote project
remote-ports-failed = Cannot list the ports: { $why }
remote-port-row = Port { $port } → { $local } (forwarded)
remote-ports-title = Ports — { $host }
remote-forward-stopped = The forward is stopped
remote-forward-none = No such forward

## Changes on the host from the editor
remote-not-yet = Not available for a remote project yet
remote-symbol-renaming = Renaming to { $name } on { $host }…
remote-symbol-renamed =
    { $n ->
        [one] Renamed { $from } to { $to } in 1 file on { $host }
       *[other] Renamed { $from } to { $to } in { $n } files on { $host }
    }
remote-symbol-nothing = Nothing to rename here.
remote-symbol-failed = Rename failed: { $why }
remote-action-done = { $name }: done.
remote-action-failed = { $name } failed: { $why }

## The Remote Host window
remote-title = Remote Host
remote-title-development = Remote Development
remote-field-alias = Alias
remote-field-host = Host name
remote-field-port = Port
remote-field-user = User
remote-field-identity = Identity file
remote-hint-alias = a name to connect with, e.g. test-vm
remote-hint-host = name or address, e.g. 192.168.64.5
remote-hint-port = optional, 22
remote-hint-user = optional, your login name
remote-hint-identity = optional, e.g. ~/.ssh/id_ed25519 (else your keys and agent)
remote-port-range = Port: a number from 1 to 65535
remote-add = Add
remote-add-help = Add a host to Ferris IDEA's list · Tab next field · Enter adds · Escape cancels
remote-row-recent = Recent: { $host }  { $folder }
remote-row-open = Open { $folder } as a remote project
remote-new-file = New file in { $folder }: type a name, Enter creates, Escape cancels
remote-new-folder = New folder in { $folder }: type a name, Enter creates, Escape cancels
remote-rename = Rename { $name }: type the new name or path, Enter renames, Escape cancels
remote-from-config = { $name } comes from ~/.ssh/config, which Ferris IDEA never changes; edit that file yourself
remote-open-elsewhere = Containers, WSL and paired hosts open from Remote Development
remote-is-file = { $name } is a file: choose a folder to open as a remote project
remote-hint-path = Path on the host (absolute, ~ or relative), Enter goes there
remote-hint-connect = Host alias or user@host[:port], Enter connects
remote-help-chooser = Go to the project folder, then Enter on its Open row · Escape goes back
remote-help-project = Go to the project folder, then Enter on its Open row · Escape stops opening
remote-help-recent = Recent remote projects, Ferris IDEA's hosts and ~/.ssh/config · Enter opens or connects
remote-help-backend = Enter opens · ⌘N file · ⇧⌘N folder · ⇧F6 rename · ⌘⌫ delete · ?text @symbol ! problems > run
remote-help-files = Enter opens · ⌥↑ up · F5 reads again · ⌘N file · ⇧⌘N folder · ⇧F6 rename · ⌘⌫ delete
remote-help-hosts = Ferris IDEA's hosts and ~/.ssh/config · Enter connects with your SSH keys and agent · ⌘⌫ removes one of Ferris IDEA's
remote-jump = Jump to: { $text }
remote-no-hosts = No hosts yet: Add Host…, or type user@host into the field
remote-empty-folder = This folder is empty
remote-not-connected = not connected
remote-add-host = Add Host…
remote-remove-host = Remove Host
remote-terminal = SSH Terminal
remote-hosts = Hosts
remote-button-file = New File
remote-button-folder = New Folder
remote-backend-runs = Backend: { $name } in { $folder }
remote-backend-start = Start Backend
remote-path = Path
remote-host = Host
remote-type-folder = Type the folder after the host: { $host } /path/to/project
remote-move-into-itself = Cannot move { $name } into itself

## Files of a host outside of a remote project
remote-no-problems = No host file was checked yet: open one inside the backend's folder
remote-host-added = Added { $name } to Ferris IDEA's hosts
remote-host-removed = Removed { $name } from Ferris IDEA's hosts
remote-connecting = Connecting to { $host }…
remote-connected = Connected to { $host }
remote-cannot-open = { $file } cannot be opened
remote-opened = Opened { $file }
remote-backend-starting = Starting Ferris IDEA's backend in { $folder }…
remote-backend-found = Backend { $name } (found on the host) runs in { $folder } with { $tools } tools
remote-backend-uploaded = Backend { $name } (uploaded) runs in { $folder } with { $tools } tools
remote-searching = Searching for { $text }…
remote-finding = Finding { $text }…
remote-backend-busy = the backend is busy
remote-did-create = Created { $file }
remote-did-rename = Renamed to { $file }
remote-did-delete = Deleted { $file }
remote-did-rename-open = Renamed to { $to }; the open copy still belongs to { $from }
remote-upload-only-project = Only files of this project are uploaded
remote-moved = Moved { $from } to { $to }
remote-did-upload =
    { $n ->
        [one] Uploaded { $target }: 1 file
       *[other] Uploaded { $target }: { $n } files
    }
remote-did-download =
    { $n ->
        [one] Downloaded { $target }: 1 file
       *[other] Downloaded { $target }: { $n } files
    }
remote-did-folders =
    { $n ->
        [one] 1 folder
       *[other] { $n } folders
    }
remote-did-links = { $n } link(s) left out
remote-problems = { $n } problems on the host in { $file } (! lists them)
remote-check-failed = Host check of { $file }: { $why }
remote-no-configs = The host's project has no run configurations (.ferris-idea/run.toml)
remote-running = Running { $name } on { $host }
remote-uploading = Uploading to { $file }…
remote-uploaded = Uploaded to { $file }
remote-upload-changed = { $file } changed on the host since it was opened: nothing was sent
remote-upload-failed = Upload failed: { $why }
remote-connect-first = Connect to a host in the Remote Host window first
remote-side-yours = Your copy
remote-side-host = On the host
remote-conflict-kept = Nothing was sent to { $file }: your copy keeps its edits and the host keeps its version. Saving again asks again
remote-conflict-title = { $name }: your copy and { $file }
remote-conflict-compared = Nothing was sent to { $file }. Save again to merge or overwrite
remote-conflict-merging = Merging your copy with { $file }: Apply uploads the result, closing sends nothing
