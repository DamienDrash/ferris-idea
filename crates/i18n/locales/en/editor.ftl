### What an editor says of itself to assistive tools (SPEC-0319 behaviour 45f).

editor-untitled = New file
editor-held-back = This file may hold keys or passwords, so its text is not given to assistive tools. To let them read it until it is closed, choose Show Text to Screen Readers… in Find Action
editor-released = This file may hold keys or passwords. Screen readers can read it until it is closed or hidden again
editor-hide-again = Hide Again
editor-show-to-readers = Show Text to Screen Readers…
editor-hide-from-readers = Hide Text from Screen Readers
editor-nothing-held-back = The text of this file is not held back from screen readers, or the file is not on this computer

# What a screen reader says of the marks left of the text.
gutter-said-run = Run or debug, line { $line }
gutter-said-breakpoint = Breakpoint, line { $line }: remove
gutter-said-fold = Fold, line { $line }
gutter-said-unfold = Unfold, line { $line }
gutter-said-bookmark = Bookmark, line { $line }
gutter-said-mark = { $what }, line { $line }
gutter-said-run-failed = Run or debug, line { $line }: failed in the last run

# Behind the line of a test whose last run failed; $reason is what the test runner said.
test-failed-here = Failed
test-failed-because = Failed: { $reason }
