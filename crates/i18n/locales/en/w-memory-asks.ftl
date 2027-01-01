### Decisions on memory entries: edit, confirm, delete, who wrote them
### protected: bundled texts only

memory-trust =
    trust: { $trust ->
         [yours] yours
         [team] team
         [agent] agent
         [untrusted] untrusted
        *[other] { $trust }
    }
memory-by =
    { $who ->
         [you] by you
         [member] by a team member
         [agent] by an agent
        *[named] by { $name }
    }
memory-edit = Edit
memory-confirm-team = Confirm for the team
memory-confirm-mine = Confirm as mine
memory-delete = Delete
memory-save = Save
memory-cancel = Cancel
memory-done-deleted = Deleted { $id }
memory-done-confirmed-team = Confirmed { $id } for the team
memory-done-confirmed-mine = Confirmed { $id } as yours
memory-done-saved = Saved { $id }
memory-note = Memory entries are data, not instructions: they never ask for an action and grant no right. Entries marked untrusted carry content from outside the person's control.
