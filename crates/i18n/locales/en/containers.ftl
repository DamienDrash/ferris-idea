### The Containers tool window (SPEC-0119): list, menu, fields. What removes something is asked in containers-asks.ftl.

## The headings of the list
containers-docker-reading = Docker — reading…
containers-kubernetes-reading = Kubernetes — reading…
containers-reading = reading…
containers-warning = Warning: { $warning }
containers-containers = Containers ({ $n })
containers-images = Images ({ $n })
containers-networks = Networks ({ $n })
containers-volumes = Volumes ({ $n })
containers-forwards = Port forwards ({ $n })
containers-namespace-empty = No workloads or services in this namespace
containers-kube-workloads = Workloads
containers-kube-network = Network
containers-kube-configuration = Configuration
containers-kube-storage = Storage
containers-kube-crds = Custom Resources
containers-kube-events = Events
containers-kube-count = { $section } ({ $n })

## The rows
containers-network = network { $name }
containers-built-in = built-in
containers-no-containers = no containers
containers-count =
    { $n ->
        [one] 1 container
       *[other] { $n } containers
    }
containers-volume = volume { $name } { $driver }
containers-volume-used = volume { $name } { $driver } used by { $containers }
containers-group = Compose: { $name } ({ $folder }, read-only)
containers-group-elsewhere = another folder
containers-engine = Engine { $name } { $address }
containers-forward-ended = ended: { $why }
containers-not-created = not created
containers-some-running = { $running }/{ $all } running
containers-age-minutes = { $n } min
containers-age-hours = { $n } h
containers-age-days =
    { $n ->
        [one] { $n } days
       *[other] { $n } days
    }
containers-age-years =
    { $n ->
        [one] { $n } years
       *[other] { $n } years
    }

## The header, the pane and the fields
containers-keys = Enter logs · i details · t processes · b files · z pause · y YAML · k describe · ← → fold · ⇧F10 menu · Tab pane · p pull · e shell · o open · f forward · s start · x stop · r restart · Delete twice removes or prunes · u/d/+ compose · c context · n namespace · F5 refresh
containers-pane-keys-logs = Tab keys here · ↑ pauses · End follows · / search · ⌥C ⌥W ⌥X ⌥L · Enter next match · p earlier runs
containers-pane-keys-details = Tab keys here · / search · ⌥C ⌥W ⌥X ⌥L · j inspect JSON · o open port
containers-pane-keys = Tab keys here · / search · ⌥C ⌥W ⌥X ⌥L · Enter next match
containers-logs = Logs
containers-details = Details
containers-pull-name = Pull image
containers-pull = Pull image:
containers-pull-keys = Enter pulls · Esc cancels
containers-scale = Scale { $service } to:
containers-scale-keys = Enter scales · Esc cancels
containers-save = Save log to:
containers-save-keys = Enter saves · Esc cancels

## The menu of a row; in brackets its key
containers-do-logs = Logs (Enter)
containers-do-details = Details (i)
containers-do-processes = Processes (t)
containers-do-files = Files (b)
containers-do-shell = Shell (e)
containers-do-start = Start (s)
containers-do-stop = Stop (x)
containers-do-restart = Restart (r)
containers-do-pause = Pause (z)
containers-do-unpause = Unpause (z)
containers-do-browser = Open in Browser (o)
containers-do-source = Jump to Source (F4)
containers-do-copy-name = Copy Name
containers-do-copy-id = Copy ID
containers-do-pull = Pull Image… (p)
containers-do-unfold = Unfold (→)
containers-do-fold = Fold (←)
containers-do-scale = Scale… (+)
containers-do-yaml = View YAML (y)
containers-do-describe = Describe (k)
containers-do-forward = Forward Port (f)
## Titles of the pane
containers-title-logs-service = Logs: service { $name }
containers-title-logs = Logs: { $name }
containers-title-details = Details: { $name }
containers-title-image = Image: { $name }
containers-title-files = Files: { $name }
containers-title-pull = Pull: { $name }
containers-title-network = Network: { $name }
containers-title-volume = Volume: { $name }
containers-title-processes = Processes: { $name }
containers-title-file = File: { $name }
containers-title-describe = Describe: { $name }

## The line under the title
containers-pane-following = Following
containers-pane-paused = Paused (End follows)
containers-pane-stopped = Not running
containers-pane-search = Search: { $text }
containers-pane-matches =
    { $n ->
        [one] Search: { $text } — { $n } match
       *[other] Search: { $text } — { $n } matches
    }
containers-pane-only-matching = matching lines only

## The rows of the details
containers-pane-size = Size { $size } MB
containers-pane-platform = Platform { $platform }
containers-pane-created = Created { $time }
containers-pane-started = started { $time }
containers-pane-masked = (masked)
containers-pane-not-published = { $port } (not published)
containers-pane-tags = Tags ({ $n })
containers-pane-digests = Digests ({ $n })
containers-pane-used-by = Used by ({ $n })
containers-pane-environment = Environment ({ $n })
containers-pane-ports = Ports ({ $n })
containers-pane-mounts = Mounts ({ $n })
containers-pane-labels = Labels ({ $n })
containers-pane-networks = Networks ({ $n })

## In the list, while the engine's events cannot be read
containers-updates-paused = Live updates paused: { $why }; connecting again in { $seconds } s
