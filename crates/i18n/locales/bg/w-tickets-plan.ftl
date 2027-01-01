### Задачи: табла Scrum, Гант и Айзенхауер
### needs native review

tickets-plan-name = Име
tickets-plan-start = Начало
tickets-plan-end = Край
tickets-plan-goal = Цел
tickets-plan-not-date = `{ $field }` е дата във формат ГГГГ-ММ-ДД, а не `{ $text }`
tickets-plan-into = Планиране в { $name }
tickets-plan-from = от { $name }
tickets-plan-unestimated-count = { $points }, { $count } без оценка
tickets-plan-group-todo = За вършене
tickets-plan-group-progress = В изпълнение
tickets-plan-group-done = Готови
tickets-plan-backlog = Беклог
tickets-plan-backlog-head = Беклог  { $rest }
tickets-plan-new = Нова итерация
tickets-plan-edit = Редактиране
tickets-plan-ended = приключила
tickets-plan-days-left =
    { $count ->
        [one] остава 1 ден
       *[other] остават { $count } дни
    }
tickets-plan-burndown-day = { $day }: остават { $remaining }, готови { $done }, обхват { $scope }, идеално { $ideal }
tickets-plan-burnup-day = { $day }: готови { $done }, обхват { $scope }
tickets-plan-burndown = Бърндаун
tickets-plan-burnup = Бърнъп
tickets-plan-unestimated = Без оценка, броени като 0: { $keys }
tickets-plan-unverified =
    { $count ->
        [one] 1 пропуснат заради непроверено състояние
       *[other] { $count } пропуснати заради непроверено състояние
    }
tickets-plan-no-iteration = Още няма итерация: „Нова итерация“ планира такава.
tickets-plan-no-data = няма достатъчно данни
tickets-plan-mean =
    { $unit ->
        [hours] { $mean } часа, средно от последните три
       *[points] { $mean } точки, средно от последните три
    }
tickets-plan-velocity-row = { $iteration }: приключила { $end }, готови { $done }
tickets-plan-velocity-mean = скорост { $mean }
tickets-plan-velocity = Скорост: { $mean }
tickets-plan-iteration = Итерация
tickets-plan-milestone = { $key } { $title }, крайъгълен камък на { $date }
tickets-plan-bar = { $key } { $title } от { $from } до { $to }
tickets-plan-late =
    { $count ->
        [one] закъснение 1 ден
       *[other] закъснение { $count } дни
    }
tickets-plan-slack =
    { $count ->
        [one] резерв 1 ден
       *[other] резерв { $count } дни
    }
tickets-plan-after = след { $keys }
tickets-plan-no-path = Няма критичен път
tickets-plan-path = Критичен път: { $path }
tickets-plan-finish = край { $date }
tickets-plan-cycle = Непланирани, в цикъл: { $path }
tickets-plan-gantt = Гант
tickets-plan-due = срок { $date }
tickets-plan-matrix-rule = Важно: приоритет висок или критичен. Спешно: отбелязано като спешно или със срок до { $count } дни.
tickets-plan-eisenhower = Айзенхауер
tickets-plan-edit-title = Редактиране на итерацията
tickets-plan-new-title = Нова итерация
tickets-plan-save = Запазване
tickets-plan-cancel = Отказ
tickets-plan-do-now = Направете сега
tickets-plan-plan = Планиране
tickets-plan-hand-off = Предаване
tickets-plan-later = По-късно
