### AI асистентът откъм редактора: прикачване, вмъкване и споделяне (SPEC-0369).
### needs native review

ai-ide-session-gone = тази сесия вече не се предлага
ai-ide-not-yet = { $file } още не съществува
ai-ide-opened = Отворен е { $url }
ai-ide-open-to-attach = Отворете файл, за да го прикачите
ai-ide-select-to-attach = Маркирайте текст, за да го прикачите
ai-ide-open-to-put = Отворете файл, в който да отиде кодът
ai-ide-select-to-replace = Първо маркирайте в редактора кода за заместване
ai-ide-open-to-apply = Отворете файла, към който да се приложи кодът
ai-ide-selection = { $file } (селекция)
ai-ide-not-open = Файлът вече не е отворен
ai-ide-changed = Файлът е променен след прегледа; натиснете отново „Прилагане“ за новите разлики
ai-ide-applied = Приложено към { $file }; „Отмяна“ го връща
ai-ide-select-code = Маркирайте код в редактора, за да го прикачите
ai-ide-no-commit = Проектът няма Git ревизия за прикачване
ai-ide-structure =
    Структура на проекта · { $n ->
        [one] { $n } файл
       *[other] { $n } файла
    }
ai-ide-off = AI асистентът е изключен; включете го в Настройки › Инструменти › AI асистент
ai-ide-attach-to = Прикачване към чата
ai-ide-no-text = { $file } не е текстов файл; нищо не е прикачено
ai-ide-commit = Ревизия { $hash } · { $subject }
ai-ide-no-such-commit = Git няма ревизия { $hash }
ai-ide-no-terminal = Няма отворен раздел на терминала
ai-ide-terminal-empty = Терминалът не показва нищо за прикачване
ai-ide-foreign-terminal = Терминал на друг човек или устройство не се споделя с чата
ai-ide-shared = Този раздел е споделен с AI чата, докато не спрете споделянето
ai-ide-unshared = Този раздел вече не е споделен с AI чата
ai-ide-private = Този раздел е личен: нищо от него не отива в чата
ai-ide-no-output = Прозорецът „Изпълнение“ не показва изход
ai-ide-run = Изпълнение „{ $name }“
ai-ide-select-failed = Първо изберете неуспешен тест
ai-ide-test = Тест { $name }
ai-ide-no-problems = Няма проблеми за прикачване
ai-ide-problems-file = Проблеми { $file }
ai-ide-problems-many = Проблеми { $file } · { $n }
ai-ide-problems = Проблеми · { $n }
ai-ide-no-repo = Проектът не е Git хранилище
ai-ide-no-changes = Няма промени спрямо HEAD
ai-ide-diff =
    Git разлики · { $files ->
        [one] { $files } файл
       *[other] { $files } файла
    }
ai-ide-inserted-terminal = Вмъкнато в терминала; натиснете Enter за изпълнение
ai-ide-no-cache = Няма кеш папка за журнала на агента
ai-ide-log-failed = Журналът на агента не може да бъде записан: { $why }
ai-ide-turn-gone = Ход { $turn } вече не се пази
ai-ide-replaced-in = Селекцията в { $file } е заместена; „Отмяна“ го връща
ai-ide-inserted-into = Вмъкнато в { $file }; „Отмяна“ го връща
ai-ide-no-stderr = Засега няма нищо в стандартния изход за грешки.
