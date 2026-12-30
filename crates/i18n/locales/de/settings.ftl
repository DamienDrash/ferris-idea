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
settings-appearance-sync-note = Beim Abgleich mit dem System wird ein gewähltes Theme zum Theme seiner Art (hell oder dunkel)
settings-appearance-editor-scheme = Farbschema des Editors
settings-appearance-editor-scheme-hint = ←/→ oder Enter wählt; Editoren, Konsolen und Diffs folgen, das Fenster behält sein Theme
settings-appearance-scheme-same-as-theme = Wie das Theme

settings-appearance-language = Sprache
settings-appearance-language-hint = ←/→ oder Enter wählt; übersetzte Texte wechseln sofort
settings-appearance-language-scope = Bisher sind nur Teile des Fensters für die Übersetzung vorbereitet, zum Beispiel das Willkommensfenster und die Fragen zu Vertrauen und Speichern; alles andere ist Englisch
settings-appearance-language-system = System ({ $name })
settings-appearance-language-share = { $name } · { $share } % der vorbereiteten Texte übersetzt
settings-appearance-language-review = { $name } · { $share } % der vorbereiteten Texte übersetzt, Prüfung ausstehend
settings-appearance-language-override = { $value } ist in der Umgebungsvariablen FERRIS_IDEA_LANG gesetzt und gilt statt dieser Einstellung

## The frame of the dialog (SPEC-0388 behaviours 1, 1a).

settings-title = Einstellungen
settings-search = Suchen
settings-revert = Änderungen verwerfen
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

# Closing while AI fields are not applied (SPEC-0138 v11 behaviour 13h).
settings-close-ask = Noch nicht angewendet: { $fields }. Trotzdem schließen?
settings-close-stay = Weiter bearbeiten
settings-close-discard = Verwerfen
settings-close-apply = Anwenden und schließen
