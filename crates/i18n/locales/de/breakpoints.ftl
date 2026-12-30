### Haltepunkte (SPEC-0127, SPEC-0146).
### needs native review

breakpoints-title = Haltepunkte
breakpoints-line = Zeilenhaltepunkt
breakpoints-method = Methodenhaltepunkt

breakpoints-enabled = Aktiviert
breakpoints-suspend = Anhalten
breakpoints-suspend-all = Alle
breakpoints-suspend-thread = Thread
breakpoints-watch = Überwachen
breakpoints-entry = Methodeneintritt
breakpoints-exit = Methodenaustritt
breakpoints-log-hit = Meldung „Haltepunkt erreicht“ protokollieren
breakpoints-log-stack = Stacktrace protokollieren
breakpoints-remove-once = Nach dem ersten Treffer entfernen

breakpoints-condition = Bedingung
breakpoints-condition-hint = nur anhalten, wenn wahr, z. B. i == 3
breakpoints-condition-hint-kotlin = nur anhalten, wenn wahr, z. B. i == 3 · Kotlin: von Ferris IDEA bei jedem Treffer ausgewertet (langsamer)
breakpoints-pass-count = Durchlaufzähler
breakpoints-pass-count-hint = nur bei diesem Treffer anhalten, z. B. 5
breakpoints-log-message = Protokollmeldung
breakpoints-log-message-hint = protokollieren statt anhalten; {"{"}expr{"}"} wird ausgewertet
breakpoints-instances = Instanzfilter
breakpoints-instances-hint = nur für diese Objekte: IDs, wie die Werte sie zeigen, z. B. 33
breakpoints-classes = Klassenfilter
breakpoints-classes-hint = nur in diesen Klassen: dbg.*, -dbg.Main$Item schließt aus
breakpoints-callers = Aufruferfilter
breakpoints-callers-hint = nur bei Aufruf aus: Main.main, -Main.test schließt aus
breakpoints-depends = Deaktiviert, bis dieser erreicht ist
breakpoints-after-hit = Nach dem Treffer
breakpoints-after-hit-button = Nach dem Treffer: { $choice } ({ $key })
breakpoints-leave-enabled = Aktiviert lassen
breakpoints-disable-again = Wieder deaktivieren

breakpoints-exceptions-of = { $language }-Ausnahmehaltepunkte
breakpoints-any-off = Jede Ausnahme: aus
breakpoints-any-caught = Jede Ausnahme: abgefangen
breakpoints-any-uncaught = Jede Ausnahme: nicht abgefangen
breakpoints-any-both = Jede Ausnahme: abgefangen und nicht abgefangen
breakpoints-caught = Abgefangene Ausnahmen
breakpoints-uncaught = Nicht abgefangene Ausnahmen
breakpoints-types = Ausnahmetypen
breakpoints-types-hint = leer: jede Ausnahme; sonst Typen, z. B. java.lang.NullPointerException
breakpoints-thrown-in = Ausnahmeklassen
breakpoints-thrown-in-hint = nur, wenn in diesen Klassen ausgelöst (Java): dbg.*, -dbg.Test schließt aus
breakpoints-method-group = Methodenhaltepunkte
breakpoints-method-new = (neuer Methodenhaltepunkt)
breakpoints-method-name = Methode
breakpoints-method-name-hint = Funktion oder Methode, z. B. main, Shapes::area, com.acme.Shop.total
breakpoints-method-condition = Bedingung der Methode
breakpoints-field-group = Feldüberwachungspunkte
breakpoints-field-new = (neuer Feldüberwachungspunkt)
breakpoints-field-name = Feld
breakpoints-field-name-hint = das Feld, z. B. dbg.Main.Counter.n oder dbg.Main$Counter#n
breakpoints-field-condition = Bedingung des Feldes
breakpoints-only-when-true = nur anhalten, wenn wahr
breakpoints-field-stop = Anhalten bei: { $access }

breakpoints-no-lines = Keine Zeilenhaltepunkte. Klicken Sie auf eine Zeilennummer, um einen hinzuzufügen.
breakpoints-line-group = Zeilenhaltepunkte
breakpoints-go-to-source = Zum Quellcode (F4)
breakpoints-add-method = + Methodenhaltepunkt (⌘N)
breakpoints-add-field = + Feldüberwachungspunkt (⇧⌘N)

breakpoints-keys-expanded = ⇧↩ einklappen · ⌘↩ fertig
breakpoints-keys = ⇧↩ ausklappen · ↑↓ zuletzt
breakpoints-more = Mehr ({ $key })
