### Die Diff-Ansicht: Kopfzeile, Namen der beiden Seiten und Einstellungen (SPEC-0084).
### needs native review

diff-previous = Vorheriger Unterschied
diff-next = Nächster Unterschied
diff-count = Unterschiede
diff-none = Keine Unterschiede
diff-some =
    { $n ->
        [one] 1 Unterschied
       *[other] { $n } Unterschiede
    }
diff-side-by-side = Nebeneinander
diff-unified = Vereint
diff-keys = F7 / ⇧F7 nächster / vorheriger · U Ansicht · Esc schließt
diff-back = Zurück zur Anfrage

diff-working-copy = Arbeitskopie
diff-current = Aktuell
diff-before = Vor { $time }
diff-stash-base = Basis
diff-stash = Stash
diff-stash-title =
    { $n ->
        [one] { $stash }: { $message } — 1 Datei
       *[other] { $stash }: { $message } — { $n } Dateien
    }
diff-clipboard = Zwischenablage
diff-selection = { $name } (Auswahl)
diff-versus = { $left } und { $right }
diff-with-worktree = Unterschiede zwischen { $revision } und dem Arbeitsverzeichnis

diff-turn-of-file = { $path } – Runde { $turn }
diff-turn =
    { $n ->
        [one] Runde { $turn } – 1 Datei
       *[other] Runde { $turn } – { $n } Dateien
    }
diff-turn-before = Vor Runde { $turn }
diff-turn-after = Nach Runde { $turn }
diff-turn-by = Geändert von { $name } in Runde { $turn }
diff-turn-no-text = (binär oder nicht aufgezeichnet)

diff-settings = Diff-Einstellungen
diff-settings-side-by-side = Ansicht nebeneinander
diff-settings-unified = Vereinte Ansicht
