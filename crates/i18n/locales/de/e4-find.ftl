### In Dateien suchen und ersetzen
### needs native review

e4-find-in = In
e4-find-project = Projekt
e4-find-directory = Ordner
e4-find-open-files = Offene Dateien
e4-find-folder-hint = Ordner, relativ zum Projekt
e4-find-libraries = Bibliotheken und ignorierte Dateien
e4-find-title-replace = In Dateien ersetzen
e4-find-title = In Dateien suchen
e4-find-label = Suchen
e4-find-hint = Text, der in allen Dateien des Projekts gesucht wird
e4-find-case = Groß-/Kleinschreibung
e4-find-words = Ganze Wörter
e4-find-regex = Regex
e4-find-mask-hint = Dateien, z. B. *.cpp
e4-find-replace = Ersetzen
e4-find-replace-all = Alle ersetzen
e4-find-replacement-hint = Ersatztext
e4-find-replace-note = Ersetzen ändert den gewählten Treffer, Alle ersetzen jeden Treffer. Offene Dateien ändern sich im Editor (ungespeichert, ⌘Z macht es rückgängig), geschlossene Dateien werden auf die Platte geschrieben.
e4-find-type = Suchtext eingeben; die Treffer erscheinen hier, nach Datei gruppiert. Tab wechselt zwischen den Feldern, ↑↓ und Enter öffnen einen Treffer.
e4-find-no-matches = Keine Treffer im Projekt
e4-find-matches =
    { $matches ->
        [one] { $matches }{ $plus } Treffer
       *[other] { $matches }{ $plus } Treffer
    }
e4-find-summary =
    { $found } in { $files ->
        [one] { $files } Datei
       *[other] { $files } Dateien
    }
e4-find-left =
    { $n ->
        [one] { $n } Datei
       *[other] { $n } Dateien
    } nicht geändert: keine eigenen Quellen des Projekts
e4-find-left-why =
    { $n ->
        [one] { $n } Datei
       *[other] { $n } Dateien
    } nicht geändert: keine eigenen Quellen des Projekts ({ $why })
e4-own-outside = außerhalb des Projektordners
e4-own-link = hinter einem symbolischen Link
e4-own-vcs = Daten der Versionsverwaltung
e4-own-ide = IDE-Daten
e4-own-venv = in einer virtuellen Umgebung
e4-own-deps = in installierten Abhängigkeiten
e4-own-build = Build-Ausgabe
e4-own-excluded = in einem vom Projekt ausgeschlossenen Ordner
e4-own-ignored = von .gitignore ignoriert
