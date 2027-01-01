### Project rooms: links, roles, people, shared terminals and debug sessions (SPEC-0323).
### protected: bundled texts only

d2-join-account-note = Joining needs an account on the host: you log in with your own SSH keys, as for Remote Development…
d2-join-trust-note = The fingerprint protects against a wrong host, not against a forged link: get links over a channel you trust.
d2-join-device-note = You join as this device over the paired channel; the rights the host gave the device limit the role.
d2-join-pair-note = A link never pairs a device with a host: get links and pairing codes over a channel you trust.
d2-join-unreachable = Cannot reach { $host }:{ $port }: { $why }. Check the address, your network or VPN, and that the host is running.
d2-join-unreachable-paired = Cannot reach the room's paired host: { $why }. Check your network or VPN, and that `ferris-idea serve --pair` runs there.
d2-join-no-answer = no answer within { $seconds } s
d2-join-expired = This link ended { $ago }. Ask an admin of the room for a new one.
d2-join-not-admitted = The host did not admit this link: it was withdrawn, has ended or is not from this room. Ask an admin of the room for a new link.
d2-join-removed = You were removed from this room. Ask an admin to add you.
d2-join-unknown-key = The host key of { $host } is not in your known_hosts yet; Ferris IDEA does not add host keys itself. Follow the steps below, then Check Again.
d2-join-not-paired = This device is not paired with the room's host, and a link never pairs it. Follow the steps below, then Check Again.
d2-join-no-post-quantum = { $why }. Ferris IDEA joins only with post-quantum protection; ask the host's owner to update OpenSSH (9.0 or later, ML-KEM from 9.9), or update your own.
d2-join-login-refused = Your SSH login to { $host } was refused. Joining needs an account on the host with your SSH key.
d2-join-no-room = The project on the host has no room (any more).
d2-join-other-room = The project's room is not the one the link names; nothing was joined.
d2-join-wrong-key = The host key in the link does not match the one you trust for this host. This can mean an attack or a forged link; do not join. Check with the room's admin over another channel.
d2-join-no-known-hosts = Ferris IDEA cannot read your known_hosts here, so it cannot check the host
d2-join-device-paired = This device is paired with the room's host ({ $path })
d2-join-key-matches = The host key matches your known_hosts
d2-join-key-unknown = The host key is not in your known_hosts yet
d2-join-step-ask = Ask the host's owner to run `ferris-idea serve --pair` and tell you its address and the pairing code.
d2-join-step-open = Open Remote Development… with paired://<host>:<port>#<code> and compare the six digits with the owner.
d2-join-not-as-link = , not as { $role } as the link says

## Roles as a sentence names them.
d2-role-viewer = viewer

d2-role-editor = editor
d2-role-commenter = commenter
d2-role-runner = runner
d2-role-admin = admin
d2-role-commenter-title = Commenter

## Sharing, roles and links in the dialog.
d2-room-mine-admin = Room { $name } · you are admin
d2-room-mine-role = Room { $name } · you are { $role }. Only an admin of the room makes links and removes people.
d2-room-read-only = Your role in this room is { $role }{ $why }: files are read-only and nothing you type is shared
d2-room-lacks-rights = { " " }(editor needs { $rights }, which this connection lacks)
d2-room-gone = You are no longer in this room ({ $why }): files are read-only and nothing you type is shared
d2-room-share-of = Share { $project } on { $host }
d2-room-runner-warning = { $name } can then run any command on { $host } with the project owner's rights: terminals, programs and the debugger.
d2-room-link-fresh = { $role } link, { $ends }. Shown only now. Whoever gets it also needs an account on { $host } or a paired device of it.
d2-room-links-in-force = Links in force
d2-room-no-link = No link works now
d2-room-new-link = New link
d2-room-create-link = Create Link
d2-room-revoke = Revoke
d2-room-remove = Remove
d2-room-remove-ask = Remove { $name }?
d2-room-make-runner = Make Runner
d2-room-keep = Keep
d2-room-cancel = Cancel

## Restoring and deleting.
d2-history-needs-role = Restoring needs the role editor or higher in this room.
d2-history-restore-one-version = Restore 1 file to how it was at version “{ $version }”?
d2-history-restore-many-version = Restore { $n } files to how they were at version “{ $version }”?
d2-history-restore-one-change = Restore 1 file to how it was after this change?
d2-history-restore-many-change = Restore { $n } files to how they were after this change?
d2-comment-delete-thread = Delete this comment and its replies?
d2-comment-delete-one = Delete this comment?
d2-comment-delete = Delete
d2-comment-keep = Keep

## Shared terminals and debug sessions.
d2-watch-off = Off
d2-watch-only = Watch
d2-watch-type = Watch and type
d2-watch-control = Watch and control
d2-others-may = Others in the room may
d2-may-watch-type = watch and type
d2-may-watch = watch
d2-may-watch-only = watch only
d2-may-watch-control = watch and control
d2-term-title = Terminal of { $name } · { $may }
d2-term-shares = { $name } shares a terminal: you may { $may }

d2-avatar-role = Role: { $role }
d2-comment-needs-role = Commenting needs the role commenter or higher in this room.
d2-debug-not-yours = this is { $name }'s debug session; only they can do that
d2-debug-shares = { $name } shares a debug session ({ $adapter })
d2-history-keep = Keep
d2-history-nothing-to-restore = Nothing to restore: the files already read like this.
d2-history-restore = Restore
d2-history-restore-version = Restore this version
d2-history-restored-many = Restored { $n } files. The room's undo takes it back.
d2-history-restored-one = Restored 1 file. The room's undo takes it back.
d2-join-paste-hint = Paste a room link you got from an admin of the room (⌘V).
d2-room-you-are = You are { $role }


d2-room-start = Start Room
d2-room-copy = Copy
d2-room-history = History
d2-room-close = Close
d2-role-button-viewer = Viewer
d2-role-button-editor = Editor
d2-role-button-runner = Runner
d2-life-hour = 1 hour
d2-life-day = 1 day
d2-life-week = 7 days
d2-life-month = 30 days
d2-room-copied = Copied the link to the clipboard
d2-room-people = People
d2-room-role = Role
d2-room-works-for = Works for
