### The AI Assistant seen from the editor: attaching, inserting and sharing (SPEC-0369).

ai-ide-session-gone = that session is no longer offered
ai-ide-not-yet = { $file } does not exist yet
ai-ide-opened = Opened { $url }
ai-ide-open-to-attach = Open a file to attach it
ai-ide-select-to-attach = Select text to attach it
ai-ide-open-to-put = Open a file to put the code into
ai-ide-select-to-replace = Select the code to replace in the editor first
ai-ide-open-to-apply = Open the file to apply the code to
ai-ide-selection = { $file } (selection)
ai-ide-not-open = The file is no longer open
ai-ide-changed = The file changed since the preview; press Apply again to see the new diff
ai-ide-applied = Applied to { $file }; Undo takes it back
ai-ide-select-code = Select code in the editor to attach it
ai-ide-no-commit = The project has no Git commit to attach
ai-ide-structure =
    Project structure · { $n ->
        [one] { $n } file
       *[other] { $n } files
    }
ai-ide-off = The AI Assistant is off; switch it on in Settings › Tools › AI Assistant
ai-ide-attach-to = Attach to Chat
ai-ide-no-text = { $file } is no text file; nothing attached
ai-ide-commit = Commit { $hash } · { $subject }
ai-ide-no-such-commit = Git has no commit { $hash }
ai-ide-no-terminal = No terminal tab is open
ai-ide-terminal-empty = The terminal shows nothing to attach
ai-ide-foreign-terminal = Another person's or device's terminal is not shared with the chat
ai-ide-shared = This tab is shared with the AI chat until you stop sharing it
ai-ide-unshared = This tab is no longer shared with the AI chat
ai-ide-private = This tab is private: nothing in it goes to the chat
ai-ide-no-output = The Run tool window shows no output
ai-ide-run = Run "{ $name }"
ai-ide-select-failed = Select a failed test first
ai-ide-test = Test { $name }
ai-ide-no-problems = No problems to attach
ai-ide-problems-file = Problems { $file }
ai-ide-problems-many = Problems { $file } · { $n }
ai-ide-problems = Problems · { $n }
ai-ide-no-repo = The project is not a Git repository
ai-ide-no-changes = No changes against HEAD
ai-ide-diff =
    Git diff · { $files ->
        [one] { $files } file
       *[other] { $files } files
    }
ai-ide-inserted-terminal = Inserted into the terminal; press Enter to run it
ai-ide-no-cache = No cache folder for the agent log
ai-ide-log-failed = The agent log cannot be written: { $why }
ai-ide-turn-gone = Turn { $turn } is no longer kept
ai-ide-replaced-in = Replaced the selection in { $file }; Undo takes it back
ai-ide-inserted-into = Inserted into { $file }; Undo takes it back
ai-ide-no-stderr = Nothing on standard error so far.
