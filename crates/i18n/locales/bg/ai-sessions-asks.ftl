### Стартиране на агент и какво може той (SPEC-0348, SPEC-0357, SPEC-0363).
### needs native review

ai-sessions-asks-approval =
    { $what ->
        [command] { $name }: команда чака одобрение
        [file] { $name }: промяна на файл чака одобрение
       *[other] { $name } чака Вашето одобрение
    }
ai-sessions-asks-cancel = Отказ
ai-sessions-asks-close = Затваряне

ai-sessions-asks-one-prompt = Изпълнява една заявка
ai-sessions-asks-once = Еднократно изпълнение на { $name }
ai-sessions-asks-once-how = { $words }. Работи, без да пита, в собствен worktree и без инструментите на Ferris IDEA.
ai-sessions-asks-prompt = Заявка
ai-sessions-asks-run = Изпълнение

ai-sessions-asks-confined-row = Стартира в ограничен терминал
ai-sessions-asks-confined-popup = Стартиране в ограничен терминал
ai-sessions-asks-confined = Стартиране на { $name } в ограничен терминал
ai-sessions-asks-confined-how = { $words }. Работи в собствен worktree и без инструментите на Ferris IDEA. Този прозорец показва терминала му и не пише в него.
ai-sessions-asks-start = Стартиране
ai-sessions-asks-read-only = Ограниченият му терминал, само за четене
ai-sessions-asks-screen = Ограничен терминал

ai-sessions-asks-continue = Да продължи ли тази сесия на Claude Code в нов раздел на терминала?
ai-sessions-asks-continue-yes = Продължаване
ai-sessions-asks-claude = Claude Code работи в раздел на терминала на този проект с Вашето собствено влизане в Claude Code.
ai-sessions-dismiss = Скриване
ai-sessions-dismiss-name = Скриване на грешката
ai-sessions-in-window = в този прозорец · Вашият абонамент за Claude
