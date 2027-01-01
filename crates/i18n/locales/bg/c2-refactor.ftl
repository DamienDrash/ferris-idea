### Диалогът за преименуване на обект в база данни и SQL рефакторингите.
### needs native review

refactor-type-new-type = Въведете новия тип
refactor-type-new-name = Въведете новото име
refactor-db-renaming = Преименуване…
refactor-new-type = Нов тип
refactor-new-name = Ново име
refactor-places =
    { $n ->
        [one] { $n } място
       *[other] { $n } места
    }
refactor-files-change =
    { $n ->
        [one] в { $n } файл се променя
       *[other] в { $n } файла се променят
    }
refactor-ambiguous-stay =
    { $n ->
        [one] ; { $n } двусмислено място остава
       *[other] ; { $n } двусмислени места остават
    }
refactor-statement = Команда
refactor-changes =
    { $n ->
        [one] { $n } промяна
       *[other] { $n } промени
    }
refactor-include = , щракнете за включване
refactor-line-reason = · ред { $line }: { $reason }
refactor-derived = Имена, съдържащи старото име
refactor-do = Рефакториране
refactor-open-bundle = Първо отворете .properties файл от пакет с ресурси
refactor-not-bundle = Това не е .properties файл от пакет с ресурси
refactor-choose-connection = Изберете връзка в инструменталния прозорец „База данни“
refactor-schema-failed = Схемата на { $name } не можа да бъде прочетена
refactor-caret-on-column = Поставете курсора върху колона, за да смените типа ѝ
refactor-expand-columns = Разгъване на списъка с колони
refactor-inlined = `{ $name }` е вграден
refactor-inline-caret = Вграждане: поставете курсора върху името на WITH заявка
refactor-inline-why = Вграждане: { $why }
refactor-type-now = { $column } вече е { $kind }
refactor-db-renamed =
    { $n ->
        [one] { $old } е преименуван на { $new }: променено е { $n } място
       *[other] { $old } е преименуван на { $new }: променени са { $n } места
    }
refactor-ambiguous-left =
    { $n ->
        [one] , { $n } двусмислено място е оставено
       *[other] , { $n } двусмислени места са оставени
    }
refactor-skipped = ; променени междувременно, не са редактирани: { $files }
refactor-derived-renamed =
    { $n ->
        [one] ; преименувано е { $n } име на ограничение или индекс
       *[other] ; преименувани са { $n } имена на ограничения и индекси
    }
refactor-undo-hint = ; { $undo } в отворен файл връща промяната му, старият текст на останалите е в историята
refactor-undo-word = Отмяна
