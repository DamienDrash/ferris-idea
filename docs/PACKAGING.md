# Release files and package managers

**Status:** v1 · 2026-12-01 · Experimental: the Release and Packages workflows have not run yet in
the public repository. How the files of a release are built, which package managers carry them, and
how their manifests are made and tested.

## The files of a release

Every release `vX.Y.Z` of [DamienDrash/ferris-idea](https://github.com/DamienDrash/ferris-idea/releases)
has these files. `<v>` is the version without the `v`.

| File | Platform | Built by | Signature |
|---|---|---|---|
| `FerrisIDEA-<v>-macos-arm64.dmg` and its `.sha256` | macOS on Apple silicon | the maintainer's Mac: `scripts/release-macos.sh` ([RELEASE_MACOS.md](RELEASE_MACOS.md)) | Developer ID, notarized and stapled |
| `ferris-idea-<v>-linux-x86_64-unsigned.tar.gz`, `…-aarch64-unsigned.tar.gz` | Linux, glibc 2.39 or later | the Release workflow: `scripts/release-linux.sh --unsigned` | none (see below) |
| `ferris-idea-<v>-x86_64-unsigned.AppImage`, `…-aarch64-unsigned.AppImage` | the same | the same | none |
| `ferris-idea_<v>_amd64-unsigned.deb`, `…_arm64-unsigned.deb` | Debian 13, Ubuntu 24.04 or later | the same | none |
| `ferris-idea-<v>-linux-<arch>-unsigned.sha256` | — | the same, one list per architecture | none |
| `SHA256SUMS` | — | the Release workflow, over every file it built | provenance attestation |

**Linux files carry `-unsigned`** because the project's minisign key never enters CI
([SPEC-0354](specifications/SPEC-0354-linux-packages.md) behaviour 3). What vouches for them is
GitHub's build provenance: each file and `SHA256SUMS` is attested by the Release workflow, so

```sh
gh attestation verify ferris-idea-<v>-linux-x86_64-unsigned.tar.gz --repo DamienDrash/ferris-idea
sha256sum -c --ignore-missing SHA256SUMS
```

shows that the file was built by that workflow from the tagged commit. A maintainer holding the key
can still sign a build later with `scripts/release-linux.sh --sign <folder>` (SPEC-0354
behaviour 16); the files then lose `-unsigned` and get a `.minisig`.

**Not in a release yet:**

- **macOS on Intel (x86_64 or universal DMG): Planned.** `scripts/release-macos.sh` builds for the
  architecture of the Mac it runs on.
- **Windows: Planned.** The desktop window has no Windows backend yet
  ([WINDOWS_PORT.md](architecture/WINDOWS_PORT.md): every crate below the window builds with MSVC,
  the window itself does not). Once it builds, the Release workflow gets a Windows job, and the
  files follow [ADR-0036](adr/0036-windows-support.md) section 6 (a per-user MSI and a standalone
  ZIP from one build). The maintainer decided on 2026-12-01 to publish them unsigned until a
  code-signing certificate exists; ADR-0036 rule 3.9 (unsigned builds are not published) is to be
  revised with the first Windows release. `generate.py` already expects these names:
  - `ferris-idea-<v>-windows-x86_64[-unsigned].zip` (and `aarch64`), holding one folder
    `ferris-idea-<v>-windows-<arch>\` with `ferris-idea.exe` in it;
  - `ferris-idea-<v>-windows-x86_64[-unsigned].msi`, installing per user.

## How a release is made

1. The version's commit is exported and tagged `vX.Y.Z` in the public repository.
2. The tag starts the **Release** workflow (`.github/workflows/release.yml`). It checks that the tag
   matches the version in `Cargo.toml`, builds the Linux files on GitHub's x86_64 and arm64 runners,
   writes `SHA256SUMS`, attests the provenance of every file and adds them to the tag's release: to
   the existing one, or to a new **draft** with the version's section of `CHANGELOG.md` as notes. It
   never replaces a file that is already there. Its only write permission is in the last job. A run
   started by hand (`workflow_dispatch`) builds the same files and publishes nothing.
3. The maintainer builds the macOS DMG on a clean checkout of the tagged commit
   (`scripts/release-macos.sh`, [RELEASE_MACOS.md](RELEASE_MACOS.md)) and uploads it with its
   checksum file:

   ```sh
   gh release upload vX.Y.Z FerrisIDEA-X.Y.Z-macos-arm64.dmg FerrisIDEA-X.Y.Z-macos-arm64.dmg.sha256 \
     --repo DamienDrash/ferris-idea
   ```

   The DMG is not in `SHA256SUMS` and has no GitHub attestation: Apple's notarization ticket and its
   own `.sha256` file stand for it.
4. The maintainer publishes the draft.
5. Publishing the release starts two workflows of the public repository ("After a release" below):
   **Manifests after a release** writes the manifests from the published release and offers them
   as the branch `packaging/vX.Y.Z` (with a Packages run and, where allowed, a pull request) and
   updates the tap; **MCP bundle and registry** attaches the MCP Bundle and publishes the version
   to the MCP Registry. By hand the same is `python3 -I scripts/packaging/generate.py vX.Y.Z`.
6. With the Packages workflow green, the manifests go to their places (table below). The next
   version's cut in the development repository runs `generate.py` for the newest public release
   too, so an export never carries manifests older than that release: the cask's `brew audit`
   fails as soon as a newer release exists than the one it names.

## Manifests

The manifests in [`packaging/`](../packaging) are written per release by
`scripts/packaging/generate.py <tag>` and are not edited by hand. It reads the release's
`SHA256SUMS` and the `.sha256` files of separately uploaded files with `gh api`, downloads nothing
else, and stops when two files state different checksums for the same name. A manager whose file
the release lacks is skipped with a note, and its manifest of an earlier release is removed. Tests:
`python3 -I scripts/packaging/generate_test.py`.

| Manager | What | File | Published in | Status |
|---|---|---|---|---|
| Homebrew cask | the app for macOS (notarized DMG) and the `ferris-idea` command | `homebrew/Casks/ferris-idea.rb` | tap `DamienDrash/homebrew-tap` | Published (v1.5.0, 2026-12-01) |
| AUR | `ferris-idea-bin`, from the portable archives (x86_64, aarch64) | `aur/PKGBUILD`, `aur/.SRCINFO` | aur.archlinux.org | Planned |
| Flatpak | `io.github.DamienDrash.FerrisIDEA`, from the portable archives | `flatpak/` (manifest, desktop entry, metainfo) | Flathub | Planned |
| Scoop | Windows ZIP | `scoop/ferris-idea.json` | bucket `DamienDrash/scoop-bucket` | Planned, needs a Windows build |
| Chocolatey | Windows ZIP | `chocolatey/` (nuspec, `tools/chocolateyinstall.ps1`) | community.chocolatey.org | Planned, needs a Windows build |
| winget | Windows MSI, else the ZIP as a portable package | `winget/<version>/` (four manifests, `DamienDrash.FerrisIDEA`) | pull request to `microsoft/winget-pkgs` | Planned, needs a Windows build |

There is **no Homebrew formula**: no release file holds the command line alone, and the cask links
the `ferris-idea` command into Homebrew's `bin`. Debian and Ubuntu users install the `.deb` of the
release directly (`sudo apt install ./ferris-idea_<v>_amd64-unsigned.deb`); there is no APT
repository.

The **Packages** workflow (`.github/workflows/packages.yml`) installs each manifest the way a user
would and runs `ferris-idea --version`: the cask on macOS (with `brew audit --strict` and a
Gatekeeper check), the AUR package in an Arch Linux container (after comparing `.SRCINFO` with
`makepkg --printsrcinfo`), the Flatpak with `flatpak-builder` (the Flathub linter runs as advice),
and Scoop, Chocolatey and `winget validate` on Windows. A manager without a manifest is skipped.

### Publishing (maintainer)

- **Homebrew:** copy `packaging/homebrew/Casks/ferris-idea.rb` into the tap's `Casks/` and push.
  Users run `brew install --cask damiendrash/tap/ferris-idea`. Own tap, because homebrew-cask takes
  only software that is already well known.
- **AUR:** push `PKGBUILD` and `.SRCINFO` to the Git repository of `ferris-idea-bin` on
  aur.archlinux.org (over SSH; needs an AUR account with an SSH key). Users run `yay -S ferris-idea-bin` or build it with
  `makepkg -si`.
- **Flathub:** the first version is a pull request to `flathub/flathub` with the three files of
  `packaging/flatpak/`; later versions go to the app's own repository there. Flathub accepts a
  reverse-DNS app ID only for a domain the developer verifiably controls; the project has no such
  domain, so the Flatpak's ID is `io.github.DamienDrash.FerrisIDEA` (decided 2026-12-01). The
  macOS bundle and the AppStream data of the other Linux packages keep `dev.ferrisidea.FerrisIDEA`.
- **Scoop:** copy `packaging/scoop/ferris-idea.json` into the bucket's `bucket/` and push. Users run
  `scoop bucket add ferris-idea https://github.com/DamienDrash/scoop-bucket` and
  `scoop install ferris-idea/ferris-idea`.
- **Chocolatey:** `choco pack` in `packaging/chocolatey`, then `choco push` with the maintainer's API
  key; every version goes through Chocolatey's moderation.
- **winget:** a pull request that adds `manifests/d/DamienDrash/FerrisIDEA/<version>/` with the four
  files of `packaging/winget/<version>/` (for example `wingetcreate submit packaging/winget/<version>`).
  winget does not need a signed installer; SmartScreen warns on first start of an unsigned one.

## After a release

Two workflows of the public repository start when a release is published. Both can be run by hand
for a tag (Actions tab, "Run workflow").

**Manifests after a release** (`.github/workflows/manifests.yml`) runs `generate.py` for the tag
with the run's read-only token and compares the result with `main`. When the manifests differ, it

- pushes them as the branch `packaging/<tag>` and starts the Packages workflow on that branch;
- opens a pull request from it, if the repository lets workflows open pull requests (Settings ›
  Actions › General › "Allow GitHub Actions to create and approve pull requests"). That setting is
  off, so the run's summary links the branch instead. A pull request opened by a workflow does not
  start the required checks by itself; the maintainer closes and reopens it once;
- copies the cask into the tap `DamienDrash/homebrew-tap`, if the repository secret
  `HOMEBREW_TAP_TOKEN` exists: a fine-grained token with "Contents: read and write" on that one
  repository and nothing else, made by the maintainer. Without the secret the job says what to
  copy by hand. The tap's own test installs the cask after every push.

The development repository gets the manifests like any accepted outside change (the public
repository is a one-way export), and its next version cut regenerates them anyway.

**MCP bundle and registry** (`.github/workflows/mcp-bundle.yml`) builds
`ferris-idea-mcp-<v>.mcpb` with `scripts/mcpb/build.py`, checks its manifest with the MCP Bundle
tool (`@anthropic-ai/mcpb validate`), attaches it, its `.sha256` file and its build provenance to the
release, and publishes [`server.json`](../server.json) with the bundle's URL and SHA-256 to the
official [MCP Registry](https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea)
as `io.github.DamienDrash/ferris-idea`. The Registry login is the run's GitHub OIDC token; no key or
password is involved, and the `mcp-publisher` program is checked with cosign before it runs.

The bundle holds **no copy of the IDE**: the launcher `packaging/mcpb/ferris-idea-mcp`, the
manifest, the icon and the licence. The launcher starts `ferris-idea mcp <project folder>` of the
Ferris IDEA the user installed (DMG or cask on macOS; `.deb`, AppImage or archive on Linux), or of
the program named in the bundle's setting "Ferris IDEA program". The macOS program is signed and
notarized only inside its app, so a copy outside it would not pass Gatekeeper. The zip is
reproducible: the same version gives the same SHA-256, which is why the committed `server.json`
can carry the bundle's checksum before the release exists.

## Notes

- **Flatpak sandbox.** The manifest gives the app the home folder, the network, the display and
  the Secret Service, and **no** access to commands of the host system
  (`--talk-name=org.freedesktop.Flatpak` is left out on purpose). Inside the sandbox Ferris IDEA sees
  only the tools of the Freedesktop runtime: compilers, language servers and debuggers installed on
  the host are not found. Until that is solved (SDK extensions, or a host-command bridge the user
  turns on), the Flatpak is the least capable form; the archive, AppImage, `.deb` and AUR packages
  have no such limit.
- **Flatpak window id.** On Linux the window carries the application id `ferris-idea`; the Flatpak's
  desktop entry is named after the app ID. On X11 `StartupWMClass` joins them; on Wayland the
  window may not be matched to its desktop entry until the window uses the app ID.
- **Cask zap.** `brew uninstall --zap` removes the settings, caches and logs. Passwords and keys stay
  in the login keychain.
- **Scoop checkver** reads GitHub's latest release; drafts and pre-releases are not offered.
