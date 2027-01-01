### Das Werkzeugfenster Profiler, das Anhängen an einen Prozess und die Zeiten neben den Zeilen (SPEC-0120).
### needs native review

profiler-title = Profiler
profiler-tab-call-tree = Aufrufbaum
profiler-tab-hot-spots = Hotspots
profiler-tab-flame = Flame-Graph
profiler-tab-timeline = Zeitleiste
profiler-tab-events = Ereignisse
profiler-tab-types = Ereignistypen
profiler-ms = { $ms } ms
profiler-lane = { $thread }  { $from }–{ $to }  CPU { $cpu }  gewartet { $waited }
profiler-event-type = Typ  { $name }
profiler-stack = Stapel
profiler-peak = JVM bis { $jvm } · Rechner { $machine }
profiler-no-cpu = keine CPU-Last aufgezeichnet
profiler-thread = Thread { $name }
profiler-busy = { $name } wird profiliert…
profiler-none = Noch kein Profil: Ausführungskonfiguration wählen und Profilieren wählen
profiler-samples = { $count } Stichproben
profiler-measured = { $amount } gemessen
profiler-held = { $amount } belegt
profiler-of-allocations = · Allokationen
profiler-of-total-time = · Gesamtzeit
profiler-dropped =
    { $n ->
        [one] · { $n } weiteres Ereignis nicht behalten
       *[other] · { $n } weitere Ereignisse nicht behalten
    }
profiler-self = selbst { $time }
profiler-total = gesamt { $time }
profiler-gc-pauses =
    { $n ->
        [one] GC  { $n } Pause in { $span }
       *[other] GC  { $n } Pausen in { $span }
    }
profiler-attach-head = An laufenden Prozess anhängen: Teil des Befehls oder PID tippen
profiler-filter = Filter: { $filter }
profiler-cpu-time = CPU-Zeit
profiler-total-time = Gesamtzeit
profiler-allocations = Allokationen
profiler-help-picker = Tippen filtert · Enter hängt an (CPU) · ⌥Enter Heap-Abbild · Escape schließt
profiler-help-hot-memory = Funktionen nach selbst allokierten Bytes · Enter Quelle · Tab nächste Ansicht · F5 erneut profilieren
profiler-help-flame-memory = Breite = Anteil der belegten Bytes, oberste Aufrufe unten · Doppelklick öffnet die Quelle
profiler-help-tree = ↑↓ wählen · → auf · ← zu · Enter Quelle · P nur Projektcode · Tab nächste Ansicht · F5 erneut profilieren
profiler-help-hot = Funktionen nach eigener Zeit · Enter Quelle · P nur Projektcode · Tab nächste Ansicht · F5 erneut profilieren
profiler-help-flame = Breite = Anteil am Lauf, oberste Aufrufe unten · Klick wählt, Doppelklick öffnet die Quelle
profiler-help-timeline = Threads im Lauf: Dauer, Ausführung, Warten; CPU und GC oben · ↑↓ wählen · Enter zeigt Aufrufe · = − Zoom · ←→ schieben · 0 alles · T CPU-/Gesamtzeit
profiler-help-types = Alle Ereignistypen der Aufzeichnung nach Kategorie mit Anzahl · Enter listet die Ereignisse mit Eigenschaften
profiler-help-events = Ereignisse nach Beginn, Eigenschaften unten · ↑↓ wählen · Enter Quelle · 5 diese Ereignisse · 6 alle Ereignistypen
profiler-properties = Eigenschaften des Ereignisses
profiler-only-project = Nur Projektcode
profiler-close-profile = Profil schließen
profiler-end-limit = · an der Zeitgrenze beendet
profiler-end-unknown = · Exit-Code unbekannt
profiler-end-code = · Exit-Code { $code }
profiler-end-signal = · durch Signal beendet

profiler-not-in-workspace = { $file } liegt nicht im Arbeitsbereich
profiler-cannot-list = Prozesse lassen sich nicht auflisten: { $error }
profiler-already = Es wird bereits ein Profil aufgezeichnet
profiler-process = Prozess { $pid }
profiler-attached-title = { $name } (angehängt)
profiler-attached = An { $pid } angehängt
profiler-attach-failed = Anhängen an { $pid } fehlgeschlagen: { $error }
profiler-done = { $name } profiliert: { $ms } ms
profiler-failed = Profilieren von { $name } fehlgeschlagen: { $error }
profiler-not-in-profile = { $name } ist nicht im angezeigten Profil
profiler-line = Zeile { $line }: { $share } des Laufs ({ $total }), selbst { $own_share } ({ $own }) in { $where }
