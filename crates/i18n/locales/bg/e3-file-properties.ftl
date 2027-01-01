### Кодиране, разделители на редове и защита срещу запис
### needs native review

e3-encoding-title = Кодиране на файла
e3-separators-title = Разделители на редове
e3-no-file = Няма файл: отворете файл или изберете в дървото на проекта
e3-properties-remote = Свойствата не са достъпни за файлове на отдалечен проект
e3-bom-add = Добавяне на BOM
e3-bom-remove = Премахване на BOM
e3-why-outside = той е извън проекта
e3-why-missing = не може да се прочете ({ $why })
e3-why-folder = това е папка
e3-why-large = той е по-голям от { $size } MiB
e3-why-binary = не е текстов файл
e3-why-read-only = той е само за четене
e3-why-unsaved = незаписаните промени не можаха да се запишат, затова остава записваем
e3-encoding-not-changed = Кодирането на { $name } не е променено: { $why }
e3-encoding-already = { $name } вече е в { $to }
e3-unreadable = { $name } не може да се прочете: { $why }
e3-encoding-set = Оттук нататък { $name } се чете и записва като { $to }
e3-not-reloaded = { $name } не е презареден в { $to }: { $why }
e3-reloaded = { $name } е презареден в { $to }
e3-converted = { $name } е преобразуван в { $to }
e3-not-converted = { $name } не е преобразуван в { $to }: { $why }
e3-bom-not-added = Към { $name } не е добавен BOM: { $why }
e3-bom-not-removed = От { $name } не е премахнат BOM: { $why }
e3-separators-already = { $file } вече има разделители { $name }
e3-separators-not-changed = Разделителите на { $file } не са променени: { $why }
e3-separators-already-had = { $count } вече ги имаха
e3-refused = { $count } отказани ({ $file }: { $why })
e3-now-read-only = { $file } вече е само за четене
e3-now-writable = { $file } вече е записваем
e3-not-changed = { $file } не е променен: { $why }
e3-count-read-only = { $count } вече само за четене
e3-count-writable = { $count } вече записваеми
e3-characters-written =
    { $n ->
        [one] { $said }: { $n } знак е записан като ?
       *[other] { $said }: { $n } знака са записани като ?
    }
e3-separators-changed =
    { $n ->
        [one] Разделителите са сменени на { $name }: { $n } нов ред в { $file }
       *[other] Разделителите са сменени на { $name }: { $n } нови реда в { $file }
    }
e3-separators-changed-many = Разделителите са сменени на { $name } в { $changed } от { $all } файла
e3-read-only-many = { $all } файла: { $parts }
e3-folders-left-out =
    { $n ->
        [one] папката { $first } е пропусната: изберете файлове
       *[other] { $n } папки са пропуснати: изберете файлове
    }
