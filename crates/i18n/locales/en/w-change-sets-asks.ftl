### Decisions on change sets: accept, reject, undo, hybrid mode
### protected: bundled texts only

change-sets-status =
    { $status ->
         [pending] pending
         [applied] applied
         [rejected] rejected
         [undone] undone
        *[other] { $status }
    }
change-sets-count =
    { $status ->
         [pending] { $count } pending
         [applied] { $count } applied
         [rejected] { $count } rejected
         [undone] { $count } undone
        *[other] { $count } { $status }
    }
change-sets-new-file = new file
change-sets-file-deleted = deleted
change-sets-no-files = no files
change-sets-dropped = Accept applies the checked hunks; unchecked ones are dropped
change-sets-stale-base = Changed since the edit was proposed: accepting it is refused
change-sets-stale-written = Changed since the set wrote it: undoing it is refused
change-sets-rejected = Rejected
change-sets-accept-check = Accept
change-sets-reject = Reject
change-sets-accept-file = Accept File
change-sets-reject-file = Reject File
change-sets-undo-file = Undo File
change-sets-accept-all = Accept All
change-sets-reject-all = Reject All
change-sets-undo = Undo
change-sets-withheld = Text withheld: the name commonly holds secrets
change-sets-done-applied =
    { $count ->
        [one] Applied 1 file
       *[other] Applied { $count } files
    }
change-sets-done-undone =
    { $count ->
        [one] Undid 1 file
       *[other] Undid { $count } files
    }
change-sets-done-rejected =
    { $count ->
        [one] Rejected 1 file
       *[other] Rejected { $count } files
    }
change-sets-done-hunk = Rejected 1 hunk
change-sets-hybrid = Hybrid mode
change-sets-hybrid-line = Agents' writes wait here for your review
change-sets-hybrid-since = Agents' writes wait here for your review · On since { $when }, turned on by { $by }
change-sets-hybrid-unreadable = No settings folder: hybrid mode cannot be read
change-sets-hybrid-counts-on = Counts as on: { $why }
change-sets-allow-runs = Allow runs
change-sets-allow-runs-line = Agents may still start programs, tests and terminals
change-sets-hybrid-now-on = Hybrid mode is on
change-sets-hybrid-now-off = Hybrid mode is off
change-sets-runs-again = Agents may start programs again
change-sets-runs-no-more = Agents may no longer start programs
