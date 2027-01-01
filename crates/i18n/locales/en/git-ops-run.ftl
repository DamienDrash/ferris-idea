### Git operations in the status bar: stash, rebase, merge, fetch, push, update (SPEC-0106, SPEC-0109, SPEC-0144)

git-op-running =
    { $op ->
        [stash] Stash…
        [stash-pop] Pop stash…
        [stash-apply] Apply stash…
        [stash-drop] Drop stash…
        [continue] Continue…
        [abort] Abort…
        [skip] Skip…
        [irebase] Interactive rebase…
        [fetch] Fetch…
        [push] Push…
        [update] Update…
        [reset-upstream] Reset…
        [undo] Undo commit { $name }…
        [new-tag] New tag at { $name }…
        [new-branch] New branch at { $name }…
        [rename] Rename { $name } to { $other }…
        [delete-branch] Delete branch { $name }…
        [rebase-onto] Rebase onto { $name }…
        [smart-rebase-onto] Smart rebase onto { $name }…
        [rebase] Rebase { $name } onto { $other }…
        [smart-rebase] Smart rebase { $name } onto { $other }…
        [merge] Merge { $name }…
        [smart-merge] Smart merge { $name }…
        [cherry-pick] Cherry-pick { $name }…
        [smart-cherry-pick] Smart cherry-pick { $name }…
        [revert] Revert { $name }…
        [smart-revert] Smart revert { $name }…
        [reset] Reset ({ $name }) to { $other }…
        [smart-reset] Smart reset ({ $name }) to { $other }…
        [drop] Drop { $name }…
        [smart-drop] Smart drop { $name }…
        [checkout] Checkout { $name }…
        [smart-checkout] Smart checkout { $name }…
       *[other] { $name }…
    }
git-op-done =
    { $op ->
        [stash] Stash done{ $notes }
        [stash-pop] Pop stash done{ $notes }
        [stash-apply] Apply stash done{ $notes }
        [stash-drop] Drop stash done{ $notes }
        [continue] Continue done{ $notes }
        [abort] Abort done{ $notes }
        [skip] Skip done{ $notes }
        [irebase] Interactive rebase done{ $notes }
        [fetch] Fetch done{ $notes }
        [push] Push done{ $notes }
        [update] Update done{ $notes }
        [reset-upstream] Reset done{ $notes }
        [undo] Undo commit { $name } done{ $notes }
        [new-tag] New tag at { $name } done{ $notes }
        [new-branch] New branch at { $name } done{ $notes }
        [rename] Rename { $name } to { $other } done{ $notes }
        [delete-branch] Delete branch { $name } done{ $notes }
        [rebase-onto] Rebase onto { $name } done{ $notes }
        [smart-rebase-onto] Smart rebase onto { $name } done{ $notes }
        [rebase] Rebase { $name } onto { $other } done{ $notes }
        [smart-rebase] Smart rebase { $name } onto { $other } done{ $notes }
        [merge] Merge { $name } done{ $notes }
        [smart-merge] Smart merge { $name } done{ $notes }
        [cherry-pick] Cherry-pick { $name } done{ $notes }
        [smart-cherry-pick] Smart cherry-pick { $name } done{ $notes }
        [revert] Revert { $name } done{ $notes }
        [smart-revert] Smart revert { $name } done{ $notes }
        [reset] Reset ({ $name }) to { $other } done{ $notes }
        [smart-reset] Smart reset ({ $name }) to { $other } done{ $notes }
        [drop] Drop { $name } done{ $notes }
        [smart-drop] Smart drop { $name } done{ $notes }
        [checkout] Checkout { $name } done{ $notes }
        [smart-checkout] Smart checkout { $name } done{ $notes }
       *[other] { $name } done{ $notes }
    }
git-op-failed =
    { $op ->
        [stash] Stash failed: { $why }
        [stash-pop] Pop stash failed: { $why }
        [stash-apply] Apply stash failed: { $why }
        [stash-drop] Drop stash failed: { $why }
        [continue] Continue failed: { $why }
        [abort] Abort failed: { $why }
        [skip] Skip failed: { $why }
        [irebase] Interactive rebase failed: { $why }
        [fetch] Fetch failed: { $why }
        [push] Push failed: { $why }
        [update] Update failed: { $why }
        [reset-upstream] Reset failed: { $why }
        [undo] Undo commit { $name } failed: { $why }
        [new-tag] New tag at { $name } failed: { $why }
        [new-branch] New branch at { $name } failed: { $why }
        [rename] Rename { $name } to { $other } failed: { $why }
        [delete-branch] Delete branch { $name } failed: { $why }
        [rebase-onto] Rebase onto { $name } failed: { $why }
        [smart-rebase-onto] Smart rebase onto { $name } failed: { $why }
        [rebase] Rebase { $name } onto { $other } failed: { $why }
        [smart-rebase] Smart rebase { $name } onto { $other } failed: { $why }
        [merge] Merge { $name } failed: { $why }
        [smart-merge] Smart merge { $name } failed: { $why }
        [cherry-pick] Cherry-pick { $name } failed: { $why }
        [smart-cherry-pick] Smart cherry-pick { $name } failed: { $why }
        [revert] Revert { $name } failed: { $why }
        [smart-revert] Smart revert { $name } failed: { $why }
        [reset] Reset ({ $name }) to { $other } failed: { $why }
        [smart-reset] Smart reset ({ $name }) to { $other } failed: { $why }
        [drop] Drop { $name } failed: { $why }
        [smart-drop] Smart drop { $name } failed: { $why }
        [checkout] Checkout { $name } failed: { $why }
        [smart-checkout] Smart checkout { $name } failed: { $why }
       *[other] { $name } failed: { $why }
    }
git-op-stopped =
    { $op ->
        [stash] Stash stopped: conflicts in { $files }{ $notes }
        [stash-pop] Pop stash stopped: conflicts in { $files }{ $notes }
        [stash-apply] Apply stash stopped: conflicts in { $files }{ $notes }
        [stash-drop] Drop stash stopped: conflicts in { $files }{ $notes }
        [continue] Continue stopped: conflicts in { $files }{ $notes }
        [abort] Abort stopped: conflicts in { $files }{ $notes }
        [skip] Skip stopped: conflicts in { $files }{ $notes }
        [irebase] Interactive rebase stopped: conflicts in { $files }{ $notes }
        [fetch] Fetch stopped: conflicts in { $files }{ $notes }
        [push] Push stopped: conflicts in { $files }{ $notes }
        [update] Update stopped: conflicts in { $files }{ $notes }
        [reset-upstream] Reset stopped: conflicts in { $files }{ $notes }
        [undo] Undo commit { $name } stopped: conflicts in { $files }{ $notes }
        [new-tag] New tag at { $name } stopped: conflicts in { $files }{ $notes }
        [new-branch] New branch at { $name } stopped: conflicts in { $files }{ $notes }
        [rename] Rename { $name } to { $other } stopped: conflicts in { $files }{ $notes }
        [delete-branch] Delete branch { $name } stopped: conflicts in { $files }{ $notes }
        [rebase-onto] Rebase onto { $name } stopped: conflicts in { $files }{ $notes }
        [smart-rebase-onto] Smart rebase onto { $name } stopped: conflicts in { $files }{ $notes }
        [rebase] Rebase { $name } onto { $other } stopped: conflicts in { $files }{ $notes }
        [smart-rebase] Smart rebase { $name } onto { $other } stopped: conflicts in { $files }{ $notes }
        [merge] Merge { $name } stopped: conflicts in { $files }{ $notes }
        [smart-merge] Smart merge { $name } stopped: conflicts in { $files }{ $notes }
        [cherry-pick] Cherry-pick { $name } stopped: conflicts in { $files }{ $notes }
        [smart-cherry-pick] Smart cherry-pick { $name } stopped: conflicts in { $files }{ $notes }
        [revert] Revert { $name } stopped: conflicts in { $files }{ $notes }
        [smart-revert] Smart revert { $name } stopped: conflicts in { $files }{ $notes }
        [reset] Reset ({ $name }) to { $other } stopped: conflicts in { $files }{ $notes }
        [smart-reset] Smart reset ({ $name }) to { $other } stopped: conflicts in { $files }{ $notes }
        [drop] Drop { $name } stopped: conflicts in { $files }{ $notes }
        [smart-drop] Smart drop { $name } stopped: conflicts in { $files }{ $notes }
        [checkout] Checkout { $name } stopped: conflicts in { $files }{ $notes }
        [smart-checkout] Smart checkout { $name } stopped: conflicts in { $files }{ $notes }
       *[other] { $name } stopped: conflicts in { $files }{ $notes }
    }
git-op-stopped-go =
    { $op ->
        [plain-rebase] Rebase stopped: conflicts in { $files } — resolve and stage them, then Git: Continue (or Git: Abort){ $notes }
       *[plain-merge] Merge stopped: conflicts in { $files } — resolve and stage them, then Git: Continue (or Git: Abort){ $notes }
        [plain-cherry-pick] Cherry-pick stopped: conflicts in { $files } — resolve and stage them, then Git: Continue (or Git: Abort){ $notes }
    }
git-op-unsaved =
    { $op ->
        [rebase-onto] Rebase onto { $name } failed: { $files } could not be saved
        [rebase] Rebase { $name } onto { $other } failed: { $files } could not be saved
        [merge] Merge { $name } failed: { $files } could not be saved
        [cherry-pick] Cherry-pick { $name } failed: { $files } could not be saved
        [revert] Revert { $name } failed: { $files } could not be saved
        [reset] Reset ({ $name }) to { $other } failed: { $files } could not be saved
        [drop] Drop { $name } failed: { $files } could not be saved
       *[other] { $name } failed: { $files } could not be saved
    }
