### Branch-Wechsel in einem Projekt auf einem anderen Computer (SPEC-0068 Verhalten 36).
### needs native review

switch-running = Wechsel zu { $branch }…
switch-not-shown = Nicht angezeigt: { $file } liegt außerhalb des Projekts

switch-rebase-question = { $count ->
    [one] Kein Rebase: { $files } hat hier Änderungen, die vor einem Rebase von „{ $branch }“ beiseitegelegt werden müssen
   *[other] Kein Rebase: { $files } haben hier Änderungen, die vor einem Rebase von „{ $branch }“ beiseitegelegt werden müssen
}
switch-rebase-aside = Meine Änderungen beiseitelegen, Rebase, zurückholen

switch-act-question = { $act ->
    [merge] Kein Merge
    [cherry-pick] Kein Cherry-Pick
    [revert] Kein Revert
    [drop] Commit nicht entfernt
   *[reset] Kein Reset
}: { $files } { $count ->
    [one] hat
   *[other] haben
} hier Änderungen, die zuerst beiseitegelegt werden müssen
switch-act-aside = Meine Änderungen beiseitelegen, { $act ->
    [drop] den Commit entfernen
   *[other] { $act }
}, zurückholen
