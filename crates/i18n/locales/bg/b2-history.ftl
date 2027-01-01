### Прозорецът със сесиите на агентите.
### needs native review

b2-history-remote = Историята на сесиите се показва само за проекти на тази машина
b2-history-empty = За този проект няма записани сесии на агенти
b2-history-no-folder = Няма папка с настройки: историята на сесиите не може да се прочете
b2-history-pause = Пауза
b2-history-play = Пусни
b2-history-step = Стъпка
b2-history-speed = Скорост { $speed }×
b2-history-timeline = Времева линия
b2-history-refresh = Опресни
b2-history-sessions = Сесии
b2-history-calls =
    { $n ->
        [one] { $n } извикване
       *[other] { $n } извиквания
    }
b2-history-errors =
    { $n ->
        [one] { $n } грешка
       *[other] { $n } грешки
    }
b2-history-refused = { $n } отказани
b2-history-truncated = съкратено
b2-history-no-price = без цена
b2-history-no-gates = Няма записани проверки
b2-history-passed = { $n } преминали
b2-history-passed-failed = { $passed } преминали · { $failed } неуспешни: { $names }
b2-history-cost-unknown-turns =
    { $n ->
        [one] Неизвестен разход: { $n } ход не съобщи потребление
       *[other] Неизвестен разход: { $n } хода не съобщиха потребление
    }
b2-history-no-cost = Няма записан разход
b2-history-partly = отчасти без цена
b2-history-unknown-for =
    { $n ->
        [one] неизвестно за { $n } ход
       *[other] неизвестно за { $n } хода
    }
b2-history-totals = { $input } входни токена · { $out } изходни токена · { $price } · { $models }
b2-history-client = Клиент
b2-history-started = Начало
b2-history-calls-label = Извиквания
b2-history-gates = Проверки
b2-history-cost = Разход
b2-history-unreadable = Нечетими
b2-history-lines =
    { $n ->
        [one] { $n } ред
       *[other] { $n } реда
    }
b2-history-line = { $label }: { $value }
b2-history-start = начало · { $client }
b2-history-format = формат { $version }
b2-history-turn = ход { $turn } · { $reason } · { $duration }
b2-history-prompt-chars =
    { $n ->
        [one] { $n } знак в заявката
       *[other] { $n } знака в заявката
    }
b2-history-cost-unknown = неизвестен разход
b2-history-ok = успех
b2-history-error = грешка
b2-history-was-refused = отказано
b2-history-cancelled = отменено
b2-history-tool-line = { $tool } · { $outcome } · { $duration } · { $bytes } байта
b2-history-context = контекст · { $target }
b2-history-pieces = { $pieces } части · { $chars } знака
b2-history-change-set = набор от промени · { $id } · { $state }
b2-history-gate = проверка · { $gate } · { $result }
b2-history-gate-passed = преминала
b2-history-gate-failed = неуспешна
b2-history-findings =
    { $n ->
        [one] { $n } констатация
       *[other] { $n } констатации
    }
b2-history-cost-line = разход · { $model }
b2-history-tokens = { $input } входни токена · { $out } изходни токена · { $price }
b2-history-estimate-unbilled = (приблизително, неотчетено)
b2-history-estimate = (приблизително)
b2-history-limit = ограничение: { $reason }
