### HTTP-Anfragen im Fenster: die Zeilen in Ausgabe und die Freigabe von Response-Handlern (SPEC-0046, SPEC-0096).
### needs native review

d2-http-decoded-from = , { $size } aus { $codings } dekodiert
d2-http-then = dann
d2-http-status = { $method } { $url } → { $status } { $reason }{ $class } · { $millis } ms · { $size } Byte{ $decoded }
d2-http-client-error = Client-Fehler
d2-http-server-error = Server-Fehler
d2-http-binary = ({ $size } Byte Binärdaten)
d2-http-not-decoded = ({ $size } Byte, Content-Coding { $coding }, nicht dekodiert)
d2-http-cut = (nach { $size } dekodierten Byte abgeschnitten: { $limit })
d2-http-damaged = (der kodierte Inhalt ist beschädigt, { $why }: { $size } Byte wurden davor dekodiert)
d2-http-handler-summary =
    { $n ->
        [one] Response-Handler { $name }: { $n } Test, { $failed } fehlgeschlagen · { $millis } ms
       *[other] Response-Handler { $name }: { $n } Tests, { $failed } fehlgeschlagen · { $millis } ms
    }
d2-http-log = Protokoll: { $line }
d2-http-globals-set = gesetzte Variablen: { $names }
d2-http-stopped = abgebrochen: { $why }
d2-http-unresolved = Nicht aufgelöste Variablen: { $names }
d2-http-not-sent = Nicht gesendet: { $why }
d2-http-no-request = Keine Anfrage in dieser Datei
d2-http-all-requests = Alle Anfragen · { $n }
