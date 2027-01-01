### Решения за наборите промени
### protected: bundled texts only
### needs native review

change-sets-status =
    { $status ->
         [pending] чакащ
         [applied] приложен
         [rejected] отхвърлен
         [undone] отменен
        *[other] { $status }
    }
change-sets-count =
    { $status ->
         [pending] { $count ->
        [one] { $count } чакащ
       *[other] { $count } чакащи
    }
         [applied] { $count ->
        [one] { $count } приложен
       *[other] { $count } приложени
    }
         [rejected] { $count ->
        [one] { $count } отхвърлен
       *[other] { $count } отхвърлени
    }
         [undone] { $count ->
        [one] { $count } отменен
       *[other] { $count } отменени
    }
        *[other] { $count } { $status }
    }
change-sets-new-file = нов файл
change-sets-file-deleted = изтрит
change-sets-no-files = няма файлове
change-sets-dropped = Приемането прилага отметнатите блокове; неотметнатите се изоставят
change-sets-stale-base = Променен след предлагането на редакцията: приемането ѝ се отказва
change-sets-stale-written = Променен, след като наборът го записа: отмяната се отказва
change-sets-rejected = Отхвърлен
change-sets-accept-check = Приемане
change-sets-reject = Отхвърляне
change-sets-accept-file = Приемане на файла
change-sets-reject-file = Отхвърляне на файла
change-sets-undo-file = Отмяна за файла
change-sets-accept-all = Приемане на всички
change-sets-reject-all = Отхвърляне на всички
change-sets-undo = Отмяна
change-sets-withheld = Текстът не се показва: файлове с такова име често съдържат тайни
change-sets-done-applied =
    { $count ->
        [one] Приложен е 1 файл
       *[other] Приложени са { $count } файла
    }
change-sets-done-undone =
    { $count ->
        [one] Отменено за 1 файл
       *[other] Отменено за { $count } файла
    }
change-sets-done-rejected =
    { $count ->
        [one] Отхвърлен е 1 файл
       *[other] Отхвърлени са { $count } файла
    }
change-sets-done-hunk = Отхвърлен е 1 блок
change-sets-hybrid = Хибриден режим
change-sets-hybrid-line = Записите на агентите чакат тук за Вашия преглед
change-sets-hybrid-since = Записите на агентите чакат тук за Вашия преглед · Включен от { $when }, включил го: { $by }
change-sets-hybrid-unreadable = Няма папка с настройки: хибридният режим не може да бъде прочетен
change-sets-hybrid-counts-on = Смята се за включен: { $why }
change-sets-allow-runs = Разрешаване на изпълнения
change-sets-allow-runs-line = Агентите пак могат да стартират програми, тестове и терминали
change-sets-hybrid-now-on = Хибридният режим е включен
change-sets-hybrid-now-off = Хибридният режим е изключен
change-sets-runs-again = Агентите отново могат да стартират програми
change-sets-runs-no-more = Агентите вече не могат да стартират програми
