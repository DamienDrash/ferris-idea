### Преработки в няколко файла: преименуване, промяна на сигнатура, преместване, отмяна на група (SPEC-0148, SPEC-0193).
### needs native review

refactor-renaming = Преименува се на { $name }…
refactor-rename-nothing = Тук няма какво да се преименува.
refactor-rename-failed = Преименуването е неуспешно: { $why }
refactor-rename-cancelled = Преименуването е отказано.
refactor-renamed =
    { $n ->
        [one] { $old } е преименувано на { $new } в { $n } файл.
       *[other] { $old } е преименувано на { $new } в { $n } файла.
    }
refactor-renamed-extra =
    { $n ->
        [one] 1 срещане е в коментари, низове или текстови файлове.
       *[other] { $n } срещания са в коментари, низове или текстови файлове.
    }
refactor-renamed-file = Файлът вече се казва { $file }.
refactor-signature-reading = Чете се сигнатурата…
refactor-signature-changing = Променя се сигнатурата…
refactor-signature-refused = Промяна на сигнатурата: { $why }
refactor-signature-failed = Промяната на сигнатурата е неуспешна: { $why }
refactor-move-save-first = Запазете файла, преди да го преместите
refactor-moving = Премества се в { $folder }…
refactor-move-failed = Преместване: { $why }
refactor-move-no-target = няма целева папка
refactor-move-outside = { $folder } е извън проекта
refactor-moved = Преместено в { $path }
refactor-schema-not-read = Схемата на { $name } не можа да се прочете
refactor-cannot-undo = { $name } не може да се отмени: { $file } е променен след това. Първо отменете тази промяна или възстановете от локалната история.
refactor-cannot-redo = { $name } не може да се повтори: { $file } е променен след това. Първо повторете тази промяна или възстановете от локалната история.
refactor-undone = Отменено: { $name } ({ $n } файла)
refactor-redone = Повторено: { $name } ({ $n } файла)
refactor-undo-failed = Отмяна на { $name }: записът е неуспешен: { $why }
refactor-redo-failed = Повторение на { $name }: записът е неуспешен: { $why }
