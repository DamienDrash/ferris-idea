# Ferris IDEA server for Linux

`ferris-idea-serve`, the headless server of Ferris IDEA, for self-hosting on one architecture
(x86_64 or aarch64). It has no window and needs no graphics libraries.

**What it does today:** it serves the projects of its data folder to browsers over TLS. As it is
set up here people read, and nothing else: no terminal, run or agent starts. A higher
`organisation.max_role` lets people edit, or start a workspace in a container; for that read
[Self-hosting: workspaces](https://github.com/DamienDrash/ferris-idea/blob/main/docs/SELF_HOSTING.md).
The start prints every setting, what you loosened and what is not enforced.

## First start

Run it as a user of its own, not as root. All paths below are those of the sample; change them in
`selfhost.toml` as you like.

```sh
sudo install -m 755 bin/ferris-idea-serve bin/ferris-idea-sandbox-launch /usr/local/bin/
sudo useradd --system --create-home ferris-idea
sudo install -d -o ferris-idea -g ferris-idea -m 700 /etc/ferris-idea /var/lib/ferris-idea /var/lib/ferris-idea/projects
sudo install -o ferris-idea -g ferris-idea -m 600 selfhost.toml /etc/ferris-idea/selfhost.toml
```

`ferris-idea-sandbox-launch` stays beside the server: `ferris-idea-serve serve` starts AI agents for
paired devices only through it, in a sandbox. Where AppArmor refuses user namespaces (Ubuntu), allow
them for this one program, not for the whole system:

```sh
echo 'profile ferris-idea-sandbox-launch /usr/local/bin/ferris-idea-sandbox-launch flags=(unconfined) { userns, }' |
  sudo tee /etc/apparmor.d/ferris-idea-sandbox-launch
sudo apparmor_parser -r /etc/apparmor.d/ferris-idea-sandbox-launch
```

Put your TLS certificate and its key into `/etc/ferris-idea/tls-cert.pem` and `tls-key.pem` (owner
`ferris-idea`, mode 0600), and each project, a folder owned by `ferris-idea`, into
`/var/lib/ferris-idea/projects/`. Then give the server its key and start it, as the next two parts say.

## The key for identity and audit

The server seals its list of people and its audit log with a key. A machine without a desktop session
usually has no key store, and the server then exits with status 78. Let systemd keep the key, encrypted for
this machine:

```sh
sudo install -d -m 700 /etc/credstore.encrypted
head -c 32 /dev/urandom | sudo systemd-creds encrypt --name=ferris-idea-identity-kek-1 - \
  /etc/credstore.encrypted/ferris-idea-identity-kek-1
```

Without this key nobody can read the people and the audit log again, and it opens only on this machine.
Keep an export (below) somewhere else.

As a weaker choice, `allow_key_file = true` in a section `[identity]` puts the key on the same disk as the
data it protects; the start says so.

## The service

Save this as `/etc/systemd/system/ferris-idea.service`:

```ini
[Unit]
Description=Ferris IDEA server
Wants=network-online.target
After=network-online.target docker.service

[Service]
User=ferris-idea
ExecStart=/usr/local/bin/ferris-idea-serve selfhost --config /etc/ferris-idea/selfhost.toml
LoadCredentialEncrypted=ferris-idea-identity-kek-1
StateDirectory=ferris-idea-keys
StateDirectoryMode=0700
AmbientCapabilities=CAP_NET_BIND_SERVICE
TimeoutStopSec=45
Restart=on-failure
RestartPreventExitStatus=2 78

[Install]
WantedBy=multi-user.target
```

- `StateDirectory` must name a folder of its own, not that of `data_dir`: systemd would give the data
  folder other rights, and the server refuses it then.
- `AmbientCapabilities` is needed only for a port below 1024.
- `TimeoutStopSec` leaves the server the time to end its workspaces.

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now ferris-idea
journalctl -u ferris-idea
```

The secret that lets you in as the owner is in `/var/lib/ferris-idea/secrets/owner-secret`. It is new at each
start. **Your browser needs TLS 1.3 with the post-quantum group `X25519MLKEM768`**; the server speaks nothing
weaker, so an older `curl` or OpenSSL (before 3.5) ends with a handshake failure.

## People

People sign in with a passkey. The commands need the same key as the service, so run them in a unit of the
same kind:

```sh
serve() {
  sudo systemd-run --quiet --pipe --wait --uid=ferris-idea \
    -p LoadCredentialEncrypted=ferris-idea-identity-kek-1 \
    -p StateDirectory=ferris-idea-keys -p StateDirectoryMode=0700 \
    ferris-idea-serve serve --state-dir /var/lib/ferris-idea "$@"
}
serve --add-person "Ada"
serve --enrol <person id> --enrol-file /var/lib/ferris-idea-keys/code-ada
sudo cat /var/lib/ferris-idea-keys/code-ada
```

The code registers one passkey within 60 minutes. Give it to the person, and delete the file afterwards.
Passkeys need the server's host name, so set `server.origin` first.

## Other commands

- `ferris-idea-serve --version`
- `ferris-idea-serve export --config <file> --out <archive>`: everything the server holds, without
  secrets.
- `ferris-idea-serve --help`

## What it needs

Linux with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40 or later).

## Checking the download

The archive stands in the release's `SHA256SUMS` and in
`ferris-idea-<version>-linux-<arch>[-unsigned].sha256`, and the release has its build provenance:

```sh
sha256sum -c --ignore-missing SHA256SUMS
gh attestation verify ferris-idea-serve-<version>-linux-<arch>-unsigned.tar.gz --repo DamienDrash/ferris-idea
```

The licence is in `LICENSE.md`, those of the included components in `THIRD-PARTY-NOTICES.md` and
`LICENSES/`.
