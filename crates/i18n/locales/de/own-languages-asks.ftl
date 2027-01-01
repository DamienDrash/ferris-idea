### protected: bundled texts only
### needs native review

## $name is the name the person gave the language, $base the bundled language's own name
own-lang-mark = { $name } · von Ihnen
own-lang-menu = Ihre Sprache „{ $name }“ ist in Gebrauch: zu { $base } wechseln
own-lang-left = Das Fenster spricht wieder { $base }. Ihre Sprache „{ $name }“ bleibt erhalten; Sie wählen sie in Einstellungen › Erscheinungsbild › Sprache
own-lang-left-unsaved = Das Fenster spricht { $base }, bis Sie es schließen; das ließ sich aber nicht speichern: { $why }
own-lang-not-used = Ihre Sprache „{ $name }“ wird nicht verwendet: { $why }
own-lang-started-bundled = Mit --bundled-language gestartet: Ihre eigenen Sprachen werden erst beim nächsten Start gelesen
own-lang-key-taken = { $keys } führt immer zu einer Sprache von Ferris IDEA zurück und kann keiner anderen Aktion gegeben werden

## Why it is not used: the folder and the file
own-lang-store-link = an der Stelle ihrer Datei oder ihres Ordners steht ein Verweis
own-lang-store-rights = ihre Datei oder ihr Ordner gehört jemand anderem, oder andere dürfen sie lesen oder ändern
own-lang-store-too-large = die Datei ist größer als 2 MiB
own-lang-store-changed = sie wurde außerhalb von Ferris IDEA geändert
own-lang-store-too-many = es gibt schon { $max } eigene Sprachen
own-lang-store-missing = ihre Datei ist nicht da
own-lang-store-io = die Datei lässt sich nicht lesen oder schreiben: { $why }

## What is wrong in the file
own-lang-file-utf8 = Zeile { $line }: Die Datei ist kein UTF-8
own-lang-file-character = Zeile { $line }: Das Zeichen { $code } ist nicht erlaubt, weil niemand es sieht
own-lang-file-deep = Zeile { $line }: Klammern sind zu tief verschachtelt
own-lang-file-syntax = Zeile { $line }: Das ist kein Fluent
own-lang-file-many = die Datei hat mehr als { $max } Texte
own-lang-file-twice = Zeile { $line }: { $id } steht zweimal da
own-lang-file-slow = die Prüfung der Datei hat zu lange gedauert

## What is wrong with the lines it begins with
own-lang-head-none = die erste Zeile ist nicht „### ferris-idea: language“
own-lang-head-missing = die Zeile „{ $key }“ fehlt am Anfang der Datei
own-lang-head-twice = die Zeile „{ $key }“ steht zweimal am Anfang der Datei
own-lang-head-format = diese Version kennt das Format „{ $value }“ nicht
own-lang-head-tag = „{ $value }“ ist kein Sprachkürzel
own-lang-head-name = der Name braucht 1 bis { $max } sichtbare Zeichen
own-lang-question = Diese Frage steht immer in den Worten von Ferris IDEA.
