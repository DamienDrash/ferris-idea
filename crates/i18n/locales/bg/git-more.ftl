### Анотации, история на къмити, резултати от база данни и копиране
### needs native review

git-run-not-started = Не е стартирано: { $name }
git-run-no-settings = няма папка за настройки
git-bad-regex = Невалиден регулярен израз: { $why }
git-blame-not-committed = без къмит
git-blame-no-editor = Отворете файл, за да го анотирате
git-blame-uncommitted = Още без къмит
git-blame-changed = Този ред е променен след последния къмит.
git-blame-click = Щракнете, за да видите къмита в Git лога
git-blame-no-repository = Не може да се анотира: { $file } не е в Git хранилище
git-blame-untracked = Не може да се анотира: { $file } не се следи от Git
git-blame-no-version = Не може да се анотира: { $file } още няма версия в къмит
git-blame-failed = Не може да се анотира { $file }: { $why }
git-history-empty = В историята на проекта още няма съобщения за къмит
git-history-no-remote = В отдалечен проект още няма история на съобщенията
git-history-unread = Историята на съобщенията ({ $file }) не е прочетена: { $why }. При следващия къмит започва празна
git-history-not-saved = Съобщението не беше добавено в историята ({ $file }): { $why }
git-db-copy-failed-at = Копирането спря с грешка при израз { $n }: { $why } ({ $statement })
git-db-copy-failed = Копиране: неуспешно: { $why }
git-db-copied = Таблицата е копирана
git-db-copied-rows =
    { $n ->
        [one] Таблицата е копирана: { $n } ред
       *[other] Таблицата е копирана: { $n } реда
    }
git-db-plan =
    { $n ->
        [one] План на { $first }: { $n } стъпка
       *[other] План на { $first }: { $n } стъпки
    }
git-db-plan-failed = План на { $first }: { $why }
git-db-compared = Сравнени `{ $source }` и `{ $target }`: разлики: { $differences }, изрази: { $statements }
git-db-compared-left = Сравнени `{ $source }` и `{ $target }`: разлики: { $differences }, изрази: { $statements }, пропуснати разрушителни: { $left }
git-db-next-transaction = Следващата транзакция не можа да започне: { $why }
git-db-committed =
    { $n ->
        [one] Записана е { $n } промяна
       *[other] Записани са { $n } промени
    }
git-db-change-failed = промяна { $n } е неуспешна, нищо не е променено: { $why }
git-db-nothing-changed = нищо не е променено: { $why }
git-db-exported = `{ $name }` е експортиран в { $path }
git-db-exported-with = `{ $name }` е експортиран в { $path } заедно с { $file }
git-db-exported-left = `{ $name }` е експортиран в { $path }; пропуснати: { $left }
git-db-exported-both = `{ $name }` е експортиран в { $path } заедно с { $file }; пропуснати: { $left }
