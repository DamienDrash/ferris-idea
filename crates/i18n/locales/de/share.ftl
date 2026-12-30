### Ein Projekt dieses Computers mit Gästen teilen (SPEC-0323 Verhalten 107 bis 113).
### needs native review

share-title = Dieses Projekt teilen
share-reach-computer = Solange Sie teilen, ist das Projekt nur von diesem Computer aus erreichbar, und nur ein Gast, den Sie hereinlassen, kann es öffnen.
share-reach-network = Solange Sie teilen, kann jeder Computer in Ihrem Netzwerk { $address } erreichen, aber nur ein Gast, den Sie hereinlassen, kann das Projekt öffnen.
share-access-goes-off = Der Fernzugriff für Ihre eigenen Geräte ist an. Er wird beim Start ausgeschaltet.
share-network = Aus dem Netzwerk erreichbar ({ $address })
share-network-none = Aus dem Netzwerk erreichbar (keine Netzwerkadresse)
share-qr = QR-Code statt des kurzen Codes zeigen
share-start = Teilen starten
share-cancel = Abbrechen
share-invite-code = Geben Sie Ihrem Gast diese Adresse und diesen Code. Er gibt beides unter Datei › Remote-Entwicklung… (File › Remote Development…) ein; der Code gilt einmal und 5 Minuten lang.
share-invite-qr = Lassen Sie Ihren Gast diesen Code innerhalb von 5 Minuten scannen; er gilt einmal.
share-digits-ask = „{ $name }“ ({ $fingerprint }) möchte herein.
share-digits-compare = Lassen Sie sich von Ihrem Gast die sechs Ziffern auf seinem Bildschirm nennen und vergleichen Sie sie mit diesen:
share-declined = Abgelehnt. Niemand wurde hereingelassen.
share-role-ask = Was darf „{ $name }“ in diesem Projekt tun?
share-role-viewer = Betrachter
share-role-editor = Bearbeiter
share-role-runner = Ausführender
share-role-viewer-allows = Ansehen: jede Datei dieses Projekts lesen und nichts ändern.
share-role-editor-allows = Bearbeiten: außerdem Dateien ändern, anlegen und löschen und in Git committen.
share-role-runner-allows = Ausführen: außerdem Programme, Terminals und den Debugger auf diesem Computer starten.
share-runner-warning = { $name } kann dann auf diesem Computer jeden Befehl mit den Rechten des Projekteigentümers ausführen: Terminals, Programme und den Debugger.
share-let-in-button = Hereinlassen
share-letting-in = „{ $name }“ wird hereingelassen…
share-let-in = „{ $name }“ kann dieses Projekt jetzt öffnen, als { $role }.
share-not-let-in = Abgebrochen. „{ $name }“ wurde nicht hereingelassen.
share-over = Das Teilen ist beendet. Niemand sonst ist in diesem Projekt.
share-of = { $project } teilen
share-nobody = Niemand sonst ist in diesem Projekt, und nichts davon ist von außen erreichbar.
share-guest-can = Ein Gast kann jede Datei dieses Projekts lesen, auch solche, die Git ignoriert. Ein Bearbeiter kann sie ändern und löschen. Ein Ausführender kann auf diesem Computer in Ihrem Namen jeden Befehl ausführen. Was ein Gast gelesen hat, behält er.
share-saves = Solange das Projekt geteilt ist, werden Änderungen von selbst gespeichert. Das Teilen endet, wenn Sie es beenden oder dieses Fenster schließen.
share-this-project = Dieses Projekt teilen…
share-on-computer = Geteilt unter { $address }. Nur dieser Computer erreicht es, und nur Gäste, die Sie hereinlassen, können es öffnen.
share-on-network = Geteilt unter { $address }. Ihr Netzwerk erreicht es, und nur Gäste, die Sie hereinlassen, können es öffnen.
share-waiting = Jemand hat den Code eingegeben. Vergleichen Sie die Ziffern, um ihn hereinzulassen.
share-compare = Ziffern vergleichen…
share-invite = Jemanden einladen…
share-stop = Teilen beenden
share-empty = Noch ist kein Gast hier.
share-status = { $guests ->
    [0] Geteilt: noch niemand hier
    [one] Geteilt: { $guests } Gast
   *[other] Geteilt: { $guests } Gäste
}
share-status-waiting = Geteilt: jemand möchte herein
share-status-tip = Dieses Projekt ist unter { $address } geteilt. Klicken Sie, um zu sehen, wer hier ist, einzuladen oder zu beenden.
share-needs-project = Dieses Fenster hat kein Projekt dieses Computers zum Teilen; öffnen Sie den Ordner mit Datei › Öffnen….
