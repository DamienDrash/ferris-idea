# Release files and package managers

**Status:** v2 · 2026-12-27 · Works: v1.16.0 (2026-12-26) was published this way, from a draft to an
immutable release. How the files of a release are built, which package managers carry them, and how
their manifests are made and tested.

## The files of a release

Every release `vX.Y.Z` of [DamienDrash/ferris-idea](https://github.com/DamienDrash/ferris-idea/releases)
has these files, the Android APK, the iPhone app and the Windows preview only when that release includes them. `<v>` is the version without the `v`.

| File | Platform | Built by | Signature |
|---|---|---|---|
| `FerrisIDEA-<v>-macos-arm64.dmg` and its `.sha256` | macOS on Apple silicon | the maintainer's Mac: `scripts/release-macos.sh` ([RELEASE_MACOS.md](RELEASE_MACOS.md)) | Developer ID, notarized and stapled |
| `ferris-idea-<v>-android-arm64.apk` and its `.sha256` | Android 9 or later, arm64 | the maintainer's Mac: `scripts/release-android.sh` | the project's own key; its certificate's SHA-256 is in [SECURITY.md](../SECURITY.md) |
| `ferris-idea-<v>-ios-unsigned.ipa` and its `.sha256` | iOS 17 or later, iPhone and iPad, arm64 | the maintainer's Mac: `scripts/release-ios.sh --unsigned-ipa` | none: see [iPhone app](#iphone-app) |
| `ferris-idea-<v>-linux-x86_64-unsigned.tar.gz`, `…-aarch64-unsigned.tar.gz` | Linux, glibc 2.39 or later | the Release workflow: `scripts/release-linux.sh --unsigned` | none (see below) |
| `ferris-idea-serve-<v>-linux-x86_64-unsigned.tar.gz`, `…-aarch64-unsigned.tar.gz` | Linux server for self-hosting, glibc 2.39 or later, no window libraries (SPEC-0354 behaviour 10a) | the same | none |
| `ferris-idea-<v>-x86_64-unsigned.AppImage`, `…-aarch64-unsigned.AppImage` | the same | the same | none |
| `ferris-idea-<v>-x86_64-unsigned.AppImage.zsync`, `…-aarch64-unsigned.AppImage.zsync` | update tools for the AppImage (see below) | the same | none |
| `ferris-idea_<v>_amd64-unsigned.deb`, `…_arm64-unsigned.deb` | Debian 13, Ubuntu 24.04 or later | the same | none |
| `ferris-idea-<v>-linux-<arch>-unsigned.sha256` | — | the same, one list per architecture | none |
| `ferris-idea-<v>-windows-x86_64-unsigned.zip`, `ferris-idea-<v>-windows-x86_64-unsigned.sha256` and `ferris-idea-<v>-windows.intoto.jsonl` | Windows 11 on x64, a preview (since v1.16.0) | the Release workflow: `scripts/release-windows.ps1` | none; the third file is the provenance attestation of the other two |
| `ferris-idea-mcp-<v>.mcpb` and its `.sha256` | MCP clients (launches the installed Ferris IDEA) | the Release workflow: `scripts/mcpb/build.py` | none (see below) |
| `ferris-idea-mcp-<v>.mcpb.macos-check.json` | — | the maintainer's Mac: `scripts/mcpb/mac_check.py` (since v1.18.0) | none: the result of the bundle's checks on macOS, see [below](#how-a-release-is-made) |
| `ferris-idea-<v>.intoto.jsonl` | — | the Release workflow (since v1.5.1) | the provenance attestation of the Linux files and (after v1.5.1) the MCP Bundle, as a Sigstore bundle |
| `SHA256SUMS` | — | the Release workflow's finalize step, over **every** file of the release (after v1.5.1 the DMG included) | `SHA256SUMS.intoto.jsonl` (after v1.5.1), its provenance attestation |

**Releases are immutable** (for every release after v1.5.1, the project owner's decision of 2026-12-01). Once a
release is published, GitHub lets nobody add, replace or delete a file or move its tag, and it
attests the release itself (`gh release verify vX.Y.Z --repo DamienDrash/ferris-idea`). Every file
therefore goes onto the release while it is a draft; publishing is the last step. Releases
published before that stay changeable.

**Linux files carry `-unsigned`** because the project's minisign key never enters CI
([SPEC-0354](specifications/SPEC-0354-linux-packages.md) behaviour 3). What vouches for them is
GitHub's build provenance: each file and `SHA256SUMS` is attested by the Release workflow, so

```sh
gh attestation verify ferris-idea-<v>-linux-x86_64-unsigned.tar.gz --repo DamienDrash/ferris-idea
sha256sum -c --ignore-missing SHA256SUMS
# without the GitHub API, against the attestation files of the release:
gh attestation verify ferris-idea-<v>-linux-x86_64-unsigned.tar.gz --repo DamienDrash/ferris-idea --bundle ferris-idea-<v>.intoto.jsonl
gh attestation verify SHA256SUMS --repo DamienDrash/ferris-idea --bundle SHA256SUMS.intoto.jsonl
```

shows that the file was built by that workflow from the tagged commit. A maintainer holding the key
can still sign a build later with `scripts/release-linux.sh --sign <folder>` (SPEC-0354
behaviour 16); the files then lose `-unsigned` and get a `.minisig`.

**AppImage updates.** Each AppImage carries the update information
`gh-releases-zsync|DamienDrash|ferris-idea|latest|ferris-idea-*-<arch>*.AppImage.zsync` and the
`X-AppImage-*` keys in its desktop entry, and its `.zsync` file is on the release. Update tools you
run yourself, such as AppImageUpdate or AppManager, use them to find the newest release and
download only the changed blocks over HTTPS; AppImageUpdate checks the whole new file against the
SHA-1 in the `.zsync` file. Ferris IDEA itself never looks for updates
([SPEC-0354](specifications/SPEC-0354-linux-packages.md) behaviour 11). The AppImage has no
embedded signature yet (open point: it needs the maintainer's key, which never enters CI); check
the new file with `SHA256SUMS` and its attestation as above.

**The agent sandbox.** Every Linux file holds `ferris-idea-sandbox-launch` beside the program; without it
no AI agent starts in AI Chat (v1.16.0 and earlier lack it). `scripts/packaging/check-linux-launcher.sh
<package>...` checks it, and the release script fails when it is missing. The Debian package also
installs `/etc/apparmor.d/ferris-idea-sandbox-launch`, which allows user namespaces to this one program
where AppArmor refuses them, as Ubuntu does; no system setting changes. A profile names a path, so the
AppImage, mounted at another path at each start, cannot have one. The steps for each file are in
[the Linux README](../packaging/linux/README.md).

## Windows preview

Since v1.16.0 a release can hold a Windows build as a **preview**: one ZIP for Windows 11 on x64 that
runs unpacked from any folder.

1. Download `ferris-idea-<v>-windows-x86_64-unsigned.zip` and its `.sha256` file, and compare the
   checksum in PowerShell; both lines must show the same value:

   ```powershell
   (Get-FileHash -Algorithm SHA256 .\ferris-idea-<v>-windows-x86_64-unsigned.zip).Hash.ToLower()
   Get-Content .\ferris-idea-<v>-windows-x86_64-unsigned.sha256
   ```

2. Unpack it and start `ferris-idea.exe`. The program is **not signed**, so Windows may show a warning at the
   first start. Go on only when the checksum was right.

With the GitHub CLI, `gh attestation verify <file> --repo DamienDrash/ferris-idea` shows that the
release workflow built the ZIP from the tagged commit.

What to expect: before each build is offered, its window is opened once by the build itself. By hand
the preview was tried only in virtual machines (Windows Server on x64, and Windows 11 on an Arm Mac,
which translates x64 programs), not on a Windows 11 PC. Not there yet: a signature, an installer,
updates, a build for Arm.

The first start takes some seconds (2 to 3 on one machine, 12 to 15 in a slow virtual machine), and
nothing is shown until the window appears.

**Not on Windows yet:**

- The link to Claude Code (**Send to Claude Code**, its proposed changes as a diff) does not start.
- Agent sessions that Ferris IDEA hosts in AI Chat do not start, and the check runs of the merge
  queue are refused: there is no sandbox for them on Windows yet, and they never run without one. An
  agent that you run yourself can still use Ferris IDEA's MCP tools.
- Debugging JavaScript and TypeScript, Go, Java and pages in a browser, and debug adapters that are
  reached over a network port. Debugging Python works; debugging Rust and C++ has not been shown to work.
- Profiling native programs. Profiling Java and Python programs has not been tried.
- A local Docker engine such as Docker Desktop is not found, and there is no shell in a container.
- Response scripts of HTTP requests that need your approval cannot be approved, so they do not run.
- Recording a trace of UI automation.
- Hosting a self-hosted server, adding a workspace to a running `ferris-idea serve` and importing an
  exported server need Linux or macOS.

**What needs more than Windows brings:**

- Remote Host and projects over SSH: the OpenSSH 9.5 that comes with Windows 11 is refused, because
  it offers no post-quantum key exchange. With the `ssh.exe` of Git for Windows first on the `PATH`
  of the process that starts Ferris IDEA, connecting, editing and saving worked on a Windows Server
  runner. Make sure its folder comes before `C:\Windows\System32\OpenSSH` on the `PATH`.
- Logins of Git with entries of the vault, KeePassXC among its sources, work on Windows. An Ed25519
  key of the vault for Git over SSH needs Win32-OpenSSH installed as an administrator in
  `%ProgramFiles%\OpenSSH`. That `ssh` then reads no configuration file, so your `~/.ssh/config` does
  not apply to the connection.

More on the port: [WINDOWS_PORT.md](architecture/WINDOWS_PORT.md).

## iPhone app

`scripts/release-ios.sh --unsigned-ipa` builds the app for devices in the Release configuration
without any signature and packs it as `Payload/FerrisIDEA.app`.
`scripts/check-ios-unsigned-ipa.sh <file.ipa>` runs at the end and refuses a provisioning profile, a
signature of an identity, entitlements, a debug library, a wrong version or build number, names and
folders of the building Mac and its Apple team, and secrets.

Apple approved build 1.16.0 for external testing on 2026-12-27: it is also in the
[public beta on TestFlight](https://testflight.apple.com/join/9FNfcATK), for up to 1000 testers. There is no App
Store page.

**Not offered in France.** The iPhone app contains encryption, and the declaration that French rules can
require for supplying it has not been filed. The app is therefore not offered for use in France, and
you may not install it there from TestFlight or from the release file. TestFlight cannot exclude a
country from a public link, so the project cannot block an installation technically. Whoever installs
the app in France anyway does so on their own responsibility; as far as the law allows, the project
accepts no liability for it.

An iPhone does not install an unsigned app. Whoever wants it either builds from source with Xcode or
signs the file with an Apple account of their own: steps and limits are on the website's
[install page](site/src/content/docs/start/install.mdx#iphone). The app asks Apple for no
entitlement (no push, app groups, associated domains or background modes) and stores its keys in the
default Keychain group of whoever signs it, so nothing in it is tied to the project's Apple team.
The bundle identifier `dev.ferrisidea.mobile` belongs to that team: others choose their own.

## Not in a release yet

- **macOS on Intel (x86_64 DMG): Planned.** The maintainer can build, sign and notarize it beside the
  one for Apple silicon ([RELEASE_MACOS.md](RELEASE_MACOS.md#the-optional-download-for-intel-macs)),
  but no release has it yet and its window has not been tested on an Intel Mac.
- **Windows beyond the preview: Planned.** A signature (the maintainer decided on 2026-12-01 to publish
  unsigned until a code-signing certificate exists), the per-user MSI of
  [ADR-0036](adr/0036-windows-support.md) section 6, and a build for Arm. The build is refused
  when its window does not open or the tests of the owner-only access lists fail (rule 3.9).
  `generate.py` expects these names:
  - `ferris-idea-<v>-windows-x86_64[-unsigned].zip` (and `aarch64`), holding one folder
    `ferris-idea-<v>-windows-<arch>\` with `ferris-idea.exe` in it;
  - `ferris-idea-<v>-windows-x86_64[-unsigned].msi`, installing per user.

## How a release is made

Every file goes onto a **draft** release; publishing is the last step, after which nothing about
the release can change.

1. The version's commit is exported and tagged `vX.Y.Z` in the public repository.
2. The tag starts the **Release** workflow (`.github/workflows/release.yml`). It checks that the tag
   matches the version in `Cargo.toml`, builds the Linux files on GitHub's x86_64 and arm64 runners
   and the MCP Bundle, attests their provenance (`ferris-idea-X.Y.Z.intoto.jsonl`) and adds them to
   the tag's **draft** release (the Windows preview in a job of its own, which may fail or be
   cancelled without touching the other files), which it creates with the version's section of `CHANGELOG.md` as
   notes when there is none. A release of the tag that is already published is refused. Only the
   jobs that write to the release have write permission.
3. The maintainer builds the macOS DMG on a clean checkout of the tagged commit and adds it with
   its checksum file to the draft ([RELEASE_MACOS.md](RELEASE_MACOS.md)):

   ```sh
   scripts/release-macos.sh --check --upload   # also checks that vX.Y.Z is a draft without this DMG
   scripts/release-macos.sh --upload           # build, sign, notarize, staple, check, upload to the draft
   ```

   It refuses a published release: that one can no longer take a file, and the fix is a new
   version.
   A release with the Android app also gets the signed APK and its `.sha256` file on the draft
   (`gh release upload`). The key never comes to GitHub.
   The iPhone app is added the same way: the unsigned IPA and its `.sha256` file.
   The same Mac checks the draft's MCP Bundle and adds the result
   ([RELEASE_MACOS.md](RELEASE_MACOS.md#checking-the-mcp-bundle)); no job of the workflow waits for a
   hosted Mac:

   ```sh
   python3 -I scripts/mcpb/mac_check.py draft vX.Y.Z
   ```
4. The maintainer starts the **finalize** step, first without publishing:

   ```sh
   gh workflow run release.yml --repo DamienDrash/ferris-idea --ref vX.Y.Z -f action=finalize -f tag=vX.Y.Z
   gh workflow run release.yml --repo DamienDrash/ferris-idea --ref vX.Y.Z -f action=finalize -f tag=vX.Y.Z -f publish=true
   ```

   It checks that the draft holds exactly the expected files (the DMG and its `.sha256`, the ten
   Linux files and their two `.sha256` lists, the MCP Bundle, its `.sha256` and the result
   of its check on a Mac, the provenance file; the APK and its `.sha256` may be there, but only both
   together, and so may the IPA and its
   `.sha256`, the Intel DMG and its `.sha256`, and the three Windows files), checks every `.sha256` file,
   that the APK is signed with the certificate SECURITY.md names and the IPA holds no profile or
   signature, that the MCP Bundle's result is green and names this bundle's SHA-256, this version and
   the check files of this tag, and the provenance of every file the workflow built, writes
   `SHA256SUMS` over all of them and attests it (`SHA256SUMS.intoto.jsonl`). Without `publish` the
   release stays a draft, which is the dry run; with `publish` it publishes the release, and only
   the draft of a pushed tag `vX.Y.Z`. Publishing is the step that needs the project owner's
   approval.

   The MCP Bundle's result guards against mistakes: a check on a Mac that was forgotten, was red, or
   was made for other bytes. It is not signed, so it does not prove who wrote it: whoever may write
   to the draft could forge it, as they could replace the DMG and its `.sha256` file. Once published, the attested `SHA256SUMS` fixes it like every other file.
5. Publishing starts three workflows of the public repository ("After a release" below; the finalize
   step starts them itself, because a release published with a workflow's own token starts no
   other workflow): **Manifests after a release** writes the manifests from the published release
   and offers them as the branch `packaging/vX.Y.Z` (with a Packages run and, where allowed, a pull
   request); **MCP bundle and registry** checks the bundle on the release and publishes the version
   to the MCP Registry; **Container image** publishes `ghcr.io/damiendrash/ferris-idea:X.Y.Z`
   ("Container image" below). By hand the first is `python3 -I scripts/packaging/generate.py vX.Y.Z`.
6. With the Packages workflow green, the manifests go to their places (table below); a cask job that
   still waits for a hosted Mac holds none of the others up. The next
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
| Homebrew cask | the app for macOS (notarized DMG) and the `ferris-idea` command | `homebrew/Casks/ferris-idea.rb` | tap `DamienDrash/homebrew-tap` | Published; follows each release on its own |
| AUR | `ferris-idea-bin`, from the portable archives (x86_64, aarch64) | `aur/PKGBUILD`, `aur/.SRCINFO` | aur.archlinux.org | Planned |
| Flatpak | `io.github.DamienDrash.FerrisIDEA`, from the portable archives | `flatpak/` (manifest, desktop entry, metainfo) | Flathub | Planned |
| Scoop | Windows ZIP | `scoop/ferris-idea.json` | bucket `DamienDrash/scoop-bucket` | Planned; the preview is not submitted |
| Chocolatey | Windows ZIP | `chocolatey/` (nuspec, `tools/chocolateyinstall.ps1`) | community.chocolatey.org | Planned; the preview is not submitted |
| winget | Windows MSI, else the ZIP as a portable package | `winget/<version>/` (four manifests, `DamienDrash.FerrisIDEA`) | pull request to `microsoft/winget-pkgs` | Planned; the preview is not submitted |

There is **no Homebrew formula**: no release file holds the command line alone, and the cask links
the `ferris-idea` command into Homebrew's `bin`. Debian and Ubuntu users install the `.deb` of the
release directly (`sudo apt install ./ferris-idea_<v>_amd64-unsigned.deb`); there is no APT
repository.

The **Packages** workflow (`.github/workflows/packages.yml`) installs each manifest the way a user
would and runs `ferris-idea --version`: the cask on macOS (with `brew audit --strict` and a
Gatekeeper check), the AUR package in an Arch Linux container (after comparing `.SRCINFO` with
`makepkg --printsrcinfo`), the Flatpak with `flatpak-builder` (the Flathub linter runs as advice),
and Scoop, Chocolatey and `winget validate` on Windows. A manager without a manifest is skipped.
Hosted Macs are scarce: the cask's job shows its result on a pull request without failing the run,
and runs on `main` once a day and by hand; there a red check fails the run, and the daily run also
fails when no Mac came.

### Publishing (maintainer)

- **Homebrew:** nothing to do per release: the tap's workflow follows releases (see "After a
  release"). A change to the cask other than version and checksum is copied from
  `packaging/homebrew/Casks/ferris-idea.rb` into the tap's `Casks/` by hand. Users run `brew install --cask damiendrash/tap/ferris-idea`. Own tap, because homebrew-cask takes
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

Three workflows of the public repository start when a release is published: the finalize step that publishes it starts them, and so does publishing by hand (`release: published`). Each can be run by hand
for a tag (Actions tab, "Run workflow").

**Manifests after a release** (`.github/workflows/manifests.yml`) runs `generate.py` for the tag
with the run's read-only token and compares the result with `main`. When the manifests differ, it

- pushes them as the branch `packaging/<tag>` and starts the Packages workflow on that branch;
- opens a pull request from it, if the repository lets workflows open pull requests (Settings ›
  Actions › General › "Allow GitHub Actions to create and approve pull requests"). That setting is
  off, so the run's summary links the branch instead. A pull request opened by a workflow does not
  start the required checks by itself; the maintainer closes and reopens it once.

The development repository gets the manifests like any accepted outside change (the public
repository is a one-way export), and its next version cut regenerates them anyway.

**MCP bundle and registry** (`.github/workflows/mcp-bundle.yml`) only reads the release. The
bundle `ferris-idea-mcp-<v>.mcpb` is built with `scripts/mcpb/build.py`, checked with the MCP Bundle
tool (`@anthropic-ai/mcpb validate`) and attested by the Release workflow, which adds it with its
`.sha256` file to the draft. After publishing, this workflow checks that the bundle on the release
matches its `.sha256` file and is the file the tag's `build.py` writes, and publishes
[`server.json`](../server.json) with the bundle's URL and SHA-256 to the
official [MCP Registry](https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea)
as `io.github.DamienDrash/ferris-idea`. The Registry login is the run's GitHub OIDC token; no key or
password is involved, and the `mcp-publisher` program is checked with cosign before it runs.

The bundle holds **no copy of the IDE**: the launcher `packaging/mcpb/ferris-idea-mcp`, the
manifest, the icon and the licence. The launcher starts `ferris-idea mcp <project folder>` of the
Ferris IDEA the user installed (DMG or cask on macOS; `.deb`, AppImage or archive on Linux), or of
the program named in the bundle's setting "Ferris IDEA program". The macOS program is signed and
notarized only inside its app, so a copy outside it would not pass Gatekeeper. The zip is
reproducible: the same version gives the same SHA-256, which is why the committed `server.json`
can carry the bundle's checksum before the release exists. The version cut writes it with
`python3 -I scripts/version.py set X.Y.Z`, together with `Cargo.toml` and the tool counts of the
README; `scripts/check-docs.sh` fails while `server.json` names another version than `Cargo.toml`
or a rounded tool count ("400+") no longer matches the source.

Without an installed Ferris IDEA, or with a project folder that does not exist, the launcher still
speaks MCP instead of exiting: it answers `initialize` with the reason in its instructions, lists
no tools, and answers every `tools/call` with the JSON-RPC error -32602 whose `data.reason` is
`not_installed` or `no_project_folder` and whose message says how to fix it. Registry monitors
start a bundle in exactly that state (a fresh container, no IDE, a placeholder folder); a launcher
that exited there was reported as a server that crashed on start.
`python3 -I scripts/mcpb/launcher_test.py` tests the launcher under the shells of macOS, Debian
and Alpine where present; `python3 -I scripts/mcpb/conformance.py` starts a built bundle, or the
IDE's own server, the way a client does and checks the handshake, the tools and their input
schemas, the errors and the shutdown, and checks that `server.json`, the bundle and the release
agree.

## Container image

Every release from v1.6.0 on is also a container image in GitHub Packages, listed under
"Packages" on the repository page:

```sh
docker run -i --rm -v "$PWD:/workspace" ghcr.io/damiendrash/ferris-idea:1.18.0
```

starts the MCP server over stdio for the folder mounted at `/workspace` (the image's default
command is `mcp /workspace`). Other headless commands work the same way, for example
`docker run --rm ghcr.io/damiendrash/ferris-idea:1.18.0 --version` or `… capabilities`. An MCP
client starts it with `"command": "docker"` and
`"args": ["run", "-i", "--rm", "-v", "/absolute/path/to/project:/workspace", "ghcr.io/damiendrash/ferris-idea:1.18.0"]`.

| | |
|---|---|
| Tags | `X.Y.Z`, `X.Y` and, for the newest release, `latest` |
| Platforms | `linux/amd64`, `linux/arm64` (one multi-platform image) |
| Content | the `ferris-idea` binary of the release's Linux archive, unchanged, with its licence files in `/usr/share/doc/ferris-idea`; the X11 and keyboard libraries it links against, from Debian 13 |
| Base | `gcr.io/distroless/cc-debian13:nonroot`, pinned by digest: no shell, no package manager |
| User | `65532:65532` (non-root); working folder `/workspace` |
| Not in it | the window (no display), and the programs tools start: Git command, compilers, language servers, debuggers, a shell for the terminal. Those tools report that the program is missing; build an image on top of this one to add them. |

Files in a mounted folder are written as user 65532; add `--user "$(id -u):$(id -g)"` to write them
as yourself. Settings and caches live in the container and go with `--rm`.

**How it is made.** The **Container image** workflow (`.github/workflows/container.yml`) compiles
nothing. For each architecture it downloads the Linux archive and `SHA256SUMS` of the published
release, verifies both against the Release workflow's provenance attestations and the archive
against `SHA256SUMS`, and builds [`packaging/container/Dockerfile`](../packaging/container/Dockerfile)
around the archive's binary on a runner of that architecture. Before pushing it runs
`--version` and an MCP handshake ([`packaging/container/smoke.py`](../packaging/container/smoke.py):
`initialize`, `tools/list`); after joining both architectures under the tags it tests the pushed
image again. It attests the image's build provenance and an SPDX SBOM of each architecture, so

```sh
gh attestation verify oci://ghcr.io/damiendrash/ferris-idea:1.18.0 --repo DamienDrash/ferris-idea
```

shows that the image was built by that workflow. Only its publish jobs may write packages; the run's
own token is the only credential. It starts after each published release (from the finalize step or
on `release: published`), by hand for a tag (`gh workflow run container.yml --repo
DamienDrash/ferris-idea -f tag=vX.Y.Z`), and for a pull request that changes the image, which builds
and tests it for the newest release and pushes nothing.

**Visibility.** A package that a workflow pushes for the first time is private. The maintainer makes
it public once, in the package's settings (Package settings › Danger Zone › Change visibility ›
Public); GitHub has no API for that. Later versions keep the setting.

## Listings after a release

Directories and package sources do not update by themselves. Each one follows a release this way,
and none of them needs a secret of this repository:

| Listing | Shows | How it follows a release |
|---|---|---|
| [MCP Registry](https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/ferris-idea) `io.github.DamienDrash/ferris-idea` | version, bundle | **MCP bundle and registry**, started by the finalize step that publishes the release (GitHub OIDC login) |
| [GitHub Packages](https://github.com/DamienDrash/ferris-idea/pkgs/container/ferris-idea) `ghcr.io/damiendrash/ferris-idea` | container image, tags | **Container image**, started by the finalize step that publishes the release (the run's own token) |
| Homebrew tap `DamienDrash/homebrew-tap`, cask `ferris-idea` | version, checksum | the tap's workflow `bump-ferris-idea.yml` checks the newest release every three hours with the tap's own token, compares the DMG's `.sha256` file with GitHub's digest of the DMG, commits the new version and starts the tap's install test |
| [Glama](https://glama.ai/mcp/servers/DamienDrash/ferris-idea) | release, README, tools | its build reads version and checksum from `packaging/aur/PKGBUILD` on `main`, so it follows once the manifests of the release are merged; the maintainer then starts "Build & Release" in Glama's admin page (Glama has no trigger for it) |
| [LobeHub](https://lobehub.com/mcp/damiendrash-ferris-idea) `damiendrash-ferris-idea` | version, description, install options | the maintainer's `lhm plugin update` (LobeHub's CLI under the maintainer's own login, which does not belong in a workflow) |
| [mcpservers.org](https://mcpservers.org/servers/damiendrash/ferris-idea); the awesome lists [Awesome Mac](https://github.com/jaywcjlove/awesome-mac#ide), [Awesome GPUI](https://github.com/zed-industries/awesome-gpui#developer-tools) and [TensorBlock awesome-mcp-servers](https://github.com/TensorBlock/awesome-mcp-servers/blob/main/docs/developer-productivity--utilities.md) | name, one-line description | no version; checked when the description of the product changes |
| Submitted, not listed yet: mcp.so, the awesome list `punkpeye/awesome-mcp-servers` | — | no README badge or "listed" claim until the entry is accepted (DESIGN_SYSTEM §8, earned badges) |

After each release the maintainer runs a follow-up check that compares every listing with the
release, runs the LobeHub update, names the manual Glama step and fails while a listing is behind;
a scheduled check repeats it. The descriptions come from [`server.json`](../server.json) (MCP
Registry, at most 100 characters) and the README (Glama, LobeHub's overview); change them there.

## Read-only mirrors

**Status:** Planned: the workflow exists and is off; no mirror has been created.

The workflow **Mirror** (`.github/workflows/mirror.yml`) can push this repository one way to code
hosts in China, so that `git clone` works from a host there: Gitee and AtomGit (the platform
GitCode merged into; the same account and API on `atomgit.com` and `gitcode.com`). GitHub stays the
source of truth. A mirror carries the Git history only: branches named in `MIRROR_BRANCHES` and the
release tags `v*`; release files (DMG, Linux packages) stay on GitHub Releases, and issues and pull
requests are handled here only.

What the workflow does and does not do:

- It runs on a push to `main`, on a tag `v*` and by hand, only in `DamienDrash/ferris-idea`, and only
  when the repository variable `MIRROR_ENABLED` is `true`. A fork never runs it.
- It fetches from this public repository without credentials and pushes with an SSH key; the token
  of the run stays read-only, and it uses no third-party action.
- It never forces and never deletes at the mirror. A mirror with commits or tags the source does
  not have makes the run fail with the reason; `MIRROR_ALLOW_FORCE=true` (for one run, then remove
  it) overwrites them, `MIRROR_PRUNE=true` removes tags at the mirror that the source no longer has.
- The mirror host's SSH key is pinned by a variable: a changed host key stops the push.
- Each target runs in a job of its own that names only its own secret (`MIRROR_GITEE_SSH_KEY` or
  `MIRROR_ATOMGIT_SSH_KEY`), so a run never hands a job the other target's key or any other secret.

Neither host offers a per-repository deploy key that can push (Gitee's deploy keys are read-only;
GitCode/AtomGit has account keys only), so the key belongs to an account. Use a **dedicated mirror
account** that owns nothing but the mirror repositories. Do not use the hosts' own pull mirrors: they
want a GitHub token with `repo` scope stored on their platform.

### Set-up (maintainer)

1. Create the mirror account on the host and the empty repository `ferris-idea`, public. Gitee
   reviews a public repository by hand before it shows it. Both hosts ask for a phone number and
   apply the law of the People's Republic of China, including removal of content without notice.
2. Make a key pair for the mirror alone: `ssh-keygen -t ed25519 -N "" -C ferris-idea-mirror -f mirror_key`.
   Add `mirror_key.pub` to the mirror account's SSH keys.
3. Pin the host key: `ssh-keyscan -t ed25519 gitee.com` (or `gitcode.com`); compare the fingerprint
   (`ssh-keygen -lf <file>`) with the one the host publishes, or, if it publishes none, with a scan
   from a second network.
4. In this repository, Settings → Environments → **New environment** `mirror`; limit its deployment
   branches and tags to `main` and `v*`. Add the secret `MIRROR_GITEE_SSH_KEY` or
   `MIRROR_ATOMGIT_SSH_KEY` with the content of `mirror_key`, then delete `mirror_key`.
5. Repository variables: `MIRROR_GITEE_URL` or `MIRROR_ATOMGIT_URL`, the SSH address
   `git@<host>:<owner>/ferris-idea.git` with the host `gitee.com`, or `gitcode.com` (`atomgit.com`
   works too); `MIRROR_GITEE_KNOWN_HOSTS` or
   `MIRROR_ATOMGIT_KNOWN_HOSTS` (the line from step 3), optionally `MIRROR_BRANCHES` (default
   `main`), and last `MIRROR_ENABLED` = `true`.
6. Start **Mirror** by hand once and read its log. To stop mirroring, set `MIRROR_ENABLED` to
   `false`; to retire a mirror, also delete the secret and the key on the host.

A target without its URL is skipped; a URL whose host is not the target's (`gitee.com`, or
`atomgit.com` and `gitcode.com`), a missing key or a missing host key fails the run.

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
