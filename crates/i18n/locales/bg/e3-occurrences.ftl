### Открояването на употребите на символ във файла
### needs native review

e3-occ-no-other = Няма друга употреба на { $symbol } в този файл
e3-occ-escape = (Escape премахва открояването)
e3-occ-first = { $total } употреби на { $symbol }, откроени са първите { $drawn } { $escape }
e3-occ-none = В този файл не са намерени употреби на { $symbol }
e3-occ-not-offered = Не са намерени употреби: { $server } не предлага открояване на употреби
e3-occ-not-ready = Все още не са намерени употреби: { $server } още зарежда проекта
e3-occ-large = Не са намерени употреби: файлът е по-голям от 8 MiB
e3-occ-changed = Не са намерени употреби: междувременно текстът е променен
e3-occ-failed = Не са намерени употреби: { $why }
e3-occ-shown =
    { $total ->
        [one] { $total } откроена употреба на { $symbol } { $escape }
       *[other] { $total } откроени употреби на { $symbol } { $escape }
    }
