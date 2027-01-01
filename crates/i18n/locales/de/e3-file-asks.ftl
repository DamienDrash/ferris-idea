### Rückfragen vor einem Neuladen oder Konvertieren, das Text verlieren kann
### needs native review

e3-ask-reload-same = „Neu laden“ liest die Datei erneut als { $to }; ihr Text bleibt gleich.
e3-ask-reload-changes = „Neu laden“ liest die Bytes der Datei erneut als { $to }: Der Text im Editor ändert sich, die Datei nicht.
e3-ask-reload-not = Neu laden ist nicht möglich: { $why }.
e3-ask-convert-lossy = „Konvertieren“ schreibt den Text in { $to } und verliert Zeichen: { $why }.
e3-ask-convert-same = „Konvertieren“ behält den Text; die Bytes der Datei bleiben gleich.
e3-ask-convert = „Konvertieren“ schreibt den Text des Editors in { $to } in die Datei.
e3-ask-reload = Neu laden
e3-ask-convert-button = Konvertieren
e3-ask-cancel = Abbrechen
e3-ask-encoding = Kodierung von { $name } zu { $to } ändern?
e3-ask-reload-unsaved = { $name } in { $to } neu laden und ungespeicherte Änderungen verlieren?
e3-ask-reload-unsaved-detail = Der Text im Editor wird durch die Datei auf der Festplatte ersetzt. Die Datei wird nicht geändert.
e3-ask-reload-discard = Neu laden, Änderungen verwerfen
e3-ask-lossy = { $name } nach { $to } konvertieren und Zeichen verlieren?
e3-ask-lossy-detail = { $why }. Jedes davon wird als ? geschrieben und im Editor zu ?.
e3-ask-convert-anyway = Trotzdem konvertieren
e3-ask-lost =
    { $n ->
        [one] { $n } Zeichen lässt sich nicht in { $to } schreiben (das erste ist '{ $first }', { $code })
       *[other] { $n } Zeichen lassen sich nicht in { $to } schreiben (das erste ist '{ $first }', { $code })
    }
