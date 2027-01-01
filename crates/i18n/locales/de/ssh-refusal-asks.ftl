### Warum eine SSH-Verbindung oder das Koppeln abgelehnt wird (SPEC-0369 behaviours 14, 33).
### needs native review

ssh-refusal-unknown-key = { $host }: Der Host-Schlüssel ist noch nicht bekannt. Einmal in einem Terminal verbinden (`{ $command }`), den Fingerabdruck prüfen und den Schlüssel dort akzeptieren
ssh-refusal-changed-key = { $host }: Der Host-Schlüssel hat sich seit der letzten Verbindung GEÄNDERT. Es wurde nichts gesendet. Vor dem Aktualisieren von known_hosts beim Besitzer des Hosts nachfragen
ssh-refusal-no-pq = { $host }: Der Host bietet keinen Post-Quanten-Schlüsselaustausch (dort ist OpenSSH 9.0 oder neuer nötig, ML-KEM ab 9.9). Ferris IDEA verbindet nur mit Post-Quanten-Schutz (ADR-0025); es wurde nichts gesendet
ssh-refusal-client-without-pq = Der lokale SSH-Client bietet keinen Post-Quanten-Schlüsselaustausch; OpenSSH aktualisieren ({ $needs }). Ferris IDEA weicht nicht auf einen klassischen Schlüsselaustausch aus (ADR-0025)
ssh-refusal-needs-hybrid = OpenSSH 9.0 oder neuer; ML-KEM ab 9.9
ssh-refusal-needs-ml-kem = OpenSSH 9.9 oder neuer (ML-KEM)
ssh-refusal-hop-without-pq = { $host }: Der Jump-Host { $hop } bietet keinen Post-Quanten-Schlüsselaustausch (dort ist OpenSSH 9.0 oder neuer nötig, ML-KEM ab 9.9). Ferris IDEA verlangt für jeden Zwischenschritt Post-Quanten-Schutz (ADR-0025); an { $host } wurde nichts gesendet
ssh-refusal-proxy-command = { $host }: Die SSH-Konfiguration führt einen eigenen ProxyCommand aus, den Ferris IDEA nicht an den Post-Quanten-Schlüsselaustausch binden kann (ADR-0025); es wurde nichts gestartet. Stattdessen ProxyJump verwenden (Ferris IDEA schützt jeden Zwischenschritt) oder ihn unter Einstellungen > Versionskontrolle erlauben (ssh.allowOwnProxyCommand)
ssh-refusal-pair-not-local = Zum Koppeln eines Geräts ist ein lokales Projekt nötig, das über das Backend im selben Prozess geöffnet ist (Einstellungen › Darstellung & Verhalten › Systemeinstellungen); { $project } ist keines
ssh-refusal-the-remote = das Remote
ssh-refusal-tunnel-no-pq = Der SSH-Host `{ $host }` bietet keinen Post-Quanten-Schlüsselaustausch. Ferris IDEA öffnet SSH-Tunnel nur mit Post-Quanten-Schutz (ADR-0025): Aktualisieren Sie OpenSSH auf dem SSH-Host auf 9.0 oder neuer (ML-KEM ab 9.9). An die Datenbank wurde nichts gesendet.
ssh-refusal-tunnel-client-without-pq = Der SSH-Client auf diesem Computer bietet keinen Post-Quanten-Schlüsselaustausch. Aktualisieren Sie OpenSSH hier ({ $needs }); Ferris IDEA weicht nicht auf einen klassischen Schlüsselaustausch aus (ADR-0025). Es wurde nichts gesendet.
ssh-refusal-tunnel-port-taken = { $host }: Der lokale Tunnel-Port wurde von einem anderen Programm belegt; es wurde nichts gesendet
ssh-refusal-git-classic-kex = Git über SSH zu { $hosts } hat den klassischen Schlüsselaustausch { $kex } verwendet, keinen Post-Quanten-Austausch: Azure DevOps bietet keinen an (ADR-0025-Ausnahme, Einstellung { $setting }). Aufgezeichneter Datenverkehr könnte von einem künftigen Quantencomputer entschlüsselt werden; verwenden Sie HTTPS mit einem Token oder SSH, sobald Azure DevOps einen Post-Quanten-Schlüsselaustausch anbietet
