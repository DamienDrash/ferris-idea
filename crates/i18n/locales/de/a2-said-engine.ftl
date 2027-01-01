### What containers, Kubernetes and remote hosts refuse (crates/containers, crates/remote), by their English sentence.
### needs native review

said-engine-no-channel = kein Kanal in den Arbeitsbereich: { $a }
said-engine-docker-unreachable = Docker unter { $a } ist nicht erreichbar: { $b }
said-engine-docker-status = Docker antwortete { $a }: { $b }
said-engine-docker-answer = unerwartete Antwort von Docker: { $a }
said-engine-kubectl-missing = kubectl ist nicht installiert (https://kubernetes.io/docs/tasks/tools/)
said-engine-kubectl-output = unerwartete Ausgabe von kubectl: { $a }
said-engine-already-accepts = dieses Projekt nimmt bereits Geräte unter { $a } an
said-engine-shared-first = dieses Projekt ist freigegeben; beenden Sie die Freigabe, bevor Sie ein eigenes Gerät koppeln
said-engine-not-address = { $a } ist keine Adresse dieses Rechners; wählen Sie eine seiner Adressen
said-engine-host-exists = { $a } ist bereits ein Host in { $b }; wählen Sie einen anderen Alias
said-engine-host-config = { $a } stammt aus ~/.ssh/config, die Ferris IDEA nie ändert; bearbeiten Sie die Datei selbst
said-engine-host-unknown = { $a } gehört nicht zu den Hosts von Ferris IDEA
said-engine-host-no-list = die Hostliste von Ferris IDEA ist nicht verfügbar: kein Einstellungsordner (setzen Sie HOME oder FERRIS_IDEA_CONFIG_DIR)
said-engine-host-unwritten = die Hostliste von Ferris IDEA konnte nicht geschrieben werden: { $a }
said-engine-share-local = nur ein Projekt dieses Computers wird aus seinem Fenster freigegeben; { $a } ist keines
said-engine-share-not = dieses Projekt ist nicht freigegeben
said-engine-share-busy = gerade wird jemand hereingelassen; schließen Sie das zuerst ab
said-engine-unreachable = { $a }: Der Host ist nicht erreichbar: { $b }
said-engine-timeout = { $a }: keine Antwort innerhalb von { $b } s
said-engine-conflict = Konflikt: { $a } wurde seit dem Lesen auf dem Host geändert (erwarteter Stempel { $b }, Stempel des Hosts { $c }); nichts wurde geschrieben
