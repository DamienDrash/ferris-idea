# Releasing the macOS download

**Status:** v1 · 2026-11-17 · in use: the macOS downloads of the releases are signed with the Developer ID
and notarized this way. How the signed and notarized macOS download of a release is built
([SPEC-0282](specifications/SPEC-0282-macos-app-bundle.md) v7, behaviours 1a, 4a and 9–17).

The download is a DMG with `FerrisIDEA.app`, signed with the project's Developer ID, notarized by
Apple and stapled, so it opens on any Mac with its processor without a Gatekeeper warning, also offline.
`scripts/release-macos.sh` builds and checks it. With `--upload` it adds the DMG to the release's
draft; publishing the release is a separate step that needs the project owner's approval.

No credential, key, certificate hash, team ID or Apple account detail belongs in this repository,
in a commit, a log or a release note. The scripts read them from the keychain or the environment
at run time and never print them.

## One-time setup (the project owner, on the Mac that builds releases)

Only the holder of the Apple developer account can do these steps.

1. **Developer ID Application certificate.** In Xcode › Settings › Accounts, select the team,
   choose Manage Certificates, then **+** › Developer ID Application. Xcode creates the private key
   in the login keychain and installs the certificate. Check it is there:

   ```sh
   security find-identity -v -p codesigning
   ```

   One line must read `"Developer ID Application: … (…)"`. Back up the certificate with its
   private key (Keychain Access › export as `.p12`, strong password) into the password manager;
   without the private key no further release can be signed with it.

2. **Notary credentials**, stored in the keychain under a profile name of your choice. Either with
   an app-specific password of the Apple account (create it at account.apple.com › Sign-In and
   Security › App-Specific Passwords):

   ```sh
   xcrun notarytool store-credentials <profile> --apple-id <apple-id> --team-id <team-id>
   ```

   (notarytool asks for the password; do not pass it on the command line), or with an App Store
   Connect API key (App Store Connect › Users and Access › Integrations › Team Keys, role
   Developer):

   ```sh
   xcrun notarytool store-credentials <profile> --key <path/to/AuthKey.p8> --key-id <key-id> --issuer <issuer-id>
   ```

   After storing, move the `.p8` file into the password manager and delete the copy on disk.
   The script can also take the key directly (`FERRIS_IDEA_NOTARY_KEY`, `FERRIS_IDEA_NOTARY_KEY_ID`,
   `FERRIS_IDEA_NOTARY_ISSUER`); it then refuses a key file that anyone but its owner can read.

3. **First signing.** The first time codesign uses the new key, macOS asks for the login keychain
   password and whether to allow codesign: choose Always Allow, so later runs do not stop there.

## Building a release download

On a clean checkout of the release commit (the commit tagged `vX.Y.Z`):

```sh
export FERRIS_IDEA_SIGN_IDENTITY='Developer ID Application: …'   # full name or SHA-1, from find-identity
export FERRIS_IDEA_NOTARY_PROFILE=<profile>
scripts/release-macos.sh --check   # preconditions only: clean tree, identity, credentials
scripts/release-macos.sh           # build, sign, notarize, staple, check
```

For a release, add `--upload` to both: the check then also asks GitHub whether the release `vX.Y.Z`
of `DamienDrash/ferris-idea` (or `FERRIS_IDEA_RELEASE_REPO`) is a draft without this DMG, and the
build ends by adding the DMG and its `.sha256` file to that draft with `gh`. Releases are
immutable once published, so a published release is refused before anything is built; so are a
missing release (push the tag first: the Release workflow creates the draft), a tag that is not on
the commit, and a draft that already has the DMG. After the upload the script prints the commands
that follow: the check of the MCP Bundle and the finalize step ([PACKAGING.md](PACKAGING.md), "How a
release is made").

The run takes the release build's time plus two notarization rounds of usually a few minutes each
(the app, then the DMG). It ends with the commit, the version, the DMG's path
(`target/release-macos/FerrisIDEA-<version>-macos-<arch>.dmg`) and its SHA-256, which is also
written next to it as `<dmg>.sha256`.

What it refuses: uncommitted or untracked changes; an identity that is not a Developer ID
Application identity (a development or App Store identity cannot sign a download); both kinds of
notary credentials at once or an incomplete set. A missing tag `v<version>` on the commit is a
warning.

What it checks before it ends: `codesign --verify --deep --strict`, `spctl --assess` and
`stapler validate` for the app, the DMG and the app inside the mounted DMG, and that this app
starts and reports the release version. Before the first notarization it also checks that no file of
the app names a folder of the build machine (`scripts/release-paths.sh`, which also maps the source
paths for the compilers).

If notarization is not accepted, the script prints the submission ID; Apple's report is shown by
`xcrun notarytool log <submission-id> --keychain-profile <profile>`.

## Checking the MCP Bundle

The Release workflow uses no hosted Mac, so the bundle's checks on macOS run here, once the draft
exists and before the finalize step, on a checkout of the release:

```sh
python3 -I scripts/mcpb/mac_check.py draft vX.Y.Z
```

It downloads the draft's `ferris-idea-mcp-X.Y.Z.mcpb`, runs the launcher's tests, starts the bundle
without a Ferris IDEA, compares it with `server.json`, and adds the result to the draft as
`ferris-idea-mcp-X.Y.Z.mcpb.macos-check.json`. This takes seconds. It needs a Mac with Apple silicon
and refuses one where Ferris IDEA is in `/Applications` or on the usual program paths, because the
start without it cannot be checked there; a check that skips a part counts as failed. Run it again
when the draft's bundle changes.

## The optional download for Intel Macs

**Experimental,** since v1.19.0. A contributor tested a test build on a MacBook Pro (15,1) with
macOS 15.8.5; it is not tested on the project's own hardware. The same script builds it on the same Mac, Apple silicon
included, after the DMG for Apple silicon and before the finalize step:

1. Once per Mac, and again after a change of the Rust version: `rustup target add x86_64-apple-darwin`.
2. On the same clean checkout of the tagged commit, with the same two variables as above:

   ```sh
   scripts/release-macos.sh --check --upload --target x86_64-apple-darwin
   scripts/release-macos.sh --upload --target x86_64-apple-darwin
   ```

   This adds `FerrisIDEA-<version>-macos-x86_64.dmg` and its `.sha256` file to the draft, signed,
   notarized and stapled like the first DMG. It is a whole second release build.
3. **Open the DMG on an Intel Mac**: the window opens, and About shows the version. On Apple silicon
   without Rosetta the script cannot start the app; it makes every other check and ends with
   `NOT STARTED`. It never installs Rosetta. With Rosetta installed it also runs the version and MCP
   checks, which does not replace the look at the window.
4. If the app does not work there, remove both files from the draft
   (`gh release delete-asset v<version> <file>`) and release without them. The finalize step takes
   both Intel files or neither; the DMG for Apple silicon stays required.
5. For a release without the file, take its rows out of the download pages. The Homebrew
   cask needs nothing: `scripts/packaging/generate.py` writes both processors into it when the
   release has both DMGs.

`scripts/bundle-macos.sh --target x86_64-apple-darwin` builds only a test bundle, in
`target/x86_64-apple-darwin/bundle/macos/`. `CARGO_BUILD_TARGET` works like `--target` in both
scripts. With `--out`, give each processor's test bundle a folder of its own.

## Without a Developer ID

`scripts/bundle-macos.sh` alone builds a test bundle for the Mac it runs on (window checks, hand
tests, the window self-test). It is signed with the first "Apple Development" identity in the
keychain, or with `FERRIS_IDEA_TEST_SIGN_IDENTITY` (name or SHA-1; `-` for ad hoc), without hardened
runtime, entitlements or timestamp. Such a signature keeps the same designated requirement across
rebuilds, so "Always Allow" on a keychain prompt of the test bundle (e.g. for a test database
password) is asked once and not again after the next build. Without such an identity (CI, other
Macs) the bundle is signed ad hoc and the script says so; macOS then asks again after every build.
With `FERRIS_IDEA_SIGN_IDENTITY` set to any signing identity it signs with the hardened runtime,
which is how the runtime is checked without the Developer ID; such a bundle is not distributed.

## Hardened runtime and entitlements

The app runs with the hardened runtime. `packaging/macos/FerrisIDEA.entitlements` grants only Apple
Events, microphone and camera, each matching a usage description in the app's Info.plist, because
programs started in Ferris IDEA's terminal count as Ferris IDEA for the system's privacy prompts. It
grants no code-signing exception: no JIT, no unsigned executable memory, no disabled library
validation. The reasons are in SPEC-0282 behaviour 4a.
