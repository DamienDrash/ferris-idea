### Das Werkzeugfenster Commit (SPEC-0063, SPEC-0230).
### needs native review

commit-changes = Änderungen
commit-unversioned = Nicht versionierte Dateien
commit-no-changes = Keine Änderungen
commit-files =
    { $n ->
        [one] 1 Datei
       *[other] { $n } Dateien
    }
commit-files-ticked = { $ticked } von { $n } Dateien angekreuzt
commit-group-directory = Verzeichnis
commit-group-module = Modul

commit-message = Commit-Nachricht
commit-amend = Letzten Commit ändern
commit-hooks = Git-Hooks ausführen
commit-author = Autor
commit-author-form = Name <E-Mail>

commit-do = Committen
commit-do-amend = Commit ändern
commit-doing = Commit läuft…
commit-and-push = Committen und pushen…

commit-check-one = Kreuzen Sie mindestens eine Datei zum Committen an
commit-nothing-to-roll-back = Keine Änderungen zum Zurücksetzen
commit-rolled-back =
    { $n ->
        [one] { $n } Datei zurückgesetzt
       *[other] { $n } Dateien zurückgesetzt
    }
commit-blocked = Der Hook { $hook } hat den Commit verhindert ({ $status })
commit-done =
    { $n ->
        [one] { $n } Datei committet: { $summary }
       *[other] { $n } Dateien committet: { $summary }
    }
commit-done-amended =
    { $n ->
        [one] Commit geändert, { $n } Datei: { $summary }
       *[other] Commit geändert, { $n } Dateien: { $summary }
    }
