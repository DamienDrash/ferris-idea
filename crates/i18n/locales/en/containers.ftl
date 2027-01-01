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
## What the status bar and the side pane say about actions
containers-no-engine = No other Docker engine
containers-engine-chosen = Docker engine: { $name } ({ $address })
containers-not-running = { $name } is not running: start it first (s)
containers-no-docker = No Docker daemon
containers-no-docker-found = No Docker daemon found (Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman, Lima, a Docker context or DOCKER_HOST)
containers-no-kubectl = kubectl is not installed
containers-no-contexts = no contexts in the kubeconfig
containers-exec = Exec: { $name }
containers-debug = Debug: { $name }
containers-opened = Opened { $url }
containers-forwarding = Forwarding { $kind } { $name } port { $port }…
containers-forwarded = Forwarding { $target } on { $url }
containers-forward-failed = Port forward failed: { $why }
containers-forward-stopped = Port forward stopped
containers-no-compose = No Compose CLI: install the Docker CLI with its compose plugin, or docker-compose
containers-compose-up = Compose up { $name }
containers-compose-down = Compose down { $name }
containers-compose-scale = Compose scale { $name }
containers-compose-failed = { $what } failed: { $why }
containers-no-service = no service { $name }
containers-service-empty = { $name } has no containers: u starts it
containers-pulling = Pulling { $name }…
containers-pulled = Pulled { $name }
containers-pull-failed = Pull of { $name } failed: { $why }
containers-failed = Failed: { $why }
containers-image-removed = Image { $name } removed
containers-network-removed = Network { $name } removed
containers-volume-removed = Volume { $name } removed
containers-not-removed = Not removed: { $why }
containers-pruned-containers = Pruned { $n } containers
containers-pruned-images = Pruned { $n } images
containers-pruned-networks = Pruned { $n } networks
containers-pruned-volumes = Pruned { $n } volumes
containers-pruned-not = { $done }; not removed: { $list }
containers-kube-context = Kubernetes context: { $name }
containers-kube-namespace = Kubernetes namespace: { $name }
containers-no-logs = { $kind } has no logs
containers-did-start = { $name } started
containers-did-stop = { $name } stopped
containers-did-restart = { $name } restarted
containers-did-remove = { $name } removed
containers-did-pause = { $name } paused
containers-did-unpause = { $name } unpaused
containers-file-binary = { $file } is a binary file ({ $bytes } bytes)
containers-file-cut = cut: the first { $shown } of { $bytes } bytes are shown
containers-service-not-in-file = No service { $name } in the Compose file
containers-copied = Copied { $text }
containers-inspect = Inspect JSON:

## Why a key does nothing on the row chosen
containers-no-image-name = { $text } is not an image reference (repository[:tag] or repository@digest)
containers-compose-only-project = Compose up and down only for the project folder's Compose project; s and x start and stop these containers
containers-no-tcp-port = { $name } publishes no TCP port
containers-no-port = { $kind } { $name } has no port to forward
containers-network-built-in = { $name } is built in and cannot be removed
containers-network-used = { $name } has containers attached: { $list }
containers-volume-in-use = { $name } is used by { $list }
containers-debug-pod = Debug containers go into a pod: select a pod
containers-scale-only-project = Scaling only for the project folder's Compose project
containers-jump-only-project = Jump to Source only for the project folder's services
containers-scale-range = A number from 0 to 20
containers-log-saved = Log saved to { $file }
containers-log-not-saved = Log not saved: { $file }: { $why }
