### Why an SSH connection or pairing is refused (SPEC-0369 behaviours 14, 33).
### protected: bundled texts only

ssh-refusal-unknown-key = { $host }: the host key is not known yet. Connect once in a terminal (`{ $command }`), check the fingerprint and accept it there
ssh-refusal-changed-key = { $host }: the host key CHANGED since the last connection. Nothing was sent. Check with the host's owner before updating known_hosts
ssh-refusal-no-pq = { $host }: the host offers no post-quantum key exchange (OpenSSH 9.0 or later needed there, ML-KEM from 9.9). Ferris IDEA connects only with post-quantum protection (ADR-0025); nothing was sent
ssh-refusal-client-without-pq = the local ssh client offers no post-quantum key exchange; update OpenSSH ({ $needs }). Ferris IDEA does not fall back to a classical key exchange (ADR-0025)
ssh-refusal-needs-hybrid = OpenSSH 9.0 or later; ML-KEM from 9.9
ssh-refusal-needs-ml-kem = OpenSSH 9.9 or later (ML-KEM)
ssh-refusal-hop-without-pq = { $host }: the jump host { $hop } offers no post-quantum key exchange (OpenSSH 9.0 or later needed there, ML-KEM from 9.9). Ferris IDEA holds every hop to post-quantum protection (ADR-0025); nothing was sent to { $host }
ssh-refusal-proxy-command = { $host }: the SSH configuration runs its own ProxyCommand, which Ferris IDEA cannot hold to the post-quantum key exchange (ADR-0025); nothing was started. Use ProxyJump instead (Ferris IDEA protects every hop), or allow it in Settings > Version Control (ssh.allowOwnProxyCommand)
ssh-refusal-pair-not-local = Pair a device needs a local project opened through the in-process backend (Settings › Appearance & Behavior › System Settings); { $project } is not one
ssh-refusal-the-remote = the remote
ssh-refusal-tunnel-no-pq = SSH host `{ $host }` offers no post-quantum key exchange. Ferris IDEA opens SSH tunnels only with post-quantum protection (ADR-0025): update OpenSSH on the SSH host to 9.0 or later (ML-KEM from 9.9). Nothing was sent to the database.
ssh-refusal-tunnel-client-without-pq = The ssh client on this computer offers no post-quantum key exchange. Update OpenSSH here ({ $needs }); Ferris IDEA does not fall back to a classical key exchange (ADR-0025). Nothing was sent.
ssh-refusal-tunnel-port-taken = { $host }: the local tunnel port was taken by another program; nothing was sent
ssh-refusal-git-classic-kex = Git over SSH to { $hosts } used the classical key exchange { $kex }, not a post-quantum one: Azure DevOps offers none (ADR-0025 exception, setting { $setting }). Recorded traffic could be decrypted by a future quantum computer; use HTTPS with a token, or SSH once Azure DevOps offers a post-quantum key exchange
