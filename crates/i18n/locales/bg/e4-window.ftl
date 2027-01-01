### По-малки изгледи на работната площ
### needs native review

e4-bookmark-mnemonic-taken = Мнемониката { $mnemonic } е взета от отметката в { $file }:{ $line }
e4-bundle-title = Пакет с ресурси „{ $name }“
e4-bundle-new-key = Нов ключ: въведете го и натиснете Enter
e4-bundle-key-exists = `{ $key }` вече съществува
e4-bundle-missing = липсва
e4-bundle-keys = Enter записва · ⌘N нов ключ · Delete премахва ключа · Esc затваря
e4-token-no-handle = `{ $handle }` не е препратка към хранилището (vlt_…)
e4-token-tab = Токен за вход (личен)
e4-clip-title-copy = Копиране на { $name } в { $folder }
e4-clip-title-move = Преместване на { $name } в { $folder }
e4-preview-javadoc = Преглед: QuickJavaDoc
e4-preview-toggle = { $key } превключва прегледа
e4-search-for = Търсене на: { $query }
e4-nothing-matches = Няма съвпадения
e4-planning = Подготвяне…
e4-before = Преди
e4-after = След
e4-rename-code-usage = Употреба в кода
e4-rename-comment = Коментар или низ
e4-rename-text = Текст
e4-rename-title = Преименуване на „{ $old }“ на „{ $new }“
e4-rename-keys = Интервал включва или изключва · Enter преименува (Do Refactor) · Esc отменя

e4-clip-copied-one = Копирано { $name }: поставянето в папка го копира
e4-clip-cut-one = Изрязано { $name }: поставянето в папка го премества
e4-clip-copied-many =
    { $n ->
        [one] Копиран { $n } елемент: поставянето в папка го копира
       *[other] Копирани { $n } елемента: поставянето в папка ги копира
    }
e4-clip-cut-many =
    { $n ->
        [one] Изрязан { $n } елемент: поставянето в папка го премества
       *[other] Изрязани { $n } елемента: поставянето в папка ги премества
    }
e4-clip-pasted-copy =
    { $n ->
        [one] Копиран { $n } елемент в { $folder }
       *[other] Копирани { $n } елемента в { $folder }
    }
e4-clip-pasted-move =
    { $n ->
        [one] Преместен { $n } елемент в { $folder }
       *[other] Преместени { $n } елемента в { $folder }
    }
e4-rename-file-usages =
    { $n ->
        [one] { $n } употреба, { $reason }
       *[other] { $n } употреби, { $reason }
    }
e4-rename-summary = Преименуват се { $usages } употреби в кода в { $files } файла; включени са { $chosen } от { $texts } срещания в коментари, низове и текстови файлове
e4-rename-summary-outside = Преименуват се { $usages } употреби в кода в { $files } файла; включени са { $chosen } от { $texts } срещания в коментари, низове и текстови файлове; включени са { $outside } от { $outsidetotal } файла извън собствения код на проекта
e4-searching-usages = Търсене на употребите на { $symbol }… { $seconds } s
e4-find-window = Търсене
e4-usages-of = Употреби на { $symbol } ({ $count })
e4-window-minimize = Минимизиране
e4-window-maximize = Максимизиране
e4-window-restore = Възстановяване
e4-window-close = Затваряне
e4-settings-not-saved = Настройките не са записани: { $why }
e4-compare-branch = Сравняване с клон
e4-rolled-back = Върнато: { $what }
e4-copied-head = Копиран е текстът от HEAD: { $what }
e4-not-in-repo = Файлът не е в Git хранилище
e4-no-committed = Файлът няма записана в Git версия
e4-committed-one = Записана е 1 промяна в { $name } като { $commit }
e4-no-changes = Няма промени в този файл
e4-no-change-after = Няма промяна след курсора
e4-no-change-before = Няма промяна преди курсора
e4-open-file-first = Първо отворете файл
e4-path-not-in-repo = { $path } не е в Git хранилище
e4-not-tracked = { $path } не се следи от Git
e4-no-branches = Няма клонове за сравнение
e4-bar-rollback = ↶ Връщане
e4-bar-diff = Разлики
e4-bar-copy = Копиране
e4-bar-of = { $index } от { $total }
e4-bar-commit = Commit
e4-device-started = { $who } стартира { $name }
e4-device-cannot-show = { $title } не може да се покаже: { $why }
e4-device-reconnecting = Повторно свързване
e4-device-terminal = Терминал ({ $who })
e4-device-terminal-opened = { $who } отвори терминал
e4-goto-no-file = { $place } не може да се отвори: файлът не съществува.
e4-goto-looking =
    Търсене на { $kind ->
        [type] декларацията на типа
        [impl] имплементацията
       *[decl] декларацията
    }…
e4-goto-no-answer = Езиковият сървър не отговори: { $why }
e4-goto-library = Изходен код от библиотека { $archive }: само за четене, без проверка и не участва в компилацията
e4-goto-not-downloaded =
    { $kind ->
        [type] Декларацията на типа
        [impl] Имплементацията
       *[decl] Декларацията
    } е в библиотечния клас { $class }; изходният му код не е изтеглен (Download Sources в прозореца на инструментите за компилация)
e4-goto-none =
    Не е намерена { $kind ->
        [type] декларация на тип
        [impl] имплементация
       *[decl] декларация
    }, към която да се премине.
e4-no-notifications = Няма известия
e4-notifications = Известия
e4-editor-no-file = редакторът няма файл
e4-not-renamed = Не е преименувано: „{ $old }“ остава. За „{ $new }“ преименувайте отново.
e4-cloned = Клонирано: { $name }
e4-file-not-there = { $file } липсва
e4-search-everywhere = Търсене навсякъде
e4-settings-menu = Настройки
e4-more-actions = Още действия
