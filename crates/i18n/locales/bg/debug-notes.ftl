### Какво казва дебъгерът, когато не стартира, и в лентата на състоянието (SPEC-0091, SPEC-0127).
### needs native review

debug-note-cannot = Дебъгването не е възможно: { $why }
debug-note-cannot-language = { $language } не може да се дебъгва: { $why }
debug-note-cannot-attach = Прикачването не е възможно: { $why }
debug-note-cannot-attach-language = Прикачването за { $language } не е възможно: { $why }
debug-note-no-lldb = lldb-dap не е инсталиран
debug-note-no-java = приставката java-debug не е инсталирана (JAR com.microsoft.java.debug.plugin в ~/.local/opt/java-debug)
debug-note-no-node = липсва node или js-debug (разархивирайте js-debug в ~/.local/opt или задайте FERRIS_IDEA_JS_DEBUG)
debug-note-no-kotlin = липсва kotlin-debug-adapter (разархивирайте го в ~/.local/opt или задайте FERRIS_IDEA_KOTLIN_DEBUG)
debug-note-no-go = Delve не е инсталиран (go install github.com/go-delve/delve/cmd/dlv@latest или задайте FERRIS_IDEA_DLV)
debug-note-developer-mode = на този Mac трябва да се включи режимът за разработчици (`sudo DevToolsSecurity -enable`)

debug-note-attach-failed = прикачването към { $target } не е възможно: { $why }
debug-note-no-profile-folder = няма папка за профила на браузъра (няма домашна папка)
debug-note-browser-closing = браузърът от предишната сесия на този проект още се затваря
debug-note-profile-folder = папката на профила на браузъра: { $why }
debug-note-build-failed = изграждането е неуспешно; нищо не е дебъгвано
debug-note-build-not-started = изграждането не можа да започне: { $why }
debug-note-nothing-to-attach = няма към какво да се прикачи
debug-note-pages = към страници не се прикачва; дебъгвайте конфигурацията за изпълнение на страницата

debug-note-exception = изключение: { $info }
debug-note-hidden-frames =
    { $n ->
        [one] 1 скрита рамка
       *[other] { $n } скрити рамки
    }
debug-note-not-paused = Изчисляването не е възможно: програмата не е на пауза
debug-note-nothing-to-evaluate = При курсора няма какво да се изчисли
debug-note-breakpoints-none = Няма точки на прекъсване за премахване
debug-note-breakpoints-none-file = В този файл няма точки на прекъсване за премахване
debug-note-breakpoints-removed =
    { $n ->
        [one] Премахната е 1 точка на прекъсване
       *[other] Премахнати са { $n } точки на прекъсване
    }
debug-note-breakpoints-removed-file =
    { $n ->
        [one] Премахната е 1 точка на прекъсване в този файл
       *[other] Премахнати са { $n } точки на прекъсване в този файл
    }
