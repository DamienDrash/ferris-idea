### "Waiting for you" in the overview: agents' requests and their answers (SPEC-0392 behaviours 13 to 19).
### protected: bundled texts only

overview-ask-title = Waiting for You ({ $count })
overview-ask-new = { $who } waits for you

overview-ask-command = { $agent } wants to run a command
overview-ask-edit = { $count ->
    [one] { $agent } wants to edit 1 file
   *[other] { $agent } wants to edit { $count } files
}
overview-ask-more-files = { $count ->
    [one] and 1 more file
   *[other] and { $count } more files
}
overview-ask-other = { $agent } asks for your approval
overview-ask-question = { $agent } has a question
overview-ask-sign-in = { $agent } needs you to sign in
overview-ask-error = { $agent } stopped with an error
overview-ask-in = in { $folder }
overview-ask-in-project = in { $folder }, the project folder
overview-ask-in-copy = in { $folder }, the task’s own working copy
overview-ask-refused-before = You refused a similar request in this turn.
overview-ask-hidden = Part of this command cannot be shown here: a secret or a character nobody sees. Decide in the task.

overview-ask-allow = Allow Once
overview-ask-refuse = Don’t Allow
overview-ask-show-all = Show All { $count } Lines
overview-ask-open = Open Task
overview-ask-review = Review the Change
overview-ask-answer = Answer in the Task
overview-ask-sign-in-there = Sign In in the Task

overview-ask-only-you-click = Only you can approve: click to allow. It runs this exact command one time.
overview-ask-only-you-space = Only you can approve: click, or press Space twice. It runs this exact command one time.
overview-ask-only-you-system = Only you can approve: click, or press Space and confirm with the system check. It runs this exact command one time.
overview-ask-not-yet = not yet active
overview-ask-not-active = Allow Once was not active yet: the list just changed. Click again.
overview-ask-not-in-view = Nothing was allowed: the whole request was not in view. Look at it, then press again.
overview-ask-too-tall = Nothing was allowed: this command is taller than the list. Allow it in the task.
overview-ask-pointer-only = Allow needs a click. Keys cannot approve in this setting.
overview-ask-not-from-keyboard = Keys sent by a program cannot approve. Press Space on the keyboard or click.
overview-ask-not-enter = Return never approves. Press Space twice or click.
overview-ask-too-soon = Allow is not active yet: wait a moment, then press Space.
overview-ask-space-again = Press Space again within 2 seconds to allow.
overview-ask-system = Ferris IDEA: allow { $agent } to run { $command } once
overview-ask-system-open = Confirm in the system’s dialog…
overview-ask-system-not-passed = The system check was not passed. Nothing was allowed.
overview-ask-system-failed = The system check could not run: { $why }

overview-ask-allowed = You allowed once: { $command }
overview-ask-refused = You did not allow it.
overview-ask-gone = This request has gone
overview-ask-over = No longer waits for you
overview-ask-stop-all = Stop All Agents
overview-ask-resume = Resume Agents
