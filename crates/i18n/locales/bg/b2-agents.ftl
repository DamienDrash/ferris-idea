### Агентите в прозореца „AI Chat“.
### needs native review

b2-agents-working = Работи
b2-agents-needs-approval = Чака одобрение
b2-agents-needs-input = Чака отговор
b2-agents-idle = Неактивен
b2-agents-done = Готово
b2-agents-failed = Неуспешно
b2-agents-unknown = Неизвестно

b2-agents-session-folder = папката на сесията му: { $why }
b2-agents-no-settings = не е известна папка с настройки, затова няма конфигуриран агент
b2-agents-started-in-mode = { $id } стартира в режим { $mode }, който пита преди промени; друг изберете от „Режим“
b2-agents-mode-switch-failed = { $id } не можа да се превключи на { $mode }: { $why }
b2-agents-no-model-name = `{ $model }` не е име на модел
b2-agents-claude-code-failed = Claude Code не можа да се стартира: { $why }
b2-agents-nothing-starts = Нищо не може да се стартира: { $why }
b2-agents-not-configured = `{ $agent }` липсва в agent-host.toml
b2-agents-start-failed = { $agent } не можа да се стартира: { $why }
b2-agents-checking = Проверка на Claude Code…
b2-agents-token-error = Жетонът за влизане на Claude Agent: { $why }
b2-agents-answer-unsaved = Отговорът не беше записан: { $why }
b2-agents-claude-agent-failed = Claude Agent не можа да се стартира: { $why }
b2-agents-added = { $name } е добавен като `{ $id }` в { $file }
b2-agents-add-failed = { $name } не можа да се добави: { $why }
b2-agents-turn-undone =
    { $files ->
        [one] Ход { $turn } е отменен: възстановен е { $files } файл
       *[other] Ход { $turn } е отменен: възстановени са { $files } файла
    }
b2-agents-undo-refused = Отмяната е отказана: { $why }

b2-agents-mode-asks = Пита преди промени
b2-agents-mode-edits = Редактира без питане
b2-agents-mode-plans = Само планира
b2-agents-mode-button = Режим: { $words } ({ $mode })
b2-agents-mode-for-claude = Режим за Claude Code
b2-agents-model = Модел
b2-agents-model-for-claude = Модел за Claude Code (празно: по подразбиране)
b2-agents-model-empty = празно: по подразбиране на Claude Code

b2-agents-headless = CLI без интерфейс, изпълнява една заявка
b2-agents-terminal-agent = Терминален агент в ограничен терминал
b2-agents-acp = ACP агент
b2-agents-no-network = без мрежа
b2-agents-https = HTTPS към { $hosts }
b2-agents-without = без { $features }
b2-agents-tools = инструменти: { $kinds }
b2-agents-budget = бюджет { $amount }

b2-agents-log-error = Грешка
b2-agents-log-warning = Предупреждение
b2-agents-log-info = Информация
b2-agents-log-debug = Отстраняване на грешки
b2-agents-log-trace = Проследяване
b2-agents-models-more = { $n } модела: { $shown } и още { $more }
b2-agents-models =
    { $n ->
        [one] { $n } модел: { $shown }
       *[other] { $n } модела: { $shown }
    }
b2-agents-data-fields =
    данни от агента ({ $n ->
        [one] { $n } поле
       *[other] { $n } полета
    })
b2-agents-data-items =
    данни от агента ({ $n ->
        [one] { $n } елемент
       *[other] { $n } елемента
    })
b2-agents-confined-tab = Агент { $id } (ограничен)
b2-agents-no-acp = На този компютър не е открита друга ACP програма.

b2-agents-default = По подразбиране
b2-agents-mode-value = Режим: { $value }
b2-agents-mode-of-agent = Режим на агента
b2-agents-model-name = Модел: { $name }
b2-agents-model-of-agent = Модел на агента
b2-agents-model-header = Модел: { $header } ⓘ
b2-agents-model-set-by = Модел: зададен от { $agent } ⓘ
b2-agents-model-not-chosen = Агентът отговаря с различен от избрания модел
b2-agents-plan-model-set = { $agent } не може да използва зададения си модел: планът Ви при доставчика не го включва. Изберете включен в плана модел от настройките на агента (вижте „Модел: зададен от“) и го стартирайте отново.
b2-agents-plan-model-named-set = { $agent } не може да използва модела { $model }: планът Ви при доставчика не го включва. Изберете включен в плана модел от настройките на агента (вижте „Модел: зададен от“) и го стартирайте отново.
b2-agents-plan-model-choose = { $agent } не може да използва зададения си модел: планът Ви при доставчика не го включва. Изберете включен в плана модел от „Модел“.
b2-agents-plan-model-named-choose = { $agent } не може да използва модела { $model }: планът Ви при доставчика не го включва. Изберете включен в плана модел от „Модел“.
b2-agents-modes = Режими
b2-agents-models-list = Модели
b2-agents-close = Затвори
b2-agents-no-choice = { $agent } не предлага избор на модел на Ferris IDEA; използва модела от собствените си настройки. Промяна там важи от следващата сесия.
b2-agents-no-choice-at = { $agent } не предлага избор на модел на Ferris IDEA; използва модела от собствените си настройки ({ $place }). Промяна там важи от следващата сесия.
b2-agents-reported-last = Последно е съобщил { $model }.
b2-agents-open-settings = Отвори настройките на { $name }
b2-agents-copy-path = Копирай пътя
