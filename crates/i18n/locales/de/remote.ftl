### Entfernte Projekte und Hosts: das Fenster Remote-Host, Verbindung, Dateien, Ports und Ausführungen auf dem Host (SPEC-0121, SPEC-0253, SPEC-0282).
### needs native review

remote-reconnecting = Verbindung wird wiederhergestellt
remote-widget-reconnecting = { $host } · Neu verbinden (Versuch { $n })
remote-widget-disconnected = { $host } · Getrennt
remote-widget-closed = { $host } · Geschlossen
remote-widget-removed = { $host } · Aus dem Raum entfernt
remote-widget-pending = Speichern steht aus
remote-tip-pending = Ein Speichern wartet auf die Verbindung und wird nachgeholt, sobald sie wieder da ist
remote-tip-round = Mit { $host } verbunden, Umlaufzeit { $ms } ms
remote-tip-connected = Mit { $host } verbunden
remote-tip-reconnecting = Neu verbinden mit { $host }: Versuch { $n } in { $next } s, der Host hält die Sitzung noch { $left }
remote-tip-disconnected = Von { $host } getrennt: { $why }
remote-tip-closed = { $host }: geschlossen
remote-tip-edits =
    { $n ->
        [one] 1 Änderung wartet auf den Host
       *[other] { $n } Änderungen warten auf den Host
    }
remote-menu-reconnect = Neu verbinden
remote-menu-disconnect = Trennen
remote-menu-log = Verbindungsprotokoll anzeigen
remote-menu-backend = Angaben zum Backend
remote-menu-ports = Ports…
remote-reconnecting-to = Verbindung zu { $host } wird wiederhergestellt…
remote-disconnected = Von { $host } getrennt; Sie können weiter tippen, „Neu verbinden“ stellt die Verbindung wieder her
remote-log-empty = noch nichts
remote-log-title = Verbindungsprotokoll – { $host }
remote-backend-title = Backend – { $host }
remote-workspace = Arbeitsbereich: { $name }
remote-workspaces = Weitere Arbeitsbereiche, die Sie öffnen dürfen: { $names }

remote-no-clipboard = Ausschneiden, Kopieren und Einfügen von Dateien gibt es in einem Projekt auf einem anderen Rechner noch nicht; verwenden Sie „Umbenennen“
remote-save-first = speichern Sie zuerst { $name }; der Text liegt beim Backend
remote-opening-project = { $folder } auf { $host } wird geöffnet: verbinden, Backend prüfen, starten, Sitzung öffnen… Escape bricht ab
remote-opened-project = { $folder } auf { $host } als entferntes Projekt geöffnet
remote-pairing = Kopplung mit { $address }…
remote-opening-stopped = Öffnen abgebrochen; was auf dem Host gestartet wurde, ist beendet
remote-opening-file = { $file } auf { $host } wird geöffnet…
remote-open-failed = { $file } auf { $host } lässt sich nicht öffnen: { $why }
remote-list-failed = Ein Ordner lässt sich nicht auflisten: { $why }
remote-edits-refused = { $file }: Der Host nimmt Ihre Änderungen nicht an. Was Sie getippt haben, steht nur in diesem Fenster; kopieren Sie es, um es zu behalten
remote-save-not-open = { $file } konnte nicht gespeichert werden: Das Backend auf { $host } hat die Datei nicht geöffnet; die Änderungen stehen nur in diesem Editor
remote-saving = { $file } wird auf { $host } gespeichert…
remote-no-history = Nicht im lokalen Verlauf: { $why }
remote-saved = Auf dem Host gespeichert
remote-save-failed = { $file } konnte auf { $host } nicht gespeichert werden: { $why }
remote-unsaved-host = Einige Dateien konnten auf dem Host nicht gespeichert werden: { $files }
remote-unsaved = Einige Dateien konnten nicht gespeichert werden: { $files }
remote-restore-changed = { $file }: seither auf dem Host geändert; beim Speichern wird erst gefragt
remote-restored =
    { $n ->
        [one] { $n } Datei wiederhergestellt
       *[other] { $n } Dateien wiederhergestellt
    }
remote-restored-notes = Wiederhergestellt; { $notes }
remote-enter-name = Geben Sie einen Namen ein
remote-enter-new-name = Geben Sie einen neuen Namen ohne / ein
remote-not-in-project = nicht im Projekt
remote-no-project = kein entferntes Projekt
remote-root-rename = Der Projektordner selbst lässt sich nicht umbenennen
remote-created = { $file } auf { $host } angelegt
remote-renamed = { $from } auf { $host } in { $to } umbenannt
remote-doc-not-open = { $file } ist auf { $host } noch nicht geöffnet

remote-run-unavailable = Ausführen gibt es auf diesem Backend nicht: { $why }
remote-run-configs-failed = Run-Konfigurationen: { $why }
remote-run-starting = { $name } wird auf { $host } gestartet…
remote-run-not-started = Auf { $host } nicht gestartet: { $why }
remote-run-not-watched = Die Ausführung lässt sich nicht verfolgen: { $why }
remote-debugging = Debuggen auf { $host }…
remote-debug-failed = Debuggen auf { $host } nicht möglich: { $why }
remote-debug-kind = Debuggen auf dem Host nicht möglich: unbekannte Art von Programm
remote-processes-failed = Keine Prozesse von { $host }: { $why }
remote-run-item = „{ $name }“ auf { $host } ausführen
remote-debug-item = „{ $name }“ auf { $host } debuggen
remote-attach-no-folder = der Host hat keinen Projektordner genannt
remote-attach-kind = an diese Art von Programm wird nicht angehängt
remote-attach-target = der Host hat kein Ziel zum Anhängen genannt
remote-attach-failed = Anhängen nicht möglich: { $why }

remote-port-debug = Port { $port } auf { $host } ist ein Debug-Port: Der Debugger erreicht ihn über die Sitzung
remote-port-listening = Auf { $host } lauscht Port { $port }
remote-port-listening-of = Auf { $host } lauscht Port { $port } ({ $program })
remote-port-ignore = Ignorieren
remote-port-debug-not = Port { $port } ist ein Debug-Port: Der Debugger erreicht ihn über die Sitzung, er wird nicht weitergeleitet
remote-port-forwarding = Port { $port } von { $host } wird weitergeleitet…
remote-port-reconnecting = Verbindung zu { $host } wird wiederhergestellt
remote-port-done = Port { $port } von { $host } wird nach { $local } weitergeleitet
remote-port-failed = Port { $port } nicht weitergeleitet: { $why }
remote-ports-remote-only = Ports werden für ein entferntes Projekt aufgelistet
remote-ports-failed = Die Ports lassen sich nicht auflisten: { $why }
remote-port-row = Port { $port } → { $local } (weitergeleitet)
remote-ports-title = Ports – { $host }
remote-forward-stopped = Die Weiterleitung ist beendet
remote-forward-none = Diese Weiterleitung gibt es nicht

remote-not-yet = Für ein entferntes Projekt noch nicht verfügbar
remote-symbol-renaming = Wird auf { $host } in { $name } umbenannt…
remote-symbol-renamed =
    { $n ->
        [one] { $from } auf { $host } in 1 Datei in { $to } umbenannt
       *[other] { $from } auf { $host } in { $n } Dateien in { $to } umbenannt
    }
remote-symbol-nothing = Hier gibt es nichts umzubenennen.
remote-symbol-failed = Umbenennen fehlgeschlagen: { $why }
remote-action-done = { $name }: fertig.
remote-action-failed = { $name } fehlgeschlagen: { $why }

remote-title = Remote-Host
remote-title-development = Remote-Entwicklung
remote-field-alias = Alias
remote-field-host = Hostname
remote-field-port = Port
remote-field-user = Benutzer
remote-field-identity = Schlüsseldatei
remote-hint-alias = ein Name zum Verbinden, z. B. test-vm
remote-hint-host = Name oder Adresse, z. B. 192.168.64.5
remote-hint-port = optional, 22
remote-hint-user = optional, Ihr Anmeldename
remote-hint-identity = optional, z. B. ~/.ssh/id_ed25519 (sonst Ihre Schlüssel und der Agent)
remote-port-range = Port: eine Zahl von 1 bis 65535
remote-add = Hinzufügen
remote-add-help = Host zur Liste von Ferris IDEA hinzufügen · Tab nächstes Feld · Enter fügt hinzu · Escape bricht ab
remote-row-recent = Zuletzt: { $host }  { $folder }
remote-row-open = { $folder } als entferntes Projekt öffnen
remote-new-file = Neue Datei in { $folder }: Namen eingeben, Enter legt an, Escape bricht ab
remote-new-folder = Neuer Ordner in { $folder }: Namen eingeben, Enter legt an, Escape bricht ab
remote-rename = { $name } umbenennen: neuen Namen oder Pfad eingeben, Enter benennt um, Escape bricht ab
remote-from-config = { $name } stammt aus ~/.ssh/config, die Ferris IDEA nie ändert; bearbeiten Sie die Datei selbst
remote-open-elsewhere = Container, WSL und gekoppelte Hosts öffnen Sie über Remote-Entwicklung
remote-is-file = { $name } ist eine Datei: Wählen Sie einen Ordner, der als entferntes Projekt geöffnet werden soll
remote-hint-path = Pfad auf dem Host (absolut, ~ oder relativ), Enter öffnet ihn
remote-hint-connect = Host-Alias oder user@host[:port], Enter verbindet
remote-help-chooser = Zum Projektordner gehen, dann Enter auf der Zeile zum Öffnen · Escape geht zurück
remote-help-project = Zum Projektordner gehen, dann Enter auf der Zeile zum Öffnen · Escape bricht das Öffnen ab
remote-help-recent = Zuletzt geöffnete entfernte Projekte, Hosts von Ferris IDEA und ~/.ssh/config · Enter öffnet oder verbindet
remote-help-backend = Enter öffnet · ⌘N Datei · ⇧⌘N Ordner · ⇧F6 umbenennen · ⌘⌫ löschen · ?Text @Symbol ! Probleme > ausführen
remote-help-files = Enter öffnet · ⌥↑ nach oben · F5 liest neu · ⌘N Datei · ⇧⌘N Ordner · ⇧F6 umbenennen · ⌘⌫ löschen
remote-help-hosts = Hosts von Ferris IDEA und ~/.ssh/config · Enter verbindet mit Ihren SSH-Schlüsseln und dem Agenten · ⌘⌫ entfernt einen von Ferris IDEA
remote-jump = Springen zu: { $text }
remote-no-hosts = Noch keine Hosts: „Host hinzufügen…“, oder user@host in das Feld eingeben
remote-empty-folder = Dieser Ordner ist leer
remote-not-connected = nicht verbunden
remote-add-host = Host hinzufügen…
remote-remove-host = Host entfernen
remote-terminal = SSH-Terminal
remote-hosts = Hosts
remote-button-file = Neue Datei
remote-button-folder = Neuer Ordner
remote-backend-runs = Backend: { $name } in { $folder }
remote-backend-start = Backend starten
remote-path = Pfad
remote-host = Host
remote-type-folder = Geben Sie den Ordner hinter dem Host ein: { $host } /pfad/zum/projekt
remote-move-into-itself = { $name } lässt sich nicht in sich selbst verschieben

remote-no-problems = Noch keine Datei des Hosts geprüft: Öffnen Sie eine im Ordner des Backends
remote-host-added = { $name } zu den Hosts von Ferris IDEA hinzugefügt
remote-host-removed = { $name } aus den Hosts von Ferris IDEA entfernt
remote-connecting = Verbindung mit { $host }…
remote-connected = Mit { $host } verbunden
remote-cannot-open = { $file } lässt sich nicht öffnen
remote-opened = { $file } geöffnet
remote-backend-starting = Backend von Ferris IDEA wird in { $folder } gestartet…
remote-backend-found = Backend { $name } (auf dem Host gefunden) läuft in { $folder } mit { $tools } Werkzeugen
remote-backend-uploaded = Backend { $name } (hochgeladen) läuft in { $folder } mit { $tools } Werkzeugen
remote-searching = Suche nach { $text }…
remote-finding = { $text } wird gesucht…
remote-backend-busy = das Backend ist beschäftigt
remote-did-create = { $file } angelegt
remote-did-rename = Umbenannt in { $file }
remote-did-delete = { $file } gelöscht
remote-did-rename-open = Umbenannt in { $to }; die geöffnete Kopie gehört noch zu { $from }
remote-upload-only-project = Nur Dateien dieses Projekts werden hochgeladen
remote-moved = { $from } nach { $to } verschoben
remote-did-upload =
    { $n ->
        [one] { $target } hochgeladen: 1 Datei
       *[other] { $target } hochgeladen: { $n } Dateien
    }
remote-did-download =
    { $n ->
        [one] { $target } heruntergeladen: 1 Datei
       *[other] { $target } heruntergeladen: { $n } Dateien
    }
remote-did-folders =
    { $n ->
        [one] 1 Ordner
       *[other] { $n } Ordner
    }
remote-did-links =
    { $n ->
        [one] { $n } Link ausgelassen
       *[other] { $n } Links ausgelassen
    }
remote-problems =
    { $n ->
        [one] { $n } Problem auf dem Host in { $file } (! listet es auf)
       *[other] { $n } Probleme auf dem Host in { $file } (! listet sie auf)
    }
remote-check-failed = Prüfung von { $file } auf dem Host: { $why }
remote-no-configs = Das Projekt des Hosts hat keine Run-Konfigurationen (.ferris-idea/run.toml)
remote-running = { $name } läuft auf { $host }
remote-uploading = Hochladen nach { $file }…
remote-uploaded = Nach { $file } hochgeladen
remote-upload-changed = { $file } hat sich auf dem Host seit dem Öffnen geändert: Nichts wurde gesendet
remote-upload-failed = Hochladen fehlgeschlagen: { $why }
remote-connect-first = Verbinden Sie sich zuerst im Fenster „Remote-Host“ mit einem Host
remote-side-yours = Ihre Kopie
remote-side-host = Auf dem Host
remote-conflict-kept = Nichts wurde an { $file } gesendet: Ihre Kopie behält ihre Änderungen und der Host seine Version. Erneutes Speichern fragt wieder
remote-conflict-title = { $name }: Ihre Kopie und { $file }
remote-conflict-compared = Nichts wurde an { $file } gesendet. Speichern Sie erneut, um zu mergen oder zu überschreiben
remote-conflict-merging = Ihre Kopie wird mit { $file } gemergt: „Anwenden“ lädt das Ergebnis hoch, Schließen sendet nichts
