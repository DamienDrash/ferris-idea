### Изгледът за сливане (SPEC-0101).
### needs native review

merge-title = Конфликти при сливане
merge-result = Резултат

merge-yours-branch = Ваши ({ $branch })
merge-yours-rebased = Ваши (при rebase)
merge-yours-head = Ваши (HEAD)
merge-theirs = Чужди
merge-theirs-rebase = Чужди (цел на rebase)

merge-resolve-simple = Решаване на простите
merge-accept-left = Приемане на лявата
merge-accept-right = Приемане на дясната
merge-take-left = Взимане на лявата страна на област { $n }
merge-take-right = Взимане на дясната страна на област { $n }
merge-ignore-left = Пренебрегване на лявата страна на област { $n }
merge-ignore-right = Пренебрегване на дясната страна на област { $n }

merge-no-simple = Няма прости конфликти
merge-simple-resolved =
    { $n ->
        [one] 1 прост конфликт е решен
       *[other] { $n } прости конфликта са решени
    }
merge-no-next = Няма промяна след тази
merge-no-previous = Няма промяна преди тази
merge-still-open =
    { $n ->
        [one] 1 конфликт все още е отворен
       *[other] { $n } конфликта все още са отворени
    }
merge-take-first = Първо изберете страна или редактирайте резултата
merge-all-resolved = Всички конфликти са решени
merge-open-of = { $open } от { $all } конфликта отворени
merge-changes =
    { $n ->
        [one] 1 промяна
       *[other] { $n } промени
    }
merge-changes-ignored =
    { $n ->
        [one] 1 промяна ({ $ignored } пренебрегнати)
       *[other] { $n } промени ({ $ignored } пренебрегнати)
    }

merge-ask-close =
    { $n ->
        [one] Избори или редакции в 1 файл не са приложени. Да се затвори ли и да се отхвърлят?
       *[other] Избори или редакции в { $n } файла не са приложени. Да се затвори ли и да се отхвърлят?
    }
merge-ask-close-yes = Отхвърляне и затваряне (D)
merge-ask-markers = Резултатът все още съдържа маркери за конфликт (<<<<<<<, =======, >>>>>>>). Да се приложи ли така?
merge-ask-markers-yes = Прилагане въпреки това (A)
merge-ask-no = Продължаване на решаването
