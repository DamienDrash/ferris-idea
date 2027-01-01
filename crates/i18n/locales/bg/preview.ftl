### Прегледът до кода (SPEC-0394).
### needs native review

preview-area = Преглед
preview-of = Преглед на { $file }
preview-preparing = Прегледът се подготвя…
preview-none = Няма преглед за този файл
preview-too-large = Текстът е по-голям от { $limit }. Кодът е тук както винаги.
preview-too-slow = Четенето на текста трае твърде дълго. Кодът е тук както винаги.
preview-empty = { $file } е празен
preview-empty-detail = Каквото напишете в кода, се появява тук като готов документ.
preview-no-choice = Този файл няма преглед: Код, Разделено и Преглед са за Markdown, JSON, CSV и SVG.
preview-not-kept = Изборът не е запазен: { $why }
preview-setting = { $kind ->
    [markdown] Изглед на файловете Markdown
    [json] Изглед на файловете JSON
    [csv] Изглед на файловете CSV
   *[svg] Изглед на файловете SVG
}

preview-truth-none = Още нищо не се показва
preview-truth-nothing = Нищо от текста не се показва
preview-truth-typed = Показва написаното от вас, още незапазено
preview-truth-typed-short = Актуално, незапазено
preview-truth-saved = Показва сегашния текст, както е запазен
preview-truth-saved-short = Актуално
preview-cut = Само първите { $blocks } блока
preview-links = { $count ->
    [one] 1 връзка
   *[other] { $count } връзки
}

preview-divider = Линия между кода и прегледа
preview-divider-keys = Стрелките местят линията, Enter изравнява двете половини

preview-heading-level = Ниво { $level }
preview-task-done = готово
preview-task-open = за правене
preview-rule = Линия
preview-table = { $count ->
    [one] Таблица с 1 ред
   *[other] Таблица с { $count } реда
}
preview-block-cut = Показано е само началото.

preview-link-heading = Води до ред { $line }
preview-refused-long = адресът е твърде дълъг
preview-refused-invisible = адресът има невидими знаци
preview-refused-space = адресът има интервал или обратна наклонена черта
preview-refused-scheme = отварят се само уеб и имейл адреси
preview-refused-heading = няма такова заглавие
preview-refused-file = няма такъв файл
preview-refused-outside = води извън проекта
preview-refused-other = този адрес не се отваря

preview-show-pictures = Показване на изображенията
preview-pictures = { $count ->
    [one] 1 изображение
   *[other] { $count } изображения
}
preview-picture-not-loaded = Не е заредено: { $why }
preview-picture-web = от мрежата
preview-picture-not-here = на това място не се рисуват изображения
preview-picture-elsewhere = проектът е на друг компютър
preview-picture-too-many = изображенията в този документ заемат твърде много памет
preview-picture-outside = не е в проекта
preview-picture-unreadable = файлът не може да се прочете
preview-picture-large = файлът е по-голям от { $most } MiB
preview-picture-none = не е изображение PNG, JPEG, GIF, WebP или SVG
preview-picture-pixels = { $width } x { $height } пиксела са повече, отколкото прегледът рисува
preview-picture-damaged = изображението е повредено
preview-svg-line = ред { $line } не е правилно оформен XML
preview-svg-none = във файла няма рисунка
preview-svg-elements = рисунката има твърде много части
preview-svg-deep = рисунката е вложена твърде дълбоко
preview-svg-work = рисунката изисква твърде много работа

preview-as-tree = Дърво
preview-as-table = Таблица
preview-go-to-line = Към ред { $line }
preview-put-comma = Поставяне на запетаята
preview-separator-comma = Разделено със запетаи
preview-separator-semicolon = Разделено с точка и запетая
preview-separator-tab = Табулация
preview-separator-bar = Разделено с вертикални черти
preview-header-row = Първият ред е заглавен
preview-json-value = Липсва стойност
preview-json-key = Липсва име в кавички
preview-json-colon = Липсва двоеточие
preview-json-comma = Липсва запетая
preview-json-end = Липсва запетая или затваряща скоба
preview-json-open = Започнатото тук не е затворено
preview-json-escape = Тази екранираща последователност не е валидна
preview-json-after = След стойността не се очаква нищо
preview-json-fault = Грешка на ред { $line }
preview-json-nothing = Преди ред { $line } няма какво да се покаже.
preview-json-many = Текстът има повече от { $most } стойности. Кодът е на мястото си, както винаги.
preview-json-deep = Текстът е вложен на повече от { $most } нива. Кодът е на мястото си, както винаги.
preview-json-again = името се повтаря
preview-json-not-strict = Не е строг JSON
preview-json-value-column = Стойност
preview-no-table = Няма списък за таблица
preview-no-table-detail = Изберете списък в дървото, после Таблица.
preview-empty-data = Това, което пишете в кода, се появява тук.
preview-column = Колона { $number }
preview-cell-missing = не е зададено
preview-more-rows = Останалите редове не се показват
preview-csv-open = Кавичката от ред { $line } не е затворена
preview-truth-older = По-старо от текста, отпреди грешката
preview-truth-older-short = По-старо от текста
preview-truth-part = Само това преди грешката
preview-truth-part-short = Само част
preview-rows = { $count ->
    [one] 1 ред
   *[other] { $count } реда
}
preview-more-columns = { $count ->
    [one] 1 колона не се показва
   *[other] { $count } колони не се показват
}
preview-csv-uneven = { $count ->
    [one] 1 клетка, различно от заглавния ред
   *[other] { $count } клетки, различно от заглавния ред
}

preview-truth-disk = Показва файла на диска
preview-fit = Побиране
preview-own-size = Собствен размер, 100 %
preview-smaller = По-малко
preview-larger = По-голямо
preview-picture-first = Първото изображение от анимация
preview-svg-left-out = { $count ->
    [one] 1 външно изображение е пропуснато
   *[other] { $count } външни изображения са пропуснати
}
preview-svg-fault = Текстът не е правилно оформен XML
preview-svg-nothing = Рисунката се появява, щом текстът стане цял.
preview-only-picture = Изображението няма текст за показване.

show-as-name = Показване на файла като: { $view }
show-as-title = Показване на { $file } като
show-as-code = Код
show-as-code-line = Само текстът, както е написан
show-as-split = Разделено
show-as-split-line = Текстът и готовият резултат заедно
show-as-preview = Преглед
show-as-preview-line = Само готовият резултат
show-as-off = Изключване на прегледите
show-as-off-line = Премахва този бутон и клавишите му. Настройките ги връщат
previews-off = Прегледите са изключени: без бутон, без клавиши, без записи в менюто. Настройките ги включват отново.
previews-back = Прегледите са отново тук, каквито бяха.
previews-undo = Отмяна

preview-json-names = { $count ->
    [one] {"{"}1 име{"}"}
   *[other] {"{"}{ $count } имена{"}"}
}
preview-json-entries = { $count ->
    [one] [1 запис]
   *[other] [{ $count } записа]
}
