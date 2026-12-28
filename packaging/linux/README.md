# Ferris IDEA for Linux

This folder holds Ferris IDEA for Linux on one architecture (x86_64 or aarch64). The release script
`scripts/release-linux.sh` copies this file into the portable archive as its `README.md`
(SPEC-0354 in the Ferris IDEA repository).

## Run or install

- Run it from here: `bin/ferris-idea launch` opens the most recent project, `bin/ferris-idea --version`
  prints the version.
- Install it for your user: `./install.sh` copies `bin/` and `share/` into `~/.local`, so the
  `ferris-idea` command, the menu entry, the icons and the file types are there. `~/.local/bin` must
  be on your `PATH`. `./install.sh --prefix /usr/local` installs elsewhere;
  `./install.sh --uninstall` removes exactly what it installed.
- The Debian package (`ferris-idea_<version>_<arch>.deb`) and the AppImage are the other forms of the
  same build.

## What it needs

- Linux with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40 or later).
- libxcb, libxkbcommon, libxkbcommon-x11, libwayland-client, the Vulkan loader (libvulkan) and a
  Vulkan driver (Mesa or your GPU vendor's), the fontconfig configuration and a font (DejaVu or
  Noto); without a font the window cannot start. On Debian and Ubuntu: `sudo apt install libxcb1
  libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libvulkan1 mesa-vulkan-drivers
  fontconfig-config fonts-dejavu-core`.
- A Secret Service (GNOME Keyring, KeePassXC or KWallet) to store database and host passwords.
  Without one, Ferris IDEA refuses to store passwords and says why; it never writes them in clear
  text.

## AI agents and AppArmor

Ferris IDEA starts AI agents in AI Chat inside a sandbox, through `ferris-idea-sandbox-launch`
beside `ferris-idea`; keep the two together. The sandbox uses user namespaces. Ubuntu refuses them to
programs without an AppArmor profile that allows them (`sysctl
kernel.apparmor_restrict_unprivileged_userns` then says 1). An agent that needs them is then refused
with the reason, and never starts without its sandbox. Leave that setting on; allow this one
program instead:

- **Debian package:** it installs the profile `/etc/apparmor.d/ferris-idea-sandbox-launch`, for
  `/usr/bin/ferris-idea-sandbox-launch` alone. AppArmor reads it at the next start of the computer;
  to use it at once:

  ```sh
  sudo apparmor_parser -r /etc/apparmor.d/ferris-idea-sandbox-launch
  ```

- **This archive:** install it where only root can write, then write and load the profile for that path:

  ```sh
  sudo ./install.sh --prefix /usr/local
  echo 'profile ferris-idea-sandbox-launch /usr/local/bin/ferris-idea-sandbox-launch flags=(unconfined) { userns, }' |
    sudo tee /etc/apparmor.d/ferris-idea-sandbox-launch
  sudo apparmor_parser -r /etc/apparmor.d/ferris-idea-sandbox-launch
  ```

  A profile for a path in your home folder would allow user namespaces to whatever is put there. Do not
  write this file while the Debian package is installed: it is the package's own. `./install.sh
  --uninstall` leaves it; see "Remove it".
- **AppImage:** not possible. It is mounted at another path at each start, and a profile names a
  path. Use the Debian package or the archive for agents that need user namespaces.

`ferris-idea-sandbox-launch --offered` says `user_namespaces=1` when they are allowed.

## Remove it

The Debian package has no scripts of its own that run as root. So an AppArmor profile that is loaded stays
loaded until the next start of the computer, and `apt remove` keeps its file. To leave nothing behind, unload
the profile first; an error only says that it was not loaded:

```sh
sudo apparmor_parser -R /etc/apparmor.d/ferris-idea-sandbox-launch
sudo apt purge ferris-idea
```

For the archive: the same first command, then `sudo rm /etc/apparmor.d/ferris-idea-sandbox-launch` and
`sudo ./install.sh --uninstall --prefix /usr/local`. Your settings stay in `~/.config/ferris-idea`.

## Checking the download

Each release has a checksum list `ferris-idea-<version>-linux-<arch>.sha256` and its signature
(`.minisig` or `.asc`). Check the signature first, then the files:

```sh
minisign -Vm ferris-idea-<version>-linux-<arch>.sha256 -P <the project's public key>
sha256sum -c --ignore-missing ferris-idea-<version>-linux-<arch>.sha256
```

## Privacy

Ferris IDEA sends no telemetry and does not look for updates by itself. The AppImage names its
release place for update tools you run yourself (AppImageUpdate, AppManager); the archive and the
Debian package carry no update information.

Licence: `share/doc/ferris-idea/copyright` (Apache License 2.0), with `NOTICE`,
`THIRD-PARTY-NOTICES.md` and `LICENSES/` beside it.
