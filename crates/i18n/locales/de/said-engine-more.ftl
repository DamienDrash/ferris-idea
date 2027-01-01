### Errors of containers, remote and databases without a row before (SPEC-0369 behaviour 14)
### needs native review

said-engine-login-refused = { $a }: Anmeldung abgelehnt. Ferris IDEA verwendet nur Ihre SSH-Schlüssel und Ihren Agent; fügen Sie einen Schlüssel hinzu (`ssh-add`) oder eine IdentityFile in ~/.ssh/config
said-engine-ssh = ssh: { $a }
said-engine-kubectl = kubectl: { $a }
said-engine-through-plugin = { $a } verbindet sich über das WebAssembly-Plugin `{ $b }`; verwenden Sie „Verbindung testen“ oder das MCP-Tool test_connection
said-engine-devcontainer-start = Der Dev Container kann nicht starten: { $a }
said-engine-image-build = Der Bau des Images ist fehlgeschlagen: { $a }
said-engine-feature = Ein Feature kann nicht installiert werden: { $a }
said-engine-workspace-start = Der Arbeitsbereich kann nicht starten: { $a }
said-engine-not-this-workspace = { $a } ist vorhanden, gehört aber nicht zu diesem Arbeitsbereich; entfernen Sie es oder benennen Sie es um
said-engine-exit-code = { $a } ist mit dem Exit-Code { $b } fehlgeschlagen
said-engine-port-silent = Port { $a } des Arbeitsbereichs antwortet nicht: { $b }
said-engine-connections-open = Der Arbeitsbereich hat bereits { $a } Verbindungen offen
said-engine-context-large = Der Build-Kontext ist größer als 512 MiB; tragen Sie große Ordner in .dockerignore ein
said-engine-path-long = Der Pfad { $a } ist zu lang für den Build-Kontext
said-engine-file-large = { $a } ist größer als 1 MiB
said-engine-no-object = { $a } enthält kein Objekt
said-engine-tunnel = SSH-Tunnel: { $a }
said-engine-no-port = kein freier lokaler Port: { $a }
said-engine-disconnected = von Ihnen getrennt; „Neu verbinden“ verbindet erneut
said-engine-reattach-over = der Host hat die Sitzung für die Dauer der Wiederanbindung behalten; „Neu verbinden“ startet ein neues Backend und behält jede ungespeicherte Änderung
said-engine-reconnecting = Verbindung zu { $a } wird wiederhergestellt
said-engine-busy = { $a } stellt gerade die Verbindung wieder her; versuchen Sie es gleich noch einmal
