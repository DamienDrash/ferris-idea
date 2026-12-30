# SPEC-0282: macOS app bundle and signed download

- **Version:** 8 · **Date:** 2026-12-29 (v8: the Info.plist names the interface languages, behaviour 3, AK-12); 2026-12-27 (v7: a second, optional DMG for Intel Macs, built on Apple silicon with a named target, behaviours 1a, 13, 14a, 16 and 17, AK-9–AK-11; proposed by the contributors pengpercy and shihuili1218 in the public pull requests 57 and 58); 2026-12-01 (v6: `--upload` adds the DMG to the draft release of its version and refuses a published one, because published releases are immutable, behaviours 15 and 16, AK-8; the project owner's decision of 2026-12-01 to make releases immutable); 2026-11-24 (v5: test bundles are signed with an Apple Development identity so the keychain's "Always allow" survives rebuilds, behaviour 4, AK-7; the project owner's decision of 2026-11-24, open question 37); 2026-11-18 (v4: without a project to reopen the Welcome window of SPEC-0355 appears instead of the folder chooser, behaviour 6); 2026-11-17 (v3: signing with an identity and the hardened runtime, the notarized and stapled DMG of a release, behaviours 4, 4a, 9–15, AK-4–AK-6; the project owner's decision of 2026-11-17 to publish 1.0 with a signed and notarized macOS download); 2026-11-15 (v2: a file opens its project and the file, SPEC-0094 v7 behaviours 18 and 19); 2026-11-04 (v1)
- **Sources:** STD (Apple bundle layout `Contents/{Info.plist,MacOS,Resources}`, Info.plist keys
  `CFBundleIdentifier`, `CFBundleExecutable`, `CFBundleIconFile`, `CFBundleShortVersionString`,
  `CFBundleVersion`, `LSMinimumSystemVersion`, `NSHighResolutionCapable`, privacy usage
  descriptions; `codesign` ad-hoc signatures; freedesktop.org Desktop Entry specification;
  v3: Apple's code signing with Developer ID, the hardened runtime and its resource-access
  entitlements, secure timestamps, `xcrun notarytool`, `xcrun stapler`, `spctl`, `hdiutil`);
  GEN (an IDE started from the Dock or Finder has no command line, so it needs a starting
  folder); ADR-0018 (app icon), SPEC-0060 v6 behaviour 12, SPEC-0094, SPEC-0124, SPEC-0278
- **Feature matrix rows:** F-001

## Purpose
Ferris IDEA can be started like any Mac application — from Finder, the Dock or Spotlight — from a
bundle built locally out of the same binary. Building it needs no Apple developer account and
publishes nothing. For a release (v3), the same bundle is signed with the project's Developer ID,
notarized by Apple and packed into a DMG that opens on any Mac without a Gatekeeper warning, also
offline. Building the download uploads nothing to the release page; publishing it is a separate
step that needs the project owner's approval. (v6) Releases are immutable once published, so the DMG
is added to the release while it is still a draft.

## Behaviour

### Building
1. **`scripts/bundle-macos.sh`** builds `FerrisIDEA.app` from the release binary
   (`cargo build --release -p ferris-idea`); `--debug` takes the debug binary instead (for the quick
   check in `scripts/ci-local.sh`), `--no-build` takes the binary that is already built, and
   `--out <folder>` chooses where the bundle goes (default `target/bundle/macos`, honouring
   `CARGO_TARGET_DIR`). It runs on macOS only and replaces an older bundle at the same place.
   1a. **Processor (v7).** Without a target the build is Cargo's native one, for the host of the Rust
   toolchain (`rustc -vV`, not the processor of the Mac: an Intel toolchain on Apple silicon builds
   Intel programs). `--target <triple>`, or `CARGO_BUILD_TARGET`, names `aarch64-apple-darwin` or
   `x86_64-apple-darwin`; any other is refused before the build. A named target has a folder of its
   own, `target/<triple>/bundle/macos`, so it never replaces the native app. The program must hold
   exactly the expected processor's code (`lipo -archs`), also with `--no-build`; otherwise the
   script stops before it touches an older bundle. A build that names Intel is linked for macOS 11.0
   or later like the one for Apple silicon, unless `MACOSX_DEPLOYMENT_TARGET` says otherwise.
2. **Contents.** `Contents/MacOS/ferris-idea` (the binary), `Contents/Resources/FerrisIDEA.icns`
   (unchanged from `packaging/icons/macos/`), `Contents/Info.plist` and `Contents/PkgInfo`.
3. **Info.plist.** Identifier `dev.ferrisidea.FerrisIDEA` and name `Ferris IDEA` as in the plist embedded
   in the binary (SPEC-0124); executable `ferris-idea`; icon file `Ferris IDEA`; package type `APPL`;
   `CFBundleShortVersionString` and `CFBundleVersion` = the version of the `ferris-idea` package in
   Cargo; `LSMinimumSystemVersion` = the minimum macOS the binary was linked for (read from the
   binary, not guessed); `NSHighResolutionCapable` true; category developer tools; usage
   descriptions for what Ferris IDEA and the programs it starts (terminal, run configurations,
   debuggers) may ask macOS for: Desktop, Documents and Downloads folders, removable and network
   volumes, the local network (databases, containers, remote hosts), controlling other apps, the
   microphone and the camera. Each says in plain words why. v8: `CFBundleLocalizations` names every
   interface language of the build (SPEC-0369), English first, simplified Chinese as `zh-Hans`, so
   macOS words what it adds itself (entries of the Window and Edit menus, file dialogs) in the
   system's language when the build has it; before, all of that was English. The list comes from the
   folders of `crates/i18n/locales/`. It follows the language of macOS, not the one chosen in
   Ferris IDEA. [STD]
4. **Signature.** Without `FERRIS_IDEA_SIGN_IDENTITY` the bundle is a test bundle for the
   machine that built it (window checks, hand tests, the window self-test), and the script says
   that it is not for distribution. [ADR-0007] (v3: the earlier reason against the hardened
   runtime, plugins compiling WebAssembly at run time, no longer holds: plugins run in an
   interpreter.)
   - **Test identity** (v5). The bundle is signed with the test identity
     (`codesign --force --sign <identity> --timestamp=none`): `FERRIS_IDEA_TEST_SIGN_IDENTITY`
     (name or SHA-1 of a signing identity in the keychain) when set, otherwise the first
     "Apple Development" identity that `security find-identity -v -p codesigning` lists. A
     certificate-based signature has a designated requirement that does not change when the code
     changes (bundle identifier and certificate instead of the code's hash), so a keychain
     "Always allow" given to the test bundle (e.g. for the password of a local test database)
     survives rebuilds; with an ad-hoc signature macOS asks again after every build. Like the
     ad-hoc signature, a test signature has no hardened runtime, no entitlements and no
     timestamp, and it is never distributed. The identity is never printed or written into a
     file; the script names only its kind.
   - **Ad hoc.** With `FERRIS_IDEA_TEST_SIGN_IDENTITY=-`, or when there is no Apple Development
     identity (CI, other machines), the bundle is signed ad hoc (`codesign --force --sign -`) and
     the script says why. When signing with the default identity fails (e.g. a locked keychain
     in an SSH session), it signs ad hoc with a note; a named test identity that fails stops the
     script.
   - Behaviour 4a (an identity named in `FERRIS_IDEA_SIGN_IDENTITY`, used by the release) is
     unchanged and never falls back to the test identity.
4a. **Signed with an identity** (v3). With `FERRIS_IDEA_SIGN_IDENTITY` (the name or SHA-1 of a
   signing identity in the keychain) the script signs inside-out: every Mach-O file inside the
   bundle other than the main executable, deepest path first, then the bundle (and with it the
   main executable). Every signature uses the hardened runtime (`--options runtime`) and a secure
   timestamp (`--timestamp`). The bundle gets `packaging/macos/FerrisIDEA.entitlements`, which holds
   only three resource-access entitlements and no code-signing exception:
   - Apple Events, microphone and camera — each matches a usage description of behaviour 3. The
     hardened runtime refuses these resources before macOS asks, and programs started in the
     terminal or a run configuration count as Ferris IDEA for the system's privacy checks; without
     the entitlements such a program would fail silently. macOS still asks the user once each.
   - Not granted: JIT and unsigned executable memory (plugins run in an interpreter), disabled
     library validation (the binary links only system libraries and loads no code at run time),
     DYLD environment variables, debugging of Ferris IDEA by other processes. Adding one needs a
     reason in this spec and the project owner's decision (security first).
   After signing, the script also fails unless the signature carries the runtime flag and a
   timestamp, `codesign --verify --deep --strict` accepts the bundle and the three entitlements are
   in the signature. The identity is never printed; the script names only its kind (the part
   before the colon, e.g. "Developer ID Application"), and codesign's messages are shown with the
   identity, a team ID in parentheses and certificate hashes replaced.
5. **Checks.** After building, the script fails unless `plutil -lint` accepts the Info.plist,
   `codesign --verify --strict` accepts the bundle, the icon equals the packaged file, and
   `Contents/MacOS/ferris-idea --version` prints `ferris-idea <version>` with the plist's version. It
   opens no window. With an identity, `--version` is also the check that the binary starts under
   the hardened runtime.

### Starting
6. **`ferris-idea launch [folder]`** opens the folder in a project window; without a folder it opens
   the most recent project that still exists (SPEC-0094) and, when there is none, (v4) shows the
   Welcome window (SPEC-0355); closing it without opening a project quits. Until v4 it asked for a
   folder with the system's folder chooser. [GEN]
7. **From the bundle.** Started from the bundle without arguments (Finder, Dock, Spotlight,
   `open -a`), the binary behaves as `ferris-idea launch`. Arguments macOS adds when starting an
   application (`-psn_…`) are ignored. All other commands work unchanged from
   `FerrisIDEA.app/Contents/MacOS/ferris-idea`. The Dock shows the Ferris IDEA icon, the application menu
   is named Ferris IDEA and About shows the version. [STD]
8. **Linux desktop entry.** `packaging/icons/linux/ferris-idea.desktop` starts `ferris-idea launch %f`,
   so a launcher click opens the most recent project and a folder dropped on it opens that
   folder (v2: a file opens its project, SPEC-0094 v7 behaviour 18, and the file in an editor). The README of `packaging/icons` says where to install it and the icons. [STD]

### Release download (v3)
9. **`scripts/release-macos.sh`** builds the download of the commit it is run on. It refuses to
   start when the working tree has uncommitted or untracked changes, and prints the commit, the
   version of the `ferris-idea` package and whether the tag `v<version>` is on that commit (a missing
   tag is a warning). `--check` stops after the preconditions (behaviours 9–11) and builds, signs
   and sends nothing; `--out <folder>` chooses where the DMG goes (default
   `target/release-macos`, honouring `CARGO_TARGET_DIR`); only its own working folder there is
   replaced.
10. **Identity.** `FERRIS_IDEA_SIGN_IDENTITY` must name exactly one valid signing identity of the kind
   "Developer ID Application" (by full name or SHA-1); any other kind (development, App Store
   distribution) or no match is refused with the kind it found. It then runs the release build and
   `scripts/bundle-macos.sh` with that identity (behaviour 4a).
11. **Notary credentials**, read from the environment at run time and never written or printed:
   either `FERRIS_IDEA_NOTARY_PROFILE` (a profile stored in the keychain with
   `xcrun notarytool store-credentials`) or all three of `FERRIS_IDEA_NOTARY_KEY` (path of an App
   Store Connect API key file), `FERRIS_IDEA_NOTARY_KEY_ID` and `FERRIS_IDEA_NOTARY_ISSUER`. Both kinds
   at once, an incomplete trio, a missing key file or a key file readable by anyone but its owner
   are refused.
12. **Notarized app.** The signed app is zipped (`ditto -c -k --keepParent`), submitted with
   `xcrun notarytool submit --wait`, and stapled when the answer is "Accepted"; any other answer
   stops the script with the submission ID and the command that shows Apple's log. A stapled app
   still opens offline after it was copied out of the DMG.
13. **DMG.** The download is a DMG — chosen over a zip because a DMG can carry its own signature
   and stapled ticket, so the first open is checked offline too, and it offers the usual drag to
   Applications — named `Ferris IDEA-<version>-macos-<arch>.dmg` (`arm64` or `x86_64`,
   from the binary, which must be the one asked for, behaviour 1a), compressed (UDZO, HFS+), volume name `Ferris IDEA <version>`, holding the
   stapled app and a link to `/Applications`. The DMG is signed with the same identity and a
   timestamp, notarized and stapled like the app.
14. **Checks.** The script fails unless: `codesign --verify --deep --strict` accepts the app,
   `spctl --assess --type execute` accepts it and `xcrun stapler validate` finds its ticket;
   `codesign --verify --strict` accepts the DMG, `spctl --assess --type open --context
   context:primary-signature` accepts it and its ticket validates; and the app inside the mounted
   DMG (read-only, not shown in Finder) passes the same three app checks and its `--version`
   prints the release version. It also fails when `HEAD` moved during the run. At the end it
   writes `<dmg>.sha256` and prints the commit, the version, the DMG's path and its SHA-256.
   14a. **A program this Mac cannot run (v7).** An Intel program on Apple silicon without Rosetta
   cannot be started. Only then (another processor than the Mac's, and macOS refuses to run it) do
   both scripts leave out the start, the version it prints and the MCP server, make every other
   check, and end with "NOT STARTED" and what is unchecked. A program that starts and fails is an
   error as before. The scripts never install Rosetta, whose licence is the user's to accept. Someone
   opens such a DMG on a Mac that can run it before the release is published.
15. **Nothing is published.** The script talks only to Apple's notary and timestamp services; it
   never creates or publishes a release, never pushes a tag, and uploads nothing unless `--upload`
   is given (behaviour 16). Publishing the release is a separate step that needs the project
   owner's approval.
16. **Upload to the draft (v6).** With `--upload` the script adds the DMG and its `.sha256` file to
   the release `v<version>` of the public repository (`FERRIS_IDEA_RELEASE_REPO`, default
   `DamienDrash/ferris-idea`) with `gh`, and only while that release is a draft. It checks this
   before the build (with `--check` too) and again just before the upload, and refuses, before any
   upload: a release that is already published (published releases are immutable: no file can be
   added or replaced, so the fix is a new version), a missing release (the tag push creates the
   draft), a tag `v<version>` that is not on the built commit, and a draft that already has a file
   of the DMG's name or its checksum file's (v7: the DMG for the other processor does not
   count). A draft is not visible to the public; the release is published later, by the
   release's finalize step, which checks every expected file and writes `SHA256SUMS` over all of
   them, the DMG included.
17. **The Intel download is optional (v7).** A release has the DMG for Apple silicon and its
   `.sha256` file, always. `FerrisIDEA-<version>-macos-x86_64.dmg` and its `.sha256` file may be
   there, both or neither: the finalize step refuses one without the other, and a DMG's checksum
   file that names another file. The Intel DMG is signed and notarized like the first one on the
   maintainer's Mac; the release waits for no macOS runner, and no ad-hoc signed app is offered.

## Acceptance criteria
- **AK-1** Bundle build and checks with the debug binary in `scripts/ci-local.sh` (macOS); the
  release build with `scripts/bundle-macos.sh`.
- **AK-2** Which folder `launch` opens, and when a binary counts as started from a bundle
  (`launch::tests` in `crates/app`).
- **AK-3** Hand test (round 5): start `FerrisIDEA.app` from Finder; Dock icon, the most recent
  project opens, About shows the version, ⌘Q quits.
- **AK-4** (v3) Signing with an identity: `FERRIS_IDEA_SIGN_IDENTITY=<identity>
  scripts/bundle-macos.sh` signs with runtime flag, timestamp and the three entitlements, and the
  bundled binary starts under the hardened runtime (`--version`, `ui --selftest --list-groups`,
  plugins loaded and run through `ferris-idea call`). Checked locally with a development identity;
  that bundle is not distributed.
- **AK-5** (v3) `scripts/release-macos.sh` refuses a dirty tree, a missing, unknown or
  non-Developer-ID identity and each wrong combination of notary credentials (behaviours 9–11),
  and its packaging steps (bundle, zip, DMG, DMG signature, mount, checks of the mounted app,
  SHA-256) run end to end with notarization and Gatekeeper stubbed out; `spctl` rejects the
  development-signed results, which shows the checks of behaviour 14 are not empty.
- **AK-6** (v3) First release run by the project owner with his Developer ID and notary
  credentials: the script ends with the SHA-256, and the DMG downloaded on another Mac opens
  without a Gatekeeper warning.
- **AK-7** (v5) On a Mac with an Apple Development identity, `scripts/bundle-macos.sh` without
  `FERRIS_IDEA_SIGN_IDENTITY` signs the test bundle with it (`codesign -dv`: authority
  "Apple Development"), and `codesign -d -r-` prints the same designated requirement for two
  builds from different binaries; `FERRIS_IDEA_TEST_SIGN_IDENTITY=-` signs ad hoc; the script's
  output contains neither the certificate's name nor its hash.
- **AK-8** (v6) `scripts/release-macos.sh --upload` refuses a published release, a missing
  release, a tag that is not on the commit and a draft that already has the DMG, each with a
  message that names the reason and uploads nothing; on a draft release it uploads the DMG and its
  `.sha256` file.
- **AK-9** (v7) `scripts/packaging/macos_target_test.py` (stand-ins for the tools): the native
  bundle, both named targets, an Intel toolchain on Apple silicon, a wrong and an unknown processor,
  a program that cannot be started and one that crashes (behaviours 1a and 14a).
- **AK-10** (v7) The same tests: the release for Intel beside the one for Apple silicon, each in a
  file of its own name; the upload is refused when the DMG or its checksum file is there; the finalize
  step takes both Intel files or none and still requires those for Apple silicon (behaviours 16, 17).
- **AK-11** (v7) A real Intel app built on Apple silicon holds only `x86_64` code; the window opens on
  an Intel Mac.
- **AK-12** (v8) A bundle built by the script names every folder of `crates/i18n/locales/` in
  `CFBundleLocalizations`; the script fails otherwise. Hand check: with macOS in German the Window
  menu of the bundle shows the entries of macOS in German.

## Out of scope
An installer package, automatic updates, publishing the release (a separate, approved step); a
universal binary (each DMG holds one processor's code); opening folders dropped on the
Dock icon while Ferris IDEA runs; a Windows installer.

## Known deviations from the reference
None in behaviour; the reference ships a signed installer. Ferris IDEA's download is a signed,
notarized and stapled DMG built by one script that checks what Gatekeeper checks before anyone
publishes it.
