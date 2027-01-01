### Questions about a host: trusting its project, comparing the digits, opening a database port, deleting and overwriting there (SPEC-0121, SPEC-0281, SPEC-0282).
### protected: bundled texts only

## Trusting the project on the host
remote-asks-trust-off = { $name } on { $host } is not trusted: nothing of it runs on the host — run configurations and Git hooks are skipped, language servers run in their safe configuration
remote-asks-trust = Trust { $folder } on { $host }? Its run configurations, Git hooks and build scripts may run code on the host
remote-asks-trust-yes = Trust Project
remote-asks-trust-no = Stay in Safe Mode
remote-asks-trusted = The project is trusted on { $host }
remote-asks-trust-failed = Could not trust the project on { $host }: { $why }

## Pairing: the digits and the host's key are shown exactly as they are
remote-asks-pair = Pair with { $address }?
remote-asks-digits = Compare these digits with the ones the host shows: { $digits }
remote-asks-key = Host key { $fingerprint }. Confirm only if both match.
remote-asks-digits-match = Digits Match
remote-asks-cancel = Cancel
remote-asks-declined = the pairing was declined; nothing was stored

## A port that looks like a database
remote-asks-database = Port { $port } looks like a database: a forwarded port can be reached by every user of this computer
remote-asks-forward = Forward Anyway

## Attaching a debugger over a connection Ferris IDEA does not protect
remote-asks-traffic = The traffic between the host and { $address } is not protected by Ferris IDEA.
remote-asks-delve = Cannot attach: Go on a host is attached to as a headless Delve server by its host:port on the host's loopback; start other Go programs with Debug
remote-asks-delve-loopback = Cannot attach: a Delve server's port is not protected, so it is attached to on the host's loopback only, not { $host }

## Deleting on the host and leaving a host out of the list
remote-asks-delete = Delete { $name }? Enter deletes, Escape keeps it
remote-asks-delete-folder =
    { $n ->
        [one] Delete { $name }/ and its 1 entry? Enter deletes, Escape keeps it
       *[other] Delete { $name }/ and its { $n } entries? Enter deletes, Escape keeps it
    }
remote-asks-remove-host = Remove { $name } from Ferris IDEA's hosts? Enter removes, Escape keeps it

## A file that changed on the host since it was opened
remote-asks-changed = { $name } changed on the host since you opened it
remote-asks-lines =
    { $n ->
        [one] 1 line
       *[other] { $n } lines
    }
remote-asks-deleted = Your copy: { $lines } changed since you opened it. The host deleted the file.
remote-asks-deleted-write = Overwrite writes your copy there again.
remote-asks-both = Your copy: { $yours } changed. On the host: { $theirs } changed since you opened it.
remote-asks-merge-clean = Merge takes both sides' changes; none of them conflict.
remote-asks-merge-conflicts =
    { $n ->
        [one] Merge takes both sides' changes; 1 region conflicts and needs your choice.
       *[other] Merge takes both sides' changes; { $n } regions conflict and need your choice.
    }
remote-asks-no-text = The file is not text: it can be compared, not merged.
remote-asks-overwrite-loses = Overwrite discards the host's change: { $lines }.
remote-asks-merge = Merge…
remote-asks-compare = Compare
remote-asks-overwrite = Overwrite Host Version

## Copies a closed window left behind
remote-asks-copies =
    { $n ->
        [one] 1 file had unsaved changes when Ferris IDEA last closed: { $files }
       *[other] { $n } files had unsaved changes when Ferris IDEA last closed: { $files }
    }
remote-asks-restore =
    { $n ->
        [one] Restore 1 unsaved file
       *[other] Restore { $n } unsaved files
    }
remote-asks-discard = Discard the copies
remote-asks-later = Decide later
remote-asks-discarded = The recovery copies were discarded
