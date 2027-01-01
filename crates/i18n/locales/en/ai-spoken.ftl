### What a screen reader speaks about the AI Chat window (SPEC-0363 behaviour 68).

ai-spoken-asks-nothing = { $name } now works without asking
ai-spoken-turn = { $name } finished turn { $turn }
ai-spoken-turn-files =
    { $n ->
        [one] { $name } finished turn { $turn }, 1 file changed
       *[other] { $name } finished turn { $turn }, { $n } files changed
    }
ai-spoken-active = Allow once is active
ai-spoken-answer =
    { $lines ->
        [one] Answer complete, 1 line
       *[other] Answer complete, { $lines } lines
    }
ai-spoken-answer-code = Answer complete, lines: { $lines }, code blocks: { $blocks }
