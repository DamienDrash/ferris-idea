### Git операции в лентата за състоянието
### needs native review

git-op-running =
    { $op ->
        [stash] Stash…
        [stash-pop] Прилагане и премахване на stash…
        [stash-apply] Прилагане на stash…
        [stash-drop] Изтриване на stash…
        [continue] Продължаване…
        [abort] Прекратяване…
        [skip] Пропускане…
        [irebase] Интерактивен rebase…
        [fetch] Fetch…
        [push] Push…
        [update] Обновяване…
        [reset-upstream] Reset…
        [undo] Отмяна на къмит { $name }…
        [new-tag] Нов етикет при { $name }…
        [new-branch] Нов клон при { $name }…
        [rename] Преименуване на { $name } на { $other }…
        [delete-branch] Изтриване на клона { $name }…
        [rebase-onto] Rebase върху { $name }…
        [smart-rebase-onto] Интелигентен режим: Rebase върху { $name }…
        [rebase] Rebase на { $name } върху { $other }…
        [smart-rebase] Интелигентен режим: Rebase на { $name } върху { $other }…
        [merge] Сливане на { $name }…
        [smart-merge] Интелигентен режим: Сливане на { $name }…
        [cherry-pick] Cherry-pick на { $name }…
        [smart-cherry-pick] Интелигентен режим: Cherry-pick на { $name }…
        [revert] Revert на { $name }…
        [smart-revert] Интелигентен режим: Revert на { $name }…
        [reset] Reset ({ $name }) към { $other }…
        [smart-reset] Интелигентен режим: Reset ({ $name }) към { $other }…
        [drop] Премахване на { $name }…
        [smart-drop] Интелигентен режим: Премахване на { $name }…
        [checkout] Checkout на { $name }…
        [smart-checkout] Интелигентен режим: Checkout на { $name }…
       *[other] { $name }…
    }
git-op-done =
    { $op ->
        [stash] Stash: готово{ $notes }
        [stash-pop] Прилагане и премахване на stash: готово{ $notes }
        [stash-apply] Прилагане на stash: готово{ $notes }
        [stash-drop] Изтриване на stash: готово{ $notes }
        [continue] Продължаване: готово{ $notes }
        [abort] Прекратяване: готово{ $notes }
        [skip] Пропускане: готово{ $notes }
        [irebase] Интерактивен rebase: готово{ $notes }
        [fetch] Fetch: готово{ $notes }
        [push] Push: готово{ $notes }
        [update] Обновяване: готово{ $notes }
        [reset-upstream] Reset: готово{ $notes }
        [undo] Отмяна на къмит { $name }: готово{ $notes }
        [new-tag] Нов етикет при { $name }: готово{ $notes }
        [new-branch] Нов клон при { $name }: готово{ $notes }
        [rename] Преименуване на { $name } на { $other }: готово{ $notes }
        [delete-branch] Изтриване на клона { $name }: готово{ $notes }
        [rebase-onto] Rebase върху { $name }: готово{ $notes }
        [smart-rebase-onto] Интелигентен режим: Rebase върху { $name }: готово{ $notes }
        [rebase] Rebase на { $name } върху { $other }: готово{ $notes }
        [smart-rebase] Интелигентен режим: Rebase на { $name } върху { $other }: готово{ $notes }
        [merge] Сливане на { $name }: готово{ $notes }
        [smart-merge] Интелигентен режим: Сливане на { $name }: готово{ $notes }
        [cherry-pick] Cherry-pick на { $name }: готово{ $notes }
        [smart-cherry-pick] Интелигентен режим: Cherry-pick на { $name }: готово{ $notes }
        [revert] Revert на { $name }: готово{ $notes }
        [smart-revert] Интелигентен режим: Revert на { $name }: готово{ $notes }
        [reset] Reset ({ $name }) към { $other }: готово{ $notes }
        [smart-reset] Интелигентен режим: Reset ({ $name }) към { $other }: готово{ $notes }
        [drop] Премахване на { $name }: готово{ $notes }
        [smart-drop] Интелигентен режим: Премахване на { $name }: готово{ $notes }
        [checkout] Checkout на { $name }: готово{ $notes }
        [smart-checkout] Интелигентен режим: Checkout на { $name }: готово{ $notes }
       *[other] { $name }: готово{ $notes }
    }
git-op-failed =
    { $op ->
        [stash] Stash: неуспешно: { $why }
        [stash-pop] Прилагане и премахване на stash: неуспешно: { $why }
        [stash-apply] Прилагане на stash: неуспешно: { $why }
        [stash-drop] Изтриване на stash: неуспешно: { $why }
        [continue] Продължаване: неуспешно: { $why }
        [abort] Прекратяване: неуспешно: { $why }
        [skip] Пропускане: неуспешно: { $why }
        [irebase] Интерактивен rebase: неуспешно: { $why }
        [fetch] Fetch: неуспешно: { $why }
        [push] Push: неуспешно: { $why }
        [update] Обновяване: неуспешно: { $why }
        [reset-upstream] Reset: неуспешно: { $why }
        [undo] Отмяна на къмит { $name }: неуспешно: { $why }
        [new-tag] Нов етикет при { $name }: неуспешно: { $why }
        [new-branch] Нов клон при { $name }: неуспешно: { $why }
        [rename] Преименуване на { $name } на { $other }: неуспешно: { $why }
        [delete-branch] Изтриване на клона { $name }: неуспешно: { $why }
        [rebase-onto] Rebase върху { $name }: неуспешно: { $why }
        [smart-rebase-onto] Интелигентен режим: Rebase върху { $name }: неуспешно: { $why }
        [rebase] Rebase на { $name } върху { $other }: неуспешно: { $why }
        [smart-rebase] Интелигентен режим: Rebase на { $name } върху { $other }: неуспешно: { $why }
        [merge] Сливане на { $name }: неуспешно: { $why }
        [smart-merge] Интелигентен режим: Сливане на { $name }: неуспешно: { $why }
        [cherry-pick] Cherry-pick на { $name }: неуспешно: { $why }
        [smart-cherry-pick] Интелигентен режим: Cherry-pick на { $name }: неуспешно: { $why }
        [revert] Revert на { $name }: неуспешно: { $why }
        [smart-revert] Интелигентен режим: Revert на { $name }: неуспешно: { $why }
        [reset] Reset ({ $name }) към { $other }: неуспешно: { $why }
        [smart-reset] Интелигентен режим: Reset ({ $name }) към { $other }: неуспешно: { $why }
        [drop] Премахване на { $name }: неуспешно: { $why }
        [smart-drop] Интелигентен режим: Премахване на { $name }: неуспешно: { $why }
        [checkout] Checkout на { $name }: неуспешно: { $why }
        [smart-checkout] Интелигентен режим: Checkout на { $name }: неуспешно: { $why }
       *[other] { $name }: неуспешно: { $why }
    }
git-op-stopped =
    { $op ->
        [stash] Stash: спряно, конфликти в { $files }{ $notes }
        [stash-pop] Прилагане и премахване на stash: спряно, конфликти в { $files }{ $notes }
        [stash-apply] Прилагане на stash: спряно, конфликти в { $files }{ $notes }
        [stash-drop] Изтриване на stash: спряно, конфликти в { $files }{ $notes }
        [continue] Продължаване: спряно, конфликти в { $files }{ $notes }
        [abort] Прекратяване: спряно, конфликти в { $files }{ $notes }
        [skip] Пропускане: спряно, конфликти в { $files }{ $notes }
        [irebase] Интерактивен rebase: спряно, конфликти в { $files }{ $notes }
        [fetch] Fetch: спряно, конфликти в { $files }{ $notes }
        [push] Push: спряно, конфликти в { $files }{ $notes }
        [update] Обновяване: спряно, конфликти в { $files }{ $notes }
        [reset-upstream] Reset: спряно, конфликти в { $files }{ $notes }
        [undo] Отмяна на къмит { $name }: спряно, конфликти в { $files }{ $notes }
        [new-tag] Нов етикет при { $name }: спряно, конфликти в { $files }{ $notes }
        [new-branch] Нов клон при { $name }: спряно, конфликти в { $files }{ $notes }
        [rename] Преименуване на { $name } на { $other }: спряно, конфликти в { $files }{ $notes }
        [delete-branch] Изтриване на клона { $name }: спряно, конфликти в { $files }{ $notes }
        [rebase-onto] Rebase върху { $name }: спряно, конфликти в { $files }{ $notes }
        [smart-rebase-onto] Интелигентен режим: Rebase върху { $name }: спряно, конфликти в { $files }{ $notes }
        [rebase] Rebase на { $name } върху { $other }: спряно, конфликти в { $files }{ $notes }
        [smart-rebase] Интелигентен режим: Rebase на { $name } върху { $other }: спряно, конфликти в { $files }{ $notes }
        [merge] Сливане на { $name }: спряно, конфликти в { $files }{ $notes }
        [smart-merge] Интелигентен режим: Сливане на { $name }: спряно, конфликти в { $files }{ $notes }
        [cherry-pick] Cherry-pick на { $name }: спряно, конфликти в { $files }{ $notes }
        [smart-cherry-pick] Интелигентен режим: Cherry-pick на { $name }: спряно, конфликти в { $files }{ $notes }
        [revert] Revert на { $name }: спряно, конфликти в { $files }{ $notes }
        [smart-revert] Интелигентен режим: Revert на { $name }: спряно, конфликти в { $files }{ $notes }
        [reset] Reset ({ $name }) към { $other }: спряно, конфликти в { $files }{ $notes }
        [smart-reset] Интелигентен режим: Reset ({ $name }) към { $other }: спряно, конфликти в { $files }{ $notes }
        [drop] Премахване на { $name }: спряно, конфликти в { $files }{ $notes }
        [smart-drop] Интелигентен режим: Премахване на { $name }: спряно, конфликти в { $files }{ $notes }
        [checkout] Checkout на { $name }: спряно, конфликти в { $files }{ $notes }
        [smart-checkout] Интелигентен режим: Checkout на { $name }: спряно, конфликти в { $files }{ $notes }
       *[other] { $name }: спряно, конфликти в { $files }{ $notes }
    }
git-op-stopped-go =
    { $op ->
        [plain-rebase] Rebase: спряно, конфликти в { $files } — разрешете ги и ги добавете в индекса, после Git: Продължаване (или Git: Прекратяване){ $notes }
       *[plain-merge] Сливане: спряно, конфликти в { $files } — разрешете ги и ги добавете в индекса, после Git: Продължаване (или Git: Прекратяване){ $notes }
        [plain-cherry-pick] Cherry-pick: спряно, конфликти в { $files } — разрешете ги и ги добавете в индекса, после Git: Продължаване (или Git: Прекратяване){ $notes }
    }
git-op-unsaved =
    { $op ->
        [rebase-onto] Rebase върху { $name }: неуспешно: { $files } не можа да се запише
        [rebase] Rebase на { $name } върху { $other }: неуспешно: { $files } не можа да се запише
        [merge] Сливане на { $name }: неуспешно: { $files } не можа да се запише
        [cherry-pick] Cherry-pick на { $name }: неуспешно: { $files } не можа да се запише
        [revert] Revert на { $name }: неуспешно: { $files } не можа да се запише
        [reset] Reset ({ $name }) към { $other }: неуспешно: { $files } не можа да се запише
        [drop] Премахване на { $name }: неуспешно: { $files } не можа да се запише
       *[other] { $name }: неуспешно: { $files } не можа да се запише
    }
