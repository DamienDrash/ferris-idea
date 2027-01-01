### Buttons of a row in Settings that give or take rights (SPEC-0126 behaviours 3 and 4, SPEC-0278 behaviour 8).
### needs native review

rights-use = Използване
rights-leave = Спиране на използването
rights-enable = Включване
rights-disable = Изключване
rights-grant = Даване на права
rights-withdraw = Отнемане на правата
rights-revoke-network = Отмяна на мрежовия достъп
rights-remove = Премахване
rights-keep = Запазване

# The question of a plugin's row, on the note line.
rights-remove-plugin = Да се премахне ли { $plugin } заедно с правата си? Натиснете отново Delete или „Премахване“; Esc го запазва

# "Approve with the keyboard" asks in its row (SPEC-0388 behaviours 48 and 51).
rights-approval-exposes = Излага на риск: две натискания на клавиш одобряват заявка на агент; задържан или погрешно натиснат клавиш може да я разреши
rights-keep-off = Оставяне изключено
rights-turn-on = Включване: { $choice }

# Buttons of the AI Assistant page (SPEC-0138 v12 behaviour 1a). $file is a path, $reason an error of the system.
rights-ai-sign-in = Вход…
rights-ai-sign-in-plan = Вход с вашия план…
rights-ai-sign-out = Изход
rights-ai-connect = Свързване…
rights-ai-install = Инсталиране на Claude Code…
rights-ai-update = Обновяване в терминала
rights-ai-check = Нова проверка
rights-ai-replace-token = Смяна на токена…
rights-ai-remove-token = Премахване на токена
rights-ai-details = Подробности
rights-ai-open-terminal = Отваряне в терминала
rights-ai-find-agents = Търсене на агенти на този компютър…
rights-ai-edit-config = Редактиране на настройките на агентите
rights-ai-create-config = Създаване на файла
rights-ai-config-missing = { $file } още не съществува. В него пише кои агенти може да се стартират и с какви права. „Създаване на файла“ записва файл, който не стартира нито един; Esc го оставя.
rights-ai-config-failed = { $file } не беше създаден: { $reason }
rights-ai-person-only = Само вие можете да натиснете този бутон, не и програма

# An option that lowers security asks in its row (SPEC-0388 behaviour 48). $setting is its label, $exposes one of these sentences.
rights-exposes-ai = Излага на риск: въпросите и приложеният код се изпращат до избраната услуга
rights-exposes-mcp-http = Излага на риск: всяка програма на този компютър, която може да прочете токена, може да извиква средата
rights-exposes-window = Излага на риск: агенти и скриптове с това право могат да правят в прозореца всичко, което можете и вие
rights-exposes-force-push = Излага на риск: къмити в отдалечен клон може да бъдат заменени с вашите
rights-exposes-classic-kex = Излага на риск: SSH връзките към Azure DevOps са без защита срещу бъдещи квантови компютри
rights-exposes-proxy-command = Излага на риск: за връзката се изпълнява програма, която Ferris IDEA не може да подчини на правилата си; всяка употреба се записва
rights-exposes-ptrace = Излага на риск: процесите в контейнера на този проект могат да се проследяват взаимно
rights-exposes-sudo = Излага на риск: програмите в контейнера на този проект могат да повишават правата си
rights-turn-on-now = Включване
rights-is-on = { $setting } е включено. { $exposes }

# The badge of a row that lowers security, why two of them are on by default, and the question before an address is taken (SPEC-0388 behaviours 47, 48 and 52). $exposes is one of the sentences, $address the address typed.
rights-lowers-security = Намалява сигурността
rights-why-force-push = Включено по подразбиране. Защо: иначе ваш собствен клон след rebase не може да бъде изпратен; ако междувременно друг е изпратил промени, изпращането се отказва, а защитените клонове никога не се презаписват принудително
rights-why-classic-kex = Включено по подразбиране. Защо: тази услуга не предлага по-нов обмен на ключове и клонирането, извличането и изпращането през SSH към нея биха се провалили; използва се само за хостове на Azure DevOps
rights-exposes-endpoint = Излага на риск: въпросите и приложеният код се изпращат на този адрес
rights-exposes-endpoint-key = Излага на риск: въпросите, приложеният код и въведеният API ключ се изпращат на този адрес
rights-exposes-completion-endpoint = Излага на риск: кодът около курсора се изпраща на този адрес при всяка пауза в писането
rights-exposes-report-address = Излага на риск: доклад за проблем, който изпратите, отива на този адрес
rights-exposes-at = { $exposes }: { $address }
rights-not-this-address = Без този адрес
rights-use-this-address = Използване на този адрес

# The page Permissions & Access (SPEC-0388 behaviours 54 to 63): the plain name of each right and what it allows. The names are quoted in two of the sentences: “Use Git remotes” and “Change the repository”
rights-name-write = Промяна на файлове
rights-name-vcs-write = Промяна на хранилището
rights-name-vcs-history = Пренаписване на историята на Git
rights-name-trust = Доверие към проекта
rights-name-secret-read = Четене на тайни файлове
rights-name-run = Стартиране на програми
rights-name-debug = Отстраняване на грешки
rights-name-terminal-read = Четене на терминала
rights-name-http = Изпращане на HTTP заявки
rights-name-remote = Използване на отдалечени Git хранилища
rights-name-ssh = Достъп до SSH хостове
rights-name-ports = Пренасочване на портове
rights-name-ui = Управление на прозореца
rights-name-settings = Промяна на вашите настройки
rights-name-quit = Изход
rights-name-agents = Управление на други агенти
rights-name-recent-projects = Четене на скорошните проекти
rights-name-vault = Съхраняване на данни за достъп
rights-name-ticket-write = Промяна на тикети
rights-name-portfolio = Четене на портфолиото
rights-name-audit-read = Четене на одитния журнал
rights-means-write = Създаване, промяна, преместване и изтриване на файлове на проекта.
rights-means-vcs-write = Commit, клонове, превключване, сливане, stash, pull и push. Изпращането (push) се разрешава и от „Използване на отдалечени Git хранилища“.
rights-means-vcs-history = Rebase, reset, промяна или премахване на commit-и, изтриване на клонове, отмяна на изпратена или по-стара работа.
rights-means-trust = Отбелязване на проекта като доверен, така че собственият му код може да се изпълнява.
rights-means-secret-read = Четене на файлове, които често съдържат тайни (.env, ключове, данни за достъп), и личните стойности на HTTP клиента.
rights-means-run = Стартиране на конфигурации и команди на този компютър.
rights-means-debug = Стартиране на сесии за отстраняване на грешки.
rights-means-terminal-read = Четене на изхода от разделите на терминала; тайните са скрити.
rights-means-http = Изпращане на заявки чрез HTTP клиента.
rights-means-remote = Fetch, pull и push. Изпращането (push) се разрешава и от „Промяна на хранилището“.
rights-means-ssh = Преглед, четене и запис на файлове на вашите SSH хостове.
rights-means-ports = Порт от хоста на отдалечен проект става достъпен само на този компютър.
rights-means-ui = Четене на интерфейса, щракване, писане и натискане на клавиши в него.
rights-means-settings = Промяна на настройки, клавишни комбинации, тема и права на приставки; те важат за всеки проект.
rights-means-quit = Изход от Ferris IDEA или затваряне на прозореца на проект.
rights-means-agents = Стартиране на настроените от вас агенти, подаване на задачи и спиране, четене на изхода им, отговаряне на исканията им за права.
rights-means-recent-projects = Преглед на папките на другите проекти, които сте отваряли наскоро.
rights-means-vault = Съхраняване, генериране, изброяване и премахване на записи в хранилището за тайни, без четене на стойност; вие одобрявате всяка употреба.
rights-means-ticket-write = Създаване на тикети, коментари и придвижване; затварянето все още изисква вашето потвърждение.
rights-means-portfolio = Четене на основните показатели на всеки проект от вашето портфолио.
rights-means-audit-read = Четене на одитния журнал на сървър, който посочва хора и адресите, от които идват.

# The page Permissions & Access: headings, counts, the words of a cell for screen readers, taking rights back. $project is a folder name, $right one of the names, $file the file that was written
rights-group-files = Файлове и код
rights-group-run = Изпълнение
rights-group-network = Мрежа
rights-group-ide = Самата IDE
rights-group-other = Други данни
rights-page-scope = IDE · { $file }, по един запис за проект; settings.toml за двата превключвателя; нищо в проекта не може да даде право
rights-page-intro = Какво могат да правят агентите във всеки проект. Щракване върху отметка или интервал върху нея отнема правото. Право се дава там, където агент го поиска, не тук.
rights-page-count = { $count } от { $total } дадени
rights-page-shown = Проекти от { $first } до { $last } от общо { $total }
rights-page-earlier = Предишни проекти
rights-page-later = Следващи проекти
rights-cell-granted = { $right }, { $project }, дадено
rights-cell-not-granted = { $right }, { $project }, не е дадено
rights-page-nothing = „{ $right }“ не е дадено в { $project }. Право се дава там, където агент го поиска
rights-page-withdrawn = „{ $right }“ е отнето от агентите в { $project }, записано в { $file }
rights-page-returned = „{ $right }“ е върнато на агентите в { $project }
rights-page-withdraw-all = Отнемане на всички…
rights-page-withdraw-all-in = Отнемане на всички…: { $project }
rights-page-withdraw = Отнемане
rights-page-own-program = Само вие можете да променяте права тук, не и програма
rights-page-unreadable = Правата не могат да се прочетат: { $reason }
rights-page-all-ask = { $count ->
    [one] Да се отнеме ли 1 право на агентите в { $project }?
   *[other] Да се отнемат ли { $count } права на агентите в { $project }?
}
rights-page-all-withdrawn = { $count ->
    [one] 1 право е отнето от агентите в { $project }, записано в { $file }
   *[other] { $count } права са отнети от агентите в { $project }, записани в { $file }
}
rights-page-all-returned = { $count ->
    [one] 1 право е върнато на агентите в { $project }
   *[other] { $count } права са върнати на агентите в { $project }
}

# Under the table of Permissions & Access (SPEC-0388 behaviours 61 and 62): where agents may push, and their rights on database connections. $connection is the name of a connection, $rights a list of the four names
rights-page-push = { $count ->
    [0] Агентите не могат да изпращат (push) в нито един от { $total } проекта
   *[other] Агентите могат да изпращат (push) в { $count } от { $total } проекта
}
rights-page-kept-in = Записано в { $file }
rights-page-db = Връзки към бази данни
rights-page-db-none = Нито един агент няма права върху връзка към база данни.
rights-db-read-schema = Четене на структурата
rights-db-read-data = Четене на данни
rights-db-modify-data = Промяна на данни
rights-db-modify-schema = Промяна на структурата
rights-page-db-row = { $connection } в { $project }: { $rights }
rights-page-db-remove = Премахване
rights-page-db-remove-in = Премахване на правата върху { $connection } в { $project }
rights-page-db-withdrawn = Правата върху { $connection } са отнети от агентите в { $project }, записано в { $file }
rights-page-db-returned = Правата върху { $connection } са върнати на агентите в { $project }

# Under them the paired devices, such as a phone (SPEC-0388 behaviour 62a), and what each may do. $device is the name the device gave itself, $rights a list of the nine names, $folders a list of folder names
rights-device-view = Четене на проекта
rights-device-edit = Промяна на файлове
rights-device-run = Стартиране на програми и терминали
rights-device-debug = Отстраняване на грешки
rights-device-vcs-write = Промяна на хранилището
rights-device-push = Push и pull
rights-device-ports = Пренасочване на портове
rights-device-agents = Ползване на инструментите за агенти
rights-device-ui = Управление на прозореца
rights-page-devices = Сдвоени устройства
rights-page-devices-none = Няма сдвоено устройство.
rights-page-device = { $device }: { $rights }
rights-page-device-folders = Може да отваря само: { $folders }
rights-page-device-nowhere = Не може да отваря нито един проект
rights-page-devices-help = Правата на едно устройство важат за устройството, а не за отделен проект. Отнемате ги или премахвате устройството в списъка с устройства.
rights-page-devices-open = Устройства…
rights-page-devices-unreadable = Списъкът със сдвоени устройства не може да се прочете: { $reason }

# The filter of Settings for what lowers security, the state of each row, its help and a search without a hit (SPEC-0388 behaviours 37 and 38). $count is the number of rows, $project a folder name, $query the text typed.
rights-filter-lowers = Намалява сигурността ({ $count })
rights-state-on = Включено
rights-state-off = Изключено
rights-state-empty = Празно
rights-state-granted = Дадено в { $project }
rights-filter-lowers-help = Всичко, което намалява сигурността, включено или не, и правата на агентите. Изберете ред, за да отидете при настройката му
rights-filter-lowers-none = Нищо, което намалява сигурността, не съответства на „{ $query }“
