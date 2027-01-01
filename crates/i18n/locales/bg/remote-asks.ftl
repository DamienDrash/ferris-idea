### Въпроси за хост: доверие към проекта му, сравняване на цифрите, отваряне на порт на база данни, изтриване и презаписване там (SPEC-0121, SPEC-0281, SPEC-0282).
### needs native review

remote-asks-trust-off = { $name } на { $host } не е доверен: нищо от него не се изпълнява на хоста — конфигурациите за изпълнение и Git hooks се пропускат, езиковите сървъри работят в безопасната си конфигурация
remote-asks-trust = Доверяване на { $folder } на { $host }? Конфигурациите за изпълнение, Git hooks и скриптовете за изграждане там ще могат да изпълняват код на хоста
remote-asks-trust-yes = Довери се на проекта
remote-asks-trust-no = Остани в безопасен режим
remote-asks-trusted = Проектът е доверен на { $host }
remote-asks-trust-failed = Проектът на { $host } не можа да бъде доверен: { $why }

remote-asks-pair = Сдвояване с { $address }?
remote-asks-digits = Сравнете тези цифри с показаните от хоста: { $digits }
remote-asks-key = Ключ на хоста { $fingerprint }. Потвърдете само ако и двете съвпадат.
remote-asks-digits-match = Цифрите съвпадат
remote-asks-cancel = Отказ
remote-asks-declined = сдвояването е отказано; нищо не е запазено

remote-asks-database = Порт { $port } изглежда като база данни: пренасочен порт е достъпен за всеки потребител на този компютър
remote-asks-forward = Пренасочване въпреки това

remote-asks-traffic = Трафикът между хоста и { $address } не е защитен от Ferris IDEA.
remote-asks-delve = Не може да се закачи: към Go на хост се закача през Delve сървър без интерфейс, с неговия хост:порт на loopback адреса на хоста; стартирайте другите Go програми с „Дебъгване“
remote-asks-delve-loopback = Не може да се закачи: портът на Delve сървър не е защитен, затова се закача само на loopback адреса на хоста, не на { $host }

remote-asks-delete = Изтриване на { $name }? Enter изтрива, Escape запазва
remote-asks-delete-folder =
    { $n ->
        [one] Изтриване на { $name }/ с 1 елемент? Enter изтрива, Escape запазва
       *[other] Изтриване на { $name }/ с { $n } елемента? Enter изтрива, Escape запазва
    }
remote-asks-remove-host = Премахване на { $name } от хостовете на Ferris IDEA? Enter премахва, Escape запазва

remote-asks-changed = { $name } е променен на хоста, откакто го отворихте
remote-asks-lines =
    { $n ->
        [one] 1 ред
       *[other] { $n } реда
    }
remote-asks-deleted = Вашето копие: променени { $lines }, откакто го отворихте. Хостът е изтрил файла.
remote-asks-deleted-write = Презаписването записва копието ви там отново.
remote-asks-both = Вашето копие: променени { $yours }. На хоста: променени { $theirs }, откакто отворихте файла.
remote-asks-merge-clean = Сливането взема промените и от двете страни; няма конфликти.
remote-asks-merge-conflicts =
    { $n ->
        [one] Сливането взема промените и от двете страни; 1 област е в конфликт и изисква вашия избор.
       *[other] Сливането взема промените и от двете страни; { $n } области са в конфликт и изискват вашия избор.
    }
remote-asks-no-text = Файлът не е текст: може да се сравни, но не и да се слее.
remote-asks-overwrite-loses = Презаписването отхвърля промяната на хоста: { $lines }.
remote-asks-merge = Сливане…
remote-asks-compare = Сравняване
remote-asks-overwrite = Презаписване на версията на хоста

remote-asks-copies =
    { $n ->
        [one] 1 файл имаше незаписани промени при последното затваряне на Ferris IDEA: { $files }
       *[other] { $n } файла имаха незаписани промени при последното затваряне на Ferris IDEA: { $files }
    }
remote-asks-restore =
    { $n ->
        [one] Възстановяване на 1 незаписан файл
       *[other] Възстановяване на { $n } незаписани файла
    }
remote-asks-discard = Отхвърляне на копията
remote-asks-later = Решение по-късно
remote-asks-discarded = Копията за възстановяване са отхвърлени
