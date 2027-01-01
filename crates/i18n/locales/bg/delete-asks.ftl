### Въпросът преди изтриване на файлове (SPEC-0275, поведения 6 и 25).
### needs native review

delete-asks-title = Изтриване
delete-asks-cancel = Отказ
delete-asks-kept = Изтритите файлове остават в локалната история.
delete-asks-file = Да се изтрие ли файлът „{ $name }“?
delete-asks-empty-folder = Да се изтрие ли празната папка „{ $name }“?
delete-asks-folder =
    Да се изтрие ли папката „{ $name }“ с { $files ->
        [one] 1 файл
       *[other] { $files } файла
    } и { $dirs ->
        [one] 1 папка
       *[other] { $dirs } папки
    }?
delete-asks-items =
    Да се изтрият ли { $n } елемента: { $files ->
        [one] 1 файл
       *[other] { $files } файла
    } и { $dirs ->
        [one] 1 папка
       *[other] { $dirs } папки
    }?
delete-asks-anyway = Изтриване въпреки това
delete-asks-usages =
    { $n ->
        [one] Безопасно изтриване на { $name }: 1 употреба
       *[other] Безопасно изтриване на { $name }: { $n } употреби
    }
delete-asks-occurrences =
    { $n ->
        [one] Безопасно изтриване на { $name }: 1 срещане в текста
       *[other] Безопасно изтриване на { $name }: { $n } срещания в текста
    }
delete-asks-mentions =
    { $n ->
        [one] Безопасно изтриване на { $name }: 1 споменаване
       *[other] Безопасно изтриване на { $name }: { $n } споменавания
    }
