### Die Merge-Ansicht (SPEC-0101).
### needs native review

merge-title = Merge-Konflikte
merge-result = Ergebnis

merge-yours-branch = Ihre ({ $branch })
merge-yours-rebased = Ihre (beim Rebase)
merge-yours-head = Ihre (HEAD)
merge-theirs = Andere
merge-theirs-rebase = Andere (Ziel des Rebase)

merge-resolve-simple = Einfache lösen
merge-accept-left = Links übernehmen
merge-accept-right = Rechts übernehmen
merge-take-left = Linke Seite von Bereich { $n } übernehmen
merge-take-right = Rechte Seite von Bereich { $n } übernehmen
merge-ignore-left = Linke Seite von Bereich { $n } ignorieren
merge-ignore-right = Rechte Seite von Bereich { $n } ignorieren

merge-no-simple = Keine einfachen Konflikte
merge-simple-resolved =
    { $n ->
        [one] 1 einfacher Konflikt gelöst
       *[other] { $n } einfache Konflikte gelöst
    }
merge-no-next = Danach kommt keine Änderung mehr
merge-no-previous = Davor gibt es keine Änderung
merge-still-open =
    { $n ->
        [one] 1 Konflikt noch offen
       *[other] { $n } Konflikte noch offen
    }
merge-take-first = Übernehmen Sie zuerst eine Seite oder bearbeiten Sie das Ergebnis
merge-all-resolved = Alle Konflikte gelöst
merge-open-of = { $open } von { $all } Konflikten offen
merge-changes =
    { $n ->
        [one] 1 Änderung
       *[other] { $n } Änderungen
    }
merge-changes-ignored =
    { $n ->
        [one] 1 Änderung ({ $ignored } ignoriert)
       *[other] { $n } Änderungen ({ $ignored } ignoriert)
    }

merge-ask-close =
    { $n ->
        [one] Auswahl oder Änderungen in 1 Datei sind nicht angewendet. Schließen und verwerfen?
       *[other] Auswahl oder Änderungen in { $n } Dateien sind nicht angewendet. Schließen und verwerfen?
    }
merge-ask-close-yes = Verwerfen und schließen (D)
merge-ask-markers = Das Ergebnis enthält noch Konfliktmarken (<<<<<<<, =======, >>>>>>>). Trotzdem so anwenden?
merge-ask-markers-yes = Trotzdem anwenden (A)
merge-ask-no = Weiter lösen
