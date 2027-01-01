### What containers, Kubernetes and remote hosts refuse (crates/containers, crates/remote), by their English sentence.

said-engine-no-channel = no channel into the workspace: { $a }
said-engine-docker-unreachable = cannot reach Docker at { $a }: { $b }
said-engine-docker-status = Docker answered { $a }: { $b }
said-engine-docker-answer = unexpected answer from Docker: { $a }
said-engine-kubectl-missing = kubectl is not installed (https://kubernetes.io/docs/tasks/tools/)
said-engine-kubectl-output = unexpected output from kubectl: { $a }
said-engine-already-accepts = this project already accepts devices on { $a }
said-engine-shared-first = this project is shared; stop sharing it before you pair a device of your own
said-engine-not-address = { $a } is not an address of this machine; pick one of its addresses
said-engine-host-exists = { $a } is already a host in { $b }; choose another alias
said-engine-host-config = { $a } comes from ~/.ssh/config, which Ferris IDEA never changes; edit that file yourself
said-engine-host-unknown = { $a } is not one of Ferris IDEA's hosts
said-engine-host-no-list = Ferris IDEA's host list is not available: no settings folder (set HOME or FERRIS_IDEA_CONFIG_DIR)
said-engine-host-unwritten = Ferris IDEA's host list could not be written: { $a }
said-engine-share-local = only a project of this computer is shared from its window; { $a } is not one
said-engine-share-not = this project is not shared
said-engine-share-busy = somebody is being let in right now; finish that first
said-engine-unreachable = { $a }: cannot reach the host: { $b }
said-engine-timeout = { $a }: no answer within { $b } s
said-engine-conflict = conflict: { $a } changed on the host since it was read (expected stamp { $b }, host stamp { $c }); nothing was written
