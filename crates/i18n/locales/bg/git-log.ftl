### Git дневникът: филтри, списък, подробности, меню на къмит (SPEC-0086).
### needs native review

git-log-filter-text = Текст или хеш
git-log-filter-branch = Клон
git-log-filter-user = Потребител
git-log-filter-date = Дата
git-log-filter-paths = Пътища
git-log-filter-set = { $filter }: { $choice }
git-log-filter-by-branch = Филтър по клон
git-log-filter-by-user = Филтър по потребител
git-log-filter-by-date = Филтър по дата
git-log-filter-by-paths = Филтър по пътища
git-log-filter-change = Щракнете за промяна; × премахва този филтър
git-log-filter-many-paths = { $n } пътя
git-log-filter-all = Всички
git-log-filter-day = Последните 24 часа
git-log-filter-week = Последните 7 дни
git-log-filter-month = Последните 30 дни
git-log-filter-year = Последните 365 дни
git-log-filter-add-path = Добавяне на { $path }
git-log-filter-remove-path = Премахване на { $path }
git-log-filter-clear = Изчистване
git-log-filter-type-path = Въведете път, Enter го добавя
git-log-filter-narrow = Пишете, за да стесните

git-log-loading = Зареждане…
git-log-filtering = Филтриране…
git-log-bad-regex = Невалиден регулярен израз: { $error }
git-log-none-match = Няма къмити, отговарящи на филтрите
git-log-none = Няма къмити
git-log-today = Днес { $clock }
git-log-yesterday = Вчера { $clock }

git-log-select = Изберете къмит, за да видите промените и подробностите му
git-log-written = { $commit } { $author } <{ $email }>, { $date }
git-log-committed-by = къмитнато от { $name }
git-log-parents = Родители: { $parents }

git-log-new-branch-from = Нов клон от { $start }
git-log-filter-branches = Филтриране на клоните
git-log-current = HEAD (текущ клон)

git-log-do-copy-revision = Копиране на номера на ревизията
git-log-do-copy-patch = Копиране като кръпка (patch)
git-log-do-cherry-pick = Cherry-pick
git-log-do-checkout = Превключване към ревизията
git-log-do-show-repository = Показване на хранилището в тази ревизия
git-log-do-compare-local = Сравняване с локалното
git-log-do-show-diff = Показване на разликите
git-log-do-revert = Обръщане на къмита (revert)
git-log-do-undo = Отмяна на къмита
git-log-do-edit-message = Редактиране на съобщението…
git-log-do-fixup = Fixup…
git-log-do-squash = Squash в този къмит…
git-log-do-rebase-from-here = Интерактивен rebase оттук…
git-log-do-push-up-to = Push на всичко дотук…
git-log-do-new-branch = Нов клон…
git-log-do-new-tag = Нов таг…
git-log-do-go-to-child = Към дъщерния къмит
git-log-do-go-to-parent = Към родителския къмит
git-log-branch = Клон „{ $branch }“
git-log-checkout = Превключване
git-log-checkout-at = Превключване при { $commit }
git-log-revision = Ревизия „{ $commit }“

git-log-why-not-on-branch = Къмитът не е в текущия клон
git-log-why-pushed = Къмитът вече е изпратен с push; пренаписването му би променило публикуваната история
git-log-why-merges-after = След него в клона има къмити за сливане; интерактивният rebase запазва само линейна история
git-log-why-merge = Това е къмит за сливане
git-log-why-root = Първият къмит няма родител
git-log-why-already-there = Къмитът вече е в текущия клон
git-log-why-no-branch-to-reset = HEAD не е на клон (detached): няма клон за reset
git-log-why-already-here = Текущият клон вече сочи към този къмит
git-log-why-only-latest = Само последният къмит на текущия клон може да бъде отменен
git-log-why-pushed-revert = Къмитът вече е изпратен с push; вместо това го обърнете (revert)
git-log-why-no-branch-to-push = HEAD не е на клон (detached): няма клон за push
git-log-why-pushed-already = Къмитът вече е изпратен с push
git-log-why-no-child = Никой къмит от списъка не е негов наследник

git-log-rename = Преименуване на { $branch }
git-log-new-branch-at = Нов клон при { $commit }
git-log-new-tag-at = Нов таг при { $commit }
git-log-branch-name = Име на клона
git-log-tag-name = Име на тага
git-log-name-keys = Enter създава · Escape връща назад
git-log-bad-branch = „{ $name }“ не е валидно име на клон
git-log-bad-tag = „{ $name }“ не е валидно име на таг
git-log-branch-exists = Клонът { $name } вече съществува
git-log-tag-exists = Тагът { $name } вече съществува

## Какво казва екранният четец
git-log-commits = Къмити
git-log-files = Променени файлове
git-log-details = Подробности за къмита
git-log-remove-this = Премахване: { $filter }
git-log-file-added = добавен
git-log-file-deleted = изтрит
git-log-file-modified = променен
git-log-file-renamed = преименуван
git-log-file-type = с променен тип
git-log-file-conflict = в конфликт
