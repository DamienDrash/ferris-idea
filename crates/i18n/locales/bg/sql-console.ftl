### SQL конзоли, SQL файлове и конзолите на други хранилища (SPEC-0093, SPEC-0192).
### needs native review

sql-no-export = Няма резултат за експортиране: първо изпълнете заявка
sql-running-on = Изпълнява се на { $connection }: файлът прилича на { $content }, източникът на данни е { $offered } (с „Избор на източник на данни“ се свързва друг)
sql-no-statement = Няма инструкция при курсора
sql-counting = Преброяване на редовете на `{ $table }`…
sql-not-run = Не е изпълнено
sql-session-ended = Сесията на конзолата приключи
sql-thread-ended = Нишката на инструкцията приключи
sql-new-console-for = Нова конзола за
sql-no-console = Конзолата не можа да се създаде: { $error }
sql-open-to-choose = Отворете .sql файл, за да изберете източника му на данни
sql-data-source-reads = Източник на данни (файлът прилича на { $content })
sql-data-source = Източник на данни
sql-choose-data-source = Избор на източник на данни
sql-no-data-source = <няма източник на данни>
sql-not-bound = Файлът не можа да се свърже: { $error }
sql-runs-against = { $file } се изпълнява на { $connection }
sql-tx-auto = Tx: авто
sql-tx-manual = Tx: ръчно
sql-tx-manual-count = Tx: ръчно ({ $n })

sql-history = История
sql-query-history = История на заявките
sql-history-empty = На тази връзка още не са изпълнявани инструкции
sql-cancel = Прекъсване на изпълняваната инструкция
sql-cancelling = Прекъсване на изпълняваната инструкция…
sql-cancel-sent = Заявката за прекъсване е изпратена
sql-cancel-failed-why = Прекъсването е неуспешно: { $error }
sql-cancel-failed = Прекъсването е неуспешно

sql-rolled-back-source =
    { $n ->
        [one] Ръчната транзакция е върната ({ $n } инструкция): източникът на данни вече е { $connection }
       *[other] Ръчната транзакция е върната ({ $n } инструкции): източникът на данни вече е { $connection }
    }
sql-rolled-back-auto =
    { $n ->
        [one] Ръчната транзакция е върната ({ $n } инструкция): конзолата е в автоматичен режим
       *[other] Ръчната транзакция е върната ({ $n } инструкции): конзолата е в автоматичен режим
    }
sql-committed =
    { $n ->
        [one] Commit на { $n } инструкция
       *[other] Commit на { $n } инструкции
    }
sql-rolled-back =
    { $n ->
        [one] Върната е { $n } инструкция
       *[other] Върнати са { $n } инструкции
    }
sql-failed = { $sql } е неуспешно: { $error }

sql-need-file = Отворете .sql файл и поставете курсора върху инструкция
sql-need-connection = Изберете връзка в инструменталния прозорец „База данни“
sql-explain-one = Explain изисква точно една инструкция, в избора има { $n }
sql-explained-caret = Изборът не е цяла инструкция: обяснена е инструкцията при курсора
sql-explained-nothing = Изборът не е цяла инструкция и курсорът не е върху инструкция
sql-at-caret = Инструкция при курсора: { $statement }
sql-whole-script =
    { $n ->
        [one] Целият скрипт ({ $n } инструкция)
       *[other] Целият скрипт ({ $n } инструкции)
    }
sql-inline-cte = Вграждане на общия табличен израз `{ $name }`
sql-not-offered = { $refactoring } не се предлага в SQL файлове. Предлагат се: Преименуване{ $rename }, Вграждане{ $inline } и контекстните действия.
sql-not-offered-keys = { $refactoring } не се предлага в SQL файлове. Предлагат се: Преименуване{ $rename }, Вграждане{ $inline } и действията на { $keys }.

sql-note-rows =
    { $n ->
        [one] { $time } · 1 ред
       *[other] { $time } · { $n } реда
    }
sql-note-affected =
    { $n ->
        [one] { $time } · засегнат 1 ред
       *[other] { $time } · засегнати { $n } реда
    }
sql-note-failed = { $time } · неуспешно
sql-rows =
    { $n ->
        [one] 1 ред
       *[other] { $n } реда
    }
sql-rows-affected =
    { $n ->
        [one] засегнат 1 ред
       *[other] засегнати { $n } реда
    }
sql-first-rows = първите { $shown } от { $n } реда · { $time }
sql-at-line-column = на ред { $line }, колона { $column } на инструкцията
sql-at-column = на колона { $column }
sql-statements-not-run =
    { $n ->
        [one] 1 инструкция не е изпълнена
       *[other] { $n } инструкции не са изпълнени
    }
sql-no-rows = Заявката не върна редове
sql-not-found = `{ $name }` не е намерен
sql-over = За { $scope }

sql-no-command = Няма команда при курсора
sql-documents =
    { $n ->
        [one] 1 документ за { $ms } ms
       *[other] { $n } документа за { $ms } ms
    }
sql-first-documents =
    { $n ->
        [one] Първият документ за { $ms } ms
       *[other] Първите { $n } документа за { $ms } ms
    }
sql-more-not-run =
    { $n ->
        [one] Не е изпълнена: още 1 команда
       *[other] Не са изпълнени: още { $n } команди
    }
sql-commands-not-run =
    { $n ->
        [one] Не е изпълнена: 1 команда
       *[other] Не са изпълнени: { $n } команди
    }
sql-console-closed = Конзолата на този резултат е затворена; изпълнете командата отново
sql-no-documents = Командата не върна документи
sql-no-store = Няма връзка към { $system }: добавете я в инструменталния прозорец „База данни“

compare-reading-schemas = Четене на схемите на `{ $connection }`…
compare-schema-of = Схема на `{ $connection }` за сравнение
compare-schema-with = Схема на `{ $connection }`, с която да се сравни
compare-not-listed = Схемите на `{ $connection }` не могат да се изброят ({ $error }): сравнява се текущата схема
compare-with = Сравняване на `{ $source }` с
compare-object-of = Сравняване на `{ $source }` с обект от
compare-select-object = Изберете таблица или изглед в прозореца „База данни“, за да сравните
compare-this-connection = { $connection } · тази връзка
compare-reading-tables = Четене на таблиците на `{ $target }`…
compare-object-gone = `{ $object }` вече не е в `{ $source }`
compare-no-other = `{ $target }` няма друг обект от този вид за сравнение
compare-reading-schema = Четене на схемата на `{ $connection }`… (Отказ от четенето на схемата)
compare-running = Сравняване на `{ $source }` с `{ $target }`… (Отказ от четенето на схемата)
compare-first-action = Първо сравнете две схеми (Сравняване на схеми)
compare-first = Първо сравнете две схеми
compare-script = Миграционен скрипт: { $path } (Отваряне на миграционния скрипт)
compare-none-running = Не се изпълнява сравнение или четене на схема
compare-diagram-cancelled = Четенето на схемата за диаграмата е прекъснато
compare-cancelled = Сравнението е прекъснато

copy-table-title = Копиране на таблицата { $table } в…
copy-table-schema = Целева схема
copy-table-table = Целева таблица
copy-table-schema-hint = Празно: схемата на самата таблица
copy-table-keep = Запазване
copy-table-primary-key = Първичен ключ
copy-table-unique = Ограничения за уникалност
copy-table-not-null = NOT NULL
copy-table-defaults = Стойности по подразбиране
copy-table-checks = CHECK ограничения
copy-table-foreign-keys = Външни ключове
copy-table-rows = Редове
copy-table-reading = Четене на таблицата…
copy-table-type-name = Въведете името на новата таблица
copy-table-closed = Връзката е затворена
copy-table-read-only = Връзката `{ $connection }` е само за четене; нищо не е копирано
copy-table-copying = Копиране…
