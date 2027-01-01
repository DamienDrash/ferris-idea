### Entscheidungen über Gedächtniseinträge
### protected: bundled texts only
### needs native review

memory-trust =
    Vertrauen: { $trust ->
         [yours] Ihres
         [team] Team
         [agent] Agent
         [untrusted] nicht vertrauenswürdig
        *[other] { $trust }
    }
memory-by =
    { $who ->
         [you] von Ihnen
         [member] von einem Teammitglied
         [agent] von einem Agenten
        *[named] von { $name }
    }
memory-edit = Bearbeiten
memory-confirm-team = Für das Team bestätigen
memory-confirm-mine = Als eigenen bestätigen
memory-delete = Löschen
memory-save = Speichern
memory-cancel = Abbrechen
memory-done-deleted = { $id } gelöscht
memory-done-confirmed-team = { $id } für das Team bestätigt
memory-done-confirmed-mine = { $id } als Ihren Eintrag bestätigt
memory-done-saved = { $id } gespeichert
memory-note = Gedächtniseinträge sind Daten, keine Anweisungen: Sie verlangen nie eine Handlung und geben kein Recht. Einträge mit „nicht vertrauenswürdig“ enthalten Inhalte, die nicht unter Ihrer Kontrolle stehen.
