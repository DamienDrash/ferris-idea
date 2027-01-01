### Das Werkzeugfenster Probleme, seine Prüfungen und die Zahlen am Editor (SPEC-0070, SPEC-0098).
### needs native review

problems-scope-copyright = Copyright aktualisieren: Bereich
problems-scope-one = „{ $name }“ ausführen: Bereich
problems-scope-inspect = Code prüfen: Bereich
problems-profile = Profil:
problems-profile-default = Projektstandard
problems-configure = Konfigurieren…
problems-run = Ausführen
problems-analyze = Prüfen

problems-none-in-file = Keine Probleme in dieser Datei
problems-none-in-project = Keine Fehler im Projekt gefunden
problems-project-errors = Projektfehler
problems-attach = An den Chat anhängen
problems-select-preview = Für die Vorschau ein Problem auswählen
problems-results = Ergebnisse
problems-results-count = Ergebnisse: { $n }
problems-results-profile = Profil „Projektstandard“ · { $count }
problems-count =
    { $n ->
        [one] 1 Problem
       *[other] { $n } Probleme
    }
problems-fix-all = Alle Probleme „{ $name }“ beheben
problems-suppress = Unterdrücken
problems-select-inspection = Für die Beschreibung eine Prüfung auswählen
problems-inspecting = Code wird geprüft…
problems-nothing-found = Keine Probleme gefunden („Code prüfen“ im Menü Code ausführen)
problems-rerun = Erneut prüfen

problems-clipboard-empty = Die Zwischenablage enthält keinen Text zum Vergleichen
problems-not-written = { $path } kann nicht geschrieben werden: { $why }
problems-suppressed = Für die Anweisung unterdrückt
problems-fixed = Behoben
problems-nothing-to-change = Nichts zu ändern
problems-fixed-files =
    { $n ->
        [one] In 1 Datei behoben
       *[other] In { $n } Dateien behoben
    }

problems-hidden =
    { $n ->
        [one] 1 Problem durch die Stufe ausgeblendet
       *[other] { $n } Probleme durch die Stufe ausgeblendet
    }
problems-errors =
    { $n ->
        [one] 1 Fehler
       *[other] { $n } Fehler
    }
problems-warnings =
    { $n ->
        [one] 1 Warnung
       *[other] { $n } Warnungen
    }
problems-weak-warnings =
    { $n ->
        [one] 1 schwache Warnung
       *[other] { $n } schwache Warnungen
    }
problems-none = Keine Probleme
