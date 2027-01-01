### Kodierung, Zeilentrenner und Schreibschutz einer Datei
### needs native review

e3-encoding-title = Dateikodierung
e3-separators-title = Zeilentrenner
e3-no-file = Keine Datei: Datei öffnen oder im Projektbaum wählen
e3-properties-remote = Dateieigenschaften gibt es nicht für Dateien eines Remote-Projekts
e3-bom-add = BOM hinzufügen
e3-bom-remove = BOM entfernen
e3-why-outside = sie liegt außerhalb des Projekts
e3-why-missing = sie ist nicht lesbar ({ $why })
e3-why-folder = es ist ein Ordner
e3-why-large = sie ist größer als { $size } MiB
e3-why-binary = sie ist keine Textdatei
e3-why-read-only = sie ist schreibgeschützt
e3-why-unsaved = ungespeicherte Änderungen ließen sich nicht speichern, sie bleibt beschreibbar
e3-encoding-not-changed = Die Kodierung von { $name } wird nicht geändert: { $why }
e3-encoding-already = { $name } ist bereits { $to }
e3-unreadable = { $name } ist nicht lesbar: { $why }
e3-encoding-set = { $name } wird ab jetzt als { $to } gelesen und gespeichert
e3-not-reloaded = { $name } wurde nicht in { $to } neu geladen: { $why }
e3-reloaded = { $name } wurde in { $to } neu geladen
e3-converted = { $name } wurde nach { $to } konvertiert
e3-not-converted = { $name } wurde nicht nach { $to } konvertiert: { $why }
e3-bom-not-added = { $name } hat keine Byte-Reihenfolge-Marke erhalten: { $why }
e3-bom-not-removed = Aus { $name } wurde keine Byte-Reihenfolge-Marke entfernt: { $why }
e3-separators-already = { $file } hat bereits Zeilentrenner { $name }
e3-separators-not-changed = Zeilentrenner von { $file } nicht geändert: { $why }
e3-separators-already-had = bei { $count } waren sie schon so
e3-refused = { $count } abgelehnt ({ $file }: { $why })
e3-now-read-only = { $file } ist jetzt schreibgeschützt
e3-now-writable = { $file } ist jetzt beschreibbar
e3-not-changed = { $file } wurde nicht geändert: { $why }
e3-count-read-only = { $count } jetzt schreibgeschützt
e3-count-writable = { $count } jetzt beschreibbar
e3-characters-written =
    { $n ->
        [one] { $said }: { $n } Zeichen wurde als ? geschrieben
       *[other] { $said }: { $n } Zeichen wurden als ? geschrieben
    }
e3-separators-changed =
    { $n ->
        [one] Zeilentrenner auf { $name } geändert: { $n } Zeilenumbruch in { $file }
       *[other] Zeilentrenner auf { $name } geändert: { $n } Zeilenumbrüche in { $file }
    }
e3-separators-changed-many = Zeilentrenner auf { $name } geändert in { $changed } von { $all } Dateien
e3-read-only-many = { $all } Dateien: { $parts }
e3-folders-left-out =
    { $n ->
        [one] der Ordner { $first } wurde ausgelassen: Dateien wählen
       *[other] { $n } Ordner wurden ausgelassen: Dateien wählen
    }
