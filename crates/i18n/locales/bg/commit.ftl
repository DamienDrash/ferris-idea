### Инструменталният прозорец за къмит (SPEC-0063, SPEC-0230).
### needs native review

commit-changes = Промени
commit-unversioned = Неследени файлове
commit-no-changes = Няма промени
commit-files =
    { $n ->
        [one] 1 файл
       *[other] { $n } файла
    }
commit-files-ticked = Отметнати са { $ticked } от { $n } файла
commit-group-directory = Директория
commit-group-module = Модул

commit-message = Съобщение на къмита
commit-amend = Поправяне на последния къмит
commit-hooks = Изпълнение на Git hooks
commit-author = Автор
commit-author-form = Име <имейл>

commit-do = Къмит
commit-do-amend = Поправяне на къмита
commit-doing = Къмитва се…
commit-and-push = Къмит и push…

commit-check-one = Отметнете поне един файл за къмит
commit-nothing-to-roll-back = Няма промени за връщане назад
commit-rolled-back =
    { $n ->
        [one] { $n } файл е върнат назад
       *[other] { $n } файла са върнати назад
    }
commit-blocked = Къмитът е спрян от hook { $hook } ({ $status })
commit-done =
    { $n ->
        [one] Къмитнат е { $n } файл: { $summary }
       *[other] Къмитнати са { $n } файла: { $summary }
    }
commit-done-amended =
    { $n ->
        [one] Къмитът е поправен, { $n } файл: { $summary }
       *[other] Къмитът е поправен, { $n } файла: { $summary }
    }
