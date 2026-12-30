### Changelists in the Commit tool window (SPEC-0335).

## The menu of the toolbar button
changelists-new = New Changelist…
changelists-edit = Edit Changelist…
changelists-set-active = Set Active Changelist
changelists-delete = Delete Changelist
changelists-move = Move to Another Changelist…

## What the strip asks
changelists-ask-new = New changelist
changelists-ask-edit = Edit changelist '{ $list }'
changelists-ask-delete =
    { $n ->
        [one] Delete changelist '{ $list }'? Its 1 file will be moved to the active changelist.
       *[other] Delete changelist '{ $list }'? Its { $n } files will be moved to the active changelist.
    }
changelists-ask-delete-active-empty = Delete the active changelist '{ $list }'? Select the changelist to make active:
changelists-ask-delete-active =
    { $n ->
        [one] Delete the active changelist '{ $list }'? Select the changelist its 1 file moves to; it becomes active:
       *[other] Delete the active changelist '{ $list }'? Select the changelist its { $n } files move to; it becomes active:
    }
changelists-ask-move =
    { $n ->
        [one] Move 1 file to the changelist:
       *[other] Move { $n } files to the changelist:
    }
changelists-create = Create
changelists-move-files = Move
changelists-is-new = New
changelists-make-active = Set active
changelists-files =
    { $n ->
        [one] 1 file
       *[other] { $n } files
    }

## Why a name or a change is refused
changelists-name-blank = A changelist needs a name
changelists-name-long = A changelist's name has at most { $max } characters
changelists-name-control = A changelist's name cannot hold control characters
changelists-name-taken = A changelist named '{ $list }' already exists
changelists-unknown = There is no changelist named '{ $list }'
changelists-too-many = A project has at most { $max } changelists
changelists-needs-active = Deleting the active changelist needs the changelist that becomes active
changelists-same-list = The changelist that becomes active cannot be the deleted one
