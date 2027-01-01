### Прозорецът „Контейнери“ (SPEC-0119): списък, меню, полета.
### needs native review

containers-docker-reading = Docker — четене…
containers-kubernetes-reading = Kubernetes — четене…
containers-reading = четене…
containers-warning = Предупреждение: { $warning }
containers-containers = Контейнери ({ $n })
containers-images = Образи ({ $n })
containers-networks = Мрежи ({ $n })
containers-volumes = Томове ({ $n })
containers-forwards = Пренасочвания на портове ({ $n })
containers-namespace-empty = Няма работни натоварвания или услуги в това пространство от имена
containers-kube-workloads = Работни натоварвания
containers-kube-network = Мрежа
containers-kube-configuration = Конфигурация
containers-kube-storage = Съхранение
containers-kube-crds = Потребителски ресурси
containers-kube-events = Събития
containers-kube-count = { $section } ({ $n })

containers-network = мрежа { $name }
containers-built-in = вградена
containers-no-containers = няма контейнери
containers-count =
    { $n ->
        [one] 1 контейнер
       *[other] { $n } контейнера
    }
containers-volume = том { $name } { $driver }
containers-volume-used = том { $name } { $driver }, използван от { $containers }
containers-group = Compose: { $name } ({ $folder }, само за четене)
containers-group-elsewhere = друга папка
containers-engine = Engine { $name } { $address }
containers-forward-ended = приключи: { $why }
containers-not-created = не е създаден
containers-some-running = работят { $running }/{ $all }
containers-age-minutes = { $n } мин
containers-age-hours = { $n } ч
containers-age-days =
    { $n ->
        [one] { $n } ден
       *[other] { $n } дни
    }
containers-age-years =
    { $n ->
        [one] { $n } година
       *[other] { $n } години
    }

containers-keys = Enter дневници · i подробности · t процеси · b файлове · z пауза · y YAML · k описание · ← → сгъване · ⇧F10 меню · Tab панел · p изтегляне · e shell · o отваряне · f пренасочване · s стартиране · x спиране · r рестартиране · два пъти Delete премахва или почиства · u/d/+ compose · c контекст · n пространство от имена · F5 опресняване
containers-pane-keys-logs = Tab клавишите тук · ↑ пауза · End следва · / търсене · ⌥C ⌥W ⌥X ⌥L · Enter следващо съвпадение · p предишни изпълнения
containers-pane-keys-details = Tab клавишите тук · / търсене · ⌥C ⌥W ⌥X ⌥L · j JSON от inspect · o отваряне на порт
containers-pane-keys = Tab клавишите тук · / търсене · ⌥C ⌥W ⌥X ⌥L · Enter следващо съвпадение
containers-logs = Дневници
containers-details = Подробности
containers-pull-name = Изтегляне на образ
containers-pull = Изтегляне на образ:
containers-pull-keys = Enter изтегля · Esc отказва
containers-scale = Мащабиране на { $service } до:
containers-scale-keys = Enter мащабира · Esc отказва
containers-save = Запазване на дневника в:
containers-save-keys = Enter запазва · Esc отказва

containers-do-logs = Дневници (Enter)
containers-do-details = Подробности (i)
containers-do-processes = Процеси (t)
containers-do-files = Файлове (b)
containers-do-shell = Shell (e)
containers-do-start = Стартиране (s)
containers-do-stop = Спиране (x)
containers-do-restart = Рестартиране (r)
containers-do-pause = Пауза (z)
containers-do-unpause = Продължаване (z)
containers-do-browser = Отваряне в браузъра (o)
containers-do-source = Към източника (F4)
containers-do-copy-name = Копиране на името
containers-do-copy-id = Копиране на ID
containers-do-pull = Изтегляне на образ… (p)
containers-do-unfold = Разгъване (→)
containers-do-fold = Сгъване (←)
containers-do-scale = Мащабиране… (+)
containers-do-yaml = Преглед на YAML (y)
containers-do-describe = Описание (k)
containers-do-forward = Пренасочване на порт (f)
containers-title-logs-service = Дневници: услуга { $name }
containers-title-logs = Дневници: { $name }
containers-title-details = Подробности: { $name }
containers-title-image = Образ: { $name }
containers-title-files = Файлове: { $name }
containers-title-pull = Изтегляне: { $name }
containers-title-network = Мрежа: { $name }
containers-title-volume = Том: { $name }
containers-title-processes = Процеси: { $name }
containers-title-file = Файл: { $name }
containers-title-describe = Описание: { $name }

containers-pane-following = Следва
containers-pane-paused = На пауза (End следва)
containers-pane-stopped = Не работи
containers-pane-search = Търсене: { $text }
containers-pane-matches =
    { $n ->
        [one] Търсене: { $text } — { $n } съвпадение
       *[other] Търсене: { $text } — { $n } съвпадения
    }
containers-pane-only-matching = само редове със съвпадение

containers-pane-size = Размер { $size } MB
containers-pane-platform = Платформа { $platform }
containers-pane-created = Създаден { $time }
containers-pane-started = стартиран { $time }
containers-pane-masked = (скрито)
containers-pane-not-published = { $port } (не е публикуван)
containers-pane-tags = Тагове ({ $n })
containers-pane-digests = Дайджести ({ $n })
containers-pane-used-by = Използва се от ({ $n })
containers-pane-environment = Среда ({ $n })
containers-pane-ports = Портове ({ $n })
containers-pane-mounts = Монтирания ({ $n })
containers-pane-labels = Етикети ({ $n })
containers-pane-networks = Мрежи ({ $n })

containers-updates-paused = Обновяването на живо е на пауза: { $why }; ново свързване след { $seconds } с
containers-no-engine = Няма друг Docker engine
containers-engine-chosen = Docker engine: { $name } ({ $address })
containers-not-running = { $name } не работи: първо го стартирайте (s)
containers-no-docker = Няма Docker daemon
containers-no-docker-found = Не е намерен Docker daemon (Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman, Lima, Docker контекст или DOCKER_HOST)
containers-no-kubectl = kubectl не е инсталиран
containers-no-contexts = няма контексти в kubeconfig
containers-exec = Exec: { $name }
containers-debug = Дебъгване: { $name }
containers-opened = Отворено: { $url }
containers-forwarding = Пренасочване на порт { $port } от { $kind } { $name }…
containers-forwarded = { $target } се пренасочва към { $url }
containers-forward-failed = Пренасочването на порт е неуспешно: { $why }
containers-forward-stopped = Пренасочването на порт е спряно
containers-no-compose = Няма Compose CLI: инсталирайте Docker CLI с приставката compose или docker-compose
containers-compose-up = Compose up { $name }
containers-compose-down = Compose down { $name }
containers-compose-scale = Compose scale { $name }
containers-compose-failed = Неуспешно „{ $what }“: { $why }
containers-no-service = няма услуга { $name }
containers-service-empty = { $name } няма контейнери: u я стартира
containers-pulling = Изтегляне на { $name }…
containers-pulled = Изтеглено: { $name }
containers-pull-failed = Неуспешно изтегляне на { $name }: { $why }
containers-failed = Неуспешно: { $why }
containers-image-removed = Образът { $name } е премахнат
containers-network-removed = Мрежата { $name } е премахната
containers-volume-removed = Томът { $name } е премахнат
containers-not-removed = Не е премахнато: { $why }
containers-pruned-containers =
    { $n ->
        [one] Изчистен е { $n } контейнер
       *[other] Изчистени са { $n } контейнера
    }
containers-pruned-images =
    { $n ->
        [one] Изчистен е { $n } образ
       *[other] Изчистени са { $n } образа
    }
containers-pruned-networks =
    { $n ->
        [one] Изчистена е { $n } мрежа
       *[other] Изчистени са { $n } мрежи
    }
containers-pruned-volumes =
    { $n ->
        [one] Изчистен е { $n } том
       *[other] Изчистени са { $n } тома
    }
containers-pruned-not = { $done }; не са премахнати: { $list }
containers-kube-context = Kubernetes контекст: { $name }
containers-kube-namespace = Kubernetes namespace: { $name }
containers-no-logs = { $kind } няма журнали
containers-did-start = { $name } е стартиран
containers-did-stop = { $name } е спрян
containers-did-restart = { $name } е рестартиран
containers-did-remove = { $name } е премахнат
containers-did-pause = { $name } е на пауза
containers-did-unpause = { $name } е продължен
containers-file-binary = { $file } е двоичен файл ({ $bytes } байта)
containers-file-cut = съкратено: показани са първите { $shown } от { $bytes } байта
containers-service-not-in-file = Няма услуга { $name } в Compose файла
containers-copied = Копирано: { $text }
containers-inspect = Inspect JSON:

containers-no-image-name = { $text } не е препратка към образ (repository[:tag] или repository@digest)
containers-compose-only-project = Compose up и down само за Compose проекта на папката; s и x стартират и спират тези контейнери
containers-no-tcp-port = { $name } не публикува TCP порт
containers-no-port = { $kind } { $name } няма порт за пренасочване
containers-network-built-in = { $name } е вградена и не може да се премахне
containers-network-used = Към { $name } са свързани контейнери: { $list }
containers-volume-in-use = { $name } се използва от { $list }
containers-debug-pod = Контейнерите за дебъгване влизат в pod: изберете pod
containers-scale-only-project = Мащабиране само за Compose проекта на папката
containers-jump-only-project = Отиване до източника само за услугите на папката на проекта
containers-scale-range = Число от 0 до 20
containers-log-saved = Журналът е записан в { $file }
containers-log-not-saved = Журналът не е записан: { $file }: { $why }
