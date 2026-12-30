### Git-Aktionen, bei denen Arbeit verloren gehen kann: erzwungener Push, Reset, Rollback, Löschen eines Branches oder Stashes.
### needs native review

git-asks-push-title = { $branch } pushen → { $remote }/{ $target }
git-asks-push-title-new = { $branch } pushen → { $remote }/{ $target } (neu)
git-asks-push-title-upto = { $branch } bis { $commit } pushen → { $remote }/{ $target }
git-asks-push-title-upto-new = { $branch } bis { $commit } pushen → { $remote }/{ $target } (neu)
git-asks-push = Pushen
git-asks-push-none = Keine Commits zu pushen (Stand des letzten Fetch)
git-asks-push-target = Ziel-Branch
git-asks-push-tags = Tags pushen (⌥T)
git-asks-push-force = Push erzwingen, nur wenn seit dem Fetch unverändert (⌥F)
git-asks-push-forced = Push erzwingen
git-asks-push-force-off = Erzwungener Push ist in den Einstellungen unter Version Control ausgeschaltet
git-asks-push-force-protected = { $branch } ist ein geschützter Branch und wird nie erzwungen gepusht (Einstellungen › Version Control)
git-asks-cancel = Abbrechen

git-asks-update-title = Projekt aktualisieren
git-asks-update-merge = Eingehende Änderungen in den aktuellen Branch mergen (⌥M)
git-asks-update-rebase = Rebase des aktuellen Branches auf die eingehenden Änderungen (⌥R)
git-asks-update-reset =
    { $n ->
        [0] Aktuellen Branch auf seinen Upstream zurücksetzen (keine lokalen Commits zu verlieren) (⌥E)
        [one] Aktuellen Branch auf seinen Upstream zurücksetzen und 1 lokalen Commit aufgeben (⌥E)
       *[other] Aktuellen Branch auf seinen Upstream zurücksetzen und { $n } lokale Commits aufgeben (⌥E)
    }
git-asks-update-note = Lokale Änderungen werden vor einem Rebase oder Reset gestasht und danach zurückgeholt. Enter aktualisiert, Escape bricht ab.
git-asks-update = Aktualisieren

git-asks-rollback-choose = Zurücksetzen: Dateien ankreuzen
git-asks-rollback-one = Änderungen in { $file } zurücksetzen?
git-asks-rollback-many =
    { $n ->
        [one] Änderungen in { $n } Datei zurücksetzen?
       *[other] Änderungen in { $n } Dateien zurücksetzen?
    }
git-asks-rollback-files =
    { $n ->
        [one] 1 Datei zurücksetzen
       *[other] { $n } Dateien zurücksetzen
    }
git-asks-rollback-lost =
    { $n ->
        [one] 1 Datei auf den letzten Commit zurücksetzen? Lokale Änderungen gehen verloren.
       *[other] { $n } Dateien auf den letzten Commit zurücksetzen? Lokale Änderungen gehen verloren.
    }
git-asks-rollback-added = Lokale Kopien hinzugefügter Dateien löschen
git-asks-rollback = Zurücksetzen
git-asks-rollback-more = { $files } und { $n } weitere
git-asks-rollback-unkept = Der lokale Verlauf kann den Text dieser Dateien nicht aufbewahren, deshalb wurde nichts zurückgesetzt. Wenn Sie fortfahren, ist er endgültig weg: { $files }
git-asks-rollback-anyway = Trotzdem zurücksetzen

git-asks-merged = „{ $branch }“ in „{ $into }“ gemergt
git-asks-branch-keep = „{ $branch }“ behalten
git-asks-branch-delete = Branch „{ $branch }“ löschen

git-asks-stash-changes = Änderungen stashen
git-asks-stash-untracked = Änderungen samt nicht versionierten Dateien stashen
git-asks-stash-none = Keine Stashes
git-asks-stash-keys = Stashes · Enter wendet an, Umschalt+Enter wendet an und löscht, ⌘D zeigt Änderungen, Entf löscht

git-asks-rebase-title = Interaktiver Rebase auf { $base }
git-asks-rebase-no-earlier = { $commit } hat keinen früheren Commit für { $action }
git-asks-rebase-no-message = reword von { $commit } braucht eine Nachricht
git-asks-rebase-message = Neue Nachricht
git-asks-rebase-keys = P pick · R reword · S squash · F fixup · D drop · ⌥↑/⌥↓ verschieben · Tab Dateien · Enter startet · Escape bricht ab
git-asks-rebase-start = Rebase starten
git-asks-rebase-reading = Commit wird gelesen…
git-asks-rebase-committer = committet von { $name }
git-asks-rebase-diff-keys = { $path } — F7/⇧F7 nächste/vorherige Änderung, Escape schließt

git-asks-delete-branch = Löschen
git-asks-abort-rebase = Rebase abbrechen
git-asks-abort-cherry-pick = Cherry-Pick abbrechen
git-asks-abort-merge = Merge abbrechen

git-asks-log-reset = Aktuellen Branch hierher zurücksetzen…
git-asks-log-reset-title = { $branch } auf { $commit } zurücksetzen
git-asks-log-soft = Soft — Änderungen vorgemerkt (staged) behalten
git-asks-log-mixed = Mixed — Änderungen behalten, nicht vorgemerkt (unstaged)
git-asks-log-hard = Hard — Änderungen verwerfen (vorher in einem Stash gesichert)
git-asks-log-keep = Keep — lokale Änderungen behalten; ablehnen, wenn sie kollidieren
git-asks-log-drop = Commit verwerfen
