### Инструменталният прозорец за профилиране, закачането към процес и времената до редовете (SPEC-0120).
### needs native review

profiler-title = Профилиране
profiler-tab-call-tree = Дърво на извикванията
profiler-tab-hot-spots = Горещи точки
profiler-tab-flame = Пламъкова диаграма
profiler-tab-timeline = Времева линия
profiler-tab-events = Събития
profiler-tab-types = Типове събития
profiler-ms = { $ms } ms
profiler-lane = { $thread }  { $from }–{ $to }  CPU { $cpu }  чакане { $waited }
profiler-event-type = Тип  { $name }
profiler-stack = Стек
profiler-peak = JVM до { $jvm } · машина { $machine }
profiler-no-cpu = няма записано натоварване на CPU
profiler-thread = Нишка { $name }
profiler-busy = Профилиране на { $name }…
profiler-none = Още няма профил: изберете конфигурация за изпълнение и „Профилиране“
profiler-samples = { $count } извадки
profiler-measured = измерени { $amount }
profiler-held = заети { $amount }
profiler-of-allocations = · заделяния
profiler-of-total-time = · общо време
profiler-dropped =
    { $n ->
        [one] · още { $n } събитие не е запазено
       *[other] · още { $n } събития не са запазени
    }
profiler-self = собствено { $time }
profiler-total = общо { $time }
profiler-gc-pauses =
    { $n ->
        [one] GC  { $n } пауза за { $span }
       *[other] GC  { $n } паузи за { $span }
    }
profiler-attach-head = Закачане към работещ процес: въведете част от командата или PID
profiler-filter = Филтър: { $filter }
profiler-cpu-time = CPU време
profiler-total-time = Общо време
profiler-allocations = Заделяния
profiler-help-picker = Пишете за филтър · Enter закача (CPU) · ⌥Enter снимка на heap · Escape затваря
profiler-help-hot-memory = Функции по байтове, заделени от самите тях · Enter изходен код · Tab следващ изглед · F5 нов профил
profiler-help-flame-memory = Ширина = дял от заетите байтове, горните извиквания отдолу · двойно щракване отваря кода
profiler-help-tree = ↑↓ избор · → отваряне · ← затваряне · Enter код · P само кодът на проекта · Tab следващ изглед · F5 нов профил
profiler-help-hot = Функции по собствено време · Enter код · P само кодът на проекта · Tab следващ изглед · F5 нов профил
profiler-help-flame = Ширина = дял от изпълнението, горните извиквания отдолу · щракване избира, двойно щракване отваря кода
profiler-help-timeline = Нишките в изпълнението: живот, работа, чакане; отгоре CPU и GC · ↑↓ избор · Enter показва извикванията · = − мащаб · ←→ преместване · 0 всичко · T CPU/общо време
profiler-help-types = Всички типове събития в записа по категории, с брой · Enter показва събитията и свойствата им
profiler-help-events = Събития по начало, свойствата отдолу · ↑↓ избор · Enter код · 5 тези събития · 6 всички типове
profiler-properties = Свойства на събитието
profiler-only-project = Само кодът на проекта
profiler-close-profile = Затваряне на профила
profiler-end-limit = · спрян при ограничението за време
profiler-end-unknown = · неизвестен код за изход
profiler-end-code = · код за изход { $code }
profiler-end-signal = · прекратен от сигнал

profiler-not-in-workspace = { $file } не е в работното пространство
profiler-cannot-list = Процесите не могат да бъдат изброени: { $error }
profiler-already = Вече се записва профил
profiler-process = процес { $pid }
profiler-attached-title = { $name } (закачен)
profiler-attached = Закачено към { $pid }
profiler-attach-failed = Закачането към { $pid } не успя: { $error }
profiler-done = { $name } е профилиран: { $ms } ms
profiler-failed = Профилирането на { $name } не успя: { $error }
profiler-not-in-profile = { $name } не е в показания профил
profiler-line = Ред { $line }: { $share } от изпълнението ({ $total }), собствено { $own_share } ({ $own }) в { $where }
