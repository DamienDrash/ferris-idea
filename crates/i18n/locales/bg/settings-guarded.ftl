### Имената на настройките, които намаляват защита или дават достъп на други (SPEC-0105).
### needs native review

settings-vcs-allow-force-push = Разрешаване на принудителен push (with lease)
settings-git-ssh-allow-classic-kex-for-azure-dev-ops = Разрешаване на класически SSH обмен на ключове за Azure DevOps
settings-ssh-allow-own-proxy-command = Разрешаване на ProxyCommand от SSH конфигурацията
settings-containers-debugger = Дебъгер: добавяне на SYS_PTRACE за този проект
settings-containers-sudo = sudo: без no-new-privileges за този проект
settings-containers-registries = Регистри за features
settings-ai-endpoint = Крайна точка
settings-ai-completion-endpoint = Крайна точка за довършване
settings-ai-sessions-keyboard-approval = Одобряване с клавиатурата
settings-mcp-http = MCP за локални агенти през HTTP
settings-ui-driver-external = Разрешаване на агенти и скриптове да управляват прозореца
settings-database-report-url =
    Адрес за доклади за проблеми с базата данни
    .hint = Празно за шаблона за проблеми на Ferris IDEA, off само за копиране на доклада, иначе https адрес с {"{"}title{"}"} и {"{"}body{"}"}.
settings-force-push-help = Разделени със запетаи, * съответства на произволен текст. В защитените клонове никога не се прави принудителен push, нито от диалога за push, нито през MCP. Enter или излизането от полето записва, Esc възстановява.
settings-classic-kex-help = Git през SSH изисква постквантов обмен на ключове. Azure DevOps все още не предлага такъв; когато това е включено, Git към ssh.dev.azure.com и vs-ssh.visualstudio.com приема и най-силния му класически обмен и предупреждава. HTTPS с токен го избягва.
settings-proxy-on = Предупреждение: ProxyCommand изпълнява програма, която Ferris IDEA не може да задължи да използва постквантов обмен на ключове; междинните ѝ връзки може да са класически. Всяка употреба се записва в ssh-proxy-command.log. ProxyJump не се нуждае от изключение.
settings-proxy-off = Изключено: хостовете, чиято SSH конфигурация изпълнява собствен ProxyCommand, се отказват. ProxyJump работи и всеки междинен хост получава постквантов обмен на ключове (ADR-0025).
settings-ai-help = Чат, обяснение на код, довършване в реда и агенти. Докато това е изключено, нищо не се изпраща към AI услуга и никой агент не се стартира.
settings-mcp-help = Само 127.0.0.1, с нов токен при всяко стартиране; адресът и токенът са в mcp-http/ в папката с настройки
settings-window-help = С правото „Управление на прозореца“ в проекта; отбелязва се, докато се случва; Esc или „Спиране“ го прекратява и изключва това.
settings-terminal-help = Терминалите се четат само когато прикачите или споделите раздел.

settings-goes-claude-key = Claude използва API ключа; въпросите отиват към { $endpoint }
settings-goes-claude-nowhere = Claude използва API ключа; без Anthropic API от AI чата не се изпраща нищо
settings-goes-to = Въпросите отиват към { $endpoint }
settings-goes-nowhere = Няма крайна точка: нищо не може да се изпрати

settings-key-ask = Да се премахне ли API ключът за { $account } от ключодържателя?
settings-key-ask-remove = Премахване
settings-key-ask-cancel = Отказ

settings-trust-unread = Файлът с доверените места не може да се прочете: { $why }
settings-trust-by-switch = На този проект се има доверие: безопасният режим е изключен в този процес
settings-trust-by-environment = На този проект се има доверие: { $variable }
settings-trust-by-session = На този проект се има доверие: само за тази сесия: { $path }
settings-trust-by-project = На този проект се има доверие: доверен проект { $path }
settings-trust-by-folder = На този проект се има доверие: доверена папка { $path }
settings-trust-none = Този проект е в безопасен режим: нищо от него не се изпълнява, докато не му се доверите
settings-trust-environment = { $variable } дава доверие на проекти за тази сесия
settings-trust-removed = { $path } е премахнато: проектите в него се отварят в безопасен режим
settings-trust-head = Проектите в тези местоположения могат да изпълняват своя код: скриптове за изграждане, синхронизиране с инструментите за изграждане, конфигурации за изпълнение, тестове и задачи.
settings-trust-help = Delete премахва избраното местоположение; проектите в него се отварят в безопасен режим
settings-trust-empty = Няма доверени местоположения.
settings-trust-kind-project = проект
settings-trust-kind-folder = папка и проектите в нея

settings-plugin-no-folder = Няма папка с настройки за плъгини
settings-plugin-failed = Не е инсталиран: { $why }
settings-plugin-none-installed = Нищо не е инсталирано
settings-plugin-prompt = Инсталиране на плъгин
settings-plugin-install = Инсталиране на { $plugin }
settings-plugin-update = Обновяване на { $plugin } { $from } → { $to }
settings-plugin-reinstall = Преинсталиране на { $plugin }
settings-plugin-downgrade = Връщане на { $plugin } към по-стара версия: { $from } → { $to }
settings-plugin-replace = Замяна на { $old } с { $plugin }
settings-plugin-installed = { $plugin } е инсталиран
settings-plugin-updated = { $plugin } е обновен: { $from } → { $to }
settings-plugin-reinstalled = { $plugin } е преинсталиран
settings-plugin-downgraded = { $plugin } е върнат към по-стара версия: { $from } → { $to }
settings-plugin-replaced = { $old } е заменен с { $plugin }
settings-plugin-contributes = Добавя: { $what }
settings-plugin-contributes-nothing = Не добавя нищо
settings-plugin-asks-nothing = Не иска права
settings-plugin-asks = Права (интервал или щракване ги дава при инсталирането):
settings-plugin-grant = { $right } (даване)
settings-plugin-granted = { $right } (дадено)
settings-plugin-not-granted = { $right } (не е дадено)
settings-plugin-disabled = изключен
settings-plugin-cancel = Отказ
settings-plugin-confirm = Инсталиране
settings-plugin-no-permissions = { $file } не иска права
settings-plugin-rights-granted = { $file } получи права: { $what }
settings-plugin-rights-withdrawn = На { $file } са отнети права: { $what }
settings-plugin-no-network = { $file } няма права за мрежа
settings-plugin-network-revoked =
    { $n ->
        [one] { $file }: отнето е { $n } право за мрежа
       *[other] { $file }: отнети са { $n } права за мрежа
    }
settings-plugin-network-you = мрежа: { $host } (Вие, { $date })
settings-plugin-network-agents = мрежа: { $host } (агенти, { $date })
settings-plugin-tls = Преминаване към TLS: { $protocols } (заявката се изпраща от Ferris IDEA)
settings-plugin-removed = { $file } е премахнат
settings-plugin-by-program = Клавиши, изпратени от програма, не инсталират плъгин
settings-plugin-list-help = Enter включва или изключва · интервал дава или отнема правата · ⇧Delete отнема правата за мрежа · два пъти Delete премахва · ⌘O инсталира
settings-plugin-list-empty = Няма инсталирани плъгини.
settings-plugin-list-no-folder = няма папка с настройки
settings-plugin-reads = чете проекта
settings-plugin-suggests = предлага команди за изпълнение
settings-plugin-connects = свързва се с хоста и порта на връзка, която избирате
settings-plugin-actions =
    { $n ->
        [one] { $n } действие
       *[other] { $n } действия
    }
settings-plugin-completion = довършване
settings-plugin-inspections = проверки
settings-plugin-status-bar = лента на състоянието
settings-plugin-tool-window = инструментален прозорец
settings-plugin-run-configurations = конфигурации за изпълнение
settings-plugin-database-connector = конектор за база данни
settings-plugin-file-types = типове файлове: { $types }
settings-token-sheet = Свързване на Claude Agent
settings-containers-no-project = Отворете проект, за да зададете превключвателите му
settings-containers-no-folder = Няма папка с настройки извън проекта: нищо не може да се запише
settings-containers-kept = Пази се в { $folder }
settings-containers-full = Пълна защита за този проект
settings-containers-loosened = Разхлабено за този проект: { $what }
settings-containers-removed = { $entry } е премахнат: неговите features отново се отказват
settings-containers-not-added = Не е добавен: { $why }
settings-containers-already = { $entry } вече е в списъка
settings-containers-added = { $entry } е добавен: могат да се инсталират features от него с фиксиран digest
settings-containers-head = Вашите собствени настройки за dev контейнери, пазени в папката Ви с настройки и никога в проекта. Агентите ги четат чрез devcontainer_plan, но не могат да ги променят.
settings-containers-debugger-on = Включено: процесите в контейнера на този проект могат да се проследяват взаимно; всяко стартиране и всеки план го съобщава.
settings-containers-debugger-off = Изключено: дебъгери, които се закачат към работещи процеси, не работят в контейнера.
settings-containers-sudo-on = Включено: програмите в контейнера на този проект могат да повишават правата си със sudo; всяко стартиране и всеки план го съобщава.
settings-containers-sudo-off = Изключено: нищо в контейнера не може да получи повече права; командите от жизнения цикъл, които се нуждаят от root, се изпълняват като root.
settings-containers-registries-help = Feature се инсталира само когато пътят на регистъра му е в този списък и digest-ът му е фиксиран. Delete премахва избрания запис.
settings-containers-registries-none = Няма регистри: всеки feature се отказва.
settings-containers-registry-name = Регистър за разрешаване
settings-containers-add = Добавяне

settings-claude-now-plan = Claude: Моят план в Claude — Claude Code работи с Вашия собствен вход
settings-claude-now-key = Claude: API ключ — Claude Code никога не се стартира за отговор
settings-claude-no-token = Claude Agent няма токен за вход за този проект.
settings-claude-token-stays = Токенът за вход не е премахнат: { $why }
settings-claude-plan-note = Изпълнява Claude Code, инсталиран на този компютър, с вход чрез собствения Ви Claude акаунт. Използването се отчита към ограниченията на плана Ви, които Anthropic определя и може да променя. Ferris IDEA никога не вижда данните Ви за вход.
settings-claude-use-plan = Използване на моя план в Claude
settings-claude-keep-key = Запазване на API ключа
settings-never-the-plan = Довършването в реда никога не използва плана Ви в Claude. Изберете API, за да го включите.
settings-approve-pointer = Само с показалеца
settings-approve-space-twice = Два пъти интервал
settings-approve-system-check = Системна проверка
settings-approve-help = Само с показалеца: „Allow once“ и „Вход“ изискват щракване. Два пъти интервал: интервалът подготвя „Allow once“ с фокус след една секунда, втори интервал в рамките на 2 секунди разрешава; Enter никога не разрешава. Системна проверка: интервалът отваря собствената проверка на системата (Touch ID, Windows Hello, polkit).
settings-approve-no-system = Системна проверка не се предлага: { $why }

settings-stop = Аварийно спиране
settings-stop-holds-since = В сила от { $when }; „Инструменти › Продължаване на агентите“ го отменя
settings-stop-holds = В сила
settings-stop-not-set = Не е задействано

settings-outside-held = Не е прието, защото намалява сигурността: { $keys }. За да го използвате, задайте го в настройките или рестартирайте
settings-outside-unread = settings.toml не може да се прочете: { $why }. Докато не бъде поправен, никоя промяна на настройка не се записва
settings-branches-none = Сега няма защитен клон
settings-branches-now = Защитени клонове: { $names }
settings-part-claude = Claude
settings-part-my-claude-plan = Моят план в Claude
settings-part-anthropic-api-key = API ключ за Anthropic
settings-claude-api-key = API ключ
settings-revert = Отмяна на промените
settings-undo = Отмяна
settings-undo-name = Отмяна: { $change }
settings-reset-keep = Запазване
settings-reset-now = По подразбиране
# Closing while AI fields are not applied (SPEC-0138 v11 behaviour 13h).
settings-close-ask = Още неприложено: { $fields }. Да се затвори ли въпреки това?
settings-close-stay = Продължаване на редактирането
settings-close-discard = Отхвърляне
settings-close-apply = Прилагане и затваряне
settings-uses-claude-key = Claude — API ключ от Anthropic
settings-key-stored-name = API ключът е записан в ключодържателя
settings-key-stored-for = в ключодържателя за { $account }
settings-key-replace = Замяна
settings-key-remove = Премахване…
settings-key-removing = Ключът се премахва… (ако системата поиска достъп до ключодържателя, разрешете го)
settings-key-removed = Ключът е премахнат
settings-key-not-removed = Ключът не е премахнат: { $why }
settings-key-storing = Ключът се записва… (ако системата поиска достъп до ключодържателя, разрешете го)
settings-key-storing-too = { $note }; API ключът се записва в ключодържателя… (ако системата поиска достъп до ключодържателя, разрешете го)
settings-key-stored = Ключът е записан в ключодържателя
settings-key-not-stored = Ключът не е записан: { $why }
settings-key-stored-too = { $note }; API ключът е записан в ключодържателя
settings-key-not-stored-too = { $note }; API ключът не е записан: { $why }
settings-agents-closing = Когато се затвори прозорец с работещи агенти
settings-agents-closing-ask = Пита
settings-agents-closing-keep = Продължават
settings-agents-closing-stop = Спират
