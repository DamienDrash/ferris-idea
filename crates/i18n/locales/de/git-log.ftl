### Das Git-Log: Filter, Liste, Details, Menü eines Commits (SPEC-0086).
### needs native review

git-log-filter-text = Text oder Hash
git-log-filter-branch = Branch
git-log-filter-user = Benutzer
git-log-filter-date = Datum
git-log-filter-paths = Pfade
git-log-filter-set = { $filter }: { $choice }
git-log-filter-by-branch = Nach Branch filtern
git-log-filter-by-user = Nach Benutzer filtern
git-log-filter-by-date = Nach Datum filtern
git-log-filter-by-paths = Nach Pfaden filtern
git-log-filter-change = Klicken zum Ändern; × entfernt diesen Filter
git-log-filter-many-paths = { $n } Pfade
git-log-filter-all = Alle
git-log-filter-day = Letzte 24 Stunden
git-log-filter-week = Letzte 7 Tage
git-log-filter-month = Letzte 30 Tage
git-log-filter-year = Letzte 365 Tage
git-log-filter-add-path = { $path } hinzufügen
git-log-filter-remove-path = { $path } entfernen
git-log-filter-clear = Leeren
git-log-filter-type-path = Pfad eingeben, Enter fügt ihn hinzu
git-log-filter-narrow = Tippen zum Eingrenzen

git-log-loading = Wird geladen…
git-log-filtering = Wird gefiltert…
git-log-bad-regex = Ungültiger regulärer Ausdruck: { $error }
git-log-none-match = Keine Commits passen zu den Filtern
git-log-none = Keine Commits
git-log-today = Heute { $clock }
git-log-yesterday = Gestern { $clock }

git-log-select = Wählen Sie einen Commit aus, um seine Änderungen und Details zu sehen
git-log-written = { $commit } { $author } <{ $email }>, { $date }
git-log-committed-by = committet von { $name }
git-log-parents = Eltern: { $parents }

git-log-new-branch-from = Neuer Branch von { $start }
git-log-filter-branches = Branches filtern
git-log-current = HEAD (aktueller Branch)

git-log-do-copy-revision = Revisionsnummer kopieren
git-log-do-copy-patch = Als Patch kopieren
git-log-do-cherry-pick = Cherry-Pick
git-log-do-checkout = Revision auschecken
git-log-do-show-repository = Repository in dieser Revision anzeigen
git-log-do-compare-local = Mit lokalem Stand vergleichen
git-log-do-show-diff = Diff anzeigen
git-log-do-revert = Commit umkehren (Revert)
git-log-do-undo = Commit rückgängig machen
git-log-do-edit-message = Commit-Nachricht bearbeiten…
git-log-do-fixup = Fixup…
git-log-do-squash = Squash in diesen Commit…
git-log-do-rebase-from-here = Interaktiver Rebase ab hier…
git-log-do-push-up-to = Alles bis hier pushen…
git-log-do-new-branch = Neuer Branch…
git-log-do-new-tag = Neuer Tag…
git-log-do-go-to-child = Zum Kind-Commit
git-log-do-go-to-parent = Zum Eltern-Commit
git-log-branch = Branch „{ $branch }“
git-log-checkout = Auschecken
git-log-checkout-at = Auschecken bei { $commit }
git-log-revision = Revision „{ $commit }“

git-log-why-not-on-branch = Der Commit ist nicht im aktuellen Branch
git-log-why-pushed = Der Commit ist schon gepusht; ihn umzuschreiben würde veröffentlichten Verlauf ändern
git-log-why-merges-after = Im Branch folgen Merge-Commits auf ihn; interaktiver Rebase behält nur linearen Verlauf
git-log-why-merge = Es ist ein Merge-Commit
git-log-why-root = Der erste Commit hat keinen Eltern-Commit
git-log-why-already-there = Der Commit ist schon im aktuellen Branch
git-log-why-no-branch-to-reset = HEAD ist losgelöst (detached): Es gibt keinen Branch zum Zurücksetzen
git-log-why-already-here = Der aktuelle Branch zeigt schon auf diesen Commit
git-log-why-only-latest = Nur der neueste Commit des aktuellen Branches kann rückgängig gemacht werden
git-log-why-pushed-revert = Der Commit ist schon gepusht; kehren Sie ihn stattdessen um (Revert)
git-log-why-no-branch-to-push = HEAD ist losgelöst (detached): Es gibt keinen Branch zum Pushen
git-log-why-pushed-already = Der Commit ist schon gepusht
git-log-why-no-child = Kein aufgeführter Commit ist sein Kind

git-log-rename = { $branch } umbenennen
git-log-new-branch-at = Neuer Branch bei { $commit }
git-log-new-tag-at = Neuer Tag bei { $commit }
git-log-branch-name = Name des Branches
git-log-tag-name = Name des Tags
git-log-name-keys = Enter erstellt · Escape geht zurück
git-log-bad-branch = „{ $name }“ ist kein gültiger Branch-Name
git-log-bad-tag = „{ $name }“ ist kein gültiger Tag-Name
git-log-branch-exists = Der Branch { $name } existiert schon
git-log-tag-exists = Der Tag { $name } existiert schon

## Was ein Screenreader sagt
git-log-commits = Commits
git-log-files = Geänderte Dateien
git-log-details = Einzelheiten des Commits
git-log-remove-this = Entfernen: { $filter }
git-log-file-added = hinzugefügt
git-log-file-deleted = gelöscht
git-log-file-modified = geändert
git-log-file-renamed = umbenannt
git-log-file-type = Typ geändert
git-log-file-conflict = im Konflikt
