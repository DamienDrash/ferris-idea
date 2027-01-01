### The questions and notices about closing a window and quitting: what ends and what stays
### (SPEC-0261, SPEC-0369 behaviour 14).
### protected: bundled texts only
f3-quit-running = Still running, ended when Ferris IDEA quits:
f3-quit-stop-question = Stop running processes and quit?
f3-quit-stop = Stop and Quit
f3-quit-save-question = Save changes before quitting?
f3-quit-save = Save All and Quit
f3-quit-discard = Quit Without Saving
f3-quit-confirm = Quit Ferris IDEA?
f3-quit = Quit
f3-more = and { $count } more
f3-close-running = Still running, ended when the window closes:
f3-close-stop-question = Stop running processes and close?
f3-close-stop = Stop and Close
f3-close-save-question-one = Save changes before closing { $project }?
f3-close-save-question-many = Save changes before closing the { $count } projects?
f3-close-save = Save All and Close
f3-close-discard = Close Without Saving
f3-unsaved-files = { $count ->
    [one] 1 file is unsaved
   *[other] { $count } files are unsaved
}
f3-unsaved-remote = { $count ->
    [one] 1 remote file is unsaved
   *[other] { $count } remote files are unsaved
}
f3-save-all = Save All
f3-dont-save = Don't Save
f3-work-run = { $project }: run configuration "{ $name }"
f3-work-debug = { $project }: debug session "{ $name }"
f3-work-statement = { $project }: database statement
f3-pending = work became pending meanwhile: { $what }
f3-not-saved = not saved: { $what }
f3-nothing-closed = Nothing was closed
f3-did-not-quit = Ferris IDEA did not quit
f3-not-started = Not started: { $name } keeps running
