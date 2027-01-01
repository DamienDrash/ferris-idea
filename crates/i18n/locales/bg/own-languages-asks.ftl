### protected: bundled texts only
### needs native review

## $name is the name the person gave the language, $base the bundled language's own name
own-lang-mark = { $name } · Ваш
own-lang-menu = Използва се Вашият език „{ $name }“: смяна с { $base }
own-lang-left = Прозорецът отново е на { $base }. Вашият език „{ $name }“ е запазен; изберете го в Настройки › Външен вид › Език
own-lang-left-unsaved = Прозорецът е на { $base }, докато го затворите, но това не можа да се запази: { $why }
own-lang-not-used = Вашият език „{ $name }“ не се използва: { $why }
own-lang-started-bundled = Стартирано с --bundled-language: Вашите собствени езици няма да се четат до следващото стартиране
own-lang-key-taken = { $keys } винаги връща език на Ferris IDEA и не може да се даде на друго действие

## Why it is not used: the folder and the file
own-lang-store-link = на мястото на файла или папката му има връзка
own-lang-store-rights = файлът или папката му принадлежи на друг или други могат да го четат или променят
own-lang-store-too-large = файлът е по-голям от 2 MiB
own-lang-store-changed = променен е извън Ferris IDEA
own-lang-store-too-many = вече има { $max } собствени езика
own-lang-store-missing = файлът му липсва
own-lang-store-io = файлът не може да се прочете или запише: { $why }

## What is wrong in the file
own-lang-file-utf8 = ред { $line }: файлът не е UTF-8
own-lang-file-character = ред { $line }: знакът { $code } не е позволен, защото никой не го вижда
own-lang-file-deep = ред { $line }: скобите са вложени твърде дълбоко
own-lang-file-syntax = ред { $line }: това не е Fluent
own-lang-file-many = файлът има повече от { $max } текста
own-lang-file-twice = ред { $line }: { $id } се среща два пъти
own-lang-file-slow = проверката на файла отне твърде много време

## What is wrong with the lines it begins with
own-lang-head-none = първият ред не е „### ferris-idea: language“
own-lang-head-missing = редът „{ $key }“ липсва в началото на файла
own-lang-head-twice = редът „{ $key }“ се среща два пъти в началото на файла
own-lang-head-format = тази версия не познава формата „{ $value }“
own-lang-head-tag = „{ $value }“ не е езиков код
own-lang-head-name = името трябва да има от 1 до { $max } видими знака
own-lang-question = Този въпрос винаги се показва с думите на самата Ferris IDEA.
