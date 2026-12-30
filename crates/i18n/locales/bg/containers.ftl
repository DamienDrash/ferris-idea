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
