### Projekträume: Links, Rollen, Personen, geteilte Terminals und Debug-Sitzungen (SPEC-0323).
### needs native review

d2-join-account-note = Zum Beitreten ist ein Konto auf dem Host nötig: Die Anmeldung erfolgt mit den eigenen SSH-Schlüsseln, wie bei der Remote-Entwicklung…
d2-join-trust-note = Der Fingerabdruck schützt vor einem falschen Host, nicht vor einem gefälschten Link: Links nur über einen vertrauenswürdigen Kanal beziehen.
d2-join-device-note = Der Beitritt erfolgt als dieses Gerät über den gekoppelten Kanal; die Rechte, die der Host dem Gerät gegeben hat, begrenzen die Rolle.
d2-join-pair-note = Ein Link koppelt nie ein Gerät mit einem Host: Links und Kopplungscodes nur über einen vertrauenswürdigen Kanal beziehen.
d2-join-unreachable = { $host }:{ $port } ist nicht erreichbar: { $why }. Adresse, Netzwerk oder VPN prüfen und ob der Host läuft.
d2-join-unreachable-paired = Der gekoppelte Host des Raums ist nicht erreichbar: { $why }. Netzwerk oder VPN prüfen und ob dort `ferris-idea serve --pair` läuft.
d2-join-no-answer = keine Antwort innerhalb von { $seconds } s
d2-join-expired = Dieser Link ist { $ago } abgelaufen. Bitte einen Admin des Raums um einen neuen bitten.
d2-join-not-admitted = Der Host hat diesen Link nicht zugelassen: Er wurde widerrufen, ist abgelaufen oder gehört nicht zu diesem Raum. Bitte einen Admin des Raums um einen neuen Link bitten.
d2-join-removed = Sie wurden aus diesem Raum entfernt. Bitte einen Admin, Sie hinzuzufügen.
d2-join-unknown-key = Der Host-Schlüssel von { $host } steht noch nicht in known_hosts; Ferris IDEA trägt Host-Schlüssel nicht selbst ein. Den Schritten unten folgen, dann „Erneut prüfen“.
d2-join-not-paired = Dieses Gerät ist nicht mit dem Host des Raums gekoppelt, und ein Link koppelt es nie. Den Schritten unten folgen, dann „Erneut prüfen“.
d2-join-no-post-quantum = { $why }. Ferris IDEA tritt nur mit Post-Quanten-Schutz bei; OpenSSH muss beim Besitzer des Hosts oder hier aktualisiert werden (9.0 oder neuer, ML-KEM ab 9.9).
d2-join-login-refused = Die SSH-Anmeldung an { $host } wurde abgelehnt. Zum Beitreten ist ein Konto auf dem Host mit Ihrem SSH-Schlüssel nötig.
d2-join-no-room = Das Projekt auf dem Host hat keinen Raum (mehr).
d2-join-other-room = Der Raum des Projekts ist nicht der im Link genannte; es wurde nicht beigetreten.
d2-join-wrong-key = Der Host-Schlüssel im Link stimmt nicht mit dem überein, dem Sie für diesen Host vertrauen. Das kann ein Angriff oder ein gefälschter Link sein; nicht beitreten. Beim Admin des Raums über einen anderen Kanal nachfragen.
d2-join-no-known-hosts = Ferris IDEA kann known_hosts hier nicht lesen und den Host daher nicht prüfen
d2-join-device-paired = Dieses Gerät ist mit dem Host des Raums gekoppelt ({ $path })
d2-join-key-matches = Der Host-Schlüssel stimmt mit known_hosts überein
d2-join-key-unknown = Der Host-Schlüssel steht noch nicht in known_hosts
d2-join-step-ask = Den Besitzer des Hosts bitten, `ferris-idea serve --pair` auszuführen und Adresse und Kopplungscode zu nennen.
d2-join-step-open = „Remote-Entwicklung…“ mit paired://<host>:<port>#<code> öffnen und die sechs Ziffern mit dem Besitzer vergleichen.
d2-join-not-as-link = , nicht als { $role }, wie der Link angibt

d2-role-viewer = Betrachter

d2-role-editor = Bearbeiter
d2-role-commenter = Kommentator
d2-role-runner = Ausführender
d2-role-admin = Admin
d2-role-commenter-title = Kommentator

d2-room-mine-admin = Raum { $name } · Sie sind Admin
d2-room-mine-role = Raum { $name } · Rolle: { $role }. Nur ein Admin des Raums erstellt Links und entfernt Personen.
d2-room-read-only = Ihre Rolle in diesem Raum ist { $role }{ $why }: Dateien sind schreibgeschützt, und nichts Getipptes wird geteilt
d2-room-lacks-rights = { " " }(Bearbeiten braucht { $rights }, was dieser Verbindung fehlt)
d2-room-gone = Sie sind nicht mehr in diesem Raum ({ $why }): Dateien sind schreibgeschützt, und nichts Getipptes wird geteilt
d2-room-share-of = { $project } auf { $host } teilen
d2-room-runner-warning = { $name } kann dann jeden Befehl auf { $host } mit den Rechten des Projektbesitzers ausführen: Terminals, Programme und Debugger.
d2-room-link-fresh = Link für { $role }, { $ends }. Wird nur jetzt angezeigt. Wer ihn erhält, braucht auch ein Konto auf { $host } oder ein damit gekoppeltes Gerät.
d2-room-links-in-force = Gültige Links
d2-room-no-link = Derzeit gilt kein Link
d2-room-new-link = Neuer Link
d2-room-create-link = Link erstellen
d2-room-revoke = Widerrufen
d2-room-remove = Entfernen
d2-room-remove-ask = { $name } entfernen?
d2-room-make-runner = Zum Ausführenden machen
d2-room-keep = Behalten
d2-room-cancel = Abbrechen

d2-history-needs-role = Zum Wiederherstellen ist in diesem Raum die Rolle Bearbeiter oder höher nötig.
d2-history-restore-one-version = 1 Datei auf den Stand der Version „{ $version }“ zurücksetzen?
d2-history-restore-many-version = { $n } Dateien auf den Stand der Version „{ $version }“ zurücksetzen?
d2-history-restore-one-change = 1 Datei auf den Stand nach dieser Änderung zurücksetzen?
d2-history-restore-many-change = { $n } Dateien auf den Stand nach dieser Änderung zurücksetzen?
d2-comment-delete-thread = Diesen Kommentar und seine Antworten löschen?
d2-comment-delete-one = Diesen Kommentar löschen?
d2-comment-delete = Löschen
d2-comment-keep = Behalten

d2-watch-off = Aus
d2-watch-only = Zusehen
d2-watch-type = Zusehen und tippen
d2-watch-control = Zusehen und steuern
d2-others-may = Andere im Raum dürfen
d2-may-watch-type = zusehen und tippen
d2-may-watch = zusehen
d2-may-watch-only = nur zusehen
d2-may-watch-control = zusehen und steuern
d2-term-title = Terminal von { $name } · { $may }
d2-term-shares = { $name } teilt ein Terminal: Sie dürfen { $may }

d2-avatar-role = Rolle: { $role }
d2-comment-needs-role = Zum Kommentieren ist in diesem Raum die Rolle Kommentator oder höher nötig.
d2-debug-not-yours = dies ist die Debug-Sitzung von { $name }; nur diese Person darf das
d2-debug-shares = { $name } teilt eine Debug-Sitzung ({ $adapter })
d2-history-keep = Behalten
d2-history-nothing-to-restore = Nichts wiederherzustellen: Die Dateien sehen bereits so aus.
d2-history-restore = Wiederherstellen
d2-history-restore-version = Diese Version wiederherstellen
d2-history-restored-many = { $n } Dateien wiederhergestellt. Das Rückgängig des Raums nimmt es zurück.
d2-history-restored-one = 1 Datei wiederhergestellt. Das Rückgängig des Raums nimmt es zurück.
d2-join-paste-hint = Einen Raum-Link einfügen, den ein Admin des Raums geschickt hat (⌘V).
d2-room-you-are = Ihre Rolle: { $role }


d2-room-start = Raum starten
d2-room-copy = Kopieren
d2-room-history = Verlauf
d2-room-close = Schließen
d2-role-button-viewer = Betrachter
d2-role-button-editor = Bearbeiter
d2-role-button-runner = Ausführender
d2-life-hour = 1 Stunde
d2-life-day = 1 Tag
d2-life-week = 7 Tage
d2-life-month = 30 Tage
d2-room-copied = Link in die Zwischenablage kopiert
d2-room-people = Personen
d2-room-role = Rolle
d2-room-works-for = Gültig für
