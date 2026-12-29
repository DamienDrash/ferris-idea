### Sharing a project of this computer with guests (SPEC-0323 behaviours 107 to 113).
### protected: bundled texts only

## Before anything listens.

share-title = Share This Project
share-reach-computer = While you share, only this computer can reach the project, and only a guest you let in can open it.
share-reach-network = While you share, any computer on your network can reach { $address }, but only a guest you let in can open the project.
share-access-goes-off = Remote access for your own devices is on. It is turned off when you start.
share-network = Reachable from the network ({ $address })
share-network-none = Reachable from the network (no network address)
share-qr = Show a QR code instead of the short code
share-start = Start Sharing
share-cancel = Cancel

## Letting a guest in.

share-invite-code = Give your guest this address and code. They enter both under File › Remote Development…; the code works once, for 5 minutes.
share-invite-qr = Let your guest scan this code within 5 minutes; it works once.
share-digits-ask = “{ $name }” ({ $fingerprint }) wants to come in.
share-digits-compare = Ask your guest for the six digits on their screen and compare them with these:
share-declined = Declined. Nobody was let in.
share-role-ask = What may “{ $name }” do in this project?
share-role-viewer = Viewer
share-role-editor = Editor
share-role-runner = Runner
share-role-viewer-allows = View: read every file of this project and change nothing.
share-role-editor-allows = Edit: also change, create and delete files, and commit to Git.
share-role-runner-allows = Run: also start programs, terminals and the debugger on this computer.
share-runner-warning = { $name } can then run any command on this computer with the project owner's rights: terminals, programs and the debugger.
share-let-in-button = Let In
share-letting-in = Letting “{ $name }” in…
share-let-in = “{ $name }” can open this project now, as { $role }.
share-not-let-in = Cancelled. “{ $name }” was not let in.
share-over = The sharing has ended. Nobody else is in this project.

## The Share dialog.

share-of = Share { $project }
share-nobody = Nobody else is in this project, and nothing of it can be reached from outside.
share-guest-can = A guest can read every file of this project, also ones Git ignores. An Editor can change and delete them. A Runner can run any command on this computer as you. What a guest has read stays with them.
share-saves = While the project is shared, changes are saved by themselves. Sharing ends when you stop it or close this window.
share-this-project = Share This Project…
share-on-computer = Shared at { $address }. Only this computer can reach it, and only guests you let in can open it.
share-on-network = Shared at { $address }. Your network can reach it, and only guests you let in can open it.
share-waiting = Somebody entered the code. Compare the digits to let them in.
share-compare = Compare Digits…
share-invite = Invite Someone…
share-stop = Stop Sharing
share-empty = No guest is here yet.

## The status bar.

share-status = { $guests ->
    [0] Shared: nobody is here yet
    [one] Shared: { $guests } guest
   *[other] Shared: { $guests } guests
}
share-status-waiting = Shared: somebody wants to come in
share-status-tip = This project is shared at { $address }. Click to see who is here, to invite or to stop.
share-needs-project = This window has no project of this computer to share; open the folder with File › Open.
