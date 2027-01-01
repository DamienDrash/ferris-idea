### Projekträume: Links, Rollen, Personen, geteilte Terminals und Debug-Sitzungen (SPEC-0323).
### needs native review

d2-join-ago-moments = vor weniger als einer Minute
d2-join-ago-minutes = vor { $n } Min.
d2-join-ago-hours = vor { $n } Std.
d2-join-ago-days = vor { $n } Tagen
d2-join-paired-host = Gekoppelter Host
d2-join-row-host = Host
d2-join-row-project = Projekt
d2-join-row-room = Raum
d2-join-row-key = Host-Schlüssel
d2-join-row-role = Rolle
d2-join-row-link = Link
d2-join-row-pasted = Eingefügt
d2-join-done = Dem Raum von { $folder } auf { $host } als { $role } beigetreten{ $less }
d2-join-joined = Beigetreten
d2-join-no-settings = kein Einstellungsordner für Remote-Projekte
d2-join-cannot-open = Fenster kann nicht geöffnet werden: { $why }
d2-join-title = Projekt per Link beitreten
d2-join-paste = Einfügen
d2-join-clear = Leeren
d2-join-check-again = Erneut prüfen
d2-join-working = Läuft…
d2-join-join = Beitreten
d2-join-cancel = Abbrechen

d2-room-asking = Host wird nach dem Raum gefragt…
d2-room-none = Noch kein Raum. In einem Raum arbeiten andere gleichzeitig mit an denselben Dateien.
d2-room-name = Raum { $name }
d2-room-never-ends = endet nie
d2-room-ends-moments = endet in weniger als einer Minute
d2-room-ends-minutes = endet in { $n } Min.
d2-room-ends-hours = endet in { $n } Std.
d2-room-ends-days = endet in { $n } Tagen
d2-room-connected = Verbunden
d2-room-reconnecting-line = Neu verbinden – Änderungen warten und werden gesendet, sobald die Verbindung wieder steht
d2-room-offline-line = Offline – Änderungen warten bis zur erneuten Verbindung
d2-room-you-in = Sie sind im Raum
d2-room-nobody = Sonst ist niemand hier
d2-room-and-more = und { $n } weitere
d2-room-with = Mit { $names }
d2-room-click-share = Klicken zum Teilen
d2-room-widget = Raum · { $count }
d2-room-widget-title = Projektraum { $name }
d2-room-you = Sie
d2-room-away = abwesend
d2-room-not-here = nicht hier

d2-follow-following = { $name } wird gefolgt. Zum Beenden tippen oder den Cursor bewegen.
d2-follow-stopped = { $name } wird nicht mehr gefolgt
d2-follow-left = { $name } hat den Raum verlassen; Folgen beendet
d2-follow-unknown = kein Teilnehmer { $name } im Raum
d2-follow-self = ein Fenster kann sich nicht selbst folgen
d2-news-started = { $who } hat { $name } gestartet
d2-news-finished = { $name } von { $who } ist beendet
d2-news-failed = { $name } von { $who } ist fehlgeschlagen
d2-avatar-away = Abwesend
d2-avatar-follows-you = Folgt Ihnen
d2-avatar-click-stop = Klicken, um nicht mehr zu folgen
d2-avatar-click-follow = Klicken zum Folgen
d2-avatar-more = { $n } weitere

d2-comment-resolved = Erledigt
d2-comment-reply = Antworten
d2-comment-reopen = Wieder öffnen
d2-comment-resolve = Erledigen
d2-comment-new-on-line = Neuer Kommentar in Zeile { $line }
d2-comment-comment = Kommentieren
d2-comment-reply-to = { $name } antworten
d2-comment-title = Kommentare
d2-comment-close = Schließen
d2-comment-cannot = Kommentare brauchen einen Projektraum und darin die Rolle Kommentator oder höher
d2-comment-count =
    { $n ->
    [one] { $n } Kommentar
   *[other] { $n } Kommentare
    }
d2-comment-one-resolved = { $count } · erledigt
d2-comment-all-resolved = { $count } · alle erledigt
d2-comment-empty = Zuerst einen Kommentar schreiben
d2-comment-too-long = Ein Kommentar hat höchstens 16384 Byte
d2-comment-just-now = gerade eben
d2-comment-add = Kommentar hinzufügen

d2-history-needs-room = Der Raumverlauf braucht einen Projektraum (Datei › Projekt teilen…)
d2-history-outside = Außerhalb des Raums
d2-history-edited = { $what } bearbeitet
d2-history-created = { $what } erstellt
d2-history-created-folder = Ordner { $what } erstellt
d2-history-renamed = { $from } in { $to } umbenannt
d2-history-deleted = { $what } gelöscht
d2-history-changed-outside = { $what } außerhalb des Raums geändert
d2-history-version = Version „{ $name }“
d2-history-and-more = { $shown } und { $n } weitere
d2-history-changes = { " " }({ $n } Änderungen)
d2-history-marks = Die Version „{ $name }“ markiert diesen Punkt. „Diese Version wiederherstellen“ setzt jede danach geänderte Datei auf den hiesigen Stand zurück.
d2-history-same = { $file } ist vorher und nachher gleich
d2-history-empty = In diesem Raum wurde noch nichts geändert
d2-history-loading = Wird geladen…
d2-history-version-badge = Version
d2-history-of = Raumverlauf von { $project }
d2-history-close = Schließen

d2-debug-of = { $adapter } von { $name }
d2-debug-stopped = { $name } teilt eine Debug-Sitzung nicht mehr
d2-debug-stopped-this = { $name } teilt diese Sitzung nicht mehr
d2-debug-watch-ended = Zusehen beendet: { $why }
d2-debug-no-thread = kein Thread zum Zusehen: { $why }
d2-debug-refused = der Debugger hat es abgelehnt
d2-debug-watching = Zusehen: { $title }
d2-debug-open-of = Debug-Sitzung von { $name } öffnen
d2-debug-open = Öffnen
d2-debug-cannot-share = Teilen nicht möglich: { $why }
d2-debug-stop-own = Zuerst die eigene Debug-Sitzung beenden, dann zusehen
d2-debug-cannot-watch = Zusehen nicht möglich: { $why }
d2-term-gone = { $name } teilt kein Terminal mehr
d2-term-no-room = Dieses Fenster ist in keinem Raum; zuerst das Projekt teilen
d2-term-starting = Dieses Terminal startet noch
d2-term-not-shared = nicht mehr geteilt
d2-term-ended = beendet
d2-term-reconnecting = Neu verbinden
d2-term-tab = Terminal ({ $name })
d2-term-back-editor = Zurück zum Editor
d2-term-back-terminal = Zurück zum Terminal
d2-term-yours-alone = Dieses Terminal ist nur Ihres; ein neues kann geteilt werden
d2-term-open-of = Terminal von { $name } öffnen
d2-term-open = Öffnen
d2-undo-undone =
    { $n ->
        [one] Rückgängig: { $name } ({ $n } Datei)
       *[other] Rückgängig: { $name } ({ $n } Dateien)
    }

d2-undo-redone =
    { $n ->
        [one] Wiederholt: { $name } ({ $n } Datei)
       *[other] Wiederholt: { $name } ({ $n } Dateien)
    }
d2-undo-cannot-undo = { $name } kann nicht rückgängig gemacht werden: { $why }
d2-undo-cannot-redo = { $name } kann nicht wiederholt werden: { $why }
