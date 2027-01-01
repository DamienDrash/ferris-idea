### Отдалечени проекти и хостове: прозорецът „Отдалечен хост“, връзката, файловете, портовете и изпълненията на хоста (SPEC-0121, SPEC-0253, SPEC-0282).
### needs native review

remote-reconnecting = Повторно свързване
remote-widget-reconnecting = { $host } · Повторно свързване (опит { $n })
remote-widget-disconnected = { $host } · Прекъсната връзка
remote-widget-closed = { $host } · Затворена
remote-widget-removed = { $host } · Премахнати сте от стаята
remote-widget-pending = чака запис
remote-tip-pending = Един запис чака връзката и ще бъде изпълнен, когато тя се върне
remote-tip-round = Свързан с { $host }, време за отговор { $ms } ms
remote-tip-connected = Свързан с { $host }
remote-tip-reconnecting = Повторно свързване с { $host }: опит { $n } след { $next } s, хостът пази сесията още { $left }
remote-tip-disconnected = Връзката с { $host } е прекъсната: { $why }
remote-tip-closed = { $host }: затворена
remote-tip-edits =
    { $n ->
        [one] 1 редакция чака хоста
       *[other] { $n } редакции чакат хоста
    }
remote-menu-reconnect = Повторно свързване
remote-menu-disconnect = Прекъсване
remote-menu-log = Показване на журнала на връзката
remote-menu-backend = Информация за backend
remote-menu-ports = Портове…
remote-reconnecting-to = Повторно свързване с { $host }…
remote-disconnected = Връзката с { $host } е прекъсната; можете да пишете, „Повторно свързване“ я възстановява
remote-log-empty = още нищо
remote-log-title = Журнал на връзката — { $host }
remote-backend-title = Backend — { $host }
remote-workspace = Работно пространство: { $name }
remote-workspaces = Други работни пространства, които можете да отворите: { $names }

remote-no-clipboard = Изрязване, копиране и поставяне на файлове още няма в проект на друг компютър; използвайте „Преименуване“
remote-save-first = първо запазете { $name }; текстът му се държи от backend
remote-opening-project = Отваряне на { $folder } на { $host }: свързване, проверка на backend, стартиране, отваряне на сесията… Escape спира
remote-opened-project = { $folder } на { $host } е отворен като отдалечен проект
remote-pairing = Сдвояване с { $address }…
remote-opening-stopped = Отварянето е спряно; стартираното на хоста е прекратено
remote-opening-file = Отваряне на { $file } на { $host }…
remote-open-failed = { $file } на { $host } не може да се отвори: { $why }
remote-list-failed = Папка не може да се покаже: { $why }
remote-edits-refused = { $file }: хостът не приема редакциите ви. Написаното е само в този прозорец; копирайте го, за да го запазите
remote-save-not-open = { $file } не можа да се запише: backend на { $host } не го е отворил; промените са само в този редактор
remote-saving = Записване на { $file } на { $host }…
remote-no-history = Не е в локалната история: { $why }
remote-saved = Записано на хоста
remote-save-failed = { $file } не можа да се запише на { $host }: { $why }
remote-unsaved-host = Някои файлове не можаха да се запишат на хоста: { $files }
remote-unsaved = Някои файлове не можаха да се запишат: { $files }
remote-restore-changed = { $file }: междувременно е променен на хоста; записването първо ще попита
remote-restored =
    { $n ->
        [one] Възстановен е { $n } файл
       *[other] Възстановени са { $n } файла
    }
remote-restored-notes = Възстановено; { $notes }
remote-enter-name = Въведете име
remote-enter-new-name = Въведете ново име без /
remote-not-in-project = не е в проекта
remote-no-project = няма отдалечен проект
remote-root-rename = Самата папка на проекта не може да се преименува
remote-created = { $file } е създаден на { $host }
remote-renamed = { $from } е преименуван на { $to } на { $host }
remote-doc-not-open = { $file } още не е отворен на { $host }

remote-run-unavailable = Този backend не може да изпълнява: { $why }
remote-run-configs-failed = Конфигурации за изпълнение: { $why }
remote-run-starting = Стартиране на { $name } на { $host }…
remote-run-not-started = Не е стартирано на { $host }: { $why }
remote-run-not-watched = Изпълнението не може да се следи: { $why }
remote-debugging = Дебъгване на { $host }…
remote-debug-failed = Не може да се дебъгва на { $host }: { $why }
remote-debug-kind = Не може да се дебъгва на хоста: непознат вид програма
remote-processes-failed = Няма процеси от { $host }: { $why }
remote-run-item = Изпълнение на „{ $name }“ на { $host }
remote-debug-item = Дебъгване на „{ $name }“ на { $host }
remote-attach-no-folder = хостът не посочи папка на проекта
remote-attach-kind = към този вид програма не може да се закачи
remote-attach-target = хостът не посочи цел за закачане
remote-attach-failed = не може да се закачи: { $why }

remote-port-debug = Порт { $port } на { $host } е порт за дебъгване: дебъгерът го достига през сесията
remote-port-listening = Порт { $port } на { $host } слуша
remote-port-listening-of = Порт { $port } на { $host } слуша ({ $program })
remote-port-ignore = Пренебрегване
remote-port-debug-not = Порт { $port } е порт за дебъгване: дебъгерът го достига през сесията, той не се пренасочва
remote-port-forwarding = Пренасочване на порт { $port } от { $host }…
remote-port-reconnecting = повторно свързване с { $host }
remote-port-done = Порт { $port } от { $host } е пренасочен към { $local }
remote-port-failed = Порт { $port } не е пренасочен: { $why }
remote-ports-remote-only = Портове се показват за отдалечен проект
remote-ports-failed = Портовете не могат да се покажат: { $why }
remote-port-row = Порт { $port } → { $local } (пренасочен)
remote-ports-title = Портове — { $host }
remote-forward-stopped = Пренасочването е спряно
remote-forward-none = Няма такова пренасочване

remote-not-yet = Още не е налично за отдалечен проект
remote-symbol-renaming = Преименуване на { $name } на { $host }…
remote-symbol-renamed =
    { $n ->
        [one] { $from } е преименуван на { $to } в 1 файл на { $host }
       *[other] { $from } е преименуван на { $to } в { $n } файла на { $host }
    }
remote-symbol-nothing = Тук няма какво да се преименува.
remote-symbol-failed = Преименуването е неуспешно: { $why }
remote-action-done = { $name }: готово.
remote-action-failed = Неуспешно „{ $name }“: { $why }

remote-title = Отдалечен хост
remote-title-development = Отдалечена разработка
remote-field-alias = Псевдоним
remote-field-host = Име на хоста
remote-field-port = Порт
remote-field-user = Потребител
remote-field-identity = Файл с ключ
remote-hint-alias = име за свързване, напр. test-vm
remote-hint-host = име или адрес, напр. 192.168.64.5
remote-hint-port = по избор, 22
remote-hint-user = по избор, вашето потребителско име
remote-hint-identity = по избор, напр. ~/.ssh/id_ed25519 (иначе вашите ключове и агент)
remote-port-range = Порт: число от 1 до 65535
remote-add = Добавяне
remote-add-help = Добавяне на хост в списъка на Ferris IDEA · Tab следващо поле · Enter добавя · Escape отказва
remote-row-recent = Скорошен: { $host }  { $folder }
remote-row-open = Отваряне на { $folder } като отдалечен проект
remote-new-file = Нов файл в { $folder }: въведете име, Enter създава, Escape отказва
remote-new-folder = Нова папка в { $folder }: въведете име, Enter създава, Escape отказва
remote-rename = Преименуване на { $name }: въведете новото име или път, Enter преименува, Escape отказва
remote-from-config = { $name } идва от ~/.ssh/config, който Ferris IDEA никога не променя; редактирайте файла сами
remote-open-elsewhere = Контейнери, WSL и сдвоени хостове се отварят от „Отдалечена разработка“
remote-is-file = { $name } е файл: изберете папка, която да се отвори като отдалечен проект
remote-hint-path = Път на хоста (абсолютен, ~ или относителен), Enter отива там
remote-hint-connect = Псевдоним на хост или user@host[:port], Enter свързва
remote-help-chooser = Отидете в папката на проекта, после Enter на реда за отваряне · Escape връща назад
remote-help-project = Отидете в папката на проекта, после Enter на реда за отваряне · Escape спира отварянето
remote-help-recent = Скорошни отдалечени проекти, хостовете на Ferris IDEA и ~/.ssh/config · Enter отваря или свързва
remote-help-backend = Enter отваря · ⌘N файл · ⇧⌘N папка · ⇧F6 преименуване · ⌘⌫ изтриване · ?текст @символ ! проблеми > изпълнение
remote-help-files = Enter отваря · ⌥↑ нагоре · F5 чете отново · ⌘N файл · ⇧⌘N папка · ⇧F6 преименуване · ⌘⌫ изтриване
remote-help-hosts = Хостовете на Ferris IDEA и ~/.ssh/config · Enter свързва с вашите SSH ключове и агент · ⌘⌫ премахва един от тези на Ferris IDEA
remote-jump = Отиване до: { $text }
remote-no-hosts = Още няма хостове: „Добавяне на хост…“ или въведете user@host в полето
remote-empty-folder = Тази папка е празна
remote-not-connected = няма връзка
remote-add-host = Добавяне на хост…
remote-remove-host = Премахване на хост
remote-terminal = SSH терминал
remote-hosts = Хостове
remote-button-file = Нов файл
remote-button-folder = Нова папка
remote-backend-runs = Backend: { $name } в { $folder }
remote-backend-start = Стартиране на backend
remote-path = Път
remote-host = Хост
remote-type-folder = Въведете папката след хоста: { $host } /path/to/project
remote-move-into-itself = { $name } не може да се премести в себе си

remote-no-problems = Още не е проверен файл от хоста: отворете някой от папката на backend
remote-host-added = { $name } е добавен към хостовете на Ferris IDEA
remote-host-removed = { $name } е премахнат от хостовете на Ferris IDEA
remote-connecting = Свързване с { $host }…
remote-connected = Свързан с { $host }
remote-cannot-open = { $file } не може да се отвори
remote-opened = { $file } е отворен
remote-backend-starting = Стартиране на backend на Ferris IDEA в { $folder }…
remote-backend-found = Backend { $name } (намерен на хоста) работи в { $folder } с { $tools } инструмента
remote-backend-uploaded = Backend { $name } (качен) работи в { $folder } с { $tools } инструмента
remote-searching = Търсене на { $text }…
remote-finding = Намиране на { $text }…
remote-backend-busy = backend е зает
remote-did-create = { $file } е създаден
remote-did-rename = Преименуван на { $file }
remote-did-delete = { $file } е изтрит
remote-did-rename-open = Преименуван на { $to }; отвореното копие още принадлежи на { $from }
remote-upload-only-project = Качват се само файлове от този проект
remote-moved = { $from } е преместен в { $to }
remote-did-upload =
    { $n ->
        [one] Качено { $target }: 1 файл
       *[other] Качено { $target }: { $n } файла
    }
remote-did-download =
    { $n ->
        [one] Изтеглено { $target }: 1 файл
       *[other] Изтеглено { $target }: { $n } файла
    }
remote-did-folders =
    { $n ->
        [one] 1 папка
       *[other] { $n } папки
    }
remote-did-links =
    { $n ->
        [one] { $n } връзка е пропусната
       *[other] { $n } връзки са пропуснати
    }
remote-problems =
    { $n ->
        [one] { $n } проблем на хоста в { $file } (! го показва)
       *[other] { $n } проблема на хоста в { $file } (! ги показва)
    }
remote-check-failed = Проверка на { $file } на хоста: { $why }
remote-no-configs = Проектът на хоста няма конфигурации за изпълнение (.ferris-idea/run.toml)
remote-running = { $name } се изпълнява на { $host }
remote-uploading = Качване в { $file }…
remote-uploaded = Качено в { $file }
remote-upload-changed = { $file } е променен на хоста, откакто е отворен: нищо не е изпратено
remote-upload-failed = Качването е неуспешно: { $why }
remote-connect-first = Първо се свържете с хост в прозореца „Отдалечен хост“
remote-side-yours = Вашето копие
remote-side-host = На хоста
remote-conflict-kept = Нищо не е изпратено до { $file }: копието ви пази редакциите си, а хостът — своята версия. Ново записване ще попита отново
remote-conflict-title = { $name }: вашето копие и { $file }
remote-conflict-compared = Нищо не е изпратено до { $file }. Запишете отново, за да слеете или презапишете
remote-conflict-merging = Копието ви се слива с { $file }: „Прилагане“ качва резултата, затварянето не изпраща нищо
