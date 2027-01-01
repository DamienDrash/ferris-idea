### Инструменталният прозорец „Проблеми“, проверките му и броячите до редактора (SPEC-0070, SPEC-0098).
### needs native review

problems-scope-copyright = Обновяване на авторските права: обхват
problems-scope-one = Изпълнение на „{ $name }“: обхват
problems-scope-inspect = Проверка на кода: обхват
problems-profile = Профил:
problems-profile-default = По подразбиране за проекта
problems-configure = Конфигуриране…
problems-run = Изпълнение
problems-analyze = Анализ

problems-none-in-file = Няма проблеми в този файл
problems-none-in-project = Не са намерени грешки в проекта
problems-project-errors = Грешки в проекта
problems-attach = Прикачване към чата
problems-select-preview = Изберете проблем за преглед
problems-results = Резултати
problems-results-count = Резултати: { $n }
problems-results-profile = Профил „По подразбиране за проекта“ · { $count }
problems-count =
    { $n ->
        [one] 1 проблем
       *[other] { $n } проблема
    }
problems-fix-all = Поправяне на всички проблеми „{ $name }“
problems-suppress = Потискане
problems-select-inspection = Изберете проверка, за да видите описанието ѝ
problems-inspecting = Кодът се проверява…
problems-nothing-found = Няма намерени проблеми (изпълнете „Проверка на кода“ от менюто „Код“)
problems-rerun = Повторно изпълнение

problems-clipboard-empty = В клипборда няма текст за сравнение
problems-not-written = { $path } не може да се запише: { $why }
problems-suppressed = Потиснато за оператора
problems-fixed = Поправено
problems-nothing-to-change = Няма какво да се промени
problems-fixed-files =
    { $n ->
        [one] Поправено в 1 файл
       *[other] Поправено в { $n } файла
    }

problems-hidden =
    { $n ->
        [one] 1 проблем е скрит от нивото
       *[other] { $n } проблема са скрити от нивото
    }
problems-errors =
    { $n ->
        [one] 1 грешка
       *[other] { $n } грешки
    }
problems-warnings =
    { $n ->
        [one] 1 предупреждение
       *[other] { $n } предупреждения
    }
problems-weak-warnings =
    { $n ->
        [one] 1 слабо предупреждение
       *[other] { $n } слаби предупреждения
    }
problems-none = Няма проблеми
