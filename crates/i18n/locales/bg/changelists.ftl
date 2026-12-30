### Списъци с промени в инструменталния прозорец за къмит (SPEC-0335).
### needs native review

changelists-new = Нов списък с промени…
changelists-edit = Редактиране на списъка с промени…
changelists-set-active = Задаване като активен списък с промени
changelists-delete = Изтриване на списъка с промени
changelists-move = Преместване в друг списък с промени…

changelists-ask-new = Нов списък с промени
changelists-ask-edit = Редактиране на списъка с промени „{ $list }“
changelists-ask-delete =
    { $n ->
        [one] Да се изтрие ли списъкът с промени „{ $list }“? Неговият 1 файл ще бъде преместен в активния списък.
       *[other] Да се изтрие ли списъкът с промени „{ $list }“? Неговите { $n } файла ще бъдат преместени в активния списък.
    }
changelists-ask-delete-active-empty = Да се изтрие ли активният списък с промени „{ $list }“? Изберете списъка, който да стане активен:
changelists-ask-delete-active =
    { $n ->
        [one] Да се изтрие ли активният списък с промени „{ $list }“? Изберете списъка, в който да се премести неговият 1 файл; той става активен:
       *[other] Да се изтрие ли активният списък с промени „{ $list }“? Изберете списъка, в който да се преместят неговите { $n } файла; той става активен:
    }
changelists-ask-move =
    { $n ->
        [one] Преместване на 1 файл в списъка с промени:
       *[other] Преместване на { $n } файла в списъка с промени:
    }
changelists-create = Създаване
changelists-move-files = Преместване
changelists-is-new = Нов
changelists-make-active = Да стане активен
changelists-files =
    { $n ->
        [one] 1 файл
       *[other] { $n } файла
    }

changelists-name-blank = Списъкът с промени трябва да има име
changelists-name-long = Името на списък с промени има най-много { $max } знака
changelists-name-control = Името на списък с промени не може да съдържа управляващи знаци
changelists-name-taken = Вече има списък с промени „{ $list }“
changelists-unknown = Няма списък с промени „{ $list }“
changelists-too-many = Един проект има най-много { $max } списъка с промени
changelists-needs-active = За изтриване на активния списък трябва да се посочи кой списък става активен
changelists-same-list = Изтриваният списък с промени не може да стане активен
