### Annotationen, Commit-Verlauf, Datenbank-Ergebnisse und Kopien zum Host
### needs native review

git-run-not-started = Nicht gestartet: { $name }
git-run-no-settings = kein Einstellungsordner
git-bad-regex = Ungültiger regulärer Ausdruck: { $why }
git-blame-not-committed = nicht committet
git-blame-no-editor = Datei öffnen, um sie zu annotieren
git-blame-uncommitted = Noch nicht committet
git-blame-changed = Diese Zeile wurde seit dem letzten Commit geändert.
git-blame-click = Klicken, um den Commit im Git-Log zu zeigen
git-blame-no-repository = Annotieren nicht möglich: { $file } liegt in keinem Git-Repository
git-blame-untracked = Annotieren nicht möglich: { $file } wird von Git nicht verfolgt
git-blame-no-version = Annotieren nicht möglich: { $file } hat noch keine committete Version
git-blame-failed = Annotieren von { $file } nicht möglich: { $why }
git-history-empty = Noch keine Commit-Nachrichten im Verlauf dieses Projekts
git-history-no-remote = Den Verlauf der Commit-Nachrichten gibt es in einem Remote-Projekt noch nicht
git-history-unread = Der Verlauf der Commit-Nachrichten ({ $file }) wurde nicht gelesen: { $why }. Er beginnt beim nächsten Commit leer
git-history-not-saved = Die Commit-Nachricht wurde nicht in den Verlauf übernommen ({ $file }): { $why }
git-db-copy-failed-at = Kopieren bei Anweisung { $n } fehlgeschlagen: { $why } ({ $statement })
git-db-copy-failed = Kopieren fehlgeschlagen: { $why }
git-db-copied = Tabelle kopiert
git-db-copied-rows =
    { $n ->
        [one] Tabelle kopiert: { $n } Zeile
       *[other] Tabelle kopiert: { $n } Zeilen
    }
git-db-plan =
    { $n ->
        [one] Plan von { $first }: { $n } Schritt
       *[other] Plan von { $first }: { $n } Schritte
    }
git-db-plan-failed = Plan von { $first }: { $why }
git-db-compared = `{ $source }` mit `{ $target }` verglichen: Unterschiede: { $differences }, Anweisungen: { $statements }
git-db-compared-left = `{ $source }` mit `{ $target }` verglichen: Unterschiede: { $differences }, Anweisungen: { $statements }, ausgelassene destruktive: { $left }
git-db-next-transaction = Die nächste Transaktion konnte nicht gestartet werden: { $why }
git-db-committed =
    { $n ->
        [one] { $n } Änderung committet
       *[other] { $n } Änderungen committet
    }
git-db-change-failed = Änderung { $n } fehlgeschlagen, nichts wurde geändert: { $why }
git-db-nothing-changed = nichts wurde geändert: { $why }
git-db-exported = `{ $name }` nach { $path } exportiert
git-db-exported-with = `{ $name }` nach { $path } exportiert, mit { $file }
git-db-exported-left = `{ $name }` nach { $path } exportiert; ausgelassen: { $left }
git-db-exported-both = `{ $name }` nach { $path } exportiert, mit { $file }; ausgelassen: { $left }
