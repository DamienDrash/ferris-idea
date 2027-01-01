### The questions and notices about closing a window and quitting: what ends and what stays
### (SPEC-0261, SPEC-0369 behaviour 14).
### protected: bundled texts only
### needs native review
f3-quit-running = Все още работят и ще бъдат прекратени при изход от Ferris IDEA:
f3-quit-stop-question = Да се спрат ли работещите процеси и да се излезе?
f3-quit-stop = Спиране и изход
f3-quit-save-question = Да се запазят ли промените преди изход?
f3-quit-save = Запазване на всичко и изход
f3-quit-discard = Изход без запазване
f3-quit-confirm = Изход от Ferris IDEA?
f3-quit = Изход
f3-more = и още { $count }
f3-close-running = Все още работят и ще бъдат прекратени при затваряне на прозореца:
f3-close-stop-question = Да се спрат ли работещите процеси и да се затвори?
f3-close-stop = Спиране и затваряне
f3-close-save-question-one = Да се запазят ли промените преди затваряне на { $project }?
f3-close-save-question-many = Да се запазят ли промените преди затваряне на { $count } проекта?
f3-close-save = Запазване на всичко и затваряне
f3-close-discard = Затваряне без запазване
f3-unsaved-files = { $count ->
    [one] 1 файл не е запазен
   *[other] { $count } файла не са запазени
}
f3-unsaved-remote = { $count ->
    [one] 1 отдалечен файл не е запазен
   *[other] { $count } отдалечени файла не са запазени
}
f3-save-all = Запазване на всички
f3-dont-save = Без запазване
f3-work-run = { $project }: конфигурация за изпълнение „{ $name }“
f3-work-debug = { $project }: сесия за дебъгване „{ $name }“
f3-work-statement = { $project }: заявка към базата данни
f3-pending = междувременно се появи незавършена работа: { $what }
f3-not-saved = незапазени: { $what }
f3-nothing-closed = Нищо не беше затворено
f3-did-not-quit = Ferris IDEA не беше затворена
f3-not-started = Не е стартирано: { $name } продължава да работи
