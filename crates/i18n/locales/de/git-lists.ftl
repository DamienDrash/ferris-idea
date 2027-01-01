### Änderungslisten in der Statusleiste
### needs native review

git-list-none-selected = Zuerst eine Änderungsliste oder eine ihrer Dateien auswählen
git-list-none-to-delete = Zuerst die zu löschende Änderungsliste auswählen
git-list-nothing-to-move = Nichts Verschiebbares ausgewählt
git-list-no-remote = Änderungslisten gibt es in einem Remote-Projekt noch nicht
git-list-last-stays = Die letzte Änderungsliste bleibt
git-list-already-active = „{ $list }“ ist die aktive Änderungsliste
git-list-created = Änderungsliste „{ $list }“ erstellt
git-list-created-active = Änderungsliste „{ $list }“ erstellt und aktiviert
git-list-renamed = Änderungsliste „{ $old }“ in „{ $new }“ umbenannt
git-list-renamed-active = Änderungsliste „{ $old }“ in „{ $new }“ umbenannt und aktiviert
git-list-active-now = „{ $list }“ ist jetzt die aktive Änderungsliste
git-list-unchanged = Änderungsliste „{ $list }“ ist unverändert
git-list-deleted = Änderungsliste „{ $list }“ gelöscht
git-list-deleted-moved =
    { $n ->
        [one] Änderungsliste „{ $list }“ gelöscht; { $n } Datei nach „{ $to }“ verschoben
       *[other] Änderungsliste „{ $list }“ gelöscht; { $n } Dateien nach „{ $to }“ verschoben
    }
git-list-replaced = Änderungsliste „{ $list }“ durch „{ $other }“ ersetzt: ein Projekt behält eine Änderungsliste
git-list-nothing-moved = Nichts verschoben: die Dateien sind schon in „{ $to }“
git-list-moved =
    { $n ->
        [one] { $n } Datei nach „{ $to }“ verschoben
       *[other] { $n } Dateien nach „{ $to }“ verschoben
    }
git-list-moved-new =
    { $n ->
        [one] { $n } Datei in die neue Änderungsliste „{ $to }“ verschoben
       *[other] { $n } Dateien in die neue Änderungsliste „{ $to }“ verschoben
    }
git-list-why-not-a-file = sie ist keine normale Datei oder nicht lesbar
git-list-why-too-large = sie ist größer als { $max } MiB
git-list-why-broken = ihr Inhalt ist keine Liste von Änderungslisten
git-list-why-version = sie hat Formatversion { $version }, dieses Ferris IDEA liest Version { $reads }
git-list-unread-kept = Die Änderungslisten ({ $file }) wurden nicht gelesen: { $why }. Die Datei bleibt, wie sie ist, und Änderungslisten können nicht geändert werden
git-list-unread-replaced = Die Änderungslisten ({ $file }) wurden nicht gelesen: { $why }. Die nächste Änderung an einer Änderungsliste ersetzt die Datei
git-list-kept = Änderungslisten können nicht geändert werden: { $file } bleibt, wie sie ist, { $why }
git-list-not-saved = Die Änderungslisten wurden nicht gespeichert ({ $file }): { $why }
