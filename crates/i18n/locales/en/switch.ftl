### Switching branches in a project on another computer (SPEC-0068 behaviours 36 to 38).

switch-running = Checking out { $branch }…
switch-not-shown = Not shown: { $file } is outside the project

switch-rebase-question = { $count ->
    [one] Not rebased: { $files } has changes here, which must be put aside before a rebase of '{ $branch }'
   *[other] Not rebased: { $files } have changes here, which must be put aside before a rebase of '{ $branch }'
}
switch-rebase-aside = Put my changes aside, rebase, bring them back

switch-act-question = { $act ->
    [merge] Not merged
    [cherry-pick] Not cherry-picked
    [revert] Not reverted
    [drop] Not dropped
   *[reset] Not reset
}: { $files } { $count ->
    [one] has
   *[other] have
} changes here, which must be put aside first
switch-act-aside = Put my changes aside, { $act ->
    [drop] drop the commit
   *[other] { $act }
}, bring them back
