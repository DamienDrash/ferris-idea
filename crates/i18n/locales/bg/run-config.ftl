### Диалогът с конфигурации за изпълнение и дебъгване (SPEC-0327).
### needs native review

run-config-title = Конфигурации за изпълнение/дебъгване
run-config-select-first = Изберете конфигурация за изпълнение
run-config-remote = Конфигурациите на отдалечен проект се пазят на неговия хост; тук се показват само за четене.

run-config-back = ‹ Конфигурации
run-config-back-name = Конфигурации
run-config-templates = Шаблони
run-config-add = Добавяне ⌘N
run-config-remove = Премахване ⌫
run-config-copy = Копиране ⌘D
run-config-up = Нагоре ⌥↑
run-config-down = Надолу ⌥↓
run-config-new-folder = Нова папка
run-config-edit-templates = Редактиране на шаблоните по тип…
run-config-edit-templates-name = Редактиране на шаблоните по тип
run-config-no-configurations = Няма конфигурации за изпълнение
run-config-add-first = Добавяне на конфигурация…
run-config-add-new = Добавяне на нова конфигурация
run-config-empty = празна
run-config-folder-of = Папка { $name }
run-config-template-name = Шаблон { $kind }

run-config-folder-empty = В тази папка още няма конфигурация. Тя се записва в run.toml с първата си конфигурация: изберете конфигурация и посочете папката в полето „Папка“.
run-config-folder-members = В тази папка: { $names }
run-config-folder-remove = Премахване на папката
run-config-folder-remove-hint = Конфигурациите ѝ остават; показват се в списъка без папка.
run-config-no-folder = Без папка

run-config-template-of = Шаблон: { $kind }
run-config-template-about = Нова конфигурация от този тип започва като копие на този шаблон. Съществуващите конфигурации не се променят. Записва се в .ferris-idea/run.toml.
run-config-interpreter-hint = вместо `{ $program }`; празно за `{ $program }`
run-config-options-hint = стои веднага след програмата, с кавички както в shell

run-config-choose = Изберете конфигурация или добавете нова с ⌘N
run-config-detected = Открита от файловете за изграждане: Копиране (⌘D) прави конфигурация, която може да се редактира.
run-config-temporary = Временна: пази се само за тази сесия.
run-config-save-temporary = Запазване на конфигурацията
run-config-kind = Вид
run-config-kind-run = Изпълнение
run-config-kind-test = Тест
run-config-instances = Екземпляри
run-config-single = Един в даден момент
run-config-multiple = Разрешаване на няколко екземпляра
run-config-name = Име
run-config-command = Команден ред
run-config-command-hint = програмата и аргументите ѝ, с кавички както в shell: node main.js "two words"
run-config-cwd = Работна папка
run-config-cwd-hint = спрямо работното пространство; позволено е ${"{"}workspace{"}"}
run-config-environment = Среда
run-config-environment-hint = по едно ИМЕ=стойност на ред
run-config-report = Формат на отчета
run-config-report-hint = libtest, tap или junit
run-config-report-file = Файл с отчета
run-config-report-file-hint = JUnit файл, записан от инструмента, спрямо работното пространство
run-config-timeout = Ограничение на времето (секунди)
run-config-timeout-hint = празно за 600
run-config-folder = Папка
run-config-folder-hint = групира конфигурацията в списъците; празно за никоя
run-config-tasks = Задачи преди стартиране
run-config-tasks-hint = по една на ред, изпълняват се в този ред след конфигурациите по-горе: build · tool [cwd=папка] команден ред · browser [wait=порт] URL (отваря се след старта; с wait=, щом този локален порт отговори)
run-config-interpreter = Интерпретатор
run-config-options = Опции
run-config-folder-name = Име на папката
run-config-before = Преди стартиране
run-config-before-add = Добавяне на задача преди стартиране
run-config-task-build = Изграждане
run-config-task-tool = Изпълнение на външен инструмент…
run-config-task-browser = Отваряне на браузър…

run-config-problem = Конфигурации за изпълнение: { $why }
run-config-none-yet = Няма конфигурации за изпълнение: добавете записи [[run]] в { $file }
run-config-gone = конфигурацията вече не съществува
run-config-pin-not-kept = Закачането не можа да се запази: { $why }
run-config-saved-file = { $file } е запазен
run-config-deleted-temporary = Временната конфигурация { $name } е изтрита
run-config-deleted = { $name } е изтрита от { $file }
run-config-not-deleted = { $name } не можа да се изтрие: { $why }
run-config-saved = { $name } е запазена в { $file }
run-config-not-saved = { $name } не можа да се запази: { $why }
run-config-copied = { $name } е копирана в { $file }
run-config-not-copied = { $name } не можа да се копира: { $why }
