### Инструменталният прозорец „Услуги“: резултати от заявки, редактори на данни, отговори, портове (SPEC-0021, SPEC-0099, SPEC-0190).
### needs native review

services-output = Изход
services-ports = Портове
services-response = Отговор
services-plan = План
services-schema-diff = Разлики в схемата
services-result = Резултат { $n }
services-running = Изпълнява се…
services-output-empty = Изпълнете SQL или HTTP заявка от файла ѝ с ⌘↩ (Ctrl+Enter)
services-environment = HTTP среда
services-environment-short = Среда: { $name } ▾
services-environment-name = Среда { $name }
services-environment-none = няма

services-ports-none = Никоя програма, стартирана на { $host }, не слуша на порт
services-port-forwarded = Порт { $port } → { $local }
services-port-debug = Порт { $port } — порт за дебъгване, дебъгерът го достига през сесията
services-port-of = Порт { $port } — { $kind } — { $command }
services-port-open = Отваряне в браузъра
services-port-stop = Спиране на пренасочването
services-port-forward = Пренасочване

services-rows =
    { $n ->
        [one] 1 ред
       *[other] { $n } реда
    }
services-rows-range = { $from }–{ $to } от { $total }
services-rows-none = 0 от { $total }
services-rows-filtered = { $rows } (филтрирани от { $total })
services-filter = Филтър
services-page-size = Страница: { $size } ▾
services-page-size-title = Редове на страница
services-page-size-all = Всички
services-page-size-default = { $size } (по подразбиране)
services-transpose = Транспониране
services-view-table = Таблица
services-view-tree = Дърво
services-view-text = Текст
services-add-row = + Ред
services-delete-row = − Ред
services-preview = Преглед
services-copy-as = Копиране като: { $format } ▾
services-record = Запис
services-export = Експортиране…
services-header-row = Заглавен ред
services-tx = Tx: { $mode } ▾
services-tx-mode = Режим на транзакциите
services-tx-auto = Автоматично
services-tx-manual = Ръчно
services-isolation = Изолация
services-isolation-default = По подразбиране за базата

services-values-of = Стойности на { $name }
services-values-only = Само
services-values-all = Избиране на всички

services-side-value = Стойност
services-side-summary = Обобщение
services-value-edit = Редактиране
services-value-apply = Прилагане (⌘↩)
services-value-cancel = Отказ (Esc)

services-line = { $rows } · { $ms } ms
services-loading = зарежда се…
services-editing = редактира се `{ $table }`
services-note-where = Редакторът на данни филтрира на сървъра: въведете клаузата WHERE
services-note-isolation = Завършете транзакцията с commit или rollback, преди да смените изолацията
services-note-one-table = Само за четене: заявката не избира от една таблица с нейния ключ
services-note-view = Само за четене: `{ $name }` е изглед
services-note-read-only = Само за четене: { $why }
services-note-not-a-column = `{ $column }` не е колона на `{ $table }`
services-note-table-view = Клетките се редактират в изгледа като таблица
services-note-no-result = няма резултат
services-note-no-key = Таблицата няма ключ: страниците може да се припокриват
services-note-closed = връзката е затворена
services-note-submitting =
    { $n ->
        [one] Записва се { $n } промяна…
       *[other] Записват се { $n } промени…
    }
services-note-committed =
    { $n ->
        [one] { $n } промяна е потвърдена (commit)
       *[other] { $n } промени са потвърдени (commit)
    }
services-note-rolled-back =
    { $n ->
        [one] { $n } промяна е върната назад
       *[other] { $n } промени са върнати назад
    }
services-note-applied =
    { $n ->
        [one] { $n } промяна е приложена в транзакцията; Commit или Rollback
       *[other] { $n } промени са приложени в транзакцията; Commit или Rollback
    }
services-note-batch-failed = Неуспешно; тази група е върната назад, по-ранните остават: { $why }
services-note-batch-failed-at = Промяна { $n } е неуспешна; тази група е върната назад, по-ранните остават: { $why }
services-note-failed = Неуспешно, нищо не е променено: { $why }
services-note-failed-at = Промяна { $n } е неуспешна, нищо не е променено: { $why }
services-said-closed =
    { $n ->
        [one] { $title }: затворено с отворена транзакция; { $n } промяна е върната назад
       *[other] { $title }: затворено с отворена транзакция; { $n } промени са върнати назад
    }
services-said-auto =
    { $n ->
        [one] { $title }: превключено на автоматично; { $n } непотвърдена промяна е върната назад
       *[other] { $title }: превключено на автоматично; { $n } непотвърдени промени са върнати назад
    }
services-pending = Чакащи инструкции
services-pending-none = Няма чакащи промени

services-export-title = Експортиране на данни
services-export-formats = Формати
services-export-rows = Редове
services-export-selection = Избраното
services-export-loaded = Заредените редове
services-export-all = Всички редове на таблицата
services-export-options = Опции
services-export-options-name = Опции за експортиране
services-export-to = Към
services-export-file = Файл
services-export-clipboard = Клипборд
services-export-do = Експортиране
services-export-reading = Четат се всички редове…
services-export-done =
    { $n ->
        [one] { $n } ред е експортиран в { $file }
       *[other] { $n } реда са експортирани в { $file }
    }
services-export-copied =
    { $n ->
        [one] { $n } ред е копиран в клипборда
       *[other] { $n } реда са копирани в клипборда
    }

services-plan-tree = Дърво
services-plan-diagram = Диаграма
services-plan-flame = Пламък
services-plan-raw = Суров текст
services-plan-total = Обща цена
services-plan-startup = Начална цена
services-plan-time = Време
services-plan-fit = Побиране
services-plan-keys = ⌥R превключва · ↑↓ стъпка · ⌘C копира
services-plan-keys-hints = ⌥R превключва · ↑↓ стъпка · ⌘C копира · ⌥H съвети
services-plan-measured = Измерено
services-plan-rolled-back = Измерено; промените на инструкцията са върнати назад
services-plan-more-hints =
    { $n ->
        [one] още 1 съвет ▾
       *[other] още { $n } съвета ▾
    }
services-plan-fewer-hints = по-малко съвети ▴
services-plan-share = Дял от цената на плана
services-plan-hint = ⚠ Съвет

services-schema-direction = `{ $target }` става като `{ $source }`
services-schema-swap = Размяна
services-schema-open = Отваряне на скрипта
