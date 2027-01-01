### Das Popup VCS-Aktionen, was eine Aktualisierung gebracht hat, und der Stash-Dialog (SPEC-0109, SPEC-0144, SPEC-0106).
### needs native review

git-ops-title = VCS-Aktionen
git-ops-commit-file = Datei committen…
git-ops-rollback = Zurücksetzen…
git-ops-history = Verlauf anzeigen
git-ops-diff = Diff anzeigen
git-ops-add = Zu VCS hinzufügen
git-ops-copy-branch = Branch-Namen kopieren
git-ops-local-history = Lokaler Verlauf

git-ops-update-info =
    Aktualisierung: { $commits ->
        [one] { $commits } Commit
       *[other] { $commits } Commits
    }, { $files ->
        [one] { $files } Datei
       *[other] { $files } Dateien
    } — Enter öffnet

git-ops-stash-title = Änderungen auf { $branch } stashen
git-ops-stash-message = Nachricht (↑/↓ frühere Nachrichten)
git-ops-stash-index = Index behalten (⌥K)
git-ops-stash-untracked = Nicht versionierte Dateien einschließen (⌥U)
git-ops-stash-note = Enter stasht, Escape bricht ab. „Stash zurückholen“ listet die Stashes auf.
git-ops-stash-file-new = { $path } (neu)
git-ops-stash-file-deleted = { $path } (gelöscht)
