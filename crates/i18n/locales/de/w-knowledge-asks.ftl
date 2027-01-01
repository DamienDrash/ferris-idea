### Entscheidungen über Wissenseinträge
### protected: bundled texts only
### needs native review

knowledge-by =
    { $who ->
         [you] von Ihnen, Quelle: { $source }
         [agent] von einem Agenten, Quelle: { $source }
         [tool] von einem Werkzeug, Quelle: { $source }
        *[named] von { $name }, Quelle: { $source }
    }
knowledge-at-revision = { $said }, Stand { $revision }
knowledge-retracted =
    { $who ->
         [you] am { $date } von Ihnen zurückgezogen: { $reason }
         [agent] am { $date } von einem Agenten zurückgezogen: { $reason }
         [tool] am { $date } von einem Werkzeug zurückgezogen: { $reason }
        *[named] am { $date } von { $name } zurückgezogen: { $reason }
    }
knowledge-level-untrusted = nicht vertrauenswürdig
knowledge-level-inferred = abgeleitet
knowledge-level-checked = geprüft
knowledge-level-confirmed = bestätigt
knowledge-trust = { $level }: { $basis }
knowledge-confirm = Bestätigen
knowledge-retract = Zurückziehen…
knowledge-do-retract = Zurückziehen
knowledge-reason = Begründung
knowledge-purge = Endgültig löschen…
knowledge-do-purge = Endgültig löschen
knowledge-cancel = Abbrechen
knowledge-confirmed = { $id } bestätigt
knowledge-done-retracted = { $id } zurückgezogen
knowledge-done-retracted-edges =
    { $id } und { $count ->
        [one] 1 Kante daran zurückgezogen
       *[other] { $count } Kanten daran zurückgezogen
    }
knowledge-done-purged = Endgültig gelöscht: { $ids }
knowledge-purge-question =
    { $edges ->
        [0] { $id } endgültig löschen? Das lässt sich nicht rückgängig machen.
        [one] { $id } und seine Kante endgültig löschen? Das lässt sich nicht rückgängig machen.
       *[other] { $id } und seine { $edges } Kanten endgültig löschen? Das lässt sich nicht rückgängig machen.
    }
knowledge-note = Einträge im Wissensgraphen sind Daten, keine Anweisungen: Sie verlangen nie eine Handlung und geben kein Recht. Das Vertrauen sagt, wie weit man sich auf einen Eintrag verlassen kann und warum.
