### Fetch, Push, Update und Reset in der Statusleiste
### needs native review

git-why-credentials = das Remote braucht Zugangsdaten; richten Sie einen SSH-Schlüssel oder einen Credential Helper ein
git-why-timeout = das Remote hat nicht rechtzeitig geantwortet
git-why-failed = git ist fehlgeschlagen
git-why-refused = git hat abgelehnt
git-why-rebase-stopped = Rebase angehalten
git-rejected = { $ref } abgelehnt ({ $why })
git-rejected-stale = { $ref } abgelehnt ({ $why }): seit dem letzten Fetch wurde dorthin gepusht; Fetch ausführen, die Commits ansehen, dann erneut pushen
git-rejected-behind = { $ref } abgelehnt ({ $why }): das Remote hat Commits, die dem Branch fehlen; erst das Projekt aktualisieren, dann pushen
git-rejected-tag = { $ref } abgelehnt ({ $why }): das Remote hat einen anderen Tag dieses Namens
git-ref-tag = Tag { $name }
git-warning = { $report }. Warnung: { $notice }
git-reset-failed = Reset fehlgeschlagen: { $why }
git-reset-nothing = Reset: nichts getan
git-reset-to = Auf { $upstream } zurückgesetzt
git-reset-to-gave-up =
    { $n ->
        [one] Auf { $upstream } zurückgesetzt; { $n } lokalen Commit aufgegeben: { $ids }
       *[other] Auf { $upstream } zurückgesetzt; { $n } lokale Commits aufgegeben: { $ids }
    }
git-reset-to-kept = Auf { $upstream } zurückgesetzt; lokale Änderungen bleiben im Stash, sie stehen in Konflikt in { $files }
git-reset-to-both =
    { $n ->
        [one] Auf { $upstream } zurückgesetzt; { $n } lokalen Commit aufgegeben: { $ids }; lokale Änderungen bleiben im Stash, Konflikt in { $files }
       *[other] Auf { $upstream } zurückgesetzt; { $n } lokale Commits aufgegeben: { $ids }; lokale Änderungen bleiben im Stash, Konflikt in { $files }
    }
git-fetch-failed = Fetch fehlgeschlagen: { $why }
git-fetch-current = Fetch: alles ist aktuell
git-fetch-done =
    { $n ->
        [one] { $n } Referenz geholt
       *[other] { $n } Referenzen geholt
    }
git-update-failed = Update fehlgeschlagen: { $why }
git-update-nothing = Update: nichts aus { $upstream } gemergt
git-update-local = Update angehalten: lokale Änderungen in { $files } würden überschrieben
git-update-conflict = Update angehalten: { $files } steht in Konflikt mit { $upstream } — mit „Konflikte auflösen…“ auflösen
git-update-current = Update: bereits aktuell
git-update-done =
    { $n ->
        [one] Aus { $upstream } aktualisiert: { $n } Datei geändert
       *[other] Aus { $upstream } aktualisiert: { $n } Dateien geändert
    }
git-update-rebased =
    { $n ->
        [one] Aus { $upstream } per Rebase aktualisiert: { $n } Commit neu angewendet
       *[other] Aus { $upstream } per Rebase aktualisiert: { $n } Commits neu angewendet
    }
git-update-rebase-conflict = Update angehalten: Konflikt in { $files } beim Rebase auf { $upstream } — auflösen, dann Git.Continue oder Git.Abort
git-push-failed = Push fehlgeschlagen: { $why }
git-push-done =
    { $n ->
        [one] { $n } Commit gepusht
       *[other] { $n } Commits gepusht
    }
