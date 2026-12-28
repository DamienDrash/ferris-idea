### Смяна на клон в проект на друг компютър (SPEC-0068, поведение 36).
### needs native review

switch-running = Превключване към { $branch }…
switch-not-shown = Не е показано: { $file } е извън проекта

switch-rebase-question = { $count ->
    [one] Без rebase: { $files } има промени тук, които трябва да се отложат преди rebase на „{ $branch }“
   *[other] Без rebase: { $files } имат промени тук, които трябва да се отложат преди rebase на „{ $branch }“
}
switch-rebase-aside = Отложи промените ми, направи rebase, върни ги

switch-act-question = { $act ->
    [drop] Комитът не е премахнат
   *[other] Без { $act }
}: { $files } { $count ->
    [one] има
   *[other] имат
} промени тук, които първо трябва да се отложат
switch-act-aside = Отложи промените ми, { $act ->
    [drop] премахни комита
   *[other] направи { $act }
}, върни ги
