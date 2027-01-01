### Прозорецът AI чат (SPEC-0138, SPEC-0363, SPEC-0368).
### needs native review

ai-chat-title = AI чат

ai-chat-attach = Прикачване
ai-chat-attach-tip = Прикачване на контекст
ai-chat-attach-file = Текущ файл
ai-chat-attach-selection = Избран текст
ai-chat-attach-problems = Проблеми
ai-chat-attach-terminal = Терминал (последна команда)
ai-chat-attach-diff = Разлики в Git
ai-chat-attach-files = Файлове…
ai-chat-attach-symbol = Символ…
ai-chat-attach-commit = Къмит…
ai-chat-attach-structure = Структура на проекта
ai-chat-attachment-remove = Премахване на прикаченото

ai-chat-conversation = Разговор
ai-chat-you = Вие
ai-chat-assistant = Асистент
ai-chat-regenerate = Нов отговор
ai-chat-copied = Копирано
ai-chat-copy-answer = Копиране на отговора
ai-chat-copied-answer = Отговорът е копиран
ai-chat-answer-previous = Предишен отговор
ai-chat-answer-next = Следващ отговор
ai-chat-newest = Най-нови ↓
ai-chat-ask-heading = Попитайте за своя код.
ai-chat-rule = Разделител
ai-chat-table-size = { $columns } колони, { $rows } реда

ai-chat-code-text = текст
ai-chat-code-more = Редовете продължават; превъртете настрани
ai-chat-code-shown = Показани са { $shown } от { $total } px
ai-chat-code-insert = Вмъкване при курсора
ai-chat-code-replace = Замяна на избраното
ai-chat-code-terminal = Вмъкване в терминала
ai-chat-code-apply-ask = Прилагане…

ai-chat-model-none = Не е настроено
ai-chat-model-off = Изключено
ai-chat-model-plan = Claude · Вашият абонамент
ai-chat-model-key = { $model } · API ключ
ai-chat-model-local = { $model } · локално
ai-chat-model-off-why = Функциите с AI са изключени в Настройки › Tools › AI Assistant.
ai-chat-model-through = Чрез { $name }
ai-chat-model-through-plan = Чрез Claude Code с Вашия абонамент за Claude
ai-chat-model-through-version = Чрез Claude Code { $version } с Вашия абонамент за Claude
ai-chat-model-through-named = Чрез Claude Code с Вашия абонамент за Claude ({ $plan })
ai-chat-model-through-both = Чрез Claude Code { $version } с Вашия абонамент за Claude ({ $plan })
ai-chat-model-signed-out = Claude Code не е влязъл в профил.

ai-chat-choose = Изберете какво да използва чатът.
ai-chat-off = Функциите с AI са изключени.
ai-chat-open-settings = Отваряне на настройките за AI
ai-chat-sign-in = Влезте в Claude Code, за да ползвате чата с Вашия абонамент за Claude.
ai-chat-ended = Тази сесия приключи. Рестартирайте я, за да продължите.
ai-chat-restart = Рестартиране на сесията
ai-chat-choose-model = Изберете друг модел по-долу при „Модел“.

ai-chat-send = Изпращане
ai-chat-queue = На опашката
ai-chat-question = Въпрос
ai-chat-question-hint = Задайте въпрос…
ai-chat-keys-send = ↩ изпраща · ⇧↩ нов ред
ai-chat-keys-queue = ↩ нарежда · ⇧↩ нов ред
ai-chat-message = Съобщение до агента
ai-chat-message-answer = Съобщение до агента: той чака Вашия отговор
ai-chat-message-hint = Съобщение до { $name }…
ai-chat-answer-hint = Отговор до { $name }…
ai-chat-add-file = + Файл
ai-chat-add-file-name = Прикачване на отворения файл
ai-chat-add-selection = + Избраното
ai-chat-add-selection-name = Прикачване на избраното
ai-chat-context-remove = Премахване на { $label }
ai-chat-terminal-line = Пишете в терминала на Claude Code
ai-chat-show-terminal = Показване на терминала

ai-chat-answering = { $name } отговаря · { $secs } с
ai-chat-stop = Спиране
ai-chat-stop-key = Спиране { $key }
ai-chat-menu-log = Дневник на агента
ai-chat-menu-close = Затваряне на сесията
ai-chat-menu-inbox = Отваряне на входящите

ai-chat-thought = Мисли { $secs } с
ai-chat-start = Подробности за старта
ai-chat-plan = План · готови { $done } от { $all }
ai-chat-less = Показване на по-малко
ai-chat-full = Показване на целия текст
ai-chat-full-lines =
    { $n ->
        [one] Показване на целия текст (още 1 ред)
       *[other] Показване на целия текст (още { $n } реда)
    }
ai-chat-text-full = целият текст
ai-chat-text-summary = накратко
ai-chat-tool-done = готово
ai-chat-tool-failed = неуспешно
ai-chat-tool-running = изпълнява се
ai-chat-seconds = { $secs } с

ai-chat-turn-done =
    { $n ->
        [one] Ход { $turn } е готов · { $time } · променен е 1 файл
       *[other] Ход { $turn } е готов · { $time } · променени са { $n } файла
    }
ai-chat-turn-undone =
    { $n ->
        [one] Ход { $turn } е отменен · върнат е 1 файл
       *[other] Ход { $turn } е отменен · върнати са { $n } файла
    }
ai-chat-turn-added = добавен
ai-chat-turn-modified = променен
ai-chat-turn-deleted = изтрит
ai-chat-turn-by-command = променен от команда
ai-chat-turn-review = Преглед на промените
ai-chat-turn-undo = Отмяна на ход { $turn }

ai-chat-queue-item = { $at } от { $n }: { $text }
ai-chat-queue-chips =
    { $n ->
        [one] 1 прикачено
       *[other] { $n } прикачени
    }
ai-chat-queue-added = На опашката, място { $at } от { $n }
ai-chat-queue-moved = Преместено на място { $at } от { $n }
ai-chat-queue-back = Върнато на място { $at } от { $n }
ai-chat-queue-removed = Премахнато от опашката; ⌘Z го връща
ai-chat-queue-resume = Продължаване
ai-chat-queue-resume-name = Продължаване на опашката
ai-chat-queue-pause = Пауза
ai-chat-queue-pause-name = Пауза на опашката
ai-chat-queue-list = Съобщения на опашката: { $n }
ai-chat-queue-edit = Редактиране
ai-chat-queue-edit-name = Редактиране на съобщение { $at } от опашката
ai-chat-queue-remove-name = Премахване на съобщение { $at } от опашката
ai-chat-queue-drag = Плъзнете за пренареждане: { $name }
ai-chat-queue-menu = Съобщение на опашката
ai-chat-queue-top = Най-отгоре
ai-chat-queue-bottom = Най-отдолу

ai-chat-usage = Използване и лимити
ai-chat-usage-thousands = {"\u00A0"}
ai-chat-usage-decimal = {","}
ai-chat-usage-turn = Ход { $turn }
ai-chat-usage-in = { $n } токена вход
ai-chat-usage-in-cache = { $n } токена вход ({ $cached } от кеша)
ai-chat-usage-out = { $n } изход
ai-chat-usage-out-only = { $n } токена изход
ai-chat-usage-no-tokens = токените не са съобщени
ai-chat-usage-cost = около ${ $cost } по цени на API
ai-chat-usage-no-cost = цената не е съобщена
ai-chat-usage-none = Ход { $turn }: { $name } не съобщи използване.
ai-chat-usage-estimate = Приблизителна оценка. Абонаментът Ви не се таксува по токени.
ai-chat-usage-no-limits = { $name } не е съобщил лимитите на Вашия абонамент.
ai-chat-usage-extra = Използва се допълнителен обем
ai-chat-usage-as-of = към { $time }
ai-chat-limit = Лимит
ai-chat-limit-week = Седмичен лимит
ai-chat-limit-hours = Лимит за 5 часа
ai-chat-limit-named = Лимит { $name }
ai-chat-limit-is = { $limit }: { $state }
ai-chat-limit-within = в рамките на лимита
ai-chat-limit-close = близо до лимита
ai-chat-limit-reached = лимитът е достигнат
ai-chat-limit-unknown = състоянието не е съобщено
ai-chat-limit-used = { $n } % използвани
ai-chat-limit-resets = подновява се { $when }
ai-chat-when = { $weekday }, { $day } { $month }, { $time }
ai-chat-weekday =
    { $n ->
        [0] чт
        [1] пт
        [2] сб
        [3] нд
        [4] пн
        [5] вт
       *[6] ср
    }
ai-chat-month =
    { $n ->
        [0] ян.
        [1] февр.
        [2] март
        [3] апр.
        [4] май
        [5] юни
        [6] юли
        [7] авг.
        [8] септ.
        [9] окт.
        [10] ноем.
       *[11] дек.
    }
ai-chat-tab-local = Локален
ai-chat-queue-stopped = На пауза след спирането
ai-chat-queue-ended = На пауза: { $name } приключи
ai-chat-queue-ended-chat = На пауза: асистентът приключи
ai-chat-queue-failed = На пауза: не е изпратено: { $why }
ai-chat-queue-waits = Чака Вие да отговорите на { $name }
ai-chat-queue-waits-chat = Чака Вие да отговорите на асистента
ai-chat-queue-order = На опашката ({ $n }) · изпраща се в този ред
ai-chat-queue-why-hidden = покажете чата, за да се изпрати
ai-chat-queue-why-unknown = въпросът не можа да се изпрати
ai-chat-queue-by-you = от Вас
ai-chat-queue-by = добавено от { $name }
