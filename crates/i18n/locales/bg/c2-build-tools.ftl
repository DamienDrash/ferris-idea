### Инструменталните прозорци за изграждане, анализаторът на зависимости, Spring и йерархията.
### needs native review

build-missing = { $missing } не е намерен ({ $module })
build-not-resolved = { $module } още не е разрешен: първо презаредете прозореца
build-not-found-mark = (не е намерен)
build-not-found-part = · не е намерен
build-before-sync = Преди синхронизиране
build-after-sync = След синхронизиране
build-before-build = Преди изграждане
build-after-build = След изграждане
build-before-run = Преди изпълнение
build-trigger-on = { $task }: ще се изпълнява ({ $when })
build-trigger-off = { $task }: вече не се изпълнява ({ $when })
build-press-shortcut = Натиснете клавишната комбинация за { $task } (Escape отказва)
build-shortcut-runs = { $keys } изпълнява { $task }
build-shortcut-runs-also = { $keys } изпълнява { $task }; използва се и от { $others }
build-no-shortcut = Няма зададена клавишна комбинация
build-analyzer-needs = Анализаторът на зависимости изисква модул на Maven или Gradle
build-resolving-before = { $module } се разрешава преди анализа…
build-unresolved = { $module } не можа да бъде разрешен; вижте проблемите
build-diagram-needs = Диаграмата на зависимостите изисква модул на Maven или Gradle
build-linked = { $file } е свързан
build-select-module = Изберете модул за премахване на връзката
build-unlinked = Връзката с { $module } ({ $folder }) е премахната; „+“ свързва отново файла
build-downloading-sources = Изтегляне на изходния код…
build-resolving = Разрешаване на зависимостите…
build-reading = Четене…
build-no-files = Няма файлове за изграждане в този проект
build-analyzer = Анализатор на зависимости
build-conflicts =
    { $n ->
        [one] { $module } · { $n } конфликт
       *[other] { $module } · { $n } конфликта
    }
build-no-conflicts = Няма конфликти на версии
build-versions = { $chosen } · { $count } версии
build-all-dependencies = Всички зависимости
build-artifacts =
    { $n ->
        [one] { $n } артефакт
       *[other] { $n } артефакта
    }
build-paths =
    { $n ->
        [one] { $chosen } · { $n } път
       *[other] { $chosen } · { $n } пътя
    }
build-conflict-part = · конфликт
build-profiles = Профили
build-dependencies = Зависимости

spring-needs = Нуждае се от ({ $count })
spring-needed-by = Нужен за ({ $count })
spring-no-bean = Няма bean в проекта
spring-missing = { $kind }: няма bean
spring-beans =
    { $n ->
        [one] { $n } bean
       *[other] { $n } bean-а
    }
spring-beans-of = { $listed } от { $all } bean-а
spring-tests-hidden = · { $count } в тестовете не са показани
spring-type-to-filter = Пишете за филтриране
spring-filter = Филтър: { $text }
spring-kind = Вид: { $kind }
spring-kind-all = Всички
spring-reading = Четене на bean-овете…
spring-tests = Тестове
spring-no-match = Няма bean, отговарящ на филтъра
spring-none = В Java кода на проекта няма Spring bean-ове
spring-test-mark = тест

hierarchy-callers-of = Извикващи { $name }
hierarchy-callees-of = Извиквани от { $name }
hierarchy-class-of = Клас { $name }
hierarchy-supertypes-of = Надтипове на { $name }
hierarchy-subtypes-of = Подтипове на { $name }
hierarchy-method-of = Метод { $name }
hierarchy-callers = Извикващи
hierarchy-callees = Извиквани
hierarchy-class = Клас
hierarchy-supertypes = Надтипове
hierarchy-subtypes = Подтипове
hierarchy-legend = + дефинира метода · - наследява го · ! трябва да го дефинира
hierarchy-calls =
    { $n ->
        [one] { $place }  ({ $n } извикване)
       *[other] { $place }  ({ $n } извиквания)
    }
