### Fragen zu einem Host: seinem Projekt vertrauen, Ziffern vergleichen, einen Datenbank-Port öffnen, dort löschen und überschreiben (SPEC-0121, SPEC-0281, SPEC-0282).
### needs native review

remote-asks-trust-off = { $name } auf { $host } ist nicht vertraut: Nichts davon läuft auf dem Host – Run-Konfigurationen und Git-Hooks werden übersprungen, Sprachserver laufen in ihrer sicheren Konfiguration
remote-asks-trust = { $folder } auf { $host } vertrauen? Die Run-Konfigurationen, Git-Hooks und Build-Skripte dürfen dann Code auf dem Host ausführen
remote-asks-trust-yes = Projekt vertrauen
remote-asks-trust-no = Im sicheren Modus bleiben
remote-asks-trusted = Das Projekt ist auf { $host } vertraut
remote-asks-trust-failed = Dem Projekt auf { $host } konnte nicht vertraut werden: { $why }

remote-asks-pair = Mit { $address } koppeln?
remote-asks-digits = Vergleichen Sie diese Ziffern mit denen, die der Host zeigt: { $digits }
remote-asks-key = Host-Schlüssel { $fingerprint }. Bestätigen Sie nur, wenn beide übereinstimmen.
remote-asks-digits-match = Ziffern stimmen überein
remote-asks-cancel = Abbrechen
remote-asks-declined = die Kopplung wurde abgelehnt; nichts wurde gespeichert

remote-asks-database = Port { $port } sieht nach einer Datenbank aus: Einen weitergeleiteten Port kann jeder Benutzer dieses Computers erreichen
remote-asks-forward = Trotzdem weiterleiten

remote-asks-traffic = Der Verkehr zwischen dem Host und { $address } wird nicht von Ferris IDEA geschützt.
remote-asks-delve = Anhängen nicht möglich: An Go auf einem Host wird über einen Delve-Server ohne Oberfläche angehängt, mit seinem Host:Port auf dem Loopback des Hosts; starten Sie andere Go-Programme mit „Debuggen“
remote-asks-delve-loopback = Anhängen nicht möglich: Der Port eines Delve-Servers ist nicht geschützt, darum wird nur auf dem Loopback des Hosts angehängt, nicht an { $host }

remote-asks-delete = { $name } löschen? Enter löscht, Escape behält es
remote-asks-delete-folder =
    { $n ->
        [one] { $name }/ mit 1 Eintrag löschen? Enter löscht, Escape behält es
       *[other] { $name }/ mit { $n } Einträgen löschen? Enter löscht, Escape behält es
    }
remote-asks-remove-host = { $name } aus den Hosts von Ferris IDEA entfernen? Enter entfernt, Escape behält ihn

remote-asks-changed = { $name } hat sich auf dem Host geändert, seit Sie die Datei geöffnet haben
remote-asks-lines =
    { $n ->
        [one] 1 Zeile
       *[other] { $n } Zeilen
    }
remote-asks-deleted = Ihre Kopie: { $lines } geändert, seit Sie sie geöffnet haben. Der Host hat die Datei gelöscht.
remote-asks-deleted-write = Überschreiben legt Ihre Kopie dort wieder an.
remote-asks-both = Ihre Kopie: { $yours } geändert. Auf dem Host: { $theirs } geändert, seit Sie die Datei geöffnet haben.
remote-asks-merge-clean = Merge übernimmt die Änderungen beider Seiten; keine davon steht in Konflikt.
remote-asks-merge-conflicts =
    { $n ->
        [one] Merge übernimmt die Änderungen beider Seiten; 1 Bereich steht in Konflikt und braucht Ihre Wahl.
       *[other] Merge übernimmt die Änderungen beider Seiten; { $n } Bereiche stehen in Konflikt und brauchen Ihre Wahl.
    }
remote-asks-no-text = Die Datei ist kein Text: Sie lässt sich vergleichen, nicht mergen.
remote-asks-overwrite-loses = Überschreiben verwirft die Änderung des Hosts: { $lines }.
remote-asks-merge = Mergen…
remote-asks-compare = Vergleichen
remote-asks-overwrite = Version des Hosts überschreiben

remote-asks-copies =
    { $n ->
        [one] 1 Datei hatte ungespeicherte Änderungen, als Ferris IDEA zuletzt geschlossen wurde: { $files }
       *[other] { $n } Dateien hatten ungespeicherte Änderungen, als Ferris IDEA zuletzt geschlossen wurde: { $files }
    }
remote-asks-restore =
    { $n ->
        [one] 1 ungespeicherte Datei wiederherstellen
       *[other] { $n } ungespeicherte Dateien wiederherstellen
    }
remote-asks-discard = Kopien verwerfen
remote-asks-later = Später entscheiden
remote-asks-discarded = Die Wiederherstellungskopien wurden verworfen
