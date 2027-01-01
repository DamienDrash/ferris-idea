### Какво казва екранният четец за прозореца AI Chat (SPEC-0363, поведение 68).
### needs native review

ai-spoken-asks-nothing = { $name } вече работи без въпроси
ai-spoken-turn = { $name } завърши ход { $turn }
ai-spoken-turn-files =
    { $n ->
        [one] { $name } завърши ход { $turn }, 1 променен файл
       *[other] { $name } завърши ход { $turn }, { $n } променени файла
    }
ai-spoken-active = Allow once вече е активен
ai-spoken-answer =
    { $lines ->
        [one] Отговорът е готов, 1 ред
       *[other] Отговорът е готов, { $lines } реда
    }
ai-spoken-answer-code = Отговорът е готов, редове: { $lines }, блокове с код: { $blocks }
