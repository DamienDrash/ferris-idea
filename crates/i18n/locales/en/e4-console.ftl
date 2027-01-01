### The lines Ferris IDEA itself writes into the debug console

e4-console-client-side = The debug adapter cannot evaluate breakpoint conditions, hit counts or log messages; Ferris IDEA evaluates them at each hit. This is slower: the program stops briefly every time such a line is reached.
e4-console-kotlin-nested = kotlin-debug-adapter did not take the breakpoints of { $file } for the classes inside `{ $class }`; they stop only in code of `{ $class }` itself and of inner classes that are loaded already.
e4-console-unbound = The breakpoint at { $file }:{ $line } cannot stop the program: { $why }.
e4-console-condition = The condition `{ $condition }` at { $place } could not be evaluated: { $why }. Stopped there.
