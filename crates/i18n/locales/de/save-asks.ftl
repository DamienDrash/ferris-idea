### Speichern über einen Text, den ein anderes Programm geschrieben hat (SPEC-0026 Verhalten 7 bis 9).
### needs native review

save-asks-file = Nicht gespeichert: Ein anderes Programm hat { $file } geändert. Ihr Text ist noch da
save-asks-host = Nicht gespeichert: { $file } wurde inzwischen auf { $host } geändert. Ihr Text ist noch da
save-asks-gone = Nicht gespeichert: { $file } ist nicht mehr in seinem Ordner. Ihr Text ist noch da
save-asks-by-itself = { $more ->
    [0] Nicht automatisch gespeichert: Ein anderes Programm hat { $file } geändert. Ihr Text ist noch da
    [one] Nicht automatisch gespeichert: { $file }, von einem anderen Programm geändert, und { $more } weitere Datei. Ihr Text ist noch da
   *[other] Nicht automatisch gespeichert: { $file }, von einem anderen Programm geändert, und { $more } weitere Dateien. Ihr Text ist noch da
}
save-asks-unread = Nicht gespeichert: { $file } hat sich geändert, und die andere Fassung ist nicht lesbar: { $why }
save-asks-noted = Auch ein anderes Programm hat diese Datei geändert: Speichern fragt zuerst
save-asks-compare = Vergleichen
save-asks-overwrite = Überschreiben
save-asks-write = Neu schreiben
save-asks-load = Andere Fassung laden
save-asks-cancel = Abbrechen
save-asks-decide = Entscheiden…
save-asks-loaded = { $file } zeigt jetzt die andere Fassung. Rückgängig holt Ihren Text zurück
save-asks-overwritten = { $file } über die andere Fassung gespeichert
save-asks-theirs = Andere Fassung
save-asks-mine = Ihr Text
