### Relative Zeitangaben, Feldmenüs, Frameworks und weitere kleine Ansichten (SPEC-0369).
### needs native review
rest-just-now = gerade eben
rest-min-ago = vor { $n } Min.
rest-h-ago = vor { $n } Std.
rest-days-ago =
    vor { $n ->
        [one] { $n } Tag
       *[other] { $n } Tagen
    }
rest-revert = Zurückgesetzt
rest-deleted = Gelöscht
rest-change = Änderung
rest-a-minute = vor einer Minute
rest-minutes = vor { $n } Minuten
rest-an-hour = vor einer Stunde
rest-hours = vor { $n } Stunden
rest-reformatting = Wird formatiert…
rest-reformat-failed = Formatieren fehlgeschlagen: { $why }
rest-changed-meanwhile = Die Datei wurde inzwischen geändert; nichts angewendet
rest-reformatted-with = Mit { $program } formatiert.
rest-already-formatted = Bereits formatiert ({ $program }).
rest-optimizing = Importe werden optimiert…
rest-nothing-to-show = { $title }: nichts anzuzeigen
rest-compare-failed = Vergleich mit { $label } fehlgeschlagen: { $why }
rest-repository-failed = „Repository bei Revision anzeigen“ fehlgeschlagen: { $why }
rest-files-at = Dateien bei { $revision }
rest-compare-with-failed = „Vergleichen mit“ fehlgeschlagen: { $why }
rest-branches-title = { $branch } (+) und { $current } (-)
rest-overrides-in = Überschreibt in
rest-implements = Implementiert
rest-overridden-in = Überschrieben in
rest-implemented-in = Implementiert in
rest-inheritors = Hat Erben:
rest-doc-impl-spec = Anforderungen an Implementierungen
rest-doc-impl-note = Hinweis zur Implementierung
rest-doc-api-note = API-Hinweis
rest-doc-see-also = Siehe auch
rest-profile = Profil { $name }
rest-definitions-of = Definitionen von { $key }
rest-usages-of = Verwendungen von { $key }
rest-key-undefined = Der Konfigurationsschlüssel „{ $key }“ ist in der Anwendungskonfiguration nicht definiert
rest-key-unread = Der Konfigurationsschlüssel „{ $key }“ wird in den Java-Quellen des Projekts nicht gelesen
rest-key-text-input = keine (Texteingabe)
rest-key-held = { $time }  gehaltene Zusatztasten: { $held }
rest-key-as = (als { $us })
rest-key-focus = · Fokus { $focus }
rest-share = Teilen…
rest-import = Importieren
rest-import-hint = Eingabetaste importiert · Esc bricht ab · vor dem Import ändert sich nichts
rest-import-problems = Diese Datei kann nicht importiert werden: siehe Probleme · Esc schließt
rest-settings-not-saved = Die Einstellungen konnten nicht gespeichert werden: { $why }
rest-field-undo = Rückgängig
rest-field-redo = Wiederholen
rest-field-cut = Ausschneiden
rest-field-copy = Kopieren
rest-field-paste = Einfügen
rest-field-delete = Löschen
rest-field-select-all = Alles auswählen
rest-no-type-info = Keine Typinformation für diese Stelle
