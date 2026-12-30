### Git операции, при които може да се загуби работа: принудителен push, reset, връщане назад, изтриване на клон или stash.
### needs native review

git-asks-push-title = Push на { $branch } → { $remote }/{ $target }
git-asks-push-title-new = Push на { $branch } → { $remote }/{ $target } (нов)
git-asks-push-title-upto = Push на { $branch } до { $commit } → { $remote }/{ $target }
git-asks-push-title-upto-new = Push на { $branch } до { $commit } → { $remote }/{ $target } (нов)
git-asks-push = Push
git-asks-push-none = Няма къмити за push (към последния fetch)
git-asks-push-target = Целеви клон
git-asks-push-tags = Push на таговете (⌥T)
git-asks-push-force = Принудителен push, само без промени след последния fetch (⌥F)
git-asks-push-forced = Принудителен push
git-asks-push-force-off = Принудителният push е изключен в Настройки › Version Control
git-asks-push-force-protected = { $branch } е защитен клон и за него никога не се прави принудителен push (Настройки › Version Control)
git-asks-cancel = Отказ

git-asks-update-title = Обновяване на проекта
git-asks-update-merge = Сливане на входящите промени в текущия клон (⌥M)
git-asks-update-rebase = Rebase на текущия клон върху входящите промени (⌥R)
git-asks-update-reset =
    { $n ->
        [0] Reset на текущия клон до неговия upstream (няма локални къмити за губене) (⌥E)
        [one] Reset на текущия клон до неговия upstream със загуба на 1 локален къмит (⌥E)
       *[other] Reset на текущия клон до неговия upstream със загуба на { $n } локални къмита (⌥E)
    }
git-asks-update-note = Локалните промени се скътват (stash) преди rebase или reset и после се връщат. Enter обновява, Escape отказва.
git-asks-update = Обновяване

git-asks-rollback-choose = Връщане назад: отметнете файловете
git-asks-rollback-one = Да се върнат ли назад промените в { $file }?
git-asks-rollback-many =
    { $n ->
        [one] Да се върнат ли назад промените в { $n } файл?
       *[other] Да се върнат ли назад промените в { $n } файла?
    }
git-asks-rollback-files =
    { $n ->
        [one] Връщане назад на 1 файл
       *[other] Връщане назад на { $n } файла
    }
git-asks-rollback-lost =
    { $n ->
        [one] Да се върне ли 1 файл към последния къмит? Локалните промени се губят.
       *[other] Да се върнат ли { $n } файла към последния къмит? Локалните промени се губят.
    }
git-asks-rollback-added = Изтриване на локалните копия на добавените файлове
git-asks-rollback = Връщане назад
git-asks-rollback-more = { $files } и още { $n }
git-asks-rollback-unkept = Локалната история не може да запази текста на тези файлове, затова нищо не е върнато назад. Ако продължите, той се губи окончателно: { $files }
git-asks-rollback-anyway = Връщане назад въпреки това

git-asks-merged = „{ $branch }“ е слят в „{ $into }“
git-asks-branch-keep = Запазване на „{ $branch }“
git-asks-branch-delete = Изтриване на клона „{ $branch }“

git-asks-stash-changes = Скътване на промените (stash)
git-asks-stash-untracked = Скътване на промените с неследените файлове (stash)
git-asks-stash-none = Няма скътани промени (stash)
git-asks-stash-keys = Скътани промени (stash) · Enter прилага, Shift+Enter прилага и изтрива, ⌘D показва промените, Delete изтрива

git-asks-rebase-title = Интерактивен rebase върху { $base }
git-asks-rebase-no-earlier = { $commit } няма по-ранен къмит за { $action }
git-asks-rebase-no-message = reword на { $commit } изисква съобщение
git-asks-rebase-message = Ново съобщение
git-asks-rebase-keys = P pick · R reword · S squash · F fixup · D drop · ⌥↑/⌥↓ преместване · Tab файлове · Enter стартира · Escape отказва
git-asks-rebase-start = Начало на rebase
git-asks-rebase-reading = Къмитът се чете…
git-asks-rebase-committer = къмитнат от { $name }
git-asks-rebase-diff-keys = { $path } — F7/⇧F7 следваща/предишна промяна, Escape затваря

git-asks-delete-branch = Изтриване
git-asks-abort-rebase = Прекратяване на rebase
git-asks-abort-cherry-pick = Прекратяване на cherry-pick
git-asks-abort-merge = Прекратяване на сливането

git-asks-log-reset = Reset на текущия клон дотук…
git-asks-log-reset-title = Reset на { $branch } до { $commit }
git-asks-log-soft = Soft — промените остават подготвени (staged)
git-asks-log-mixed = Mixed — промените остават, но не са подготвени (unstaged)
git-asks-log-hard = Hard — промените се отхвърлят (преди това се скътват в stash)
git-asks-log-keep = Keep — локалните промени остават; отказ, ако се сблъскват
git-asks-log-drop = Премахване на къмита
