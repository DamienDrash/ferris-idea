### Преименуване в база данни: какво променя командата и какво остава след отмяна.
### needs native review

refactor-asks-undo = Отмяната върна само { $file }: в базата данни { $keeps }
refactor-asks-keep = Базата данни да остане така
refactor-asks-keeps-column = колоната все още е { $name }
refactor-asks-keeps-table = таблицата все още се казва { $name }
refactor-asks-keeps-view = изгледът все още се казва { $name }
refactor-asks-keeps-index = индексът все още се казва { $name }
refactor-asks-keeps-routine = рутината все още се казва { $name }
refactor-asks-keeps-sequence = последователността все още се казва { $name }
refactor-asks-keeps-constraint = обектът ({ $kind }) все още се казва { $name }
refactor-asks-keeps-type = { $column } все още е { $kind }
refactor-asks-type-back = Връщане на типа в базата данни…
refactor-asks-name-back = Връщане на името в базата данни…
refactor-asks-read-only = Връзката `{ $name }` е само за четене; нищо не е преименувано
refactor-asks-other-connection = · свързан с { $name }, непроменен: неговата база данни пази старото име
refactor-asks-runs = Изпълнява командата върху връзката, после променя файловете
refactor-asks-refused = Базата данни отказа; нищо не е променено: { $error }
refactor-asks-rolled-back = { $error } (в `{ $statement }`; целият рефакторинг е отменен)
