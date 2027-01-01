### Списъци с промени в лентата за състоянието
### needs native review

git-list-none-selected = Първо изберете списък с промени или негов файл
git-list-none-to-delete = Първо изберете списъка за изтриване
git-list-nothing-to-move = Не е избрано нищо за преместване
git-list-no-remote = В отдалечен проект още няма списъци с промени
git-list-last-stays = Последният списък с промени остава
git-list-already-active = „{ $list }“ е активният списък
git-list-created = Създаден е списък „{ $list }“
git-list-created-active = Списък „{ $list }“ е създаден и активиран
git-list-renamed = Списък „{ $old }“ е преименуван на „{ $new }“
git-list-renamed-active = Списък „{ $old }“ е преименуван на „{ $new }“ и активиран
git-list-active-now = „{ $list }“ вече е активният списък
git-list-unchanged = Списък „{ $list }“ е непроменен
git-list-deleted = Списък „{ $list }“ е изтрит
git-list-deleted-moved =
    { $n ->
        [one] Списък „{ $list }“ е изтрит; { $n } файл е преместен в „{ $to }“
       *[other] Списък „{ $list }“ е изтрит; { $n } файла са преместени в „{ $to }“
    }
git-list-replaced = Списък „{ $list }“ е заменен с „{ $other }“: проектът пази един списък
git-list-nothing-moved = Нищо не е преместено: файловете вече са в „{ $to }“
git-list-moved =
    { $n ->
        [one] { $n } файл е преместен в „{ $to }“
       *[other] { $n } файла са преместени в „{ $to }“
    }
git-list-moved-new =
    { $n ->
        [one] { $n } файл е преместен в новия списък „{ $to }“
       *[other] { $n } файла са преместени в новия списък „{ $to }“
    }
git-list-why-not-a-file = не е обикновен файл или не може да се прочете
git-list-why-too-large = по-голям е от { $max } MiB
git-list-why-broken = съдържанието му не е списък със списъци с промени
git-list-why-version = форматът му е версия { $version }, тази Ferris IDEA чете версия { $reads }
git-list-unread-kept = Списъците с промени ({ $file }) не са прочетени: { $why }. Файлът остава както е и списъците не могат да се променят
git-list-unread-replaced = Списъците с промени ({ $file }) не са прочетени: { $why }. Следващата промяна в списък ще замени файла
git-list-kept = Списъците с промени не могат да се променят: { $file } остава както е, { $why }
git-list-not-saved = Списъците с промени не са записани ({ $file }): { $why }
