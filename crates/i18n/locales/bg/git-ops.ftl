### Изскачащият прозорец с VCS операции, какво донесе обновяването и диалогът за stash (SPEC-0109, SPEC-0144, SPEC-0106).
### needs native review

git-ops-title = VCS операции
git-ops-commit-file = Къмит на файла…
git-ops-rollback = Връщане назад…
git-ops-history = Показване на историята
git-ops-diff = Показване на разликите
git-ops-add = Добавяне към VCS
git-ops-copy-branch = Копиране на името на клона
git-ops-local-history = Локална история

git-ops-update-info =
    Обновяване: { $commits ->
        [one] { $commits } къмит
       *[other] { $commits } къмита
    }, { $files ->
        [one] { $files } файл
       *[other] { $files } файла
    } — Enter отваря

git-ops-stash-title = Скътване на промените в { $branch } (stash)
git-ops-stash-message = Съобщение (↑/↓ предишни съобщения)
git-ops-stash-index = Запазване на индекса (⌥K)
git-ops-stash-untracked = Включване на неследените файлове (⌥U)
git-ops-stash-note = Enter скътва (stash), Escape отказва. „Връщане на скътаните промени“ показва списъка им.
git-ops-stash-file-new = { $path } (нов)
git-ops-stash-file-deleted = { $path } (изтрит)
