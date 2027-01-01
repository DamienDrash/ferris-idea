### Прегледът на всички проекти и задачи (SPEC-0392).
### needs native review

overview-title = Преглед
overview-this-computer = Този компютър
overview-button-waiting = { $count ->
    [one] Преглед, 1 задача ви чака
   *[other] Преглед, { $count } задачи ви чакат
}
overview-without-window = { $count ->
    [one] 1 агент без прозорец
   *[other] { $count } агента без прозорец
}
overview-close = Затваряне на прегледа
overview-merge-first = Първо завършете или затворете сливането, после отворете прегледа.

overview-list = Проекти и задачи
overview-empty = Няма отворен проект и никой агент не работи.
overview-reading = Чете се…
overview-footer = Отварянето на проект или задача не спира друг агент. ≈ е собствената оценка на агента.

overview-waiting = { $count ->
    [one] { $count } чака
   *[other] { $count } чакат
}
overview-running = { $count ->
    [one] { $count } работи
   *[other] { $count } работят
}
overview-finished = { $count ->
    [one] { $count } готова, непрегледана
   *[other] { $count } готови, непрегледани
}
overview-interrupted = { $count ->
    [one] { $count } прекъсната
   *[other] { $count } прекъснати
}

overview-go-to-project = Към проекта
overview-open-project = Отваряне на проекта
overview-this-window = Този прозорец
overview-safe-mode = Безопасен режим
overview-fold = Скриване на задачите на { $project }
overview-unfold = Показване на задачите на { $project }

overview-no-title = Задача без първо съобщение
overview-own-copy = Собствено работно копие: { $name }
overview-agent-says = { $agent }: „{ $words }“

overview-state-needs-approval = Нужно е одобрение
overview-state-needs-input = Нужен е отговор
overview-state-sign-in = Нужно е влизане
overview-state-error = Грешка
overview-state-no-sign-of-life = Няма признак на живот
overview-state-interrupted = Прекъсната
overview-state-finished = Готова, непрегледана
overview-state-working = Работи
overview-state-ready = В готовност
overview-state-done = Готова
overview-state-stopped = Спряна

overview-safe-mode-not-read = Безопасен режим: не е прочетено
overview-not-read = Още не е прочетено
overview-no-changes = Няма промени
overview-files = { $count ->
    [one] 1 файл
   *[other] { $count } файла
}
overview-commits = { $count ->
    [one] 1 комит
   *[other] { $count } комита
}
overview-without-lines = { $count ->
    [one] 1 файл без брой редове
   *[other] { $count } файла без брой редове
}
overview-since-turn = Известно от ход { $turn } нататък
overview-changes-incomplete = Не всички файлове са сравнени

overview-checks-not-run = Не са изпълнени
overview-checks-passed = Успешни
overview-checks-for-this-state = { $time }, за това състояние
overview-checks-failed = Неуспешна: { $gate }
overview-checks-out-of-date = Остарели
overview-checks-changed-since = променено след { $time }

overview-group-by = Групиране по
overview-group-by-name = Групиране по: { $what }
overview-group-project = Проект
overview-group-state = Състояние
overview-group-computer = Компютър
overview-group-agent = Агент
overview-filter = Филтър
overview-filter-name = Филтриране по думи от задача, агент, проект, компютър и състояние
overview-filter-none = Няма проект или задача с всички тези думи.
overview-tasks = { $count ->
    [one] 1 задача
   *[other] { $count } задачи
}

agents-show-running = Показване на работещите агенти
agents-stop-no-folder = Няма известна папка с настройки, затова агентите не могат да бъдат спрени
agents-stopped-all = Всички агенти са спрени: никой не започва и нищо, което агент би променил, не се прави, докато не ги продължите
agents-resumed = Агентите продължават
agents-stop-failed = Аварийното спиране не можа да бъде променено: { $error }
agents-window-title = { $count ->
    [one] Ferris IDEA, работи 1 агент
   *[other] Ferris IDEA, работят { $count } агента
}

overview-stop = Спиране
overview-stopping = Спира се…
overview-stop-failed = Агентът не можа да бъде спрян: { $error }
overview-stop-still-runs = той още работи; сесията му казва кой процес е останал

agents-notice-waits = Той чака вашия отговор.
agents-notice-failed = Той се провали.
agents-notice-finished = Той приключи.
