### Was der Debugger sagt, wenn er nicht startet, und in der Statusleiste (SPEC-0091, SPEC-0127).
### needs native review

debug-note-cannot = Debuggen nicht möglich: { $why }
debug-note-cannot-language = { $language } kann nicht debuggt werden: { $why }
debug-note-cannot-attach = Anhängen nicht möglich: { $why }
debug-note-cannot-attach-language = Anhängen für { $language } nicht möglich: { $why }
debug-note-no-lldb = lldb-dap ist nicht installiert
debug-note-no-java = das Plugin java-debug ist nicht installiert (JAR com.microsoft.java.debug.plugin in ~/.local/opt/java-debug)
debug-note-no-node = node oder js-debug fehlt (js-debug nach ~/.local/opt entpacken oder FERRIS_IDEA_JS_DEBUG setzen)
debug-note-no-kotlin = kotlin-debug-adapter fehlt (nach ~/.local/opt entpacken oder FERRIS_IDEA_KOTLIN_DEBUG setzen)
debug-note-no-go = Delve ist nicht installiert (go install github.com/go-delve/delve/cmd/dlv@latest oder FERRIS_IDEA_DLV setzen)
debug-note-developer-mode = dieser Mac braucht den Entwicklermodus (`sudo DevToolsSecurity -enable`)

debug-note-attach-failed = Anhängen an { $target } nicht möglich: { $why }
debug-note-no-profile-folder = kein Ordner für das Browserprofil (kein Benutzerordner)
debug-note-browser-closing = der Browser der vorigen Sitzung dieses Projekts wird noch geschlossen
debug-note-profile-folder = Ordner des Browserprofils: { $why }
debug-note-build-failed = der Build ist fehlgeschlagen; es wurde nichts debuggt
debug-note-build-not-started = der Build konnte nicht starten: { $why }
debug-note-nothing-to-attach = es gibt nichts zum Anhängen
debug-note-pages = an Seiten wird nicht angehängt; die Ausführungskonfiguration der Seite debuggen

debug-note-exception = Ausnahme: { $info }
debug-note-hidden-frames =
    { $n ->
        [one] 1 ausgeblendeter Frame
       *[other] { $n } ausgeblendete Frames
    }
debug-note-not-paused = Auswerten nicht möglich: Das Programm ist nicht angehalten
debug-note-nothing-to-evaluate = Am Cursor gibt es nichts auszuwerten
debug-note-breakpoints-none = Keine Haltepunkte zum Entfernen
debug-note-breakpoints-none-file = In dieser Datei gibt es keine Haltepunkte zum Entfernen
debug-note-breakpoints-removed =
    { $n ->
        [one] 1 Haltepunkt entfernt
       *[other] { $n } Haltepunkte entfernt
    }
debug-note-breakpoints-removed-file =
    { $n ->
        [one] 1 Haltepunkt in dieser Datei entfernt
       *[other] { $n } Haltepunkte in dieser Datei entfernt
    }
