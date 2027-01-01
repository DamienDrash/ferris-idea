### Das Werkzeugfenster Container (SPEC-0119): Liste, Menü, Felder.
### needs native review

containers-docker-reading = Docker — wird gelesen…
containers-kubernetes-reading = Kubernetes — wird gelesen…
containers-reading = wird gelesen…
containers-warning = Warnung: { $warning }
containers-containers = Container ({ $n })
containers-images = Images ({ $n })
containers-networks = Netzwerke ({ $n })
containers-volumes = Volumes ({ $n })
containers-forwards = Port-Weiterleitungen ({ $n })
containers-namespace-empty = Keine Workloads oder Services in diesem Namespace
containers-kube-workloads = Workloads
containers-kube-network = Netzwerk
containers-kube-configuration = Konfiguration
containers-kube-storage = Speicher
containers-kube-crds = Benutzerdefinierte Ressourcen
containers-kube-events = Ereignisse
containers-kube-count = { $section } ({ $n })

containers-network = Netzwerk { $name }
containers-built-in = eingebaut
containers-no-containers = keine Container
containers-count =
    { $n ->
        [one] 1 Container
       *[other] { $n } Container
    }
containers-volume = Volume { $name } { $driver }
containers-volume-used = Volume { $name } { $driver }, genutzt von { $containers }
containers-group = Compose: { $name } ({ $folder }, nur lesen)
containers-group-elsewhere = anderer Ordner
containers-engine = Engine { $name } { $address }
containers-forward-ended = beendet: { $why }
containers-not-created = nicht erstellt
containers-some-running = { $running }/{ $all } laufen
containers-age-minutes = { $n } min
containers-age-hours = { $n } h
containers-age-days =
    { $n ->
        [one] { $n } Tag
       *[other] { $n } Tage
    }
containers-age-years =
    { $n ->
        [one] { $n } Jahr
       *[other] { $n } Jahre
    }

containers-keys = Enter Logs · i Details · t Prozesse · b Dateien · z Pause · y YAML · k Beschreibung · ← → klappen · ⇧F10 Menü · Tab Detailbereich · p Pull · e Shell · o öffnen · f weiterleiten · s starten · x stoppen · r neu starten · zweimal Entf entfernt oder räumt auf · u/d/+ Compose · c Kontext · n Namespace · F5 aktualisieren
containers-pane-keys-logs = Tab: Tasten hierher · ↑ hält an · Ende folgt · / Suche · ⌥C ⌥W ⌥X ⌥L · Enter nächster Treffer · p frühere Läufe
containers-pane-keys-details = Tab: Tasten hierher · / Suche · ⌥C ⌥W ⌥X ⌥L · j Inspect-JSON · o Port öffnen
containers-pane-keys = Tab: Tasten hierher · / Suche · ⌥C ⌥W ⌥X ⌥L · Enter nächster Treffer
containers-logs = Logs
containers-details = Details
containers-pull-name = Image pullen
containers-pull = Image pullen:
containers-pull-keys = Enter pullt · Esc bricht ab
containers-scale = { $service } skalieren auf:
containers-scale-keys = Enter skaliert · Esc bricht ab
containers-save = Log speichern unter:
containers-save-keys = Enter speichert · Esc bricht ab

containers-do-logs = Logs (Enter)
containers-do-details = Details (i)
containers-do-processes = Prozesse (t)
containers-do-files = Dateien (b)
containers-do-shell = Shell (e)
containers-do-start = Starten (s)
containers-do-stop = Stoppen (x)
containers-do-restart = Neu starten (r)
containers-do-pause = Anhalten (z)
containers-do-unpause = Fortsetzen (z)
containers-do-browser = Im Browser öffnen (o)
containers-do-source = Zur Quelle springen (F4)
containers-do-copy-name = Namen kopieren
containers-do-copy-id = ID kopieren
containers-do-pull = Image pullen… (p)
containers-do-unfold = Ausklappen (→)
containers-do-fold = Einklappen (←)
containers-do-scale = Skalieren… (+)
containers-do-yaml = YAML anzeigen (y)
containers-do-describe = Beschreiben (k)
containers-do-forward = Port weiterleiten (f)
containers-title-logs-service = Logs: Service { $name }
containers-title-logs = Logs: { $name }
containers-title-details = Details: { $name }
containers-title-image = Image: { $name }
containers-title-files = Dateien: { $name }
containers-title-pull = Pull: { $name }
containers-title-network = Netzwerk: { $name }
containers-title-volume = Volume: { $name }
containers-title-processes = Prozesse: { $name }
containers-title-file = Datei: { $name }
containers-title-describe = Beschreibung: { $name }

containers-pane-following = Folgt
containers-pane-paused = Angehalten (Ende folgt)
containers-pane-stopped = Läuft nicht
containers-pane-search = Suche: { $text }
containers-pane-matches = Suche: { $text } — { $n } Treffer
containers-pane-only-matching = nur Zeilen mit Treffer

containers-pane-size = Größe { $size } MB
containers-pane-platform = Plattform { $platform }
containers-pane-created = Erstellt { $time }
containers-pane-started = gestartet { $time }
containers-pane-masked = (verdeckt)
containers-pane-not-published = { $port } (nicht veröffentlicht)
containers-pane-tags = Tags ({ $n })
containers-pane-digests = Digests ({ $n })
containers-pane-used-by = Genutzt von ({ $n })
containers-pane-environment = Umgebung ({ $n })
containers-pane-ports = Ports ({ $n })
containers-pane-mounts = Mounts ({ $n })
containers-pane-labels = Labels ({ $n })
containers-pane-networks = Netzwerke ({ $n })

containers-updates-paused = Live-Aktualisierung angehalten: { $why }; neue Verbindung in { $seconds } s
containers-no-engine = Keine weitere Docker-Engine
containers-engine-chosen = Docker-Engine: { $name } ({ $address })
containers-not-running = { $name } läuft nicht: Starten Sie den Container zuerst (s)
containers-no-docker = Kein Docker-Daemon
containers-no-docker-found = Kein Docker-Daemon gefunden (Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman, Lima, ein Docker-Kontext oder DOCKER_HOST)
containers-no-kubectl = kubectl ist nicht installiert
containers-no-contexts = keine Kontexte in der kubeconfig
containers-exec = Exec: { $name }
containers-debug = Debuggen: { $name }
containers-opened = { $url } geöffnet
containers-forwarding = Port { $port } von { $kind } { $name } wird weitergeleitet…
containers-forwarded = { $target } wird weitergeleitet nach { $url }
containers-forward-failed = Port-Weiterleitung fehlgeschlagen: { $why }
containers-forward-stopped = Port-Weiterleitung beendet
containers-no-compose = Kein Compose-Programm: Installieren Sie die Docker-CLI mit ihrem Compose-Plugin oder docker-compose
containers-compose-up = Compose up { $name }
containers-compose-down = Compose down { $name }
containers-compose-scale = Compose scale { $name }
containers-compose-failed = { $what } fehlgeschlagen: { $why }
containers-no-service = kein Dienst { $name }
containers-service-empty = { $name } hat keine Container: u startet den Dienst
containers-pulling = { $name } wird heruntergeladen…
containers-pulled = { $name } heruntergeladen
containers-pull-failed = Herunterladen von { $name } fehlgeschlagen: { $why }
containers-failed = Fehlgeschlagen: { $why }
containers-image-removed = Image { $name } entfernt
containers-network-removed = Netzwerk { $name } entfernt
containers-volume-removed = Volume { $name } entfernt
containers-not-removed = Nicht entfernt: { $why }
containers-pruned-containers =
    { $n ->
        [one] { $n } Container aufgeräumt
       *[other] { $n } Container aufgeräumt
    }
containers-pruned-images =
    { $n ->
        [one] { $n } Image aufgeräumt
       *[other] { $n } Images aufgeräumt
    }
containers-pruned-networks =
    { $n ->
        [one] { $n } Netzwerk aufgeräumt
       *[other] { $n } Netzwerke aufgeräumt
    }
containers-pruned-volumes =
    { $n ->
        [one] { $n } Volume aufgeräumt
       *[other] { $n } Volumes aufgeräumt
    }
containers-pruned-not = { $done }; nicht entfernt: { $list }
containers-kube-context = Kubernetes-Kontext: { $name }
containers-kube-namespace = Kubernetes-Namespace: { $name }
containers-no-logs = { $kind } hat keine Logs
containers-did-start = { $name } gestartet
containers-did-stop = { $name } gestoppt
containers-did-restart = { $name } neu gestartet
containers-did-remove = { $name } entfernt
containers-did-pause = { $name } pausiert
containers-did-unpause = { $name } fortgesetzt
containers-file-binary = { $file } ist eine Binärdatei ({ $bytes } Byte)
containers-file-cut = gekürzt: Die ersten { $shown } von { $bytes } Byte werden angezeigt
containers-service-not-in-file = Kein Dienst { $name } in der Compose-Datei
containers-copied = { $text } kopiert
containers-inspect = Inspect-JSON:

containers-no-image-name = { $text } ist kein Image-Verweis (repository[:tag] oder repository@digest)
containers-compose-only-project = Compose up und down nur für das Compose-Projekt des Projektordners; s und x starten und stoppen diese Container
containers-no-tcp-port = { $name } veröffentlicht keinen TCP-Port
containers-no-port = { $kind } { $name } hat keinen Port zum Weiterleiten
containers-network-built-in = { $name } ist eingebaut und lässt sich nicht entfernen
containers-network-used = An { $name } hängen Container: { $list }
containers-volume-in-use = { $name } wird verwendet von { $list }
containers-debug-pod = Debug-Container gehören in einen Pod: Wählen Sie einen Pod
containers-scale-only-project = Skalieren nur für das Compose-Projekt des Projektordners
containers-jump-only-project = Zur Quelle springen nur für die Dienste des Projektordners
containers-scale-range = Eine Zahl von 0 bis 20
containers-log-saved = Log gespeichert: { $file }
containers-log-not-saved = Log nicht gespeichert: { $file }: { $why }
