### Git-Aktionen in der Statusleiste
### needs native review

git-op-running =
    { $op ->
        [stash] Stash…
        [stash-pop] Stash anwenden und entfernen…
        [stash-apply] Stash anwenden…
        [stash-drop] Stash löschen…
        [continue] Fortsetzen…
        [abort] Abbrechen…
        [skip] Überspringen…
        [irebase] Interaktiver Rebase…
        [fetch] Fetch…
        [push] Push…
        [update] Update…
        [reset-upstream] Reset…
        [undo] Zurücknehmen von Commit { $name }…
        [new-tag] Neuer Tag bei { $name }…
        [new-branch] Neuer Branch bei { $name }…
        [rename] Umbenennen von { $name } in { $other }…
        [delete-branch] Löschen von Branch { $name }…
        [rebase-onto] Rebase auf { $name }…
        [smart-rebase-onto] Smart: Rebase auf { $name }…
        [rebase] Rebase von { $name } auf { $other }…
        [smart-rebase] Smart: Rebase von { $name } auf { $other }…
        [merge] Merge von { $name }…
        [smart-merge] Smart: Merge von { $name }…
        [cherry-pick] Cherry-Pick von { $name }…
        [smart-cherry-pick] Smart: Cherry-Pick von { $name }…
        [revert] Revert von { $name }…
        [smart-revert] Smart: Revert von { $name }…
        [reset] Reset ({ $name }) auf { $other }…
        [smart-reset] Smart: Reset ({ $name }) auf { $other }…
        [drop] Verwerfen von { $name }…
        [smart-drop] Smart: Verwerfen von { $name }…
        [checkout] Checkout von { $name }…
        [smart-checkout] Smart: Checkout von { $name }…
       *[other] { $name }…
    }
git-op-done =
    { $op ->
        [stash] Stash abgeschlossen{ $notes }
        [stash-pop] Stash anwenden und entfernen abgeschlossen{ $notes }
        [stash-apply] Stash anwenden abgeschlossen{ $notes }
        [stash-drop] Stash löschen abgeschlossen{ $notes }
        [continue] Fortsetzen abgeschlossen{ $notes }
        [abort] Abbrechen abgeschlossen{ $notes }
        [skip] Überspringen abgeschlossen{ $notes }
        [irebase] Interaktiver Rebase abgeschlossen{ $notes }
        [fetch] Fetch abgeschlossen{ $notes }
        [push] Push abgeschlossen{ $notes }
        [update] Update abgeschlossen{ $notes }
        [reset-upstream] Reset abgeschlossen{ $notes }
        [undo] Zurücknehmen von Commit { $name } abgeschlossen{ $notes }
        [new-tag] Neuer Tag bei { $name } abgeschlossen{ $notes }
        [new-branch] Neuer Branch bei { $name } abgeschlossen{ $notes }
        [rename] Umbenennen von { $name } in { $other } abgeschlossen{ $notes }
        [delete-branch] Löschen von Branch { $name } abgeschlossen{ $notes }
        [rebase-onto] Rebase auf { $name } abgeschlossen{ $notes }
        [smart-rebase-onto] Smart: Rebase auf { $name } abgeschlossen{ $notes }
        [rebase] Rebase von { $name } auf { $other } abgeschlossen{ $notes }
        [smart-rebase] Smart: Rebase von { $name } auf { $other } abgeschlossen{ $notes }
        [merge] Merge von { $name } abgeschlossen{ $notes }
        [smart-merge] Smart: Merge von { $name } abgeschlossen{ $notes }
        [cherry-pick] Cherry-Pick von { $name } abgeschlossen{ $notes }
        [smart-cherry-pick] Smart: Cherry-Pick von { $name } abgeschlossen{ $notes }
        [revert] Revert von { $name } abgeschlossen{ $notes }
        [smart-revert] Smart: Revert von { $name } abgeschlossen{ $notes }
        [reset] Reset ({ $name }) auf { $other } abgeschlossen{ $notes }
        [smart-reset] Smart: Reset ({ $name }) auf { $other } abgeschlossen{ $notes }
        [drop] Verwerfen von { $name } abgeschlossen{ $notes }
        [smart-drop] Smart: Verwerfen von { $name } abgeschlossen{ $notes }
        [checkout] Checkout von { $name } abgeschlossen{ $notes }
        [smart-checkout] Smart: Checkout von { $name } abgeschlossen{ $notes }
       *[other] { $name } abgeschlossen{ $notes }
    }
git-op-failed =
    { $op ->
        [stash] Stash fehlgeschlagen: { $why }
        [stash-pop] Stash anwenden und entfernen fehlgeschlagen: { $why }
        [stash-apply] Stash anwenden fehlgeschlagen: { $why }
        [stash-drop] Stash löschen fehlgeschlagen: { $why }
        [continue] Fortsetzen fehlgeschlagen: { $why }
        [abort] Abbrechen fehlgeschlagen: { $why }
        [skip] Überspringen fehlgeschlagen: { $why }
        [irebase] Interaktiver Rebase fehlgeschlagen: { $why }
        [fetch] Fetch fehlgeschlagen: { $why }
        [push] Push fehlgeschlagen: { $why }
        [update] Update fehlgeschlagen: { $why }
        [reset-upstream] Reset fehlgeschlagen: { $why }
        [undo] Zurücknehmen von Commit { $name } fehlgeschlagen: { $why }
        [new-tag] Neuer Tag bei { $name } fehlgeschlagen: { $why }
        [new-branch] Neuer Branch bei { $name } fehlgeschlagen: { $why }
        [rename] Umbenennen von { $name } in { $other } fehlgeschlagen: { $why }
        [delete-branch] Löschen von Branch { $name } fehlgeschlagen: { $why }
        [rebase-onto] Rebase auf { $name } fehlgeschlagen: { $why }
        [smart-rebase-onto] Smart: Rebase auf { $name } fehlgeschlagen: { $why }
        [rebase] Rebase von { $name } auf { $other } fehlgeschlagen: { $why }
        [smart-rebase] Smart: Rebase von { $name } auf { $other } fehlgeschlagen: { $why }
        [merge] Merge von { $name } fehlgeschlagen: { $why }
        [smart-merge] Smart: Merge von { $name } fehlgeschlagen: { $why }
        [cherry-pick] Cherry-Pick von { $name } fehlgeschlagen: { $why }
        [smart-cherry-pick] Smart: Cherry-Pick von { $name } fehlgeschlagen: { $why }
        [revert] Revert von { $name } fehlgeschlagen: { $why }
        [smart-revert] Smart: Revert von { $name } fehlgeschlagen: { $why }
        [reset] Reset ({ $name }) auf { $other } fehlgeschlagen: { $why }
        [smart-reset] Smart: Reset ({ $name }) auf { $other } fehlgeschlagen: { $why }
        [drop] Verwerfen von { $name } fehlgeschlagen: { $why }
        [smart-drop] Smart: Verwerfen von { $name } fehlgeschlagen: { $why }
        [checkout] Checkout von { $name } fehlgeschlagen: { $why }
        [smart-checkout] Smart: Checkout von { $name } fehlgeschlagen: { $why }
       *[other] { $name } fehlgeschlagen: { $why }
    }
git-op-stopped =
    { $op ->
        [stash] Stash angehalten: Konflikte in { $files }{ $notes }
        [stash-pop] Stash anwenden und entfernen angehalten: Konflikte in { $files }{ $notes }
        [stash-apply] Stash anwenden angehalten: Konflikte in { $files }{ $notes }
        [stash-drop] Stash löschen angehalten: Konflikte in { $files }{ $notes }
        [continue] Fortsetzen angehalten: Konflikte in { $files }{ $notes }
        [abort] Abbrechen angehalten: Konflikte in { $files }{ $notes }
        [skip] Überspringen angehalten: Konflikte in { $files }{ $notes }
        [irebase] Interaktiver Rebase angehalten: Konflikte in { $files }{ $notes }
        [fetch] Fetch angehalten: Konflikte in { $files }{ $notes }
        [push] Push angehalten: Konflikte in { $files }{ $notes }
        [update] Update angehalten: Konflikte in { $files }{ $notes }
        [reset-upstream] Reset angehalten: Konflikte in { $files }{ $notes }
        [undo] Zurücknehmen von Commit { $name } angehalten: Konflikte in { $files }{ $notes }
        [new-tag] Neuer Tag bei { $name } angehalten: Konflikte in { $files }{ $notes }
        [new-branch] Neuer Branch bei { $name } angehalten: Konflikte in { $files }{ $notes }
        [rename] Umbenennen von { $name } in { $other } angehalten: Konflikte in { $files }{ $notes }
        [delete-branch] Löschen von Branch { $name } angehalten: Konflikte in { $files }{ $notes }
        [rebase-onto] Rebase auf { $name } angehalten: Konflikte in { $files }{ $notes }
        [smart-rebase-onto] Smart: Rebase auf { $name } angehalten: Konflikte in { $files }{ $notes }
        [rebase] Rebase von { $name } auf { $other } angehalten: Konflikte in { $files }{ $notes }
        [smart-rebase] Smart: Rebase von { $name } auf { $other } angehalten: Konflikte in { $files }{ $notes }
        [merge] Merge von { $name } angehalten: Konflikte in { $files }{ $notes }
        [smart-merge] Smart: Merge von { $name } angehalten: Konflikte in { $files }{ $notes }
        [cherry-pick] Cherry-Pick von { $name } angehalten: Konflikte in { $files }{ $notes }
        [smart-cherry-pick] Smart: Cherry-Pick von { $name } angehalten: Konflikte in { $files }{ $notes }
        [revert] Revert von { $name } angehalten: Konflikte in { $files }{ $notes }
        [smart-revert] Smart: Revert von { $name } angehalten: Konflikte in { $files }{ $notes }
        [reset] Reset ({ $name }) auf { $other } angehalten: Konflikte in { $files }{ $notes }
        [smart-reset] Smart: Reset ({ $name }) auf { $other } angehalten: Konflikte in { $files }{ $notes }
        [drop] Verwerfen von { $name } angehalten: Konflikte in { $files }{ $notes }
        [smart-drop] Smart: Verwerfen von { $name } angehalten: Konflikte in { $files }{ $notes }
        [checkout] Checkout von { $name } angehalten: Konflikte in { $files }{ $notes }
        [smart-checkout] Smart: Checkout von { $name } angehalten: Konflikte in { $files }{ $notes }
       *[other] { $name } angehalten: Konflikte in { $files }{ $notes }
    }
git-op-stopped-go =
    { $op ->
        [plain-rebase] Rebase angehalten: Konflikte in { $files } — auflösen und stagen, dann Git: Fortsetzen (oder Git: Vorgang abbrechen){ $notes }
       *[plain-merge] Merge angehalten: Konflikte in { $files } — auflösen und stagen, dann Git: Fortsetzen (oder Git: Vorgang abbrechen){ $notes }
        [plain-cherry-pick] Cherry-Pick angehalten: Konflikte in { $files } — auflösen und stagen, dann Git: Fortsetzen (oder Git: Vorgang abbrechen){ $notes }
    }
git-op-unsaved =
    { $op ->
        [rebase-onto] Rebase auf { $name } fehlgeschlagen: { $files } konnte nicht gespeichert werden
        [rebase] Rebase von { $name } auf { $other } fehlgeschlagen: { $files } konnte nicht gespeichert werden
        [merge] Merge von { $name } fehlgeschlagen: { $files } konnte nicht gespeichert werden
        [cherry-pick] Cherry-Pick von { $name } fehlgeschlagen: { $files } konnte nicht gespeichert werden
        [revert] Revert von { $name } fehlgeschlagen: { $files } konnte nicht gespeichert werden
        [reset] Reset ({ $name }) auf { $other } fehlgeschlagen: { $files } konnte nicht gespeichert werden
        [drop] Verwerfen von { $name } fehlgeschlagen: { $files } konnte nicht gespeichert werden
       *[other] { $name } fehlgeschlagen: { $files } konnte nicht gespeichert werden
    }
