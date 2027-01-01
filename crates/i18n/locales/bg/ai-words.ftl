### Състояния на сесиите с AI (SPEC-0363).
### needs native review

ai-words-working = Работи
ai-words-silent = Няма признак на живот
ai-words-approval = Одобрение
ai-words-input = Нужен е отговор
ai-words-sign-in = Нужно е влизане
ai-words-error = Грешка
ai-words-ready = В готовност
ai-words-done = Готова
ai-words-stopped = Спряна
ai-words-group-needs-you = Чака Вас
ai-words-group-running = В ход
ai-words-group-idle = Чатове и неактивни
ai-words-group-earlier = По-ранни сесии на Claude Code

ai-words-seconds = { $n } с
ai-words-minutes = { $n } мин

ai-words-is-working = { $name } работи
ai-words-is-answering = { $name } отговаря
ai-words-is-starting = { $name } стартира
ai-words-is-signing-in = { $name } влиза в профила
ai-words-is-asking = { $name } Ви задава въпрос
ai-words-silent-for = { $name } не е изпратил нищо от { $age }
ai-words-silent-since = { $name } не е изпратил нищо от { $time } ч.
ai-words-answer-terminal = { $name } чака отговора Ви в своя терминал
ai-words-wait-terminal = { $name } Ви чака в своя терминал
ai-words-asks = { $name } има въпрос към Вас
ai-words-needs-sign-in = { $name }: нужно е да влезете в профила
ai-words-exit-code = { $name } спря неочаквано (код за изход { $code })
ai-words-signal = { $name } беше прекратен от сигнал
ai-words-limit = { $name } спря при { $limit }
ai-words-refused = { $name } отказа да продължи
ai-words-has-error = { $name } има грешка
ai-words-ready-question = { $name } е готов за следващия Ви въпрос
ai-words-ready-first = { $name } е готов за първото Ви съобщение
ai-words-ready-next = { $name } е готов за следващото Ви съобщение
ai-words-earlier = { $name } е приключил тази сесия при по-ранно стартиране
ai-words-turn-done = { $name } приключи ход { $turn }
ai-words-ended = { $name } приключи
ai-words-you-stopped = Вие спряхте { $name }

ai-words-step-on =
    { $kind ->
        [read] { $name } чете { $target }
        [edit] { $name } редактира { $target }
        [delete] { $name } изтрива { $target }
        [move] { $name } премества { $target }
        [search] { $name } търси { $target }
        [execute] { $name } изпълнява { $target }
        [fetch] { $name } изтегля { $target }
        [think] { $name } мисли
       *[other] { $name } използва инструмент: { $target }
    }
ai-words-step =
    { $kind ->
        [read] { $name } чете
        [edit] { $name } редактира
        [delete] { $name } изтрива
        [move] { $name } премества
        [search] { $name } търси
        [execute] { $name } изпълнява
        [fetch] { $name } изтегля
        [think] { $name } мисли
       *[other] { $name } използва инструмент
    }
ai-words-did-on =
    { $kind ->
        [read] Прочетено: { $target }
        [edit] Редактирано: { $target }
        [delete] Изтрито: { $target }
        [move] Преместено: { $target }
        [search] Търсено: { $target }
        [execute] Изпълнено: { $target }
        [fetch] Изтеглено: { $target }
        [think] Помисли
       *[other] { $target }
    }
ai-words-did =
    { $kind ->
        [read] Прочетено
        [edit] Редактирано
        [delete] Изтрито
        [move] Преместено
        [search] Търсено
        [execute] Изпълнено
        [fetch] Изтеглено
        [think] Помисли
       *[other] Използван е инструмент
    }
ai-words-does-on =
    { $kind ->
        [read] Чете { $target }
        [edit] Редактира { $target }
        [delete] Изтрива { $target }
        [move] Премества { $target }
        [search] Търси { $target }
        [execute] Изпълнява { $target }
        [fetch] Изтегля { $target }
        [think] Мисли
       *[other] { $target }
    }
ai-words-does =
    { $kind ->
        [read] Чете
        [edit] Редактира
        [delete] Изтрива
        [move] Премества
        [search] Търси
        [execute] Изпълнява
        [fetch] Изтегля
        [think] Мисли
       *[other] Използван е инструмент
    }
ai-words-could-not-on =
    { $kind ->
        [read] Неуспешно четене: { $target }
        [edit] Неуспешна редакция: { $target }
        [delete] Неуспешно изтриване: { $target }
        [move] Неуспешно преместване: { $target }
        [search] Неуспешно търсене: { $target }
        [execute] Неуспешно изпълнение: { $target }
        [fetch] Неуспешно изтегляне: { $target }
        [think] Неуспешно мислене
       *[other] { $target }
    }
ai-words-could-not =
    { $kind ->
        [read] Неуспешно четене
        [edit] Неуспешна редакция
        [delete] Неуспешно изтриване
        [move] Неуспешно преместване
        [search] Неуспешно търсене
        [execute] Неуспешно изпълнение
        [fetch] Неуспешно изтегляне
        [think] Неуспешно мислене
       *[other] Използван е инструмент
    }
ai-words-asked = Зададе Ви въпрос
