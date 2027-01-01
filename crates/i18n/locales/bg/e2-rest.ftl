### Относително време, менюта на полета, рамки и други малки изгледи (SPEC-0369).
### needs native review
rest-just-now = току-що
rest-min-ago = преди { $n } мин
rest-h-ago = преди { $n } ч
rest-days-ago =
    преди { $n ->
        [one] { $n } ден
       *[other] { $n } дни
    }
rest-revert = Връщане
rest-deleted = Изтрит
rest-change = Промяна
rest-a-minute = преди минута
rest-minutes = преди { $n } минути
rest-an-hour = преди час
rest-hours = преди { $n } часа
rest-reformatting = Преформатиране…
rest-reformat-failed = Преформатирането е неуспешно: { $why }
rest-changed-meanwhile = Междувременно файлът е променен; нищо не е приложено
rest-reformatted-with = Преформатирано с { $program }.
rest-already-formatted = Вече е форматирано ({ $program }).
rest-optimizing = Оптимизиране на импортите…
rest-nothing-to-show = { $title }: няма какво да се покаже
rest-compare-failed = Сравняването с { $label } е неуспешно: { $why }
rest-repository-failed = „Показване на хранилището при ревизия“ е неуспешно: { $why }
rest-files-at = Файлове при { $revision }
rest-compare-with-failed = „Сравняване със“ е неуспешно: { $why }
rest-branches-title = { $branch } (+) и { $current } (-)
rest-overrides-in = Предефинира в
rest-implements = Реализира
rest-overridden-in = Предефиниран в
rest-implemented-in = Реализиран в
rest-inheritors = Има наследници:
rest-doc-impl-spec = Изисквания към реализацията
rest-doc-impl-note = Бележка за реализацията
rest-doc-api-note = Бележка за API
rest-doc-see-also = Вижте също
rest-profile = профил { $name }
rest-definitions-of = Дефиниции на { $key }
rest-usages-of = Употреби на { $key }
rest-key-undefined = Ключът „{ $key }“ не е дефиниран в конфигурацията на приложението
rest-key-unread = Ключът „{ $key }“ не се чете в Java изходния код на проекта
rest-key-text-input = няма (въвеждане на текст)
rest-key-held = { $time }  задържани модификатори: { $held }
rest-key-as = (като { $us })
rest-key-focus = · фокус { $focus }
rest-share = Споделяне…
rest-import = Импортиране
rest-import-hint = Enter импортира · Escape отказва · нищо не се променя преди импортирането
rest-import-problems = Този файл не може да се импортира: вижте проблемите · Escape затваря
rest-settings-not-saved = Настройките не можаха да се запишат: { $why }
rest-field-undo = Отмяна
rest-field-redo = Повторение
rest-field-cut = Изрязване
rest-field-copy = Копиране
rest-field-paste = Поставяне
rest-field-delete = Изтриване
rest-field-select-all = Избиране на всичко
rest-no-type-info = Няма информация за типа на това място
