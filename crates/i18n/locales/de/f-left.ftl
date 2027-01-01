### Refused layout actions and the kind of place a chooser names (SPEC-0369 behaviour 14).
### needs native review
f2-goto-what = { $kind ->
        [type] Typdeklaration
        [impl] Implementierung
       *[decl] Deklaration
    }
f2-layout-empty = Ein Layoutname darf nicht leer sein
f2-layout-long = Ein Layoutname hat höchstens { $max } Zeichen
f2-layout-separator = Ein Layoutname darf weder / noch \ enthalten
f2-layout-control = Ein Layoutname darf keine Zeilenumbrüche oder anderen Steuerzeichen enthalten
f2-layout-reserved = „Default“ ist der Name des Standardlayouts
f2-layout-taken = Ein Layout namens „{ $name }“ ist bereits vorhanden
f2-layout-unknown = Es gibt kein Layout namens „{ $name }“
f2-layout-default = Das Standardlayout lässt sich nicht ändern; speichern Sie das aktuelle Layout unter einem neuen Namen
f2-layout-selected = Layout „{ $name }“ ist ausgewählt; wählen Sie vor dem Löschen ein anderes Layout
f2-layout-full = Es werden höchstens { $max } Layouts aufbewahrt; löschen Sie zuerst eines
f2-layout-newer = Die gespeicherten Layouts stammen von einem neueren Ferris IDEA (Format { $found }; diese Version liest bis { $read }); das Standardlayout wird verwendet und die Datei bleibt unverändert
f2-layout-broken = Die gespeicherten Layouts konnten nicht gelesen werden ({ $why }); das Standardlayout wird verwendet
