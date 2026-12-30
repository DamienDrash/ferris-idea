### Die Übersicht über alle Projekte und Aufgaben (SPEC-0392).
### needs native review

overview-title = Übersicht
overview-this-computer = Dieser Computer
overview-button-waiting = { $count ->
    [one] Übersicht, 1 Aufgabe wartet auf Sie
   *[other] Übersicht, { $count } Aufgaben warten auf Sie
}
overview-close = Übersicht schließen
overview-merge-first = Beenden oder schließen Sie erst den Merge, dann die Übersicht öffnen.

overview-list = Projekte und Aufgaben
overview-empty = Kein Projekt ist offen, und kein Agent arbeitet.
overview-reading = Wird gelesen …
overview-footer = Ein Projekt oder eine Aufgabe zu öffnen beendet keinen anderen Agenten. ≈ ist die eigene Schätzung des Agenten.

overview-waiting = { $count ->
    [one] { $count } wartet
   *[other] { $count } warten
}
overview-running = { $count ->
    [one] { $count } läuft
   *[other] { $count } laufen
}
overview-finished = { $count } fertig, nicht angesehen
overview-interrupted = { $count } unterbrochen

overview-go-to-project = Zum Projekt
overview-open-project = Projekt öffnen
overview-this-window = Dieses Fenster
overview-safe-mode = Sicherer Modus
overview-fold = Aufgaben von { $project } ausblenden
overview-unfold = Aufgaben von { $project } einblenden

overview-no-title = Aufgabe ohne erste Nachricht
overview-own-copy = Eigene Arbeitskopie: { $name }
overview-agent-says = { $agent }: „{ $words }“

overview-state-needs-approval = Braucht Freigabe
overview-state-needs-input = Braucht Eingabe
overview-state-sign-in = Anmeldung nötig
overview-state-error = Fehler
overview-state-no-sign-of-life = Kein Lebenszeichen
overview-state-interrupted = Unterbrochen
overview-state-finished = Fertig, nicht angesehen
overview-state-working = Arbeitet
overview-state-ready = Bereit
overview-state-done = Fertig
overview-state-stopped = Gestoppt

overview-safe-mode-not-read = Sicherer Modus: nicht gelesen
overview-not-read = Noch nicht gelesen
overview-no-changes = Keine Änderungen
overview-files = { $count ->
    [one] 1 Datei
   *[other] { $count } Dateien
}
overview-commits = { $count ->
    [one] 1 Commit
   *[other] { $count } Commits
}
overview-without-lines = { $count ->
    [one] 1 Datei ohne Zeilenzahl
   *[other] { $count } Dateien ohne Zeilenzahl
}
overview-since-turn = Bekannt ab Runde { $turn }
overview-changes-incomplete = Nicht jede Datei wurde verglichen

overview-checks-not-run = Nicht gelaufen
overview-checks-passed = Bestanden
overview-checks-for-this-state = { $time }, für diesen Stand
overview-checks-failed = Fehlgeschlagen: { $gate }
overview-checks-out-of-date = Veraltet
overview-checks-changed-since = geändert seit { $time }

overview-group-by = Gruppieren nach
overview-group-by-name = Gruppieren nach: { $what }
overview-group-project = Projekt
overview-group-state = Zustand
overview-group-computer = Computer
overview-group-agent = Agent
overview-filter = Filter
overview-filter-name = Filtern nach Wörtern aus Aufgabe, Agent, Projekt, Computer und Zustand
overview-filter-none = Kein Projekt und keine Aufgabe hat alle diese Wörter.
overview-tasks = { $count ->
    [one] 1 Aufgabe
   *[other] { $count } Aufgaben
}
