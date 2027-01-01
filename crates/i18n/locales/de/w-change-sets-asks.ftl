### Entscheidungen über Änderungssätze
### protected: bundled texts only
### needs native review

change-sets-status =
    { $status ->
         [pending] offen
         [applied] angewendet
         [rejected] abgelehnt
         [undone] rückgängig gemacht
        *[other] { $status }
    }
change-sets-count =
    { $status ->
         [pending] { $count } offen
         [applied] { $count } angewendet
         [rejected] { $count } abgelehnt
         [undone] { $count } rückgängig gemacht
        *[other] { $count } { $status }
    }
change-sets-new-file = neue Datei
change-sets-file-deleted = gelöscht
change-sets-no-files = keine Dateien
change-sets-dropped = Annehmen wendet die angehakten Blöcke an; die nicht angehakten werden verworfen
change-sets-stale-base = Seit dem Änderungsvorschlag geändert: Annehmen wird verweigert
change-sets-stale-written = Geändert, seit der Änderungssatz sie geschrieben hat: Rückgängigmachen wird verweigert
change-sets-rejected = Abgelehnt
change-sets-accept-check = Annehmen
change-sets-reject = Ablehnen
change-sets-accept-file = Datei annehmen
change-sets-reject-file = Datei ablehnen
change-sets-undo-file = Datei rückgängig
change-sets-accept-all = Alle annehmen
change-sets-reject-all = Alle ablehnen
change-sets-undo = Rückgängig
change-sets-withheld = Text zurückgehalten: Dateien dieses Namens enthalten häufig Geheimnisse
change-sets-done-applied =
    { $count ->
        [one] 1 Datei angewendet
       *[other] { $count } Dateien angewendet
    }
change-sets-done-undone =
    { $count ->
        [one] Änderung an 1 Datei rückgängig gemacht
       *[other] Änderungen an { $count } Dateien rückgängig gemacht
    }
change-sets-done-rejected =
    { $count ->
        [one] 1 Datei abgelehnt
       *[other] { $count } Dateien abgelehnt
    }
change-sets-done-hunk = 1 Block abgelehnt
change-sets-hybrid = Hybridmodus
change-sets-hybrid-line = Schreibzugriffe von Agenten warten hier auf Ihre Prüfung
change-sets-hybrid-since = Schreibzugriffe von Agenten warten hier auf Ihre Prüfung · Ein seit { $when }, eingeschaltet von { $by }
change-sets-hybrid-unreadable = Kein Einstellungsordner: Der Hybridmodus kann nicht gelesen werden
change-sets-hybrid-counts-on = Gilt als eingeschaltet: { $why }
change-sets-allow-runs = Ausführen erlauben
change-sets-allow-runs-line = Agenten dürfen weiterhin Programme, Tests und Terminals starten
change-sets-hybrid-now-on = Der Hybridmodus ist eingeschaltet
change-sets-hybrid-now-off = Der Hybridmodus ist ausgeschaltet
change-sets-runs-again = Agenten dürfen wieder Programme starten
change-sets-runs-no-more = Agenten dürfen keine Programme mehr starten
