### Какво казват действията от клавишните комбинации: в лентата на състоянието и като заглавия на списъците си.
### needs native review

act-font-largest = Размер на шрифта в редактора: { $size } е най-големият
act-font-smallest = Размер на шрифта в редактора: { $size } е най-малкият
act-font-size = Размер на шрифта в редактора: { $size }
act-settings-not-saved = Настройките не са запазени: { $why }

act-no-file-to-show = Няма отворен файл за показване
act-select-to-split = Изберете файл в дървото на проекта, за да го отворите в дясната част
act-no-file-to-select = Няма отворен файл за избиране
act-not-in-tree = { $path } не е в дървото на проекта
act-reloaded = Презаредено от диска
act-saved-as = Запазено като { $path }
act-not-saved = { $path } не можа да се запази: { $why }
act-not-written = { $path } не можа да се запише: { $why }
act-one-to-copy = Изберете един файл или една папка за копиране
act-compare-two = Изберете два файла в дървото на проекта, за да ги сравните
act-not-text = { $path } не може да се прочете като текст
act-took-left = Приета е лявата страна: { $title } е променен
act-took-right = Приета е дясната страна: { $title } е променен
act-took-left-unsaved = Приета е лявата страна: { $title } е променен, не е запазен
act-took-right-unsaved = Приета е дясната страна: { $title } е променен, не е запазен
act-tabs-of = Раздели на { $window }
act-no-last-window = Още никой инструментален прозорец не е бил на фокус
act-no-mnemonic = Няма отметка със знак за бърз достъп

act-scratch = Нов временен файл
act-scratch-text = Обикновен текст
act-scratch-http = HTTP заявка
act-scratch-shell = Shell скрипт
act-scratch-remote = Временните файлове още не се поддържат в отдалечен проект
act-scratch-no-folder = Няма папка с настройки за временните файлове
act-scratch-failed = Временният файл не можа да се създаде: { $why }
act-scratch-created = Създаден е временен файл { $path }

act-eof-sent = Краят на входа е изпратен на програмата
act-eof-closed = Входът на програмата вече е затворен
act-eof-no-program = В избрания раздел за изпълнение не работи програма
act-stop-tasks = Спиране на фоновите процеси
act-no-tasks = Няма работеща фонова задача, която може да се спре
act-task-clone = Клониране на хранилище
act-task-remote = Отваряне на отдалечен проект
act-task-usages = Търсене на употреби
act-task-todo = Търсене на TODO бележки в проекта
act-task-console = Изпълнение на заявка от конзолата
act-task-assistant = AI асистентът отговаря
act-task-detail = { $task }: { $detail }
act-task-stopped = Спряно: { $task }
act-recompile = Повторно компилиране: { $name }
act-nothing-to-compile = Няма какво да се компилира: файлът не е в модул на Maven, Gradle, Cargo или Go

act-nothing-excluded = В избрания ред няма нищо изключено
act-nothing-to-exclude = В избрания ред няма какво да се изключи
act-no-usages-to-group = Няма резултат от търсенето на употреби за групиране
act-no-usages-to-export = Няма резултат от търсенето на употреби за изнасяне
act-exported =
    { $n ->
        [one] 1 употреба е изнесена в { $path }
       *[other] { $n } употреби са изнесени в { $path }
    }
act-nothing-to-show-source = Изберете файл или употреба, за да видите изходния код
act-scope-project = Файлове на проекта
act-scope-file = Този файл

act-looking-definition = Търсене на дефиницията…
act-definition-remote = Бързата дефиниция не е достъпна за отдалечен документ
act-no-answer = Езиковият сървър не отговори: { $why }
act-more-targets = Още { $n } не са показани; „Имплементации“ изброява всички
act-no-definition = Не е намерена дефиниция за показване.
act-definition-in-library = Дефиницията е в библиотечния клас { $classes }; бързата дефиниция показва само файлове на проекта
act-remote-test = „Към теста“ не е достъпно за отдалечен документ
act-remote-related = „Към свързан файл“ не е достъпно за отдалечен документ
act-remote-header = „Заглавен/изходен файл“ не е достъпно за отдалечен документ
act-not-of-project = { $name } не е файл на този проект
act-choose-test = Избор на тест за { $file } ({ $n })
act-choose-subject = Избор на тестван файл за { $file } ({ $n })
act-no-test = Не е намерен тест за { $file }
act-no-subject = Не е намерен тестван файл за { $file }
act-no-test-rule = „Към теста“ не знае правило за имена за { $file }
act-choose-related = Избор на свързан файл на { $file } ({ $n })
act-no-related = Не са намерени свързани файлове за { $file }
act-related-unknown = Не са известни свързани файлове за { $file }
act-choose-source = Избор на изходен файл за { $file } ({ $n })
act-choose-header = Избор на заглавен файл за { $file } ({ $n })
act-no-header = Не е намерен заглавен файл за { $file }
act-no-source = Не е намерен изходен файл за { $file }
act-no-header-source = „Заглавен/изходен файл“ важи за файлове на C, C++ и Objective-C; { $file } не е такъв
act-no-declaration = `{ $kind }` няма декларация, към която да се премине
act-doc-failed = Документацията не можа да се получи: { $why }
act-doc-opened = Отворено: { $url }
act-no-external-doc = Няма връзка към външна документация за символа при курсора
act-type-failed = Информацията за типа не можа да се получи: { $why }

act-local-branch = Изберете локален клон за преименуване
act-no-branch = HEAD не е на клон
act-commit-empty = Избраният къмит не променя файлове
act-commit-files = Файлове на { $commit }: { $subject }

act-folding = Собствени сгъваеми области
act-no-folding = В този файл няма собствени сгъваеми области
act-unwrap = Разопаковане/премахване
act-nothing-to-unwrap = Тук няма какво да се разопакова
act-no-gutter-icons = До този ред няма икони
act-inspect-needs-file = „Проверка на текущия файл“ има нужда от отворен в редактора файл.
act-run-inspection = Изпълнение на проверка по име
act-no-class-names = Няма имена на класове за предлагане
act-surround = Обграждане с жив шаблон
act-surround-region = Коментари region...endregion
act-surround-fold = Коментари <editor-fold...>
act-surrounded = Обградено с: { $template }
act-no-surround = В този файл няма живи шаблони за обграждане
act-no-lookup = „Извеждане на теглата на предложенията“ има нужда от отворен списък за допълване
act-weights = Теглата на { $n } предложения са копирани в клипборда
act-no-emoji = „Емотикони и символи“ е палитрата със знаци на macOS; тази система няма такава

act-format-needs-file = „Преформатиране на файла“ има нужда от отворен в редактора файл
act-format-file = Преформатиране на файла: { $name }
act-format-selection = Само избраният текст
act-format-changed = Само променените редове (Git)
act-format-imports = Оптимизиране на импортите
act-read-only = Файлът е само за четене
act-formatting = Преформатиране…
act-formatted = Преформатирано
act-formatted-ranges =
    { $n ->
        [one] Преформатирана е 1 променена област
       *[other] Преформатирани са { $n } променени области
    }
act-already-formatted = Вече е форматирано.
act-no-changed-lines = Няма променени редове за форматиране
act-format-failed = Преформатирането е неуспешно: { $why }
act-format-own-failed = Преформатирането е неуспешно: форматирането на Ferris IDEA за { $language } не промени нищо: { $why }
act-changed-meanwhile = Файлът междувременно се промени; нищо не е приложено
act-imports-not = импортите не са оптимизирани: { $why }
act-refreshed-host = Принудително опресняване: файловете на хоста са прочетени отново; състоянието им в Git идва през сесията
act-refreshed =
    { $n ->
        [one] Принудително опресняване: 1 отворен файл е сравнен с диска, състоянието на Git и конфигурациите за изпълнение са прочетени отново
       *[other] Принудително опресняване: { $n } отворени файла са сравнени с диска, състоянието на Git и конфигурациите за изпълнение са прочетени отново
    }
