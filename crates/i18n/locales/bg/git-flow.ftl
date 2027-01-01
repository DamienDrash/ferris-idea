### Git операции в лентата за състоянието
### needs native review

git-files-more = { $shown } и още { $count }
git-note-restored = локалните промени са възстановени от stash на интелигентния checkout
git-note-waits-rebase = локалните промени са отложени в stash „{ $stash }“, докато rebase приключи
git-note-waits-merge = локалните промени са отложени в stash „{ $stash }“, докато сливането приключи
git-note-kept = локалните промени остават в stash „{ $stash }“: има конфликт
git-note-saved = локалните промени първо са записани: { $files }
git-checked-out-in = извлечен е { $branch }
git-host-continue = { $report }; продължете в терминал на хоста
git-checked-out = Извлечен е { $branch }
git-checked-out-unsaved = Извлечен е { $branch }; незаписаният текст дойде с него: { $files }
git-checkout-failed = Checkout: неуспешно: { $why }
git-both-here = Двете версии: тук и „{ $branch }“
git-switch-unsaved = Без превключване: { $files } не можа да се запише
git-created-tag = Създаден е етикет { $name } при { $short }
git-created-branch = Създаден е клон { $name } при { $short }
git-new-tag-failed = Нов етикет: неуспешно: { $why }
git-new-branch-failed = Нов клон: неуспешно: { $why }
git-commit-choose = Изберете файловете за „{ $message }“ и направете къмит
git-fixup-failed = Fixup…: неуспешно: { $why }
git-squash-failed = Squash в…: неуспешно: { $why }
git-copied-revision = Копирана е ревизия { $short }
git-copied-patch = { $short } е копиран като patch
git-patch-failed = Копиране като patch: неуспешно: { $why }
git-no-file-changed = { $short } не променя файлове
git-show-diff-failed = Показване на разликите: неуспешно: { $why }
git-files-at = Файлове при { $short }
git-rebase-empty = Интерактивен rebase: няма къмити след основата
git-vault-unused = трезорът не е използван: { $why }
git-vault-outcome = { $report } · трезор: { $outcome }
git-favourite = { $name } е отбелязан като любим
git-unfavourite = { $name } вече не е любим
git-favourite-failed = Любимите не можаха да се запишат: { $why }
git-copied-branch = Копирано е името на клона { $branch }
git-no-branch = HEAD не е на клон
git-no-update-yet = Още няма обновяване в тази сесия
git-open-file-first = Първо отворете файл от хранилището
git-added = { $path } е добавен в Git
git-add-failed = Добавяне: неуспешно: { $why }
git-rollback-failed = Връщане назад: неуспешно: { $why }
git-rollback-nothing = Няма промени за връщане
git-rolled-back =
    { $n ->
        [one] Върнат { $n } файл
       *[other] Върнати { $n } файла
    }
git-deleted-by-update = { $path } беше изтрит от обновяването
git-why-error = git съобщи за грешка
git-why-no-answer = няма отговор
git-why-credentials-host = отдалеченото хранилище изисква данни за достъп; настройте SSH ключ или credential helper на { $host }
