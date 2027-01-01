### Стаи за проекти: връзки, роли, хора, споделени терминали и сесии за отстраняване на грешки (SPEC-0323).
### needs native review

d2-join-ago-moments = преди по-малко от минута
d2-join-ago-minutes = преди { $n } мин
d2-join-ago-hours = преди { $n } ч
d2-join-ago-days = преди { $n } дни
d2-join-paired-host = Сдвоен хост
d2-join-row-host = Хост
d2-join-row-project = Проект
d2-join-row-room = Стая
d2-join-row-key = Ключ на хоста
d2-join-row-role = Роля
d2-join-row-link = Връзка
d2-join-row-pasted = Поставено
d2-join-done = Присъединихте се към стаята на { $folder } на { $host } като { $role }{ $less }
d2-join-joined = Присъединихте се
d2-join-no-settings = няма папка с настройки за отдалечени проекти
d2-join-cannot-open = Прозорецът не може да се отвори: { $why }
d2-join-title = Присъединяване към проект с връзка
d2-join-paste = Постави
d2-join-clear = Изчисти
d2-join-check-again = Нова проверка
d2-join-working = Работи се…
d2-join-join = Присъединяване
d2-join-cancel = Отказ

d2-room-asking = Питаме хоста за стаята…
d2-room-none = Още няма стая. В стая други работят по същите файлове едновременно с вас.
d2-room-name = Стая { $name }
d2-room-never-ends = не изтича
d2-room-ends-moments = изтича след по-малко от минута
d2-room-ends-minutes = изтича след { $n } мин
d2-room-ends-hours = изтича след { $n } ч
d2-room-ends-days = изтича след { $n } дни
d2-room-connected = Свързано
d2-room-reconnecting-line = Свързване отново — промените ви чакат и се изпращат, щом връзката се върне
d2-room-offline-line = Без връзка — промените ви чакат, докато се свържете отново
d2-room-you-in = Вие сте в стаята
d2-room-nobody = Тук няма никой друг
d2-room-and-more = и още { $n }
d2-room-with = С { $names }
d2-room-click-share = Щракнете, за да споделите
d2-room-widget = Стая · { $count }
d2-room-widget-title = Стая на проекта { $name }
d2-room-you = вие
d2-room-away = отсъства
d2-room-not-here = не е тук

d2-follow-following = Следвате { $name }. Пишете или преместете курсора, за да спрете.
d2-follow-stopped = Спряхте да следвате { $name }
d2-follow-left = { $name } напусна стаята; следването спря
d2-follow-unknown = в стаята няма участник { $name }
d2-follow-self = прозорец не може да следва себе си
d2-news-started = { $who } стартира { $name }
d2-news-finished = { $name } на { $who } приключи
d2-news-failed = { $name } на { $who } се провали
d2-avatar-away = Отсъства
d2-avatar-follows-you = Следва ви
d2-avatar-click-stop = Щракнете, за да спрете следването
d2-avatar-click-follow = Щракнете, за да следвате
d2-avatar-more = още { $n }

d2-comment-resolved = Разрешен
d2-comment-reply = Отговор
d2-comment-reopen = Отвори отново
d2-comment-resolve = Разреши
d2-comment-new-on-line = Нов коментар на ред { $line }
d2-comment-comment = Коментирай
d2-comment-reply-to = Отговор на { $name }
d2-comment-title = Коментари
d2-comment-close = Затвори
d2-comment-cannot = За коментари е нужна стая на проекта и роля коментатор или по-висока в нея
d2-comment-count =
    { $n ->
    [one] { $n } коментар
   *[other] { $n } коментара
    }
d2-comment-one-resolved = { $count } · разрешен
d2-comment-all-resolved = { $count } · всички разрешени
d2-comment-empty = Първо напишете коментар
d2-comment-too-long = Коментар е най-много 16384 байта
d2-comment-just-now = току-що
d2-comment-add = Добави коментар

d2-history-needs-room = Историята на стаята изисква стая на проекта (Файл › Споделяне на проекта…)
d2-history-outside = Извън стаята
d2-history-edited = Редактиране: { $what }
d2-history-created = Създаване: { $what }
d2-history-created-folder = Създадена папка: { $what }
d2-history-renamed = Преименуване: { $from } на { $to }
d2-history-deleted = Изтриване: { $what }
d2-history-changed-outside = Промяна извън стаята: { $what }
d2-history-version = Версия „{ $name }“
d2-history-and-more = { $shown } и още { $n }
d2-history-changes = { " " }({ $n } промени)
d2-history-marks = Версия „{ $name }“ отбелязва този момент. „Възстанови тази версия“ връща всеки променен след нея файл към вида му тук.
d2-history-same = { $file } е еднакъв преди и след
d2-history-empty = В тази стая още нищо не е променено
d2-history-loading = Зареждане…
d2-history-version-badge = Версия
d2-history-of = История на стаята на { $project }
d2-history-close = Затвори

d2-debug-of = { $adapter } на { $name }
d2-debug-stopped = { $name } спря да споделя сесия за отстраняване на грешки
d2-debug-stopped-this = { $name } спря да споделя тази сесия
d2-debug-watch-ended = гледането приключи: { $why }
d2-debug-no-thread = няма нишка за гледане: { $why }
d2-debug-refused = дебъгерът го отказа
d2-debug-watching = Гледане: { $title }
d2-debug-open-of = Отваряне на сесията за отстраняване на грешки на { $name }
d2-debug-open = Отвори
d2-debug-cannot-share = Споделянето не е възможно: { $why }
d2-debug-stop-own = Първо спрете своята сесия за отстраняване на грешки, после гледайте
d2-debug-cannot-watch = Гледането не е възможно: { $why }
d2-term-gone = { $name } вече не споделя терминал
d2-term-no-room = Този прозорец не е в стая; първо споделете проекта
d2-term-starting = Този терминал още се стартира
d2-term-not-shared = вече не се споделя
d2-term-ended = приключил
d2-term-reconnecting = Свързване отново
d2-term-tab = Терминал ({ $name })
d2-term-back-editor = Към редактора
d2-term-back-terminal = Към терминала
d2-term-yours-alone = Този терминал е само ваш; нов може да се сподели
d2-term-open-of = Отваряне на терминала на { $name }
d2-term-open = Отвори
d2-undo-undone =
    { $n ->
        [one] Отменено: { $name } ({ $n } файл)
       *[other] Отменено: { $name } ({ $n } файла)
    }

d2-undo-redone =
    { $n ->
        [one] Повторено: { $name } ({ $n } файл)
       *[other] Повторено: { $name } ({ $n } файла)
    }
d2-undo-cannot-undo = Не може да се отмени { $name }: { $why }
d2-undo-cannot-redo = Не може да се повтори { $name }: { $why }
