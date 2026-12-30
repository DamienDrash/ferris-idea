### Изгледът на разлики: заглавен ред, имена на двете страни и настройки (SPEC-0084).
### needs native review

diff-previous = Предишна разлика
diff-next = Следваща разлика
diff-count = Разлики
diff-none = Няма разлики
diff-some =
    { $n ->
        [one] 1 разлика
       *[other] { $n } разлики
    }
diff-side-by-side = Една до друга
diff-unified = Обединен
diff-keys = F7 / ⇧F7 следваща / предишна · U изглед · Esc затваря
diff-back = Обратно към заявката

diff-working-copy = Работно копие
diff-current = Текущо
diff-before = Преди { $time }
diff-stash-base = Основа
diff-stash = Скътано (stash)
diff-stash-title =
    { $n ->
        [one] { $stash }: { $message } — 1 файл
       *[other] { $stash }: { $message } — { $n } файла
    }
diff-clipboard = Клипборд
diff-selection = { $name } (избраното)
diff-versus = { $left } и { $right }
diff-with-worktree = Разлики между { $revision } и работното дърво

diff-turn-of-file = { $path } — ход { $turn }
diff-turn =
    { $n ->
        [one] Ход { $turn } — 1 файл
       *[other] Ход { $turn } — { $n } файла
    }
diff-turn-before = Преди ход { $turn }
diff-turn-after = След ход { $turn }
diff-turn-by = Променено от { $name } в ход { $turn }
diff-turn-no-text = (двоичен или незаписан)

diff-settings = Настройки на разликите
diff-settings-side-by-side = Изглед една до друга
diff-settings-unified = Обединен изглед
