### Einen Agenten starten und was er darf (SPEC-0348, SPEC-0357, SPEC-0363).
### needs native review

ai-sessions-asks-approval =
    { $what ->
        [command] { $name }: Befehl braucht Ihre Freigabe
        [file] { $name }: Dateiänderung braucht Ihre Freigabe
       *[other] { $name } wartet auf Ihre Freigabe
    }
ai-sessions-asks-cancel = Abbrechen
ai-sessions-asks-close = Schließen

ai-sessions-asks-one-prompt = Führt einen Prompt aus
ai-sessions-asks-once = { $name } einmal ausführen
ai-sessions-asks-once-how = { $words }. Er arbeitet ohne Rückfragen, in einem eigenen Worktree und ohne die Werkzeuge von Ferris IDEA.
ai-sessions-asks-prompt = Prompt
ai-sessions-asks-run = Ausführen

ai-sessions-asks-confined-row = Startet in einem abgeschirmten Terminal
ai-sessions-asks-confined-popup = In einem abgeschirmten Terminal starten
ai-sessions-asks-confined = { $name } in einem abgeschirmten Terminal starten
ai-sessions-asks-confined-how = { $words }. Er arbeitet in einem eigenen Worktree und ohne die Werkzeuge von Ferris IDEA. Dieses Fenster zeigt sein Terminal und schreibt nichts hinein.
ai-sessions-asks-start = Starten
ai-sessions-asks-read-only = Sein abgeschirmtes Terminal, nur zum Lesen
ai-sessions-asks-screen = Abgeschirmtes Terminal

ai-sessions-asks-continue = Diese Sitzung von Claude Code in einem neuen Terminal-Tab fortsetzen?
ai-sessions-asks-continue-yes = Fortsetzen
ai-sessions-asks-claude = Claude Code läuft in einem Terminal-Tab dieses Projekts mit Ihrer eigenen Anmeldung bei Claude Code.
ai-sessions-dismiss = Ausblenden
ai-sessions-dismiss-name = Fehler ausblenden
ai-sessions-in-window = in diesem Fenster · Ihr Claude-Abo
