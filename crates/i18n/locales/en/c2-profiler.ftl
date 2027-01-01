### The profiler tool window, attaching to a process and the times beside the lines (SPEC-0120).

profiler-title = Profiler
profiler-tab-call-tree = Call Tree
profiler-tab-hot-spots = Hot Spots
profiler-tab-flame = Flame Graph
profiler-tab-timeline = Timeline
profiler-tab-events = Events
profiler-tab-types = Event Types
profiler-ms = { $ms } ms
profiler-lane = { $thread }  { $from }–{ $to }  CPU { $cpu }  waited { $waited }
profiler-event-type = Type  { $name }
profiler-stack = Stack
profiler-peak = JVM up to { $jvm } · machine { $machine }
profiler-no-cpu = no CPU load recorded
profiler-thread = Thread { $name }
profiler-busy = Profiling { $name }…
profiler-none = No profile yet: select a run configuration and choose Profile
profiler-samples = { $count } samples
profiler-measured = { $amount } measured
profiler-held = { $amount } held
profiler-of-allocations = · allocations
profiler-of-total-time = · total time
profiler-dropped =
    { $n ->
        [one] · { $n } more event not kept
       *[other] · { $n } more events not kept
    }
profiler-self = self { $time }
profiler-total = total { $time }
profiler-gc-pauses =
    { $n ->
        [one] GC  { $n } pause over { $span }
       *[other] GC  { $n } pauses over { $span }
    }
profiler-attach-head = Attach to a running process: type part of its command or PID
profiler-filter = Filter: { $filter }
profiler-cpu-time = CPU time
profiler-total-time = Total time
profiler-allocations = Allocations
profiler-help-picker = Type to filter · Enter attaches (CPU) · ⌥Enter heap snapshot · Escape closes
profiler-help-hot-memory = Functions by bytes they allocated themselves · Enter source · Tab next view · F5 profile again
profiler-help-flame-memory = Width = share of the bytes held, top calls below · double-click opens the source
profiler-help-tree = ↑↓ select · → open · ← close · Enter source · P only project code · Tab next view · F5 profile again
profiler-help-hot = Functions by time spent in themselves · Enter source · P only project code · Tab next view · F5 profile again
profiler-help-flame = Width = share of the run, top calls below · click selects, double-click opens the source
profiler-help-timeline = Threads over the run: life, running, waits; CPU and GC above · ↑↓ select · Enter shows its calls · = − zoom · ←→ move · 0 all · T CPU/total time
profiler-help-types = Every event type of the recording by category, with its count · Enter lists its events with their properties
profiler-help-events = Events by start, properties below · ↑↓ select · Enter source · 5 these events · 6 all event types
profiler-properties = Event properties
profiler-only-project = Only project code
profiler-close-profile = Close profile
profiler-end-limit = · ended at the time limit
profiler-end-unknown = · exit code unknown
profiler-end-code = · exit code { $code }
profiler-end-signal = · ended by a signal

## Status bar
profiler-not-in-workspace = { $file } is not in the workspace
profiler-cannot-list = Cannot list processes: { $error }
profiler-already = A profile is already being recorded
profiler-process = process { $pid }
profiler-attached-title = { $name } (attached)
profiler-attached = Attached to { $pid }
profiler-attach-failed = Attaching to { $pid } failed: { $error }
profiler-done = Profiled { $name }: { $ms } ms
profiler-failed = Profiling { $name } failed: { $error }
profiler-not-in-profile = { $name } is not in the profile shown
profiler-line = Line { $line }: { $share } of the run ({ $total }), self { $own_share } ({ $own }) in { $where }
