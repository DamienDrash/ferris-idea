### Rückfragen zu Textverlust und Geheimnissen für Git
### protected: bundled texts only
### needs native review

git-vault-question =
    { $op ->
        [push] Tresoreintrag „{ $name }“ für Push verwenden?
        [fetch] Tresoreintrag „{ $name }“ für Fetch verwenden?
        [update] Tresoreintrag „{ $name }“ für Update verwenden?
        [reset-upstream] Tresoreintrag „{ $name }“ für Reset verwenden?
        [clone] Tresoreintrag „{ $name }“ für Klonen verwenden?
       *[other] Tresoreintrag „{ $name }“ für Git verwenden?
    }
git-vault-detail =
    { $op ->
        [push] Ferris IDEA gibt seinen Wert nur diesem einen Git-Befehl für { $destination }: ein Passwort einmal über den Credential Helper, einen SSH-Schlüssel über einen eigenen Agent, der einmal signiert. Danach können Schlüsseldateien probiert werden, die Ihre SSH-Einstellungen für den Host nennen. Ihre eigenen Credential Helper und Ihr SSH-Agent werden bei diesem Befehl nicht gefragt. „Ablehnen“ führt Push ohne den Eintrag aus.
        [fetch] Ferris IDEA gibt seinen Wert nur diesem einen Git-Befehl für { $destination }: ein Passwort einmal über den Credential Helper, einen SSH-Schlüssel über einen eigenen Agent, der einmal signiert. Danach können Schlüsseldateien probiert werden, die Ihre SSH-Einstellungen für den Host nennen. Ihre eigenen Credential Helper und Ihr SSH-Agent werden bei diesem Befehl nicht gefragt. „Ablehnen“ führt Fetch ohne den Eintrag aus.
        [update] Ferris IDEA gibt seinen Wert nur diesem einen Git-Befehl für { $destination }: ein Passwort einmal über den Credential Helper, einen SSH-Schlüssel über einen eigenen Agent, der einmal signiert. Danach können Schlüsseldateien probiert werden, die Ihre SSH-Einstellungen für den Host nennen. Ihre eigenen Credential Helper und Ihr SSH-Agent werden bei diesem Befehl nicht gefragt. „Ablehnen“ führt Update ohne den Eintrag aus.
        [reset-upstream] Ferris IDEA gibt seinen Wert nur diesem einen Git-Befehl für { $destination }: ein Passwort einmal über den Credential Helper, einen SSH-Schlüssel über einen eigenen Agent, der einmal signiert. Danach können Schlüsseldateien probiert werden, die Ihre SSH-Einstellungen für den Host nennen. Ihre eigenen Credential Helper und Ihr SSH-Agent werden bei diesem Befehl nicht gefragt. „Ablehnen“ führt Reset ohne den Eintrag aus.
        [clone] Ferris IDEA gibt seinen Wert nur diesem einen Git-Befehl für { $destination }: ein Passwort einmal über den Credential Helper, einen SSH-Schlüssel über einen eigenen Agent, der einmal signiert. Danach können Schlüsseldateien probiert werden, die Ihre SSH-Einstellungen für den Host nennen. Ihre eigenen Credential Helper und Ihr SSH-Agent werden bei diesem Befehl nicht gefragt. „Ablehnen“ führt Klonen ohne den Eintrag aus.
       *[other] Ferris IDEA gibt seinen Wert nur diesem einen Git-Befehl für { $destination }: ein Passwort einmal über den Credential Helper, einen SSH-Schlüssel über einen eigenen Agent, der einmal signiert. Danach können Schlüsseldateien probiert werden, die Ihre SSH-Einstellungen für den Host nennen. Ihre eigenen Credential Helper und Ihr SSH-Agent werden bei diesem Befehl nicht gefragt. „Ablehnen“ führt Git ohne den Eintrag aus.
    }
git-vault-deny = Ablehnen
git-vault-once = Einmal erlauben
git-vault-session = Für diese Sitzung erlauben
git-switch-cancel = Abbrechen
git-switch-aside = Meine Änderungen beiseitelegen, wechseln, zurückholen
git-switch-both = Beide Versionen anzeigen
git-switch-question =
    { $count ->
        [one] Nicht gewechselt: { $files } hat hier Änderungen und auf „{ $branch }“ eine andere Version
       *[other] Nicht gewechselt: { $files } haben hier Änderungen und auf „{ $branch }“ eine andere Version
    }
git-db-keeps-title = Die Datenbank behält die Änderung
git-safe-configurations = Sicherer Modus: diesem Projekt wird nicht vertraut; seine Konfigurationen sind schreibgeschützt und nichts startet („Projekt vertrauen…“ im Banner).
git-safe-trusted-already = Das Projekt ist nicht im sicheren Modus: ihm wird bereits vertraut
git-unsafe-ask-already = Riskante Änderungen fragen bereits vor dem Ausführen
git-unsafe-ask-again = Riskante Änderungen fragen wieder vor dem Ausführen
git-run-not-kept = Einmal gestartet; die Erlaubnis konnte nicht gespeichert werden: { $why }
git-run-asks-again = { $name } fragt vor dem Start wieder
git-run-not-revoked = Widerruf fehlgeschlagen: { $why }
git-plugin-starts = Plugins können keine Programme starten. Ferris IDEA startet genau dies, ohne Shell:
git-plugin-press-yourself = Von einem Programm gesendete Tasten entscheiden dies nicht: die Taste selbst drücken
git-plugin-run-keys = ↑↓ oder Tab wählt · Enter bestätigt · Escape bricht ab
git-plugin-grants = Freigaben gelten je Plugin und Host; widerrufbar unter Einstellungen › Plugins.
git-plugin-cancel = Abbrechen
git-plugin-allow = Erlauben und verbinden
git-plugin-network-keys = Tab oder ←→ wählt · Enter bestätigt · Escape bricht ab
