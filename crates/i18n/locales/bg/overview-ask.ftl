### „Чака ви“ в прегледа: искания на агентите и отговорите им (SPEC-0392, поведения 13 до 19).
### needs native review

overview-ask-title = Чака ви ({ $count })
overview-ask-new = { $who } ви чака

overview-ask-command = { $agent } иска да изпълни команда
overview-ask-edit = { $count ->
    [one] { $agent } иска да промени 1 файл
   *[other] { $agent } иска да промени { $count } файла
}
overview-ask-more-files = { $count ->
    [one] и още 1 файл
   *[other] и още { $count } файла
}
overview-ask-other = { $agent } иска вашето одобрение
overview-ask-question = { $agent } има въпрос
overview-ask-sign-in = { $agent } има нужда да влезете
overview-ask-error = { $agent } спря с грешка
overview-ask-in = в { $folder }
overview-ask-in-project = в { $folder }, папката на проекта
overview-ask-in-copy = в { $folder }, собственото работно копие на задачата
overview-ask-refused-before = В този ход отказахте подобно искане.
overview-ask-hidden = Част от тази команда не може да се покаже тук: тайна или невидим знак. Решете в задачата.

overview-ask-allow = Разреши веднъж
overview-ask-refuse = Не разрешавай
overview-ask-show-all = Покажи всичките { $count } реда
overview-ask-open = Отвори задачата
overview-ask-review = Прегледай промяната
overview-ask-answer = Отговори в задачата
overview-ask-sign-in-there = Влез в задачата

overview-ask-only-you-click = Само вие можете да одобрите: щракнете, за да разрешите. Точно тази команда се изпълнява веднъж.
overview-ask-only-you-space = Само вие можете да одобрите: щракнете или натиснете интервал два пъти. Точно тази команда се изпълнява веднъж.
overview-ask-only-you-system = Само вие можете да одобрите: щракнете или натиснете интервал и потвърдете системната проверка. Точно тази команда се изпълнява веднъж.
overview-ask-not-yet = още не е активно
overview-ask-not-active = „Разреши веднъж“ още не беше активно: списъкът току-що се промени. Щракнете отново.
overview-ask-not-in-view = Нищо не беше разрешено: искането не се виждаше изцяло. Прегледайте го и натиснете отново.
overview-ask-too-tall = Нищо не беше разрешено: тази команда е по-висока от списъка. Разрешете я в задачата.
overview-ask-pointer-only = Разрешаването изисква щракване. При тази настройка клавишите не одобряват.
overview-ask-not-from-keyboard = Клавиши, изпратени от програма, не одобряват. Натиснете интервал на клавиатурата или щракнете.
overview-ask-not-enter = Enter никога не одобрява. Натиснете интервал два пъти или щракнете.
overview-ask-too-soon = Разрешаването още не е активно: изчакайте малко и натиснете интервал.
overview-ask-space-again = Натиснете интервал отново до 2 секунди, за да разрешите.
overview-ask-system = Ferris IDEA: разрешете на { $agent } да изпълни { $command } веднъж
overview-ask-system-open = Потвърдете в диалога на системата…
overview-ask-system-not-passed = Системната проверка не беше премината. Нищо не беше разрешено.
overview-ask-system-failed = Системната проверка не можа да се изпълни: { $why }

overview-ask-allowed = Разрешихте веднъж: { $command }
overview-ask-refused = Не го разрешихте.
overview-ask-gone = Това искане вече го няма
overview-ask-over = Вече не ви чака
overview-ask-stop-all = Спиране на всички агенти
overview-ask-resume = Продължаване на агентите
