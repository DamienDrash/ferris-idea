### Worauf eine Verbindung mit einem schwächeren SSL-Modus verzichtet (SPEC-0016 Verhalten 16).
### needs native review

conn-asks-ssl-disable = SSL disable: kein TLS: Der Datenverkehr geht samt Passwort im Klartext über das Netz; jeder auf dem Weg kann ihn lesen und ändern. verify-full prüft Zertifikat und Hostnamen.
conn-asks-ssl-prefer = SSL prefer: Das Zertifikat des Servers wird nicht geprüft, und auf diesem Rechner kann die Verbindung im Klartext laufen: Ein Angreifer dazwischen kann den Datenverkehr lesen und ändern. verify-full prüft Zertifikat und Hostnamen.
conn-asks-ssl-require = SSL require: Das Zertifikat des Servers wird nicht geprüft: Ein Angreifer dazwischen kann den Datenverkehr lesen und ändern. verify-full prüft Zertifikat und Hostnamen.
conn-asks-ssl-verify-ca = SSL verify-ca: Der Hostname des Servers wird nicht geprüft: Jeder Server mit einem Zertifikat einer vertrauenswürdigen Stelle kann sich als dieser ausgeben. verify-full prüft Zertifikat und Hostnamen.
conn-asks-ssl-stronger = verify-full verwenden
conn-asks-saved-weaker = Verbindung `{ $name }` gespeichert. { $warning }
conn-asks-not-checked-disable = Nicht geprüft: kein TLS: Der Datenverkehr geht samt Passwort im Klartext über das Netz; jeder auf dem Weg kann ihn lesen und ändern
conn-asks-not-checked-prefer = Nicht geprüft: Das Zertifikat des Servers wird nicht geprüft, und auf diesem Rechner kann die Verbindung im Klartext laufen: Ein Angreifer dazwischen kann den Datenverkehr lesen und ändern
conn-asks-not-checked-require = Nicht geprüft: Das Zertifikat des Servers wird nicht geprüft: Ein Angreifer dazwischen kann den Datenverkehr lesen und ändern
conn-asks-not-checked-verify-ca = Nicht geprüft: Der Hostname des Servers wird nicht geprüft: Jeder Server mit einem Zertifikat einer vertrauenswürdigen Stelle kann sich als dieser ausgeben
conn-asks-startup-untrusted = Startskript nicht ausgeführt: Dem Projekt wird nicht vertraut
conn-asks-remove-again = Drücken Sie noch einmal Entf, um die Verbindung `{ $connection }` zu entfernen, oder wählen Sie in ihrem Menü noch einmal Löschen…
