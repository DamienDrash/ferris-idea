### Project rooms: links, roles, people, shared terminals and debug sessions (SPEC-0323).

d2-join-ago-moments = under a minute ago
d2-join-ago-minutes = { $n } min ago
d2-join-ago-hours = { $n } h ago
d2-join-ago-days = { $n } days ago
d2-join-paired-host = Paired host
d2-join-row-host = Host
d2-join-row-project = Project
d2-join-row-room = Room
d2-join-row-key = Host key
d2-join-row-role = Role
d2-join-row-link = Link
d2-join-row-pasted = Pasted
d2-join-done = Joined the room of { $folder } on { $host } as { $role }{ $less }
d2-join-joined = Joined
d2-join-no-settings = no settings folder for remote projects
d2-join-cannot-open = Cannot open the window: { $why }
d2-join-title = Join Project by Link
d2-join-paste = Paste
d2-join-clear = Clear
d2-join-check-again = Check Again
d2-join-working = Working…
d2-join-join = Join
d2-join-cancel = Cancel

## The Share dialog and the room widget.
d2-room-asking = Asking the host about the room…
d2-room-none = No room yet. A room lets others work on the same files with you at the same time.
d2-room-name = Room { $name }
d2-room-never-ends = never ends
d2-room-ends-moments = ends in under a minute
d2-room-ends-minutes = ends in { $n } min
d2-room-ends-hours = ends in { $n } h
d2-room-ends-days = ends in { $n } days
d2-room-connected = Connected
d2-room-reconnecting-line = Reconnecting — your edits wait and are sent when the connection is back
d2-room-offline-line = Offline — your edits wait until you reconnect
d2-room-you-in = You are in the room
d2-room-nobody = Nobody else is here
d2-room-and-more = and { $n } more
d2-room-with = With { $names }
d2-room-click-share = Click to share
d2-room-widget = Room · { $count }
d2-room-widget-title = Project room { $name }
d2-room-you = you
d2-room-away = away
d2-room-not-here = not here

## Following, activity and the avatars.
d2-follow-following = Following { $name }. Type or move the caret to stop.
d2-follow-stopped = Stopped following { $name }
d2-follow-left = { $name } left the room; stopped following
d2-follow-unknown = no participant { $name } in the room
d2-follow-self = a window cannot follow itself
d2-news-started = { $who } started { $name }
d2-news-finished = { $name } of { $who } finished
d2-news-failed = { $name } of { $who } failed
d2-avatar-away = Away
d2-avatar-follows-you = Following you
d2-avatar-click-stop = Click to stop following
d2-avatar-click-follow = Click to follow
d2-avatar-more = { $n } more

## Comments.
d2-comment-resolved = Resolved
d2-comment-reply = Reply
d2-comment-reopen = Reopen
d2-comment-resolve = Resolve
d2-comment-new-on-line = New comment on line { $line }
d2-comment-comment = Comment
d2-comment-reply-to = Reply to { $name }
d2-comment-title = Comments
d2-comment-close = Close
d2-comment-cannot = Comments need a project room and the role commenter or higher in it
d2-comment-count =
    { $n ->
    [one] { $n } comment
   *[other] { $n } comments
    }
d2-comment-one-resolved = { $count } · resolved
d2-comment-all-resolved = { $count } · all resolved
d2-comment-empty = Write a comment first
d2-comment-too-long = A comment has at most 16384 bytes
d2-comment-just-now = just now
d2-comment-add = Add Comment

## The room history.
d2-history-needs-room = Room history needs a project room (File › Share Project…)
d2-history-outside = Outside the room
d2-history-edited = Edited { $what }
d2-history-created = Created { $what }
d2-history-created-folder = Created folder { $what }
d2-history-renamed = Renamed { $from } to { $to }
d2-history-deleted = Deleted { $what }
d2-history-changed-outside = Changed { $what } outside the room
d2-history-version = Version “{ $name }”
d2-history-and-more = { $shown } and { $n } more
d2-history-changes = { " " }({ $n } changes)
d2-history-marks = Version “{ $name }” marks this point. Restore this version brings every file changed after it back to how it was here.
d2-history-same = { $file } reads the same before and after
d2-history-empty = Nothing has changed in this room yet
d2-history-loading = Loading…
d2-history-version-badge = Version
d2-history-of = Room history of { $project }
d2-history-close = Close

## Debug sessions, terminals and undo.
d2-debug-of = { $adapter } of { $name }
d2-debug-stopped = { $name } stopped sharing a debug session
d2-debug-stopped-this = { $name } stopped sharing this session
d2-debug-watch-ended = watching ended: { $why }
d2-debug-no-thread = no thread to watch with: { $why }
d2-debug-refused = the debugger refused it
d2-debug-watching = Watching { $title }
d2-debug-open-of = Open the debug session of { $name }
d2-debug-open = Open
d2-debug-cannot-share = Cannot share: { $why }
d2-debug-stop-own = Stop your own debug session first, then watch
d2-debug-cannot-watch = Cannot watch: { $why }
d2-term-gone = { $name } does not share a terminal any more
d2-term-no-room = This window is in no room; share the project first
d2-term-starting = This terminal is still starting
d2-term-not-shared = not shared any more
d2-term-ended = ended
d2-term-reconnecting = Reconnecting
d2-term-tab = Terminal ({ $name })
d2-term-back-editor = Back to Editor
d2-term-back-terminal = Back to Terminal
d2-term-yours-alone = This terminal is yours alone; a new one can be shared
d2-term-open-of = Open the terminal of { $name }
d2-term-open = Open
d2-undo-undone =
    { $n ->
        [one] Undone: { $name } ({ $n } file)
       *[other] Undone: { $name } ({ $n } files)
    }

d2-undo-redone =
    { $n ->
        [one] Redone: { $name } ({ $n } file)
       *[other] Redone: { $name } ({ $n } files)
    }
d2-undo-cannot-undo = Cannot undo { $name }: { $why }
d2-undo-cannot-redo = Cannot redo { $name }: { $why }
