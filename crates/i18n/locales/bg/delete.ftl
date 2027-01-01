### Отговорът след изтриване в дървото на проекта, с пътя обратно (SPEC-0275, поведение 51).
### needs native review

delete-done = { $name } е изтрит.
delete-done-items = Изтрити елементи: { $count }.
delete-bring-back = Връщане
delete-back = { $name } е върнат.
delete-back-items = Върнати елементи: { $count }.
delete-gone = Нищо не е върнато: последната файлова операция не е изтриване, което може да се отмени.
delete-row = изтрит
delete-row-name = { $name }, изтрит
delete-row-bring-back = Връщане на { $name }
delete-not-back = { $name } не е върнат: { $why }.
delete-not-back-occupied = Нищо не е върнато: на { $path } вече има нещо друго. То остава непроменено.
delete-not-back-folder = { $name } не е върнат: папката { $folder } вече не съществува.
delete-safe-needs = „Безопасно изтриване“ има нужда от декларация в редактора или файл в дървото на проекта
delete-safe-no-language = „Безопасно изтриване“ има нужда от езиков сървър: Ferris IDEA не познава език за { $name }
delete-safe-remote = „Безопасно изтриване“ не е достъпно за отдалечен документ
delete-safe-looking = Безопасно изтриване: търсене на употреби на `{ $name }`…
delete-safe-mentions = Безопасно изтриване: търсене на споменавания на { $name }…
delete-safe-mentions-many = Безопасно изтриване: търсене на споменавания на { $n } елемента…
delete-items = { $n } елемента
delete-safe-changed = Файлът се промени след търсенето; нищо не е изтрито, стартирайте „Безопасно изтриване“ отново
delete-safe-done = `{ $name }` е изтрито; { $key } го връща
delete-safe-done-in = `{ $name }` е изтрито във { $file }; старият текст е в локалната история
delete-safe-left =
    { $n ->
        [one] { $done }; остава 1 употреба
       *[other] { $done }; остават { $n } употреби
    }
