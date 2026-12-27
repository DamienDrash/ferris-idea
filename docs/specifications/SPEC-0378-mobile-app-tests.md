# SPEC-0378: Tests of the mobile apps — self-tests in the simulator and emulator, recorded results, hand-test catalogue (M17.4)

- **Version:** 1 · **Date:** 2026-12-16 (v1: ROADMAP M17.4 part (a): what the debug self-tests of
  the iOS and Android apps check, one repeatable run of all modes on both platforms with a result
  file, release builds without self-test, and the hand tests for what a self-test cannot reach)
- **Sources:** [SPEC-0326](SPEC-0326-mobile-core-and-ios-client.md) (the apps, behaviours 9, 13,
  28, 40, 58, 61, 65 and, once it lands, v11's SQLite steps; AK-11, AK-15, AK-54, AK-56),
  [`ADR-0029`](../adr/0029-mobile-rust-core-native-ui.md), [`ADR-0025`](../adr/0025-network-security-for-remote-connections.md),
  ROADMAP M17.4 and the Project Owner's order of 2026-12-16 for part (a) (`GEN`). Simulator and
  emulator tools: `xcrun simctl` and `adb` documentation (`DOC`, facts only). No observation of the
  reference: the mobile apps are Ferris IDEA's own scope.
- **Feature matrix rows:** M17 (no reference counterpart)

## Purpose

The apps are tested on three levels. The Rust core has its own tests (`crates/mobile/tests`). The
debug build of each app carries a self-test that walks a person's path through the app's own model
against a real host or, in the local mode, without one. This specification makes those self-tests
one repeatable run on an iOS simulator and an Android emulator whose result is written down, and
lists the hand tests for what a simulator cannot show: a real camera, a real keyboard, the screen
readers, rotation, the app being suspended, and a full disk.

## Behaviour

### What the self-tests check

1. **Remote mode** (SPEC-0326 behaviours 9, 13, 28, 40, 65): the app pairs with a real
   `ferris-idea-serve serve --pair` through the same channel as the desktop window and confirms
   the digits, which must equal the host's; on iOS the Keychain items are
   `WhenUnlockedThisDeviceOnly`; the app opens the host's folder without typing it, lists and reads
   a file, searches, edits and saves, gets a conflict for a change made on the host meanwhile,
   reloads, resumes after the connection was dropped and saves a line typed while offline; it opens
   a terminal and reads a command's output, runs a test configuration and reads its counts, creates
   a branch and pushes it to a bare repository on the host, debugs a Python program to a
   breakpoint, reads a variable, steps and runs to the end, finds the host's "Push finished"
   notice and the problem of a bare `except:` on line 4. The runner checks on the host that the
   file holds the edits, that the branch arrived and that the digits match. [GEN]
2. **Local mode** (SPEC-0326 behaviours 58 and 61): without a host and without a network, the app
   creates a project on the phone, a folder and a file, saves, replaces all, restores a version from
   the local history, reports another app's change as a conflict and reloads, searches, finds the
   file by name, copies, renames, replaces in a chosen file and deletes the folder into the history.
   The runner checks the files in the app's own storage (simulator container on iOS, `run-as` on
   Android, debug builds only) and that the history is beside the project, not in it, and then
   removes the throwaway project and its history. [GEN]
3. **SQLite** (SPEC-0326 v11, part of the local self-test once it has landed): the app creates a
   database file in the project, a write is refused while the database is read-only, a table is
   created with changes allowed and read back, and the runner checks that the file on the phone is
   a SQLite file. The runner reports these steps as a mode of their own; a build whose local
   self-test has no SQLite step gives `absent` for it, never `pass`. [GEN]

### One run of all modes (`scripts/mobile-selftest.py --all`)

4. **One command.** `scripts/mobile-selftest.py --all --by agent|person --serve <debug
   ferris-idea-serve> [--ios <UDID>] [--android <serial>]` runs, for each given device in turn
   (iOS first), the remote mode and then the local mode. Each mode is its own process through the
   script's existing entries (`… <serve> <UDID> <folder> <file>`, `--android …`, `--local …`),
   with a deadline: a mode that hangs is a failure ("no result after N s"), and a failure of one
   mode or platform does not stop the next. `--ios-app` installs a debug `FerrisIDEA.app` first;
   `--apk` uninstalls the app and installs a debug APK, because each APK build is signed with a new
   throwaway key (SPEC-0326 behaviour 13). The script boots nothing: the simulator and the
   emulator are started and shut down by whoever runs it, within the Mac's limits for simulators.
   [GEN]
5. **Throwaway data.** The remote mode gets a new project folder per run in a private temporary
   folder (mode 0700) with one file `notes.txt`; the host's key lives in another private folder; both
   are removed when the run ends, also on failure. The host is a debug build (its key in a file, not
   in the login keychain); a release build is refused. The local mode's project and history on the
   phone are removed after they were checked. [GEN]
6. **Result file.** One JSON file per run of `--all`, by default
   `target/mobile-selftest/<UTC time>.json` (not committed; a pull request or a hand-test round
   quotes it), `--out` for another path:
   - `schema` (1), `spec`, `date` (UTC, ISO 8601), `ran_by` (`agent` or `person`; an agent's run
     is always marked as one), `source` (the checkout's commit and whether it had uncommitted
     changes), `host` (SHA-256 of the `ferris-idea-serve` used);
   - `runs`: one entry per platform and mode (`remote`, `local`, `sqlite`) with `device` (iOS:
     UDID, name, OS version, simulator; Android: serial, model, Android version, API level, ABI,
     emulator or device), `app` (bundle, version and build number, iOS the executable's SHA-256,
     Android `versionName`, `versionCode`, debuggable and the installed APK's SHA-256), `steps`
     (each with its name and `passed` true or false), the app's `SELFTEST` lines, the seconds it
     took, and `result`: `pass`, `fail` or `absent`;
   - `platforms_not_run` and `result` over all: `fail` when any run failed, `incomplete` when a
     mode was absent or a platform was not given, `pass` only when every mode on both platforms
     passed. The command exits 0 only for `pass`. [GEN]
7. **Honest steps.** A step is `passed: true` only when the script saw it succeed: a step line
   `…: True`, the app's `SELFTEST … PASS` and `RESULT PASS` with exit code 0. A step the app
   reported as `FAIL` is listed by name. Nothing else of the host's or the app's output enters the
   file: no pairing code, no key, no file content beyond the app's own `SELFTEST` lines (the
   digits, which both sides show anyway, are kept). [GEN]
8. **Checks of the runner.** `scripts/mobile-selftest.py selftest` checks the reading of steps and
   the overall result on fixed outputs; `scripts/check-docs.sh` runs it. [GEN]

### Release builds

9. Release builds contain no self-test: the iOS app's self-test is compiled only under `DEBUG`,
   the Android release source set has a stub. This is already accepted as SPEC-0326 AK-11, AK-15,
   AK-54 and AK-56; this specification only refers to it, and `--all` runs only against debug
   builds. [GEN]

### Hand tests (catalogue)

10. What a simulator or emulator cannot show is tested by hand on real phones (an iPhone and an
    Android phone with the debug or a test-signed build), listed in
    the project's manual test list, Nr. 224 to 229 with steps and expectations. A run
    by an agent with the simulator, where a step allows it, is marked as an agent run. [GEN]
    - **H-1 (Nr. 224) QR scan with the real camera** (SPEC-0326 behaviours 25 and 27): the
      camera permission is asked only when the scanner opens; a desktop's pairing QR code pairs;
      a QR code with another link is ignored; a refused permission says so and the code can
      still be typed.
    - **H-2 (Nr. 225) Real keyboard**: typing in the editor, the terminal and the SQL console
      with the on-screen keyboard, autocorrection and smart quotes off in code, a hardware
      keyboard (undo, arrows, Tab), the keyboard never covering the line being typed.
    - **H-3 (Nr. 226) VoiceOver and TalkBack**: every control on the start screen, the pairing
      digits, the file list, the editor's toolbar, the debug buttons and the database screen has
      a spoken name and role; focus order follows the screen; the digits are read one by one.
    - **H-4 (Nr. 227) Rotation**: portrait and landscape on the start screen, the editor with a
      selection, the terminal and the debugger; no state lost, nothing cut off.
    - **H-5 (Nr. 228) Background and resume** (SPEC-0326 behaviours 24 and 26): the app sent to
      the background during a run, a debug session and an unsaved edit, then locked for five
      minutes; on return the session resumes, the run's output follows, the edit is still there;
      the release build's recent-apps preview hides project files on Android.
    - **H-6 (Nr. 229) Low storage**: the phone nearly full; saving a file, the local history and
      creating a database fail with a clear message and leave the old file whole; nothing is
      half written.

## Out of scope

- **Distribution** (ROADMAP M17.4 part (b)): iOS through TestFlight, Android as a signed APK outside
  the store. Google Play follows in 2027 (ROADMAP M30.2, project owner, 2026-12-23). Any upload
  needs the project owner's release.
- Booting and shutting down simulators and emulators from the script, and running on real phones
  through the script.
- Measuring performance or battery use.

## Acceptance criteria

- **AK-1** `scripts/mobile-selftest.py --all` with a simulator and an emulator runs the remote and
  the local mode on both in turn and writes one result file with the date, the commit, who ran it,
  and per run the platform, the device, the app build, each step and its result.
- **AK-2** A failed step is recorded as failed and makes the overall result `fail` with a non-zero
  exit code; a mode that hangs or ends without a result is `fail` with the reason; a `RESULT PASS`
  with a non-zero exit code is no pass.
- **AK-3** A build without the SQLite steps gives `sqlite` `absent` and the overall result
  `incomplete`; a platform not given gives `incomplete`; `pass` needs every mode on both platforms.
- **AK-4** The result file holds no pairing code, no key and none of the host's raw output.
- **AK-5** A recorded agent run on an iOS simulator and an Android emulator, quoted in the pull
  request with its pass or fail per step and platform.
- **AK-6** The hand-test catalogue H-1 to H-6 is in the project's manual test list with steps and expectations.
