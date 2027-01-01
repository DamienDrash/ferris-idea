### Die Build-Werkzeugfenster, die Abhängigkeitsanalyse, Spring und die Hierarchie.
### needs native review

build-missing = { $missing } wurde nicht gefunden ({ $module })
build-not-resolved = { $module } ist noch nicht aufgelöst: zuerst das Build-Fenster neu laden
build-not-found-mark = (nicht gefunden)
build-not-found-part = · nicht gefunden
build-before-sync = Vor dem Synchronisieren
build-after-sync = Nach dem Synchronisieren
build-before-build = Vor dem Build
build-after-build = Nach dem Build
build-before-run = Vor dem Ausführen
build-trigger-on = { $task }: läuft ({ $when })
build-trigger-off = { $task }: läuft nicht mehr ({ $when })
build-press-shortcut = Tastenkürzel für { $task } drücken (Escape bricht ab)
build-shortcut-runs = { $keys } führt { $task } aus
build-shortcut-runs-also = { $keys } führt { $task } aus; auch belegt von { $others }
build-no-shortcut = Kein Tastenkürzel zugewiesen
build-analyzer-needs = Die Abhängigkeitsanalyse braucht ein Maven- oder Gradle-Modul
build-resolving-before = { $module } wird vor der Analyse aufgelöst…
build-unresolved = { $module } ließ sich nicht auflösen; siehe Probleme
build-diagram-needs = Das Abhängigkeitsdiagramm braucht ein Maven- oder Gradle-Modul
build-linked = { $file } verknüpft
build-select-module = Ein Modul zum Trennen wählen
build-unlinked = { $module } getrennt ({ $folder }); „+“ verknüpft die Build-Datei wieder
build-downloading-sources = Quellen werden heruntergeladen…
build-resolving = Abhängigkeiten werden aufgelöst…
build-reading = Wird gelesen…
build-no-files = Keine Build-Dateien in diesem Projekt
build-analyzer = Abhängigkeitsanalyse
build-conflicts =
    { $n ->
        [one] { $module } · { $n } Konflikt
       *[other] { $module } · { $n } Konflikte
    }
build-no-conflicts = Keine Versionskonflikte
build-versions = { $chosen } · { $count } Versionen
build-all-dependencies = Alle Abhängigkeiten
build-artifacts =
    { $n ->
        [one] { $n } Artefakt
       *[other] { $n } Artefakte
    }
build-paths =
    { $n ->
        [one] { $chosen } · { $n } Pfad
       *[other] { $chosen } · { $n } Pfade
    }
build-conflict-part = · Konflikt
build-profiles = Profile
build-dependencies = Abhängigkeiten

spring-needs = Benötigt ({ $count })
spring-needed-by = Benötigt von ({ $count })
spring-no-bean = Kein Bean des Projekts
spring-missing = { $kind }: kein Bean
spring-beans =
    { $n ->
        [one] { $n } Bean
       *[other] { $n } Beans
    }
spring-beans-of = { $listed } von { $all } Beans
spring-tests-hidden = · { $count } in Tests nicht gelistet
spring-type-to-filter = Zum Filtern tippen
spring-filter = Filter: { $text }
spring-kind = Art: { $kind }
spring-kind-all = Alle
spring-reading = Beans werden gelesen…
spring-tests = Tests
spring-no-match = Kein Bean passt zum Filter
spring-none = Keine Spring-Beans in den Java-Quellen des Projekts
spring-test-mark = Test

hierarchy-callers-of = Aufrufer von { $name }
hierarchy-callees-of = Aufrufe von { $name }
hierarchy-class-of = Klasse { $name }
hierarchy-supertypes-of = Obertypen von { $name }
hierarchy-subtypes-of = Untertypen von { $name }
hierarchy-method-of = Methode { $name }
hierarchy-callers = Aufrufer
hierarchy-callees = Aufgerufene
hierarchy-class = Klasse
hierarchy-supertypes = Obertypen
hierarchy-subtypes = Untertypen
hierarchy-legend = + definiert die Methode · - erbt sie · ! muss sie definieren
hierarchy-calls =
    { $n ->
        [one] { $place }  ({ $n } Aufruf)
       *[other] { $place }  ({ $n } Aufrufe)
    }
