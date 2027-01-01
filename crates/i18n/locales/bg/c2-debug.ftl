### Инструменталният прозорец за дебъгване, редовете в конзолата му и стартирането на сесия.
### needs native review

debug-attaching = Закачане към { $target }…
debug-eval-hint = Изчисляване ({ $eval }) · Наблюдение ({ $watch })
debug-evaluate-not-paused = Изчисляването е невъзможно: програмата не е на пауза
debug-set-not-paused = Задаването е невъзможно: програмата не е на пауза
debug-finished = Процесът завърши с код за изход { $code }
debug-stopped = Дебъгването е спряно
debug-detached = Откачено; програмата продължава
debug-cannot-show = (не може да се покаже: { $error })
debug-code-changed-line = Кодът е променен: „Презареждане на променените класове“ го зарежда в програмата
debug-no-class-changed = Презареждане на класовете: няма променен клас
debug-reloaded =
    { $n ->
        [one] Презареден е { $n } клас: { $names }
       *[other] Презаредени са { $n } класа: { $names }
    }
debug-reload-failed = Презареждането на класовете не успя: { $error }
debug-watchpoint-failed = Наблюдение на поле: { $error }
debug-cannot-debug = Дебъгването е невъзможно: { $error }
debug-file-errors =
    { $n ->
        [one] { $name } ({ $n } грешка)
       *[other] { $name } ({ $n } грешки)
    }
debug-fix-errors = Презареждане на класовете: първо поправете грешките: { $files }
debug-referring = Сочещи към { $name }
debug-inspect = Преглед на { $name }
debug-run-not-paused = Изпълнението е невъзможно: програмата не е на пауза
debug-starting = Стартиране…
debug-running = Изпълнява се
debug-paused = На пауза ({ $reason })
debug-console-name = Конзола за дебъгване
debug-mark-as = Отбелязване като
debug-set-to = Задаване на
debug-show-as = Показване на { $kind } като
debug-no-frames = Няма кадри
debug-frames-when-paused = Кадрите се показват, когато програмата е на пауза
debug-tab-variables = Нишки и променливи
debug-tab-console = Конзола
debug-code-changed = Променен код: { $names }
debug-reload-classes = Презареждане на променените класове
debug-no-group = (без група)

debug-folder-failed = { $name }: папката `{ $folder }` { $why }
debug-no-chrome = Дебъгването в браузър е невъзможно: Chrome или Chromium не е инсталиран (или задайте FERRIS_IDEA_CHROME)
debug-field-watchpoint-on = Наблюдение на полето { $field }
debug-not-in-workspace = { $file } не е в работното пространство

debug-no-variables = кадърът няма променливи
debug-resumed-by = продължено от { $who }
