### What becomes of working agents when their project's window closes (SPEC-0393 behaviour 5).
### protected: bundled texts only

close-agents-one = Agents are still working in { $project }
close-agents-many = Agents are still working in { $n } projects
close-agents-kept = They can go on without a window. What they ask waits for you; nothing is allowed meanwhile.
close-agents-keep = Keep Agents Running
close-agents-stop = Stop Agents and Close
close-agents-cancel = Cancel

quit-agents = { $count ->
    [one] 1 agent is still working. Quitting stops it.
   *[other] { $count } agents are still working. Quitting stops them.
}
quit-agents-stop = Stop Agents and Quit

close-agents-from-now-on = Do this from now on
close-agents-four-hours = Stop each agent after 4 hours of running time
close-agents-no-limit = The time limit could not be set, so nothing was closed
close-agents-no-folder = There is no settings folder
close-agents-on-host = Agents are still working on the other computer
close-agents-end = Ends with the window:
