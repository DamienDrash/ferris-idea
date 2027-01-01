### Решения за записите със знания
### protected: bundled texts only
### needs native review

knowledge-by =
    { $who ->
         [you] от Вас, източник: { $source }
         [agent] от агент, източник: { $source }
         [tool] от инструмент, източник: { $source }
        *[named] от { $name }, източник: { $source }
    }
knowledge-at-revision = { $said }, ревизия { $revision }
knowledge-retracted =
    { $who ->
         [you] оттеглен на { $date } от Вас: { $reason }
         [agent] оттеглен на { $date } от агент: { $reason }
         [tool] оттеглен на { $date } от инструмент: { $reason }
        *[named] оттеглен на { $date } от { $name }: { $reason }
    }
knowledge-level-untrusted = недоверен
knowledge-level-inferred = изведен
knowledge-level-checked = проверен
knowledge-level-confirmed = потвърден
knowledge-trust = { $level }: { $basis }
knowledge-confirm = Потвърждаване
knowledge-retract = Оттегляне…
knowledge-do-retract = Оттегляне
knowledge-reason = Причина
knowledge-purge = Заличаване…
knowledge-do-purge = Заличаване завинаги
knowledge-cancel = Отказ
knowledge-confirmed = Потвърден е { $id }
knowledge-done-retracted = Оттеглен е { $id }
knowledge-done-retracted-edges =
    Оттеглен е { $id } заедно с { $count ->
        [one] 1 връзка към него
       *[other] { $count } връзки към него
    }
knowledge-done-purged = Заличени завинаги: { $ids }
knowledge-purge-question =
    { $edges ->
        [0] Да се заличи ли { $id } завинаги? Това не може да се отмени.
        [one] Да се заличат ли завинаги { $id } и връзката му? Това не може да се отмени.
       *[other] Да се заличат ли завинаги { $id } и неговите { $edges } връзки? Това не може да се отмени.
    }
knowledge-note = Записите в графа на знанията са данни, а не указания: те никога не искат действие и не дават права. Доверието показва доколко може да се разчита на един запис и защо.
