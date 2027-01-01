### Сравняване на схеми, ER диаграмата и стойностите в хранилище.
### needs native review

dbx-est-rows = редове { $n }
dbx-est-cost = цена { $n }
dbx-loops = цикли { $n }
dbx-actual = реално { $what }
dbx-op-on = { $operation } върху { $object }
dbx-estimated = Оценка: { $what }
dbx-measured = Измерено: { $what }
dbx-full-scan = Чете цялата таблица
dbx-index = индекс { $name } ({ $columns })
dbx-unique-index = уникален индекс { $name } ({ $columns })
dbx-index-where = където { $condition }
dbx-foreign-key = външен ключ ({ $columns }) → { $table } ({ $referenced })
dbx-table = таблица { $name }
dbx-view = изглед { $name }
dbx-view-definition = изглед { $name } (дефиниция)
dbx-column = колона { $column }
dbx-column-change = колона { $from } → { $to }
dbx-primary-key = първичен ключ ({ $from }) → ({ $to })
dbx-constraint = ограничение { $name } { $definition }
dbx-other-schema = { $name } · друга схема
dbx-nothing-to-compare = Няма с какво да се сравни `{ $name }`: няма друга { $dialect } връзка и друга схема
dbx-dependency-name = Диаграма на зависимостите
dbx-er-name = ER диаграма
dbx-exported = { $what }: експортирано в { $file }
dbx-copied-exported = { $what }: копирано и експортирано в { $file }
dbx-export-failed = Експортирането не успя: { $error }
dbx-artifacts =
    { $n ->
        [one] { $n } артефакт
       *[other] { $n } артефакта
    }
dbx-dependencies =
    { $n ->
        [one] { $n } зависимост
       *[other] { $n } зависимости
    }
dbx-in-conflict = , { $n } в конфликт
dbx-tables =
    { $n ->
        [one] { $n } таблица
       *[other] { $n } таблици
    }
dbx-relationships =
    { $n ->
        [one] { $n } връзка
       *[other] { $n } връзки
    }
dbx-not-shown = { $from } → { $to } (не се показва)
dbx-fit = Побиране
dbx-layout = Подреждане
dbx-export = Експорт ▾
dbx-dependency-title = Диаграма на зависимостите
dbx-er-title = ER диаграма

dbx-reading = Четене…
dbx-not-read = Не е прочетено
dbx-reading-page = Четене на страница { $page }…
dbx-documents =
    { $n ->
        [one] { $n } документ
       *[other] { $n } документа
    }
dbx-page-more = Страница { $page } · { $count } документа, следват още
dbx-page-last = Страница { $page }, последна · { $count } документа
dbx-spans = промяната засяга проектни прозорци от различен вид; приложете я по прозорци
dbx-no-settings-folder = няма папка с настройки за отдалечени проекти
dbx-not-project-window = прозорецът не е проектен
dbx-not-this-computer = прозорецът няма проект от този компютър
dbx-typing-late = въведеното в прозореца не стигна навреме до хранилището
dbx-key-not-text = Името на този ключ не е текст; прочетете го в конзола
dbx-connection-changed = Връзката „{ $name }“ е променена или премахната; отворете я отново от дървото
dbx-session-ended-write = сесията на раздела приключи; дали промяната е записана, ще се види при ново прочитане
dbx-session-ended = сесията на раздела приключи
dbx-no-documents = командата не върна документи
