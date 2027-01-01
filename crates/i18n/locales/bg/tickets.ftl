### Инструменталният прозорец „Билети“ (SPEC-0352).
### needs native review

tickets-kind-task = задача
tickets-kind-bug = грешка
tickets-kind-finding = находка
tickets-kind-question = въпрос
tickets-kind-epic = епик
tickets-kind-milestone = етапна цел
tickets-kind-incident = инцидент
tickets-kind-improvement = подобрение
tickets-state-proposed = предложен
tickets-state-ready = готов за работа
tickets-state-assigned = възложен
tickets-state-in-progress = в работа
tickets-state-in-review = в преглед
tickets-state-done = завършен
tickets-state-blocked = блокиран
tickets-state-failed = неуспешен
tickets-state-cancelled = отменен
tickets-state-unverified = { $state } (непотвърден)
tickets-priority-low = нисък
tickets-priority-normal = нормален
tickets-priority-high = висок
tickets-priority-critical = критичен

tickets-remote = Тази версия не показва билетите на отдалечени проекти.
tickets-reading = Билетите се четат…
tickets-no-match = Няма билети, които да съответстват на „{ $query }“.
tickets-none-repository = Няма билети в хранилището на репозиторито (.ferris-idea/work/). Агенти и хора ги създават през MCP (ticket_create).
tickets-none-private = Няма билети в личното хранилище на този проект. Агенти и хора ги създават през MCP (ticket_create).
tickets-none-open-repository = Няма отворени билети в хранилището на репозиторито (.ferris-idea/work/). „Показване на затворените“ изброява останалите.
tickets-none-open-private = Няма отворени билети в личното хранилище на този проект. „Показване на затворените“ изброява останалите.

tickets-field-title = Заглавие
tickets-field-kind = Вид
tickets-field-state = Състояние
tickets-field-priority = Приоритет
tickets-field-assignee = Изпълнител
tickets-field-labels = Етикети
tickets-field-description = Описание
tickets-field-created = Създаден
tickets-field-estimate = Оценка
tickets-field-iteration = Итерация
tickets-field-start = Начало
tickets-field-due = Краен срок
tickets-field-duration = Продължителност
tickets-field-urgent = Спешно
tickets-field-depends-on = Зависи от
tickets-created-by = { $time } от { $who }
tickets-points =
    { $n ->
        [one] { $n } точка
       *[other] { $n } точки
    }
tickets-hours =
    { $n ->
        [one] { $n } час
       *[other] { $n } часа
    }
tickets-days =
    { $n ->
        [one] { $n } ден
       *[other] { $n } дни
    }
tickets-yes = да
tickets-urgent = спешно
tickets-not-urgent = не е спешно
tickets-new = Нов билет
tickets-edit = Редактиране на билет
tickets-create = Създаване
tickets-save = Запазване

tickets-move-to = Преместване в
tickets-comment = Коментар
tickets-attachments = Прикачени файлове
tickets-attach-file = Прикачване на файл…
tickets-attach = Прикачване
tickets-attachment-text = { $name } · { $bytes } байта · текст
tickets-attachment-binary = { $name } · { $bytes } байта · двоичен
tickets-attachment-unrecorded = незаписан
tickets-reveal = Показване
tickets-copy-path = Копиране на пътя
tickets-other-projects = Други проекти
tickets-cost-tests = Разходи и тестове

tickets-filter = Филтър: { $query }
tickets-lanes-none = без групи
tickets-lanes-assignee = по изпълнител
tickets-lanes-kind = по вид
tickets-board = Табло
tickets-over-limit = { $n } над ограничението
tickets-hidden = ({ $n } скрити)
tickets-planning-due = под прага за планиране: { $ready } от { $trigger }
tickets-late =
    { $n ->
        [one] закъснение { $n } ден
       *[other] закъснение { $n } дни
    }

tickets-lean = Lean
tickets-lean-new = Ново подобрение
tickets-lean-throughput = Пропускателна способност { $n } ({ $rate } на седмица)
tickets-lean-lead = Време от заявка до край: медиана { $median } дни, 85-и персентил { $high } дни
tickets-lean-cycle = Време за изработка: медиана { $median } дни, 85-и персентил { $high } дни
tickets-lean-wip = В работа { $wip }, блокирани { $blocked }
tickets-lean-efficiency = Ефективност на потока { $share } %
tickets-lean-unverified =
    { $n ->
        [one] { $n } билет е пропуснат: състоянието му не е потвърдено
       *[other] { $n } билета са пропуснати: състоянието им не е потвърдено
    }
tickets-lean-flow = Поток, последните { $n } дни
tickets-lean-stream = Поток на стойността  { $share }
tickets-lean-stream-text = Поток на стойността: { $states }; { $share }
tickets-lean-work = { $state }: работа { $days } дни
tickets-lean-wait = { $state }: чакане { $days } дни
tickets-lean-none = няма завършени билети
tickets-lean-share = { $share } % работа
tickets-lean-cycles = Времена за изработка
tickets-lean-finished = { $key } е завършен на { $day } за { $days } дни
tickets-lean-few = Недостатъчно данни: завършени { $n }, необходими { $needed }
tickets-lean-percentiles = Завършени { $n }; 50-и персентил { $median } дни, 85-и персентил { $high } дни
tickets-kaizen = Кайдзен
tickets-kaizen-column = Кайдзен: { $column }
tickets-kaizen-todo = За вършене
tickets-kaizen-doing = В работа
tickets-kaizen-done = Завършени

tickets-roadmap = Пътна карта
tickets-roadmap-months = Месеци
tickets-roadmap-quarters = Тримесечия
tickets-roadmap-none = Още няма епик: епик с начало, краен срок или подчинени билети се показва като лента.
tickets-children = Подчинени билети
tickets-children-none = Няма подчинени билети
tickets-children-list = Подчинени билети: { $list }
tickets-milestones = Етапни цели
tickets-milestone = Етапна цел { $key } { $title } на { $day }
tickets-milestone-late =
    { $n ->
        [one] Етапна цел { $key } { $title } на { $day }, закъснение { $n } ден
       *[other] Етапна цел { $key } { $title } на { $day }, закъснение { $n } дни
    }
tickets-done-of = завършени { $done } от { $all }
tickets-done-share = завършени { $share } %
tickets-points-of = { $done } от { $all } точки
tickets-bar = { $key } { $title } от { $start } до { $end }, { $words }
tickets-unscheduled = Без срок
tickets-unscheduled-list = Без срок: { $list }

tickets-export-copy-csv = Копиране като CSV
tickets-export-copy-markdown = Копиране като Markdown
tickets-export-save-csv = Запазване като CSV…
tickets-export-save-markdown = Запазване като Markdown…
tickets-export-save-pdf = Запазване като PDF…
tickets-export-copied = Таблото е копирано като { $format }
tickets-export-nothing = Още няма какво да се експортира
tickets-export-saved = Таблото е запазено като { $format }: { $file }
tickets-export-saved-pdf =
    { $n ->
        [one] Таблото е запазено като PDF (1 страница): { $file }
       *[other] Таблото е запазено като PDF ({ $n } страници): { $file }
    }
tickets-export-failed = Неуспешен запис на { $file }: { $why }
tickets-export-no-pdf = Няма PDF: { $why }

tickets-stages = Етапи
tickets-stages-many = най-много { $n } етапа
tickets-stages-order = етап { $n }: първото състояние е след последното
tickets-stage-no-limit = без ограничение
tickets-stage-limit = ограничение { $n }
tickets-stage-to = до
tickets-stage = Етап { $n }: { $first } до { $last }, { $limit }
tickets-stages-add = Добавяне

tickets-flow = Поток
tickets-flow-chart = Кумулативен поток
tickets-flow-band = лента { $n } от { $all }: { $state }
tickets-flow-range = Кумулативен поток от { $first } до { $last }
tickets-flow-today = Днес: { $counts }
tickets-flow-done = { $n } завършени за периода
tickets-flow-unverified = { $n } пропуснати заради непотвърдено състояние

tickets-baseline = Базов план
tickets-baseline-name = Име на базовия план
tickets-baseline-save = Запазване на базов план…
tickets-baseline-gone = Базовият план `{ $name }` не е в хранилището
tickets-baseline-no-finish = Няма край за сравнение
tickets-baseline-as = Край както в базовия план
tickets-baseline-later =
    { $n ->
        [one] Край 1 ден след базовия план
       *[other] Край { $n } дни след базовия план
    }
tickets-baseline-earlier =
    { $n ->
        [one] Край 1 ден преди базовия план
       *[other] Край { $n } дни преди базовия план
    }

tickets-scrumban = Scrumban
tickets-scrumban-all = Всички билети
tickets-days-left =
    { $n ->
        [one] остава { $n } ден
       *[other] остават { $n } дни
    }
tickets-ended = приключила
tickets-scrumban-none = Още няма итерация: „Нова итерация“ на таблото Scrum планира такава.
tickets-trigger-off = Прагът за планиране е изключен
tickets-trigger = Праг за планиране { $n }
tickets-backlog = Списък с чакащи
tickets-backlog-count = Списък с чакащи  { $n }

tickets-todo-bar = от { $start } до { $end }
tickets-todo-bar-late =
    { $n ->
        [one] от { $start } до { $end }, закъснение { $n } ден
       *[other] от { $start } до { $end }, закъснение { $n } дни
    }
tickets-todo-cycle = в цикъл
tickets-todo-done = Завършен: { $key } { $title }
tickets-todo-add = Добавяне на задача
tickets-todo-timeline = Показване на времевата линия

tickets-in-title = заглавие
tickets-in-kind = вид
tickets-in-state = състояние
tickets-in-priority = приоритет
tickets-in-assignee = изпълнител
tickets-in-labels = етикети
tickets-in-description = описание
tickets-in-estimate = оценка
tickets-in-iteration = итерация
tickets-in-start = начало
tickets-in-due = краен срок
tickets-in-duration = продължителност
tickets-in-urgent = спешно
tickets-refused-number = `{ $field }` е цяло число, а не `{ $value }`
tickets-refused-date = `{ $field }` е дата ГГГГ-ММ-ДД, а не `{ $value }`
tickets-refused-assignee = изпълнител: { $why }
tickets-changed-by = `{ $field }` от { $who }
tickets-changed-someone = някого
tickets-changed = междувременно е променено: { $list }; нищо не беше записано. Отворете отново „Редактиране“, за да видите билета в сегашния му вид
tickets-gone = билетът вече го няма
tickets-secret-file = `{ $name }` изглежда съдържа тайна (парола, токен или ключ); билетите никога не съдържат тайни. Нищо не беше записано
tickets-secret-goal = Целта изглежда съдържа тайна; нищо не беше записано
tickets-no-settings = не е известна папка с настройки
