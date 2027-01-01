### Die Zeilen, die Ferris IDEA selbst in die Debug-Konsole schreibt
### needs native review

e4-console-client-side = Der Debug-Adapter kann weder Haltepunktbedingungen noch Trefferzahlen oder Protokollmeldungen auswerten; Ferris IDEA wertet sie bei jedem Treffer aus. Das ist langsamer: Das Programm hält jedes Mal kurz an, wenn eine solche Zeile erreicht wird.
e4-console-kotlin-nested = kotlin-debug-adapter hat die Haltepunkte von { $file } für die Klassen in `{ $class }` nicht angenommen; sie halten nur im Code von `{ $class }` selbst und in bereits geladenen inneren Klassen.
e4-console-unbound = Der Haltepunkt bei { $file }:{ $line } kann das Programm nicht anhalten: { $why }.
e4-console-condition = Die Bedingung `{ $condition }` bei { $place } ließ sich nicht auswerten: { $why }. Dort angehalten.
