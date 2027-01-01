### Таблото на проекта (SPEC-0351).
### needs native review

b2-cockpit-tests = Състояние на тестовете
b2-cockpit-build = Състояние на компилациите
b2-cockpit-coverage = Покритие
b2-cockpit-inspections = Инспекции
b2-cockpit-dependencies = Уязвимости в зависимостите
b2-cockpit-git = Git
b2-cockpit-delivery = Доставка (DORA)
b2-cockpit-flow = Поток
b2-cockpit-agents = Агенти
b2-cockpit-databases = Бази данни
b2-cockpit-pulls = Отворени заявки за сливане
b2-cockpit-computing = Изчисляване на таблото…
b2-cockpit-not-enough = Няма достатъчно данни
b2-cockpit-not-enough-why = Няма достатъчно данни: { $why }
b2-cockpit-no-value = няма стойност
b2-cockpit-green = { $n } % успешни
b2-cockpit-lines = { $n } % от редовете
b2-cockpit-problems = { $n } проблема
b2-cockpit-affected = { $n } засегнати
b2-cockpit-commits = { $n } къмита
b2-cockpit-per-week = { $n } / седмица
b2-cockpit-done-wip = { $done } готови, в работа { $wip }
b2-cockpit-sessions = { $n } сесии
b2-cockpit-success = { $n } % успех
b2-cockpit-waiting = { $n } чакащи одобрения
b2-cockpit-open = { $n } отворени
b2-cockpit-statements = { $statements } заявки, { $slow } бавни
b2-cockpit-hints = Подсказки
b2-cockpit-values = Стойности
b2-cockpit-definition = Определение
b2-cockpit-sources = Източници
b2-cockpit-source-read = { $kind }: { $path } (прочетено на { $time })
b2-cockpit-source-newest = { $kind }: { $path } (най-нов { $day })

b2-cockpit-none = Няма
b2-cockpit-min = Мин.
b2-cockpit-max = Макс.
b2-cockpit-not-number = { $name }: `{ $text }` не е число
b2-cockpit-below-zero = { $name }: { $text } е под 0
b2-cockpit-above-hundred = { $name }: { $text } е над 100
b2-cockpit-not-whole = { $name }: { $text } не е цяло число
b2-cockpit-budget-no-number = сумата на бюджета `{ $text }` не е число
b2-cockpit-week = Седмица
b2-cockpit-month = Месец
b2-cockpit-no-budget = няма бюджет
b2-cockpit-per-week-budget = { $amount } { $currency } на седмица
b2-cockpit-per-month-budget = { $amount } { $currency } на месец
b2-cockpit-budget-title = Бюджет (само информира; никога не спира агент)
b2-cockpit-budget = Бюджет: { $saved }
b2-cockpit-apply = Приложи
b2-cockpit-remove = Премахни
b2-cockpit-place = { $title }, място { $at } от { $of }
b2-cockpit-order = Ред
b2-cockpit-threshold-on = Праг за { $name }: { $bound }
b2-cockpit-thresholds = Прагове
b2-cockpit-apply-thresholds = Приложи праговете
b2-cockpit-days = { $n } дни
b2-cockpit-period = Период
b2-cockpit-customize = Персонализиране
b2-cockpit-tiles = Плочки на таблото

b2-cockpit-saved-pdf =
    { $pages ->
        [one] Таблото е записано като PDF ({ $pages } страница) в { $path }
       *[other] Таблото е записано като PDF ({ $pages } страници) в { $path }
    }
b2-cockpit-write-failed = { $path } не можа да бъде записан: { $why }
b2-cockpit-no-pdf = Няма PDF: { $why }
b2-cockpit-nothing = Още няма какво да се експортира
b2-cockpit-copied = Таблото е копирано като { $format }
b2-cockpit-saved = Таблото е записано като { $format } в { $path }
b2-cockpit-copy-csv = Копирай като CSV
b2-cockpit-copy-markdown = Копирай като Markdown
b2-cockpit-save-csv = Запиши като CSV…
b2-cockpit-save-markdown = Запиши като Markdown…
b2-cockpit-save-pdf = Запиши като PDF…

b2-cockpit-h-green = Дял успешни
b2-cockpit-h-coverage = Покритие %
b2-cockpit-h-affected = Засегнати завис.
b2-cockpit-h-deploys = Внедрявания / седм.
b2-cockpit-h-throughput = Темп
b2-cockpit-h-wip = В работа
b2-cockpit-h-blocked = Блокирани
b2-cockpit-h-sessions = Сесии на агенти
b2-cockpit-h-budget = Бюджет %
b2-cockpit-h-slow = Бавни заявки
b2-cockpit-h-prs = Отворени PR
b2-cockpit-h-other-blocked = Блокирани от други проекти
b2-cockpit-portfolio = Портфолио
b2-cockpit-project = Проект
b2-cockpit-computing-cell = Изчисляване…
b2-cockpit-row-computing = { $name }: изчислява се
b2-cockpit-row-hints = { $name }: { $hints } подсказки
b2-cockpit-add-project = Добави този проект
b2-cockpit-no-projects = Още няма проекти: „Добави този проект“ включва отворения
b2-cockpit-empty-values = Празни стойности

b2-cockpit-no-data = няма данни
b2-cockpit-of-decided = { $rate } % от { $decided }
b2-cockpit-r-agent = Агент
b2-cockpit-r-sessions = Сесии
b2-cockpit-r-median = Медианен ход
b2-cockpit-r-p90 = Ход (90 %)
b2-cockpit-r-errors = Ходове с грешка
b2-cockpit-r-tools = Извиквания на инструменти
b2-cockpit-r-success = Успех
b2-cockpit-r-cost = Разход
b2-cockpit-d-runtime = Време за изпълнение
b2-cockpit-d-turns = Ходове
b2-cockpit-model-line = Модел { $model }: успех { $rate }, разход { $cost }
b2-cockpit-no-record = Нито един агент няма запис за периода
b2-cockpit-measured-from = Измерено от
b2-cockpit-register = Регистър на агентите
