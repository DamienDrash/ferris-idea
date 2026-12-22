# Ferris IDEA server for Linux

`ferris-idea-serve`, the headless server of Ferris IDEA, for self-hosting on one architecture
(x86_64 or aarch64). It has no window and needs no graphics libraries.

**What it does today:** it serves the projects of its data folder to browsers and to Ferris IDEA
over TLS, **read-only**: nothing is changed and no terminal, run or agent starts. Workspaces in
containers are not switched on yet. The start prints every setting that is not enforced.

## First start

Run it as a user of its own, not as root. All paths below are those of the sample; change them in
`selfhost.toml` as you like.

```sh
sudo install -m 755 bin/ferris-idea-serve /usr/local/bin/
sudo useradd --system --create-home ferris-idea
sudo install -d -o ferris-idea -g ferris-idea -m 700 /etc/ferris-idea /var/lib/ferris-idea /var/lib/ferris-idea/projects
sudo install -o ferris-idea -g ferris-idea -m 600 selfhost.toml /etc/ferris-idea/selfhost.toml
```

Put your TLS certificate and its key into `/etc/ferris-idea/tls-cert.pem` and `tls-key.pem` (owner
`ferris-idea`, mode 0600), and each project, a folder owned by `ferris-idea`, into
`/var/lib/ferris-idea/projects/`. Then:

```sh
sudo -u ferris-idea -H ferris-idea-serve selfhost --config /etc/ferris-idea/selfhost.toml
```

The secret that lets you in is in `/var/lib/ferris-idea/secrets/owner-secret`.

## The keys for identity and audit

The server seals its audit log with a key. A machine without a desktop session usually has no key
store, and the server then exits with status 78. Give it one of these:

- a systemd service with a credential `ferris-idea-identity-kek-1` (32 random bytes, for example
  `LoadCredentialEncrypted=`) and a `StateDirectory=`; or
- as a weaker choice, `allow_key_file = true` in a section `[identity]`: the key then lies on the
  same disk as the data it protects, and the start says so.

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
