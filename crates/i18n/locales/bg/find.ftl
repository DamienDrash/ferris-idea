### Какво научават екранните четци за търсенето във файлове (SPEC-0066, поведение 21).
### needs native review

find-query = Търсен текст
find-replacement = Заместващ текст
find-mask = Файлова маска
find-folder = Папка
find-count = { $count ->
    [one] { $count } съвпадение
   *[other] { $count } съвпадения
}
find-held-back = Текстът не се предава, файлът може да съдържа ключове или пароли
