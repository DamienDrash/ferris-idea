### Breakpoints: the popup in the gutter and the dialog (SPEC-0127, SPEC-0146). The signs ⌥ ⇧ ⌘ ↩ are keys;
### the window writes them as Alt, Shift, Ctrl and Enter where the system does.

breakpoints-title = Breakpoints
breakpoints-line = Line breakpoint
breakpoints-method = Method breakpoint

## The switches
breakpoints-enabled = Enabled
breakpoints-suspend = Suspend
breakpoints-suspend-all = All
breakpoints-suspend-thread = Thread
breakpoints-watch = Watch
breakpoints-entry = Method entry
breakpoints-exit = Method exit
breakpoints-log-hit = Log "breakpoint hit" message
breakpoints-log-stack = Log stack trace
breakpoints-remove-once = Remove once hit

## The fields and the line under each
breakpoints-condition = Condition
breakpoints-condition-hint = stop only when true, e.g. i == 3
breakpoints-condition-hint-kotlin = stop only when true, e.g. i == 3 · Kotlin: evaluated by Ferris IDEA at each hit (slower)
breakpoints-pass-count = Pass count
breakpoints-pass-count-hint = stop on this hit only, e.g. 5
breakpoints-log-message = Log message
breakpoints-log-message-hint = log instead of stopping; {"{"}expr{"}"} is evaluated
breakpoints-instances = Instance filter
breakpoints-instances-hint = only for these objects: ids as values show them, e.g. 33
breakpoints-classes = Class filter
breakpoints-classes-hint = only in these classes: dbg.*, -dbg.Main$Item excludes
breakpoints-callers = Caller filter
breakpoints-callers-hint = only when called from: Main.main, -Main.test excludes
breakpoints-depends = Disable until hitting
breakpoints-after-hit = After hit
breakpoints-after-hit-button = After hit: { $choice } ({ $key })
breakpoints-leave-enabled = Leave enabled
breakpoints-disable-again = Disable again

## Exceptions, methods and fields
breakpoints-exceptions-of = { $language } Exception Breakpoints
breakpoints-any-off = Any exception: off
breakpoints-any-caught = Any exception: caught
breakpoints-any-uncaught = Any exception: uncaught
breakpoints-any-both = Any exception: caught and uncaught
breakpoints-caught = Caught exceptions
breakpoints-uncaught = Uncaught exceptions
breakpoints-types = Exception types
breakpoints-types-hint = empty: any exception; else types, e.g. java.lang.NullPointerException
breakpoints-thrown-in = Exception classes
breakpoints-thrown-in-hint = only where thrown in these classes (Java): dbg.*, -dbg.Test excludes
breakpoints-method-group = Method Breakpoints
breakpoints-method-new = (new method breakpoint)
breakpoints-method-name = Method
breakpoints-method-name-hint = function or method, e.g. main, Shapes::area, com.acme.Shop.total
breakpoints-method-condition = Method condition
breakpoints-field-group = Field Watchpoints
breakpoints-field-new = (new field watchpoint)
breakpoints-field-name = Field
breakpoints-field-name-hint = the field, e.g. dbg.Main.Counter.n or dbg.Main$Counter#n
breakpoints-field-condition = Field condition
breakpoints-only-when-true = stop only when true
breakpoints-field-stop = Stop on: { $access }

## The list and the buttons
breakpoints-no-lines = No line breakpoints. Click a line number to add one.
breakpoints-line-group = Line Breakpoints
breakpoints-go-to-source = Go to Source (F4)
breakpoints-add-method = + Method Breakpoint (⌘N)
breakpoints-add-field = + Field Watchpoint (⇧⌘N)

## The popup
breakpoints-keys-expanded = ⇧↩ collapse · ⌘↩ done
breakpoints-keys = ⇧↩ expand · ↑↓ recent
breakpoints-more = More ({ $key })
