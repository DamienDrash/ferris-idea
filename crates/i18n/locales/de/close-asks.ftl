### Was aus arbeitenden Agenten wird, wenn das Fenster ihres Projekts schließt (SPEC-0393 Verhalten 5).
### needs native review

close-agents-one = Agenten arbeiten noch in { $project }
close-agents-many = Agenten arbeiten noch in { $n } Projekten
close-agents-kept = Agenten können ohne Fenster weiterarbeiten. Was sie fragen, wartet auf Ihre Antwort; inzwischen wird nichts erlaubt.
close-agents-keep = Agenten weiterlaufen lassen
close-agents-stop = Agenten stoppen und schließen
close-agents-cancel = Abbrechen

quit-agents = { $count ->
    [one] 1 Agent arbeitet noch. Beenden stoppt ihn.
   *[other] { $count } Agenten arbeiten noch. Beenden stoppt sie.
}
quit-agents-stop = Agenten stoppen und beenden

close-agents-from-now-on = Künftig immer so
close-agents-four-hours = Jeden Agenten nach 4 Stunden Laufzeit stoppen
close-agents-no-limit = Die Zeitgrenze ließ sich nicht setzen, deshalb wurde nichts geschlossen
close-agents-no-folder = Es gibt keinen Ordner für die Einstellungen
close-agents-on-host = Auf dem anderen Computer arbeiten noch Agenten
close-agents-end = Endet mit dem Fenster:
