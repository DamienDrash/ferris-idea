### HTTP-Anfragen im Fenster: die Zeilen in Ausgabe und die Freigabe von Response-Handlern (SPEC-0046, SPEC-0096).
### needs native review

d2-http-waiting = Der Response-Handler { $name } wurde nicht ausgeführt: Er läuft erst nach Freigabe für dieses Projekt (Reiter „Antwort“).
d2-http-approved = Response-Handler { $name } für dieses Projekt freigegeben
d2-http-no-approvals = Skripte können nicht freigegeben werden: kein Einstellungsordner
d2-http-approval-not-saved = Die Freigabe wurde nicht gespeichert: { $why }
d2-http-not-run = Der Response-Handler { $name } wurde nicht ausgeführt: { $why }
d2-http-no-process = der Skriptprozess kann nicht starten
d2-http-cleared-cookies =
    { $n ->
        [one] { $n } HTTP-Cookie gelöscht
       *[other] { $n } HTTP-Cookies gelöscht
    }
d2-http-cleared-globals =
    { $n ->
        [one] { $n } Skript-Variable
       *[other] { $n } Skript-Variablen
    }
d2-http-cleared = { $cookies } und { $globals }
