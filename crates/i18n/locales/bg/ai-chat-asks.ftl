### AI чат: какво се изпраща и какво пита предварително (SPEC-0138, SPEC-0313, SPEC-0363).
### needs native review

ai-chat-asks-nothing-sent = Докато са изключени, нищо не се изпраща до AI услуга.
ai-chat-asks-offered = Отвореният файл се предлага под разговора; той се изпраща само ако щракнете върху него. „+“ прикачва файлове, символ, избран текст, проблеми, изход от терминала, къмит, разликите в Git или структурата на проекта; @ избира файл.
ai-chat-asks-context-on = Изпраща се със следващия въпрос; щракнете, за да не се изпраща
ai-chat-asks-context-off = Не се изпраща; щракнете, за да се изпрати със следващия въпрос
ai-chat-asks-sharing = Споделя се: { $tabs } — последната команда се изпраща с всеки въпрос, когато се е променила
ai-chat-asks-terminal = Въвежда командата в терминала; тя се изпълнява едва когато натиснете Enter

ai-chat-asks-apply-to = Прилагане в { $file }
ai-chat-asks-apply-same = { $file } вече съдържа този код
ai-chat-asks-apply-changes =
    { $added ->
        [one] Промени в { $file }: { $added } добавен ред, { $deleted } премахнати — нищо не се променя, преди да приложите
       *[other] Промени в { $file }: { $added } добавени реда, { $deleted } премахнати — нищо не се променя, преди да приложите
    }
ai-chat-asks-apply = Прилагане на промените
ai-chat-asks-cancel = Отказ

ai-chat-asks-link = Отваряне на връзка
ai-chat-asks-link-open = Да се отвори ли този адрес в браузъра?
ai-chat-asks-link-refused = От чата се отварят само адреси с http и https.
ai-chat-asks-open = Отваряне

ai-chat-asks-no-questions = без въпроси
ai-chat-asks-keychain = може да чете Вашия ключодържател за вход
ai-chat-asks-reason = причина за „Не разрешавай“
ai-chat-asks-token = Токен за вход…
