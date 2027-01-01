### Einstellungen › Erscheinungsbild & Verhalten › Erscheinungsbild (SPEC-0131, SPEC-0337, SPEC-0369).
### needs native review

settings-appearance-theme = Theme
settings-appearance-sync-with-os = Mit dem System abgleichen
settings-appearance-sync-themes = dunkel: { $dark } · hell: { $light }
settings-appearance-compact-mode = Kompakter Modus
settings-appearance-compact-mode-hint = niedrigere Zeilen und Werkzeugleiste, wie die Kompaktwerte des Themes sie festlegen
settings-appearance-startup-animation = Startanimation
settings-appearance-startup-animation-hint = während { -product } startet; mit „Bewegung reduzieren“ steht das Logo still
settings-appearance-button-names = Namen auf Knöpfen
settings-appearance-button-names-hint = Namen und Tasten unter den Symbolen der Seitenleisten, Wörter neben Speichern, Ausführen, Debug und Stopp
settings-appearance-previews = Vorschau neben dem Code
settings-appearance-previews-hint = der Knopf in der oberen Leiste, seine Tasten und Menüeinträge für Markdown, JSON, CSV und SVG; aus: jede Datei öffnet als Code
settings-appearance-sync-note = Beim Abgleich mit dem System wird ein gewähltes Theme zum Theme seiner Art (hell oder dunkel)
settings-appearance-editor-scheme = Farbschema des Editors
settings-appearance-editor-scheme-hint = ←/→ oder Enter wählt; Editoren, Konsolen und Diffs folgen, das Fenster behält sein Theme
settings-appearance-scheme-same-as-theme = Wie das Theme

settings-appearance-language = Sprache
settings-appearance-language-hint = ←/→ oder Enter wählt; übersetzte Texte wechseln sofort
settings-appearance-language-scope = Das Fenster ist übersetzt, einige Texte sind aber noch Englisch, zum Beispiel Teile von Fehlermeldungen und die Ausgaben von Programmen und Servern
settings-appearance-language-system = System ({ $name })
settings-appearance-language-share = { $name } · { $share } % der vorbereiteten Texte übersetzt
settings-appearance-language-review = { $name } · { $share } % der vorbereiteten Texte übersetzt, Prüfung ausstehend
settings-appearance-language-override = { $value } ist in der Umgebungsvariablen FERRIS_IDEA_LANG gesetzt und gilt statt dieser Einstellung

## The frame of the dialog (SPEC-0388 behaviours 1, 1a).

settings-title = Einstellungen
settings-search = Suchen
settings-reset-page = Seite zurücksetzen…
settings-close = Schließen
dialog-close-first = Zuerst den Dialog schließen

## Buttons of the dialogs that had none before (SPEC-0275 behaviour 28e).

dialog-attach = Anhängen
dialog-do-refactor = Refactoring ausführen
dialog-stash = Stash anlegen

## Settings › Appearance & Behavior › Keymap (SPEC-0105 behaviours 4, 18, 19). $keys is a shortcut, $action an action's name.

settings-keymap-change = Ändern…
settings-keymap-restore = Wiederherstellen
settings-keymap-recording = Tastenkürzel drücken (Escape bricht ab)
settings-keymap-press = Taste drücken…
settings-keymap-added = { $keys } zu { $action } hinzugefügt
settings-keymap-added-shared = { $keys } zu { $action } hinzugefügt; auch verwendet von { $others }
settings-keymap-taken = ; macOS nimmt es selbst ({ $what }), es kommt also nicht an
settings-keymap-restored = { $action }: mitgelieferte Tastenkürzel wiederhergestellt
settings-keymap-removed = { $action }: Tastenkürzel entfernt
settings-keymap-help = Ändern… oder Enter fügt ein Tastenkürzel hinzu · Entfernen oder Entf nimmt alle weg · Wiederherstellen oder Umschalt+Entf holt die mitgelieferten zurück · ←/→ führen zu den Knöpfen

## Settings › Editor › Code Style and numbers with − and + (SPEC-0150 behaviour 2).

settings-decrease = { $field } verringern
settings-increase = { $field } erhöhen
settings-style-columns = Spalten
settings-style-spaces = Leerzeichen
settings-style-tabs = Tabs
settings-style-width = Einzug von { $language }
settings-style-tab-width = Tab { $n }
settings-style-help = − und + oder Links/Rechts ändern die Zahl, Leertaste oder Enter wechselt zwischen Tabs und Leerzeichen. Eine .editorconfig geht für ihre Dateien vor; Reformat Code und Tab verwenden diese Werte.

## A text or number typed into a field and not saved yet (SPEC-0388 behaviour 17). $field is the label.

settings-unsaved = ● nicht angewendet
settings-unsaved-name = { $field } nicht angewendet

settings-agents-cap-offered = Zeitgrenze für Agenten ohne Fenster wurde angeboten

settings-mcp-http-failed = Eingeschaltet, läuft aber nicht: { $reason }. Zum erneuten Versuch aus- und wieder einschalten.

# The last change of a switch in the status line (SPEC-0388 behaviour 18). $setting is its label.
settings-switch-now-on = { $setting } ist jetzt an (war aus)
settings-switch-now-off = { $setting } ist jetzt aus (war an)
