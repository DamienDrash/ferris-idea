### The AI Chat window: what is sent, what asks before it opens or writes, and what an agent may do (SPEC-0138, SPEC-0313, SPEC-0363).
### protected: bundled texts only

## What goes to the service
ai-chat-asks-nothing-sent = Nothing is sent to an AI service while they are off.
ai-chat-asks-offered = The open file is offered below the conversation; it is sent only when you click it. "+" attaches files, a symbol, a selection, problems, terminal output, a commit, the Git diff or the project structure; @ chooses a file.
ai-chat-asks-context-on = Goes with the next question; click to leave it out
ai-chat-asks-context-off = Not sent; click to send it with the next question
ai-chat-asks-sharing = Sharing: { $tabs } — its last command goes with each question when it changed
ai-chat-asks-terminal = Types the command into the terminal; it runs only when you press Enter

## Before code of an answer is written into a file
ai-chat-asks-apply-to = Apply to { $file }
ai-chat-asks-apply-same = { $file } already has this code
ai-chat-asks-apply-changes =
    { $added ->
        [one] Changes to { $file }: { $added } line added, { $deleted } removed — nothing changes until you apply
       *[other] Changes to { $file }: { $added } lines added, { $deleted } removed — nothing changes until you apply
    }
ai-chat-asks-apply = Apply Changes
ai-chat-asks-cancel = Cancel

## Before a link of an answer opens
ai-chat-asks-link = Open link
ai-chat-asks-link-open = Open this address in the browser?
ai-chat-asks-link-refused = Only http and https addresses open from the chat.
ai-chat-asks-open = Open

## What the status line warns about
ai-chat-asks-no-questions = no questions
ai-chat-asks-keychain = may read your login keychain
ai-chat-asks-reason = reason for Don't allow
ai-chat-asks-token = Sign-in Token…
