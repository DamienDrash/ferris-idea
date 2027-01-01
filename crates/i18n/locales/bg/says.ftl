### Какво казва прозорецът в лентата на състоянието след действие и списъците с действия при курсора.
### needs native review

says-explain-needs-file = За „Обясняване на кода“ е нужен отворен файл
says-copied = Копирано: { $value }
says-paste-empty = Още нищо не е копирано
says-paste-title = Поставяне от историята
says-empty-folder = (празна папка)

says-index-loading = Изтеглят се имената на пакетите от индекса (веднъж седмично)…
says-index-not-searched = Индексът на пакетите не може да се претърси: { $why }
says-index-unknown = { $name } го няма в индекса на пакетите
says-index-not-loaded = { $name } не може да се зареди: { $why }

says-no-eslint = В този проект няма ESLint: добавете eslint и конфигурация (eslint.config.js) към пакета
says-no-prettier = В този проект няма Prettier: добавете prettier към devDependencies на пакета
says-eslint-fixing = Поправят се проблемите от ESLint…
says-prettier-formatting = Форматира се с Prettier…
says-file-changed-meanwhile = Файлът междувременно е променен; нищо не е приложено
says-eslint-nothing = Няма поправими проблеми от ESLint
says-eslint-fixed = Проблемите от ESLint са поправени
says-prettier-formatted = Преформатирано с Prettier

says-formatting = Преформатира се…
says-already-formatted = Вече е форматирано
says-format-text-changed = Текстът е променен по време на преформатирането; форматирането не е приложено.
says-formatted =
    { $n ->
        [one] Преформатирано: 1 промяна
       *[other] Преформатирано: { $n } промени
    }
says-format-file-closed = Файлът е затворен.
says-format-failed = Преформатирането е неуспешно: { $why }
says-own-format-whole-files = Форматиращият инструмент на Ferris IDEA за { $language } форматира само цели файлове, не избран текст: преформатирайте без избран текст
says-own-format-failed = Преформатирането е неуспешно: форматиращият инструмент на Ferris IDEA за { $language } не е променил нищо: { $why }
says-own-formatted = Преформатирано с форматиращия инструмент на Ferris IDEA за { $language }.

says-imports-languages = „Оптимизиране на импортите“ работи във файлове на Java, Kotlin, Python, JavaScript, TypeScript, Vue, Svelte и Rust
says-imports-already = Импортите вече са оптимизирани
says-imports-sorted = Импортите са подредени
says-imports-removed =
    { $n ->
        [one] Премахнат е 1 импорт
       *[other] Премахнати са { $n } импорта
    }

says-run-not-in-workspace = Могат да се изпълняват само файлове от работното пространство
says-run-nothing = В този файл няма нищо за изпълнение
says-run-needs-build-file = Тези тестове се изпълняват чрез Maven или Gradle: отворете проекта с неговия файл за изграждане
says-run-config = Изпълнение на „{ $name }“
says-debug-config = Дебъгване на „{ $name }“

says-generate-title = Генериране
says-generate-in = Генериране в { $class }
says-generate-no-methods = В тази структура няма методи за генериране
says-generate-languages = „Генериране“ работи в класове на Java и Kotlin и в структури на Rust
says-generate-needs-class = За да генерирате код, поставете курсора в клас
says-generated = Генерирано: { $what }

says-spring-no-model = Още няма модел на Spring bean обектите
says-spring-nothing = Тук няма нито bean, нито свойство
says-spring-candidates = { $n } възможности: { $places }

says-schema-read = Схемата е прочетена отново; SQL редакторите вече я използват
says-choose-connection = Изберете връзка в инструменталния прозорец „База данни“
says-http-environment = HTTP среда: { $name }
says-http-no-environment = Няма HTTP среда

says-no-merge-conflicts = Няма конфликти при сливане
says-conflict-resolved = { $file }: конфликтите са решени
says-history-none = За този файл още няма локална история.
says-history-remote-folder = Локалната история на папка още не е достъпна за проект на друг компютър
says-history-not-in-project = Тази папка не е в проекта
says-history-no-deleted = В локалната история на { $name } няма изтрити файлове
says-history-restored = Възстановен: { $path }
says-history-reverted = Върнато към избраната ревизия.
says-patch-empty = Няма разлики за кръпка
says-patch-copied = Кръпката е копирана в клипборда
says-not-saved-focus = Не е запазен при напускане на прозореца: { $file }
says-not-saved-focus-more = Не са запазени при напускане на прозореца: { $file } и още { $n }
says-database-file = { $name } е база данни: Enter или двойно щракване я добавя като източник на данни
says-not-opened = { $path } не е отворен: { $why }
says-cannot-open = { $path } не може да се отвори: { $why }
says-tab-not-saved = { $path } не можа да се запази и остава отворен

says-copyright-no-profile = Няма профил за авторски права: добавете .ferris-idea/copyright.txt или .idea/copyright/
says-copyright-current = Бележката за авторски права е актуална
says-copyright-updated = Бележката за авторски права е обновена
says-copyright-files = Бележка за авторски права: обновени файлове { $updated }, вече актуални { $current }
says-copyright-files-failed = Бележка за авторски права: обновени файлове { $updated }, вече актуални { $current }; незаписани: { $failed }

says-occurrences-replaced =
    { $n ->
        [one] Заменено е 1 срещане
       *[other] Заменени са { $n } срещания
    }
says-replace-remote = „Замяна във файлове“ още не е достъпна за отдалечен проект
says-replace-closed = { $file } (междувременно затворен)
says-replace-changed = { $file } (междувременно променен)
says-replace-not-written = { $file } (не можа да се запише: { $why })
says-replace-gone = Нищо не е заменено: срещането вече го няма, файлът е променен след търсенето
says-replaced-one-file =
    { $n ->
        [one] Заменено е 1 срещане в 1 файл
       *[other] Заменени са { $n } срещания в 1 файл
    }
says-replaced-files =
    { $n ->
        [one] Заменено е 1 срещане в { $files } файла
       *[other] Заменени са { $n } срещания в { $files } файла
    }
says-replace-not-changed = непроменени: { $files }
says-calls-building = Изгражда се йерархията на извикванията…
says-calls-no-function = Няма функция при курсора.
says-calls-failed = Йерархията на извикванията е неуспешна: { $why }

says-settings-not-saved = Настройките не са записани: { $why }
says-theme-not-saved = Темата не е запазена: { $why }
says-keymap-not-saved = Клавишните комбинации не са запазени: { $why }
says-claude-not-installed = Claude Code не е инсталиран; { $hint }
says-claude-no-link = Claude Code няма да вижда Ferris IDEA: { $why }
says-claude-no-folder = не е известна папка с настройки за файловете на сесията
says-open-folder = Отваряне
says-about-version = Версия { $version }
says-about-platform = { $arch } на { $os }

says-keys-on = Диагностиката на клавиатурата е включена: натискайте клавишите; редовете се записват в { $path }
says-keys-on-no-log = Диагностиката на клавиатурата е включена (няма папка за журнали: HOME не е зададена)
says-keys-off = Диагностиката на клавиатурата е изключена
says-keys-not-written = Диагностика на клавиатурата: { $path } не може да се запише: { $why }
says-keys-title = Диагностика на клавиатурата · { $layout } · за спиране изпълнете „Диагностика на клавиатурата“ отново
says-keys-empty = Натиснете клавишите за проверка; всеки получава ред.

says-fix-selected-interpreter = избрания интерпретатор
says-fix-install = pip install { $packages } в { $into }
says-fix-learn = Запазва думата в речника на проекта
says-fix-ignore = Повече не се съобщава в този проект ({ $file })
says-fix-disable = Изключва правилото в профила за проверки на проекта
says-fix-imports = Изпълнява „Оптимизиране на импортите“ за файла
says-fix-options = Натиснете → за опциите
says-fix-host-file =
    { $n ->
        [one] { $file } (1 редакция)
       *[other] { $file } ({ $n } редакции)
    }
says-fix-host = Промени на хоста: { $files }
says-refactoring-file-closed = { $title }: файлът вече не е отворен.
says-refactoring-done = { $title }: готово.
says-refactoring-failed = { $title } – неуспешно: { $why }
says-rebase-from-log = Интерактивен rebase: започнете от къмит в журнала на Git (⌥I)
says-rebase-no-upstream = клонът няма upstream; започнете от къмит в журнала на Git (⌥I)
says-rebase-nothing = Интерактивен rebase: няма къмити след основата
says-rebase-failed = Интерактивен rebase: { $why }
