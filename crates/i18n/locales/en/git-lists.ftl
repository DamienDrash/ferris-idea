### Changelists in the status bar (SPEC-0335)

git-list-none-selected = Select a changelist or one of its files first
git-list-none-to-delete = Select the changelist to delete first
git-list-nothing-to-move = Nothing is selected that can be moved
git-list-no-remote = Changelists are not available in a remote project yet
git-list-last-stays = The last changelist stays
git-list-already-active = '{ $list }' is the active changelist
git-list-created = Changelist '{ $list }' created
git-list-created-active = Changelist '{ $list }' created and set active
git-list-renamed = Changelist '{ $old }' renamed to '{ $new }'
git-list-renamed-active = Changelist '{ $old }' renamed to '{ $new }' and set active
git-list-active-now = '{ $list }' is the active changelist now
git-list-unchanged = Changelist '{ $list }' is unchanged
git-list-deleted = Changelist '{ $list }' deleted
git-list-deleted-moved =
    { $n ->
        [one] Changelist '{ $list }' deleted; { $n } file moved to '{ $to }'
       *[other] Changelist '{ $list }' deleted; { $n } files moved to '{ $to }'
    }
git-list-replaced = Changelist '{ $list }' replaced by '{ $other }': a project keeps one changelist
git-list-nothing-moved = Nothing moved: the files are in '{ $to }' already
git-list-moved =
    { $n ->
        [one] { $n } file moved to '{ $to }'
       *[other] { $n } files moved to '{ $to }'
    }
git-list-moved-new =
    { $n ->
        [one] { $n } file moved to the new changelist '{ $to }'
       *[other] { $n } files moved to the new changelist '{ $to }'
    }
git-list-why-not-a-file = it is not a regular file or cannot be read
git-list-why-too-large = it is larger than { $max } MiB
git-list-why-broken = its content is not a list of changelists
git-list-why-version = it has format version { $version }, this Ferris IDEA reads version { $reads }
git-list-unread-kept = The changelists ({ $file }) were not read: { $why }. The file is left as it is and changelists cannot be changed
git-list-unread-replaced = The changelists ({ $file }) were not read: { $why }. The next change of a changelist replaces it
git-list-kept = Changelists cannot be changed: { $file } is left as it is, { $why }
git-list-not-saved = The changelists were not saved ({ $file }): { $why }
