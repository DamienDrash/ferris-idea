### Лентата с въпросите в прозореца „AI Chat“ (SPEC-0363).
### protected: bundled texts only
### needs native review

ai-dock-key-pointer-only = Разрешаването изисква щракване. При тази настройка клавишите не одобряват.
ai-dock-key-from-program = Клавиши, изпратени от програма, не одобряват. Натиснете интервал на клавиатурата или щракнете.
ai-dock-key-not-enter = Enter никога не одобрява. Натиснете интервал два пъти или щракнете.
ai-dock-key-too-soon = Разрешаването още не е активно: изчакайте малко и натиснете интервал.
ai-dock-hint-pointer = Одобрявате само Вие: щракнете, за да разрешите.
ai-dock-hint-space = Одобрявате само Вие: щракнете или натиснете интервал два пъти.
ai-dock-hint-system = Одобрявате само Вие: щракнете или натиснете интервал и потвърдете в системната проверка.
ai-dock-platform-windows = Windows не съобщава на Ferris IDEA дали клавишът идва от клавиатурата, или от друга програма; клавишите от собствения UI драйвер на Ferris IDEA се отхвърлят.
ai-dock-platform-wayland = При Wayland Ferris IDEA не може да различи клавишите от клавиатурата от тези, изпратени от друга програма (при X11 може); клавишите от собствения UI драйвер на Ferris IDEA се отхвърлят.
ai-dock-press-again-note = Натиснете отново интервал до 2 секунди, за да разрешите.

ai-dock-check-confirm = Потвърдете в диалоговия прозорец на системата…
ai-dock-check-changed = Искането се промени междувременно; нищо не беше разрешено.
ai-dock-check-refused = Системната проверка не беше премината; нищо не беше разрешено.
ai-dock-check-cancelled = Системната проверка беше отменена; нищо не беше разрешено.
ai-dock-check-failed = Системната проверка не можа да се изпълни: { $why }
ai-dock-allow-inactive = „Разреши веднъж“ още не е активно: искането току-що се промени. Щракнете отново.
ai-dock-button-inactive = Този бутон още не е активен: лентата току-що се промени. Щракнете отново.
ai-dock-opened = Отворено в браузъра Ви.
ai-dock-copied-command = Командата е копирана
ai-dock-copied-link = Връзката е копирана.

ai-dock-type-answer = Въведете отговора си в полето за съобщения по-долу.
ai-dock-asks-you = { $name } Ви пита
ai-dock-show-terminal = Покажи терминала
ai-dock-terminal-waits = Claude Code чака отговора Ви в своя терминал
ai-dock-pager = { $at } от { $n }
ai-dock-previous = Предишно искане
ai-dock-next = Следващо искане
ai-dock-details = Подробности
ai-dock-hide-details = Скрий подробностите

ai-dock-wants-command = { $name } иска да изпълни команда
ai-dock-wants-delete = { $name } иска да изтрие файл
ai-dock-wants-move = { $name } иска да премести файл
ai-dock-wants-edit =
    { $files ->
        [one] { $name } иска да редактира { $files } файл
       *[other] { $name } иска да редактира { $files } файла
    }
ai-dock-wants-read = { $name } иска да прочете файл
ai-dock-wants-fetch = { $name } иска да изтегли от мрежата
ai-dock-wants-search = { $name } иска да търси
ai-dock-wants-approval = { $name } иска Вашето одобрение
ai-dock-calls-it = { $name } го нарича: { $title }
ai-dock-refused-similar = В този ход отказахте подобно искане.
ai-dock-in-folder = в { $folder }
ai-dock-in-project = в { $folder }, папката на проекта
ai-dock-copy-command = Копирай командата
ai-dock-line-added = ред { $n }, добавен: { $text }
ai-dock-line-removed = ред { $n }, премахнат: { $text }
ai-dock-line-unchanged = ред { $n }, непроменен: { $text }
ai-dock-more-lines =
    { $more ->
        [one] още { $more } ред
       *[other] още { $more } реда
    }

ai-dock-scope-command = „Разреши веднъж“ изпълнява точно тази команда един път. За следващата пита отново.
ai-dock-scope-edit = „Разреши веднъж“ важи само за тази редакция. Следващия път пита отново.
ai-dock-scope-request = „Разреши веднъж“ важи само за това искане. Следващия път пита отново.
ai-dock-may-not-ask-again = { $name } може да не пита отново за това.
ai-dock-standing = { $name } предлага и постоянни одобрения; Ferris IDEA пита всеки път.
ai-dock-agent-label = Надпис от { $name }: { $label }

ai-dock-dont-allow = Не разрешавай
ai-dock-dont-allow-why = Не разрешавай и кажи защо…
ai-dock-allow-once = Разреши веднъж
ai-dock-press-again-allow = Пак интервал за разрешаване
ai-dock-allow-spoken-pointer = Разреши веднъж – одобрявате само Вие; щракнете
ai-dock-allow-spoken-space = Разреши веднъж – одобрявате само Вие; щракнете или натиснете интервал два пъти
ai-dock-allow-spoken-system = Разреши веднъж – одобрявате само Вие; щракнете или натиснете интервал и потвърдете
ai-dock-not-yet-active = още не е активен
ai-dock-tell-why = Кажете на { $name } защо (по желание)
ai-dock-send-refusal = Не разрешавай и изпрати
ai-dock-cancel = Отказ

ai-dock-presence-run = Ferris IDEA: разрешаване на { $name } еднократно да изпълни { $command }
ai-dock-presence-edit = Ferris IDEA: разрешаване на { $name } еднократно да редактира { $path }
ai-dock-presence-edit-files =
    { $files ->
        [one] Ferris IDEA: разрешаване на { $name } еднократно да редактира { $files } файл
       *[other] Ferris IDEA: разрешаване на { $name } еднократно да редактира { $files } файла
    }
ai-dock-presence-other = Ferris IDEA: еднократно разрешение за { $name }: { $title }
ai-dock-presence-open = Ferris IDEA: отваряне на { $host } за { $name }
ai-dock-presence-sign-in = Ferris IDEA: влизане в { $name } чрез { $method }

ai-dock-keychain = { $name } може да чете ключодържателя Ви за влизане.
ai-dock-signing-in = Влизане чрез { $method }… Довършете го там, където { $name } го отвори.
ai-dock-wants-open = { $name } иска да отвори: { $host }
ai-dock-press-again-open = Пак интервал за отваряне
ai-dock-open-browser = Отвори в браузъра
ai-dock-open-spoken = Отваряне на { $host } в браузъра Ви
ai-dock-copy-link = Копирай връзката
ai-dock-cancel-sign-in = Отмяна на влизането
ai-dock-needs-sign-in = { $name } иска да влезете
ai-dock-sign-in-failed = Влизането чрез { $method } не бе успешно: { $why }.
ai-dock-choose-how = Изберете начин. { $name } отваря собствено влизане; Ferris IDEA никога не вижда паролата или ключа Ви.
ai-dock-retry = Нов опит: { $method }
ai-dock-sign-in = Влизане: { $method }
ai-dock-press-again-sign-in = Пак интервал за влизане
ai-dock-more-ways = Още начини ({ $n })
