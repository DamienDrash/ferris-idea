### Fetch, push, обновяване и reset в лентата за състоянието
### needs native review

git-why-credentials = отдалеченото хранилище изисква данни за достъп; настройте SSH ключ или credential helper
git-why-timeout = отдалеченото хранилище не отговори навреме
git-why-failed = git завърши с грешка
git-why-refused = git отказа
git-why-rebase-stopped = rebase спря
git-rejected = { $ref } отхвърлен ({ $why })
git-rejected-stale = { $ref } отхвърлен ({ $why }): след последния fetch някой е направил push; направете fetch, вижте къмитите и после push отново
git-rejected-behind = { $ref } отхвърлен ({ $why }): отдалеченото хранилище има къмити, които клонът няма; първо обновете проекта, после push
git-rejected-tag = { $ref } отхвърлен ({ $why }): в отдалеченото хранилище има друг етикет със същото име
git-ref-tag = етикет { $name }
git-warning = { $report }. Предупреждение: { $notice }
git-reset-failed = Reset: неуспешно: { $why }
git-reset-nothing = Reset: нищо не е направено
git-reset-to = Reset към { $upstream }
git-reset-to-gave-up =
    { $n ->
        [one] Reset към { $upstream }; изоставен { $n } локален къмит: { $ids }
       *[other] Reset към { $upstream }; изоставени { $n } локални къмита: { $ids }
    }
git-reset-to-kept = Reset към { $upstream }; локалните промени остават в stash, има конфликт в { $files }
git-reset-to-both =
    { $n ->
        [one] Reset към { $upstream }; изоставен { $n } локален къмит: { $ids }; локалните промени остават в stash, конфликт в { $files }
       *[other] Reset към { $upstream }; изоставени { $n } локални къмита: { $ids }; локалните промени остават в stash, конфликт в { $files }
    }
git-fetch-failed = Fetch: неуспешно: { $why }
git-fetch-current = Fetch: всичко е актуално
git-fetch-done =
    { $n ->
        [one] Изтеглена { $n } препратка
       *[other] Изтеглени { $n } препратки
    }
git-update-failed = Обновяване: неуспешно: { $why }
git-update-nothing = Обновяване: нищо не е слято от { $upstream }
git-update-local = Обновяването спря: локалните промени в { $files } ще бъдат презаписани
git-update-conflict = Обновяването спря: { $files } е в конфликт с { $upstream } — разрешете с „Разрешаване на конфликти…“
git-update-current = Обновяване: вече е актуално
git-update-done =
    { $n ->
        [one] Обновено от { $upstream }: променен { $n } файл
       *[other] Обновено от { $upstream }: променени { $n } файла
    }
git-update-rebased =
    { $n ->
        [one] Обновено от { $upstream } с rebase: приложен наново { $n } къмит
       *[other] Обновено от { $upstream } с rebase: приложени наново { $n } къмита
    }
git-update-rebase-conflict = Обновяването спря: конфликт в { $files } при rebase върху { $upstream } — разрешете, после Git.Continue или Git.Abort
git-push-failed = Push: неуспешно: { $why }
git-push-done =
    { $n ->
        [one] Изпратен { $n } къмит
       *[other] Изпратени { $n } къмита
    }
