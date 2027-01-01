### Търсене и замяна във файловете
### needs native review

e4-find-in = В
e4-find-project = Проект
e4-find-directory = Папка
e4-find-open-files = Отворени файлове
e4-find-folder-hint = Папка спрямо проекта
e4-find-libraries = Библиотеки и игнорирани файлове
e4-find-title-replace = Замяна във файловете
e4-find-title = Търсене във файловете
e4-find-label = Търсене
e4-find-hint = Текст за търсене във всички файлове на проекта
e4-find-case = Различаване на регистъра
e4-find-words = Цели думи
e4-find-regex = Регулярен израз
e4-find-mask-hint = Файлове, напр. *.cpp
e4-find-replace = Замяна
e4-find-replace-all = Замяна на всички
e4-find-replacement-hint = Текст за замяна
e4-find-replace-note = „Замяна“ променя избраното съвпадение, „Замяна на всички“ – всяко. Отворените файлове се променят в редактора (незаписани, ⌘Z отменя), затворените се записват на диска.
e4-find-type = Въведете какво да се търси; съвпаденията се показват тук, групирани по файл. Tab преминава между полетата, ↑↓ и Enter отварят съвпадение.
e4-find-no-matches = Няма съвпадения в проекта
e4-find-matches =
    { $matches ->
        [one] { $matches }{ $plus } съвпадение
       *[other] { $matches }{ $plus } съвпадения
    }
e4-find-summary =
    { $found } в { $files ->
        [one] { $files } файл
       *[other] { $files } файла
    }
e4-find-left =
    { $n ->
        [one] { $n } файл не е променен
       *[other] { $n } файла не са променени
    }: не са от собствения код на проекта
e4-find-left-why =
    { $n ->
        [one] { $n } файл не е променен
       *[other] { $n } файла не са променени
    }: не са от собствения код на проекта ({ $why })
e4-own-outside = извън папката на проекта
e4-own-link = зад символна връзка
e4-own-vcs = данни на системата за версии
e4-own-ide = данни на IDE
e4-own-venv = във виртуална среда
e4-own-deps = в инсталираните зависимости
e4-own-build = резултат от компилацията
e4-own-excluded = в папка, изключена от проекта
e4-own-ignored = пренебрегнат от .gitignore
