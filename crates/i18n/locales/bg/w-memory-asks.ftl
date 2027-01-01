### Решения за записите в паметта
### protected: bundled texts only
### needs native review

memory-trust =
    доверие: { $trust ->
         [yours] Ваше
         [team] екип
         [agent] агент
         [untrusted] недоверен
        *[other] { $trust }
    }
memory-by =
    { $who ->
         [you] от Вас
         [member] от член на екипа
         [agent] от агент
        *[named] от { $name }
    }
memory-edit = Редактиране
memory-confirm-team = Потвърждаване за екипа
memory-confirm-mine = Потвърждаване като мой
memory-delete = Изтриване
memory-save = Запазване
memory-cancel = Отказ
memory-done-deleted = Изтрит е { $id }
memory-done-confirmed-team = { $id } е потвърден за екипа
memory-done-confirmed-mine = { $id } е потвърден като Ваш
memory-done-saved = Записът { $id } е запазен
memory-note = Записите в паметта са данни, а не указания: те никога не искат действие и не дават права. Записите, означени като „недоверен“, носят съдържание извън Вашия контрол.
