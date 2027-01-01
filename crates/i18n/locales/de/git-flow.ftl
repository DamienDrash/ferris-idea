### Git-Aktionen in der Statusleiste
### needs native review

git-files-more = { $shown } +{ $count } weitere
git-note-restored = lokale Änderungen aus dem Smart-Checkout-Stash wiederhergestellt
git-note-waits-rebase = lokale Änderungen im Stash „{ $stash }“ beiseitegelegt, bis der Rebase abgeschlossen ist
git-note-waits-merge = lokale Änderungen im Stash „{ $stash }“ beiseitegelegt, bis der Merge abgeschlossen ist
git-note-kept = lokale Änderungen bleiben im Stash „{ $stash }“: sie stehen in Konflikt
git-note-saved = lokale Änderungen vorher gespeichert: { $files }
git-checked-out-in = { $branch } ausgecheckt
git-host-continue = { $report }; in einem Terminal auf dem Host fortsetzen
git-checked-out = { $branch } ausgecheckt
git-checked-out-unsaved = { $branch } ausgecheckt; ungespeicherter Text wurde mitgenommen: { $files }
git-checkout-failed = Checkout fehlgeschlagen: { $why }
git-both-here = Beide Versionen: hier und „{ $branch }“
git-switch-unsaved = Nicht gewechselt: { $files } konnte nicht gespeichert werden
git-created-tag = Tag { $name } bei { $short } erstellt
git-created-branch = Branch { $name } bei { $short } erstellt
git-new-tag-failed = Neuer Tag fehlgeschlagen: { $why }
git-new-branch-failed = Neuer Branch fehlgeschlagen: { $why }
git-commit-choose = Dateien für „{ $message }“ wählen und committen
git-fixup-failed = Fixup… fehlgeschlagen: { $why }
git-squash-failed = Squash in… fehlgeschlagen: { $why }
git-copied-revision = Revision { $short } kopiert
git-copied-patch = { $short } als Patch kopiert
git-patch-failed = Als Patch kopieren fehlgeschlagen: { $why }
git-no-file-changed = { $short } ändert keine Datei
git-show-diff-failed = Diff anzeigen fehlgeschlagen: { $why }
git-files-at = Dateien bei { $short }
git-rebase-empty = Interaktiver Rebase: keine Commits seit der Basis
git-vault-unused = Tresor nicht verwendet: { $why }
git-vault-outcome = { $report } · Tresor: { $outcome }
git-favourite = { $name } als Favorit markiert
git-unfavourite = { $name } ist kein Favorit mehr
git-favourite-failed = Favoriten konnten nicht gespeichert werden: { $why }
git-copied-branch = Branch-Name { $branch } kopiert
git-no-branch = HEAD steht auf keinem Branch
git-no-update-yet = In dieser Sitzung noch kein Update
git-open-file-first = Zuerst eine Datei des Repositorys öffnen
git-added = { $path } zu Git hinzugefügt
git-add-failed = Hinzufügen fehlgeschlagen: { $why }
git-rollback-failed = Zurücksetzen fehlgeschlagen: { $why }
git-rollback-nothing = Keine Änderungen zum Zurücksetzen
git-rolled-back =
    { $n ->
        [one] { $n } Datei zurückgesetzt
       *[other] { $n } Dateien zurückgesetzt
    }
git-deleted-by-update = { $path } wurde durch das Update gelöscht
git-why-error = git hat einen Fehler gemeldet
git-why-no-answer = keine Antwort darauf
git-why-credentials-host = das Remote braucht Zugangsdaten; richten Sie auf { $host } einen SSH-Schlüssel oder einen Credential Helper ein
