### Съдържанието на страниците с настройки (SPEC-0105). Рамката е в settings.ftl.
### needs native review

settings-miss = Няма настройка, която отговаря на „{ $query }“
settings-miss-actions = Търсене на „{ $query }“ в действията
settings-miss-similar = Подобни думи:

settings-tabs-top = Горе
settings-tabs-none = Няма
settings-tabs-scroll = Един ред с превъртане
settings-tabs-squeeze = Един ред, свити
settings-tabs-wrap = Няколко реда
settings-tabs-right = Вдясно
settings-tabs-left = Вляво
settings-tabs-close-none = Няма
settings-tabs-every = Всеки раздел
settings-tabs-active = Активен и посочен раздел
settings-tabs-close-unchanged = Затваряне на непроменените
settings-tabs-close-unused = Затваряне на неизползваните (първо се записват)
settings-tabs-recent = Последно отвореният
settings-tabs-to-left = Разделът отляво
settings-tabs-to-right = Разделът отдясно

## The page of the rights agents have in every project (SPEC-0388 behaviour 54)
settings-page-rights = Права и достъп
settings-page-appearance = Външен вид
settings-page-system-settings = Системни настройки
settings-page-notifications = Известия
settings-page-advanced-settings = Разширени настройки
settings-page-keymap = Клавишни комбинации
settings-page-general = Общи
settings-page-font = Шрифт
settings-page-editor-tabs = Раздели на редактора
settings-page-code-style = Стил на кода
settings-page-natural-languages = Естествени езици
settings-page-grammar-and-style = Граматика и стил
settings-page-inspections = Проверки
settings-page-plugins = Плъгини
settings-page-version-control = Контрол на версиите
settings-page-build-tools = Билд инструменти
settings-page-dev-containers = Dev контейнери
settings-page-trusted-locations = Доверени места
settings-page-languages-frameworks = Езици и фреймуърци
settings-page-terminal = Терминал
settings-page-ai-assistant = AI асистент
settings-group-appearance-behavior = Вид и поведение
settings-group-editor = Редактор
settings-group-build-execution-deployment = Изграждане и внедряване
settings-group-tools = Инструменти

settings-scope-all = IDE · settings.toml, еднакво за всички проекти
settings-scope-keymap = IDE · keymaps/FerrisIDEA.toml
settings-scope-plugins = IDE · папка plugins
settings-scope-trusted = IDE · trusted-projects.toml
settings-scope-dev-containers = IDE · devcontainer-hardening.json (по проекти) и devcontainer-features.json, никога в проекта
settings-scope-grammar = IDE · обхватът е в settings.toml; правилата са в профила за проверки на проекта
settings-scope-inspections = Проект · .idea/inspectionProfiles/Project_Default.xml, споделя се с файловете на проекта
settings-scope-found = Прочетено от този проект и този компютър; тук нищо не се записва
settings-scope-code-style = IDE · settings.toml, еднакво за всички проекти; .editorconfig на проекта е с предимство

settings-part-on-save = При записване
settings-part-code-insight = Помощ за кода
settings-part-code-folding = Сгъване на код
settings-part-disabled-intentions = Изключени намерения
settings-part-indentation = Отстъп
settings-part-installed = Инсталирани
settings-part-install-plugin-from-disk = Инсталиране на плъгин от диска…
settings-part-chat = Чат
settings-part-open-ai-compatible-api = API, съвместим с OpenAI
settings-part-inline-completion = Довършване в реда
settings-part-agents = Агенти
settings-part-sessions-and-agents = Сесии и агенти
settings-part-automation = Автоматизация
settings-part-attachments = Прикачени елементи
settings-part-checked = Проверява се
settings-part-comments = Коментари
settings-part-documentation = Документация
settings-part-string-literals = Низови литерали

settings-page-of-project = проект
settings-page-of-project-name = Настройки на този проект
settings-page-modified = Променено

settings-macos-takes = { $keys } се използва от macOS ({ $what })
settings-macos-the-previous-input-source = предишния източник за въвеждане
settings-macos-the-next-input-source = следващия източник за въвеждане
settings-macos-spotlight = Spotlight
settings-macos-a-finder-search-window = прозорец за търсене на Finder
settings-macos-switching-applications = превключване между приложения
settings-macos-screenshots = снимки на екрана
settings-macos-mission-control = Mission Control
settings-macos-the-application-s-windows = прозорците на приложението
settings-macos-moving-between-spaces = преминаване между пространства
settings-is-on = { $name } вече е включено
settings-is-off = { $name } вече е изключено
settings-severity-changed = Тежестта на { $name } е променена
settings-rules-need-project = Правилата принадлежат на проект: първо отворете проект
settings-inspection-reset = За { $name } е върната стойността по подразбиране
settings-inspection-not-saved = Профилът за проверки не може да се запише: { $why }
settings-not-a-number = „{ $text }“ не е число
settings-set-back =
    { $n ->
        [one] { $n } настройка в „{ $page }“ е върната както при отварянето на настройките
       *[other] { $n } настройки в „{ $page }“ са върнати както при отварянето на настройките
    }
settings-shell-now = Новите терминали стартират { $shell }
settings-shell-system = Новите терминали стартират $SHELL

settings-field-apply = Прилагане
settings-field-revert = Отмяна
settings-field-not-applied = не е приложено
settings-models-none = { $note }; крайната точка не посочва модели
settings-models = { $note }; модели: { $models }
settings-models-more = { $note }; модели: { $models } и още { $more }
settings-models-failed = { $note }; няма списък с модели: { $why }
settings-sign-in-where = Входът е за Codex и Gemini CLI в „Чатът използва“
settings-not-installed = { $program } не е инсталирана; { $hint }
settings-completion-key-chat = Довършването в реда пита { $model } на { $endpoint } (ключ: този на чата).
settings-completion-key-own = Довършването в реда пита { $model } на { $endpoint } (ключ: записан за този хост).
settings-completion-key-checking = Довършването в реда пита { $model } на { $endpoint } (ключ: проверява се ключодържателят…).
settings-completion-key-none = Довършването в реда пита { $model } на { $endpoint } (без ключ: достатъчно за локален сървър).
settings-completion-as-chat = Довършването в реда използва модела и крайната точка на чата; посочете собствен модел или крайна точка, за да използвате други.
settings-completion-chat-model = модела на чата
settings-completion-chat-endpoint = крайната точка на чата
settings-request-chat = Чат
settings-request-fim = Попълване в средата
settings-request-hint = „Попълване в средата“ изпраща кода преди и след курсора към /completions
settings-ai-billing = Използването на API се таксува от доставчика, отделно от абонамента за чат.
settings-tab-accepts = Tab приема

settings-dict-used = { $name } се използва за правописни грешки
settings-dict-built-in-used = { $name } е вграден и се използва за правописни грешки
settings-dict-downloading = { $name } се изтегля от проекта LibreOffice ({ $size } KB)…
settings-dict-downloaded = { $name } е изтеглен, проверен и се използва за правописни грешки
settings-dict-failed = Не е изтеглен: { $why }
settings-dict-nothing-to-remove = { $name } е вграден; няма какво да се премахне
settings-dict-copy-removed = Изтегленото копие на { $name } е премахнато; вграденото остава
settings-dict-removed = { $name } е премахнат
settings-dict-download-first = Първо натиснете Enter, за да изтеглите { $name }
settings-dict-all-used = За правописни грешки се използват: { $names }
settings-dict-state-loading = изтегля се…
settings-dict-state-built-in-used = вграден, използва се
settings-dict-state-used = използва се
settings-dict-state-downloaded = изтеглен
settings-dict-state-built-in = вграден
settings-dict-head = Граматика в коментари, Markdown и текст: повторени думи и a/an. Правописни грешки с английски списъци от думи; английски (САЩ) и английски (Обединено кралство) са вградени:
settings-dict-help = Enter използва само избрания речник и първо го изтегля, ако не е вграден; интервалът го добавя към използваните или го маха; Delete премахва изтеглен речник. Вградените са от SCOWL; останалите са речници на Hunspell от проекта LibreOffice, проверени по размер и SHA-256, и се пазят в { $folder }.
settings-folder = папката с настройки
settings-grammar-head = Къде се проверяват граматиката и правописът: в съобщенията на къмитите, после за всеки тип файл в коментарите, документацията и низовите литерали; правилата за писане по-долу са от профила за проверки на проекта.
settings-grammar-help = Интервал или Enter превключва избрания превключвател; стрелките наляво и надясно избират колона на типа файл; отворените редактори се променят веднага

settings-level-error = Грешка
settings-level-warning = Предупреждение
settings-level-weak = Слабо предупреждение
settings-level-weak-short = Слабо
settings-level-fix-only = Само поправка, без открояване
settings-level-fix-only-short = Поправка
settings-level = Тежест:
settings-on = вкл.
settings-off = изкл.
settings-reset-one = По подразбиране
settings-inspections-profile = Профил: Project Default · записан в проекта (.idea/inspectionProfiles)
settings-inspections-help = Интервал: вкл./изкл. · Enter: тежест · Delete: по подразбиране · Page Up/Down: превърта описанието · писането филтрира

settings-found-no-project = Няма проект
settings-found-no-jdk = няма намерени (JAVA_HOME, /Library/Java, SDKMAN, PATH)
settings-found-no-javac = { $jdk } (без javac)
settings-found-chosen = Избрано: { $why }
settings-found-tools = Билд инструменти
settings-found-wrapper = { $tool }: ./{ $wrapper } на проекта
settings-found-path = { $tool }: от PATH
settings-found-missing = { $tool }: не е инсталиран
settings-found-used = { $line } (използва се от този проект)
settings-found-built-in = { $language }: вграден (Ferris IDEA)
settings-found-no-server = { $language }: липсва — { $hint }
settings-found-unknown-server = няма известен сървър

settings-tabs-help = Enter или интервал превключва, стрелките наляво и надясно променят стойността; всички групи се променят веднага
settings-arrows-always = винаги
settings-arrows-hover = при посочване
settings-editor-help = Enter или интервал превключва избраната опция; при изключено намерение го включва отново
settings-font-preview = Преглед
settings-font-help = Стрелките наляво/надясно или −/+ променят избраната стойност, Enter в поле я прилага; редакторите се променят веднага
settings-update-merge = Сливане
settings-update-rebase = Rebase
settings-update-hint = Enter превключва
settings-shell-help = Празно: { $shell }. Enter или излизането от полето записва, Esc възстановява; използва се от новите терминали.

settings-area-page = Страница
settings-area-pages = Страници
settings-area-focus = Фокус
settings-change = { $label }: сега { $new } (беше { $old })
settings-change-more = { $change } и още { $n }
settings-reset-ask =
    { $n ->
        [one] Да се върне ли { $n } настройка в „{ $page }“ по подразбиране?
       *[other] Да се върнат ли { $n } настройки в „{ $page }“ по подразбиране?
    }
settings-reset-done =
    { $n ->
        [one] { $n } настройка в „{ $page }“ е върната по подразбиране
       *[other] { $n } настройки в „{ $page }“ са върнати по подразбиране
    }
settings-saved-in = { $change }, записано в { $file }
settings-not-saved = Настройките не са записани: { $why }
settings-undone = Отменено: { $change }

settings-named-dark-theme = Тема при тъмна система
settings-named-light-theme = Тема при светла система
settings-named-focus-line = Областта с фокус в лентата на състоянието
settings-named-success-notes = Съобщения за успех в лентата на състоянието
settings-named-zoom = Мащаб на интерфейса
settings-named-dictionary = Речник за правопис
settings-named-plan-mode = С плана Claude Code работи
settings-named-plan-sessions = Едновременни сесии на Claude с плана
settings-named-claude-program = Програма на Claude Code
settings-named-an-api = API
settings-named-empty = празно
settings-named-indent-tabs = табулации, ширина { $n }
settings-named-indent-spaces =
    { $n ->
        [one] { $n } интервал
       *[other] { $n } интервала
    }
settings-named-grammar = Граматика в { $kind }, { $what }
settings-named-intention = Намерение „{ $name }“

settings-agents-off = Функциите с AI са изключени.
settings-agents-no-folder = не е известна папка с настройки, затова не е настроен агент
settings-budget-spent = изразходвани { $spent } от { $cap }
settings-budget-no-cap = изразходвани { $spent }, без ограничение
settings-budget-unpriced =
    { $n ->
        [one] { $spent }, плюс { $n } отговор без съобщена цена
       *[other] { $spent }, плюс { $n } отговора без съобщена цена
    }
settings-budget-holds = { $spent }; бюджетът се смята за изчерпан, докато конфигурацията не бъде прочетена веднъж без бюджет
settings-budget-all = Всички агенти
settings-budget-each = Всеки водещ агент
settings-budget-each-unused = по { $cap }; още никой водещ агент не е стартирал агент
settings-budget-refusal = Последен отказ
settings-budget-refused = { $when }, { $what } на { $agent }: { $why }
settings-limit-rate = Ограничение на честотата
settings-limit-rate-each = { $n } промени в минута за всеки MCP клиент
settings-limit-calls = { $n } извиквания на инструменти
settings-limit-files = { $n } файла
settings-limit-seconds = { $n } s време на работа
settings-limit-session = Всяка сесия
settings-limit-share = изразходвани { $spent } от дял { $share } на `{ $caller }`
settings-limit-used = { $calls } извиквания на инструменти, { $files } файла, { $seconds } s

settings-uses-claude-plan = Claude — Вашият абонамент
settings-uses-codex = ChatGPT — Вашият абонамент (Codex)
settings-uses-gemini = Gemini — Вашият профил в Google
settings-uses-nothing = Не е настроено
settings-uses-api-open = API, съвместим с OpenAI…
settings-uses-same = Като чата
settings-uses-other = Друга крайна точка…
settings-uses-program = Довършването в реда използва програмата на чата
settings-uses-chat-api = Използва се API на чата: „Като чата“
settings-uses-switch-first = Първо превключете Claude към Вашия план
settings-uses-switch-where = Първо превключете Claude към Вашия план: Claude › Свързване чрез, по-долу.
settings-uses-switch-link = Claude › Свързване чрез
settings-service-local = Локално (Ollama)
settings-service-other = Друг URL
settings-service-filled = { $name }: крайна точка { $url }; въведете модела и API ключа, после „Прилагане“ или Enter
settings-service-enter = Друг URL: въведете крайната точка, после „Прилагане“ или Enter
settings-login-checking = Входът се проверява…
settings-login-in = Влезли сте.
settings-login-out = Не сте влезли.
settings-login-unknown = Входът ще се покаже при първия въпрос.
settings-login-missing = { $program } не е инсталирана: { $hint }
settings-uses-fields-unused = Чатът не използва крайната точка, модела и API ключа.

settings-claude-checking = Claude Code се проверява…
settings-claude-unchecked-line = Още не е проверено.
settings-claude-unchecked = Още не е проверено
settings-claude-agent-name = Claude Agent
settings-claude-install = Начините на Anthropic за инсталиране на Claude Code ({ $page }). „Отваряне в терминал“ въвежда командата в нов раздел на терминала; прочетете я и натиснете Return, за да я изпълните.

settings-quit-help-key = ⌘Q и менюто питат и когато няма незаписани промени; агентите и скриптовете не се питат
settings-quit-help = менюто пита и когато няма незаписани промени; агентите и скриптовете не се питат
settings-reopen-help = изключено: Ferris IDEA пита за папка, когато се стартира без такава
settings-save-help = записва променените файлове на прозореца като „Запазване на всичко“; изключено по подразбиране
settings-value-not-saved = Не е записано: { $why }
settings-system-note = Проектът винаги се отваря в собствен прозорец; прозорецът на отворен проект излиза отпред.
settings-option-help = Enter или интервал превключва избраната опция
settings-notes-help = Грешките винаги се пазят, независимо от тази настройка. Лентата на състоянието показва всяка бележка.
settings-advanced-search = Търсене в разширените настройки
settings-advanced-modified-only = Показване само на променените
settings-advanced-none = Няма разширена настройка, която да отговаря на търсенето.
settings-advanced-key = { $key } · по подразбиране { $value }
settings-advanced-key-modified = { $key } · по подразбиране { $value } · променено
settings-advanced-empty = (празно)
settings-advanced-help = Enter или интервал превключва, стрелките наляво и надясно променят число, Enter върху текст го поставя в полето (там Enter записва). Delete връща избраната настройка по подразбиране.

settings-outside-more = { $keys } и още { $n }
settings-outside-taken = Прието от settings.toml: { $keys }
