### Die Vorschau neben dem Code (SPEC-0394).
### needs native review

preview-area = Vorschau
preview-of = Vorschau von { $file }
preview-preparing = Vorschau wird vorbereitet …
preview-none = Keine Vorschau für diese Datei
preview-too-large = Der Text ist größer als { $limit }. Der Code ist da wie immer.
preview-too-slow = Das Lesen des Textes dauert zu lange. Der Code ist da wie immer.
preview-empty = { $file } ist leer
preview-empty-detail = Was Sie im Code tippen, erscheint hier als fertiges Dokument.
preview-no-choice = Diese Datei hat keine Vorschau: Code, Geteilt und Vorschau gibt es für Markdown, JSON, CSV und SVG.
preview-not-kept = Die Wahl ist nicht gespeichert: { $why }
preview-setting = { $kind ->
    [markdown] Ansicht von Markdown-Dateien
    [json] Ansicht von JSON-Dateien
    [csv] Ansicht von CSV-Dateien
   *[svg] Ansicht von SVG-Dateien
}

preview-truth-none = Noch wird nichts gezeigt
preview-truth-nothing = Vom Text wird nichts gezeigt
preview-truth-typed = Zeigt, was Sie getippt haben, noch nicht gespeichert
preview-truth-typed-short = Aktuell, nicht gespeichert
preview-truth-saved = Zeigt den jetzigen Text, wie gespeichert
preview-truth-saved-short = Aktuell
preview-cut = Nur die ersten { $blocks } Blöcke
preview-links = { $count ->
    [one] 1 Link
   *[other] { $count } Links
}

preview-divider = Linie zwischen Code und Vorschau
preview-divider-keys = Pfeile verschieben die Linie, Enter macht beide Hälften gleich

preview-heading-level = Ebene { $level }
preview-task-done = fertig
preview-task-open = offen
preview-rule = Linie
preview-table = { $count ->
    [one] Tabelle mit 1 Zeile
   *[other] Tabelle mit { $count } Zeilen
}
preview-block-cut = Nur der Anfang wird gezeigt.

preview-link-heading = Führt zu Zeile { $line }
preview-refused-long = die Adresse ist zu lang
preview-refused-invisible = die Adresse hat unsichtbare Zeichen
preview-refused-space = die Adresse hat ein Leerzeichen oder einen Backslash
preview-refused-scheme = nur Web- und Mailadressen werden geöffnet
preview-refused-heading = diese Überschrift gibt es nicht
preview-refused-file = diese Datei gibt es nicht
preview-refused-outside = sie führt aus dem Projekt hinaus
preview-refused-other = diese Adresse wird nicht geöffnet

preview-show-pictures = Bilder zeigen
preview-pictures = { $count ->
    [one] 1 Bild
   *[other] { $count } Bilder
}
preview-picture-not-loaded = Nicht geladen: { $why }
preview-picture-web = aus dem Web
preview-picture-not-here = an dieser Stelle werden keine Bilder gezeichnet
preview-picture-elsewhere = das Projekt liegt auf einem anderen Rechner
preview-picture-too-many = die Bilder dieses Dokuments brauchen zu viel Speicher
preview-picture-outside = es liegt nicht im Projekt
preview-picture-unreadable = die Datei ist nicht lesbar
preview-picture-large = die Datei ist größer als { $most } MiB
preview-picture-none = es ist kein PNG-, JPEG-, GIF-, WebP- oder SVG-Bild
preview-picture-pixels = { $width } x { $height } Pixel sind mehr, als die Vorschau zeichnet
preview-picture-damaged = das Bild ist beschädigt
preview-svg-line = Zeile { $line } ist kein wohlgeformtes XML
preview-svg-none = die Datei enthält keine Zeichnung
preview-svg-elements = die Zeichnung hat zu viele Teile
preview-svg-deep = die Zeichnung ist zu tief verschachtelt
preview-svg-work = die Zeichnung ist zu aufwendig

preview-as-tree = Baum
preview-as-table = Tabelle
preview-go-to-line = Zu Zeile { $line }
preview-put-comma = Komma einsetzen
preview-separator-comma = Durch Kommas getrennt
preview-separator-semicolon = Durch Semikolons getrennt
preview-separator-tab = Tab
preview-separator-bar = Durch senkrechte Striche getrennt
preview-header-row = Zeile 1 ist die Kopfzeile
preview-json-value = Ein Wert fehlt
preview-json-key = Ein Name in Anführungszeichen fehlt
preview-json-colon = Ein Doppelpunkt fehlt
preview-json-comma = Ein Komma fehlt
preview-json-end = Ein Komma oder eine schließende Klammer fehlt
preview-json-open = Was hier beginnt, wird nicht geschlossen
preview-json-escape = Diese Escape-Folge ist nicht gültig
preview-json-after = Nach dem Wert wird nichts mehr erwartet
preview-json-fault = Fehler in Zeile { $line }
preview-json-nothing = Vor Zeile { $line } lässt sich nichts zeigen.
preview-json-many = Der Text hat mehr als { $most } Werte. Der Code ist da wie immer.
preview-json-deep = Der Text ist tiefer als { $most } Ebenen verschachtelt. Der Code ist da wie immer.
preview-json-again = Name doppelt
preview-json-not-strict = Kein strenges JSON
preview-json-value-column = Wert
preview-no-table = Keine Liste für eine Tabelle
preview-no-table-detail = Wählen Sie im Baum eine Liste, dann Tabelle.
preview-empty-data = Was Sie im Code tippen, erscheint hier.
preview-column = Spalte { $number }
preview-cell-missing = nicht angegeben
preview-more-rows = Weitere Zeilen werden nicht gezeigt
preview-csv-open = Anführungszeichen aus Zeile { $line } nicht geschlossen
preview-truth-older = Älter als der Text, von vor dem Fehler
preview-truth-older-short = Älter als der Text
preview-truth-part = Nur was vor dem Fehler steht
preview-truth-part-short = Nur ein Teil
preview-rows = { $count ->
    [one] 1 Zeile
   *[other] { $count } Zeilen
}
preview-more-columns = { $count ->
    [one] 1 Spalte wird nicht gezeigt
   *[other] { $count } Spalten werden nicht gezeigt
}
preview-csv-uneven = { $count ->
    [one] 1 Zelle, anders als in der Kopfzeile
   *[other] { $count } Zellen, anders als in der Kopfzeile
}

preview-truth-disk = Zeigt die Datei auf der Platte
preview-fit = Einpassen
preview-own-size = Eigene Größe, 100 %
preview-smaller = Kleiner
preview-larger = Größer
preview-picture-first = Erstes Bild einer Animation
preview-svg-left-out = { $count ->
    [one] 1 Bild von außen weggelassen
   *[other] { $count } Bilder von außen weggelassen
}
preview-svg-fault = Der Text ist kein wohlgeformtes XML
preview-svg-nothing = Die Zeichnung erscheint, sobald der Text vollständig ist.
preview-only-picture = Ein Bild hat keinen Text zum Anzeigen.

show-as-name = Diese Datei zeigen als: { $view }
show-as-title = { $file } zeigen als
show-as-code = Code
show-as-code-line = Nur der Text, wie er geschrieben ist
show-as-split = Geteilt
show-as-split-line = Text und fertiges Ergebnis zusammen
show-as-preview = Vorschau
show-as-preview-line = Nur das fertige Ergebnis
show-as-off = Vorschauen ausschalten
show-as-off-line = Entfernt diesen Knopf und seine Tasten. Die Einstellungen bringen sie zurück
previews-off = Vorschauen sind aus: kein Knopf, keine Tasten, keine Menüeinträge. Die Einstellungen schalten sie wieder ein.
previews-back = Die Vorschauen sind wieder da, wie sie waren.
previews-undo = Rückgängig

preview-json-names = { $count ->
    [one] {"{"}1 Name{"}"}
   *[other] {"{"}{ $count } Namen{"}"}
}
preview-json-entries = { $count ->
    [one] [1 Eintrag]
   *[other] [{ $count } Einträge]
}
