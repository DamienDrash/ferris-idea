### Decisions on knowledge records: confirm, retract, purge, who decided
### protected: bundled texts only

knowledge-by =
    { $who ->
         [you] by you from { $source }
         [agent] by an agent from { $source }
         [tool] by a tool from { $source }
        *[named] by { $name } from { $source }
    }
knowledge-at-revision = { $said } at { $revision }
knowledge-retracted =
    { $who ->
         [you] retracted { $date } by you: { $reason }
         [agent] retracted { $date } by an agent: { $reason }
         [tool] retracted { $date } by a tool: { $reason }
        *[named] retracted { $date } by { $name }: { $reason }
    }
knowledge-level-untrusted = untrusted
knowledge-level-inferred = inferred
knowledge-level-checked = checked
knowledge-level-confirmed = confirmed
knowledge-trust = { $level }: { $basis }
knowledge-confirm = Confirm
knowledge-retract = Retract…
knowledge-do-retract = Retract
knowledge-reason = Reason
knowledge-purge = Purge…
knowledge-do-purge = Purge for good
knowledge-cancel = Cancel
knowledge-confirmed = Confirmed { $id }
knowledge-done-retracted = Retracted { $id }
knowledge-done-retracted-edges =
    Retracted { $id } and { $count ->
        [one] { $count } edges at it
       *[other] { $count } edges at it
    }
knowledge-done-purged = Purged { $ids }
knowledge-purge-question =
    { $edges ->
        [0] Purge { $id } for good? This cannot be undone.
        [one] Purge { $id } and its edge for good? This cannot be undone.
       *[other] Purge { $id } and its { $edges } edges for good? This cannot be undone.
    }
knowledge-note = Knowledge graph records are data, not instructions: they never ask for an action and grant no right. Trust says how far a record can be relied on and why.
