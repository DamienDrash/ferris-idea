#!/usr/bin/env python3
"""Tests of the processor choice of the macOS scripts (SPEC-0282 AK-9 to AK-11) with stand-ins for
Cargo, rustc, the signing and notary tools and gh: nothing is compiled, signed, sent or uploaded, and
no keychain is read.

    python3 -I scripts/packaging/macos_target_test.py
"""

import os
import pathlib
import plistlib
import re
import shutil
import struct
import subprocess
import tempfile
import textwrap
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
ARM, INTEL = "aarch64-apple-darwin", "x86_64-apple-darwin"
# In the development repository the public workflows lie below docs/public/overrides.
WORKFLOW = next(p for p in (ROOT / "docs/public/overrides/.github/workflows/release.yml",
                            ROOT / ".github/workflows/release.yml") if p.exists())

# One program for every tool; it logs its call. The "binary" Cargo makes is a script that says for
# which processor it is, and ends with 126 like the shell does when macOS cannot run it.
STUB = r'''#!/bin/sh
tool=$(basename "$0")
printf '%s %s\n' "$tool" "$*" >>"$STUB_LOG"
case "$tool" in
  uname) case "$1" in -m) echo "$STUB_MACHINE" ;; *) echo Darwin ;; esac ;;
  rustc) case "$1" in -vV) printf 'rustc 1.0\nhost: %s\n' "$STUB_HOST" ;; *) echo /sysroot ;; esac ;;
  cargo)
    [ "$1" != pkgid ] || { echo "path+file:///x#ferris-idea@1.2.3"; exit 0; }
    printf 'built target=%s minimum=%s flags=%s\n' "${CARGO_BUILD_TARGET:-}" "${MACOSX_DEPLOYMENT_TARGET:-}" \
      "$(env | sed -n 's/^CARGO_TARGET_\(.*\)_RUSTFLAGS=.*/\1/p')" >>"$STUB_LOG"
    triple=${CARGO_BUILD_TARGET:-$STUB_HOST}
    case "$triple" in aarch64*) arch=arm64 ;; *) arch=x86_64 ;; esac
    profile=debug; case "$*" in *--release*) profile=release ;; esac
    dir="${CARGO_TARGET_DIR:-target}${CARGO_BUILD_TARGET:+/$CARGO_BUILD_TARGET}/$profile"
    mkdir -p "$dir"
    cat >"$dir/ferris-idea" <<EOF
#!/bin/sh
# archs: ${STUB_BUILT:-$arch}
case " \$STUB_RUNS " in *" $arch "*) ;; *) exit 126 ;; esac
[ -z "\${STUB_CRASH:-}" ] || exit 134
echo "ferris-idea 1.2.3 (test)"
EOF
    chmod +x "$dir/ferris-idea" ;;
  lipo) sed -n 's/^# archs: //p' "$2" ;;
  otool) printf '%b' "$STUB_LOAD" ;;
  codesign)
    case "$*" in
      *--entitlements\ -*) echo com.apple.security.automation.apple-events com.apple.security.device.audio-input com.apple.security.device.camera ;;
      *--display*) printf 'CodeDirectory v=1 flags=0x10000(runtime)\nAuthority=Developer ID Application: Test\nTimestamp=now\n' ;;
    esac ;;
  security) echo '  1) 0123456789ABCDEF0123456789ABCDEF01234567 "Developer ID Application: Test"' ;;
  xcrun) [ "$2" != submit ] || echo '{"id":"1","status":"Accepted"}' ;;
  ditto) if [ "$1" = -c ]; then for last; do :; done; echo zip >"$last"; else cp -R "$1" "$2"; fi ;;
  hdiutil)
    case "$1" in
      create) for last; do :; done; echo dmg >"$last"
        while [ "$1" != -srcfolder ]; do shift; done; rm -rf "$STUB_LOG.dmg"; cp -R "$2" "$STUB_LOG.dmg" ;;
      attach) while [ "$1" != -mountpoint ]; do shift; done; cp -R "$STUB_LOG.dmg/FerrisIDEA.app" "$2/" ;;
    esac ;;
  gh) case "$*" in *isDraft*) echo true ;; *assets*) printf '%s\n' $STUB_ASSETS ;; esac ;;
esac
'''
TOOLS = "uname rustc cargo lipo otool codesign security xcrun ditto hdiutil gh spctl python3".split()
MODERN = "      cmd LC_BUILD_VERSION\\n    minos 11.0\\n      sdk 27.0\\n"
OLD = "      cmd LC_VERSION_MIN_MACOSX\\n  cmdsize 16\\n  version 10.12\\n      sdk 27.0\\n"


@unittest.skipUnless(shutil.which("plutil"), "needs macOS (plutil)")
class Scripts(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        base = pathlib.Path(folder.name).resolve()
        self.repo, self.log, bin_ = base / "repo", base / "log", base / "bin"
        bin_.mkdir()
        self.log.touch()
        for tool in TOOLS:
            (bin_ / tool).write_text(STUB)
            (bin_ / tool).chmod(0o755)
        for name in ("scripts/bundle-macos.sh", "scripts/release-macos.sh", "scripts/release-paths.sh",
                     "scripts/macos-target.sh", "packaging/icons/macos/FerrisIDEA.icns",
                     "packaging/macos/FerrisIDEA.entitlements"):
            (self.repo / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / name, self.repo / name)
        for tag in ("de", "en", "zh-CN"):
            (self.repo / f"crates/i18n/locales/{tag}").mkdir(parents=True)
            (self.repo / f"crates/i18n/locales/{tag}/meta.ftl").write_text("language-name = x\n")
        (self.repo / "crates/i18n/locales/README.md").write_text("no language\n")
        (self.repo / ".gitignore").write_text("target\n")
        (base / "home/.cargo").mkdir(parents=True)
        # Only these variables: the caller's own CARGO_*, FERRIS_IDEA_* and MACOSX_* stay outside.
        self.env = {"PATH": f"{bin_}:/usr/bin:/bin:/usr/sbin:/sbin", "HOME": str(base / "home"),
                    "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1",
                    "STUB_LOG": str(self.log), "STUB_MACHINE": "arm64", "STUB_HOST": ARM, "STUB_RUNS": "arm64",
                    "STUB_LOAD": MODERN, "STUB_ASSETS": "", "FERRIS_IDEA_TEST_SIGN_IDENTITY": "-"}

    def run_script(self, name, *args, ok=True, **env):
        r = subprocess.run(["/bin/sh", f"scripts/{name}", *args], cwd=self.repo, env={**self.env, **env},
                           capture_output=True, text=True)
        out = r.stdout + r.stderr
        self.assertEqual(r.returncode == 0, ok, out)
        return out

    def bundle(self, *args, **more):
        return self.run_script("bundle-macos.sh", *args, **more)

    def release(self, *args, **more):
        if not (self.repo / ".git").exists():
            git = ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid"]
            for c in (["init", "-q"], ["add", "."], ["commit", "-q", "-m", "x"], ["tag", "v1.2.3"]):
                subprocess.run(git + c, cwd=self.repo, env=self.env, check=True)
        return self.run_script("release-macos.sh", *args, **{
            "FERRIS_IDEA_SIGN_IDENTITY": "Developer ID Application: Test", "FERRIS_IDEA_NOTARY_PROFILE": "p", **more})

    def made(self, path):
        return (self.repo / path).exists()

    # --- the bundle

    def test_native_is_as_before(self):
        out = self.bundle()
        self.assertIn("built target/bundle/macos/FerrisIDEA.app: version 1.2.3, macOS 11.0 or later, ad-hoc signed "
                      "(no test identity: runs on this Mac only, not for distribution); checks passed\n", out)
        self.assertIn("cargo build -q --release -p ferris-idea\nbuilt target= minimum= flags=\n", self.log.read_text())

    def test_the_plist_names_the_languages(self):  # AK-12
        self.bundle()
        plist = self.repo / "target/bundle/macos/FerrisIDEA.app/Contents/Info.plist"
        self.assertEqual(plistlib.loads(plist.read_bytes())["CFBundleLocalizations"], ["en", "de", "zh-Hans"])
        shutil.rmtree(self.repo / "crates/i18n/locales")
        self.assertIn("no message files", self.bundle(ok=False))
        self.assertTrue(plist.exists())

    def test_explicit_arm64(self):
        self.assertIn("; checks passed\n", self.bundle("--target", ARM))
        self.assertTrue(self.made(f"target/{ARM}/bundle/macos/FerrisIDEA.app"))
        self.assertFalse(self.made("target/bundle"))

    def test_explicit_intel_by_option_and_by_variable(self):
        for args, env in ((["--target", INTEL], {}), ([], {"CARGO_BUILD_TARGET": INTEL})):
            out = self.bundle(*args, **env)
            self.assertIn(f"built target/{INTEL}/bundle/macos/FerrisIDEA.app", out)
            self.assertIn("NOT STARTED: this Mac cannot run x86_64 programs", out)
            self.assertIn(f"built target={INTEL} minimum=11.0", self.log.read_text())
            shutil.rmtree(self.repo / "target")

    def test_intel_starts_where_it_can(self):
        out = self.bundle("--target", INTEL, STUB_RUNS="arm64 x86_64")
        self.assertIn("; checks passed\n", out)
        self.assertNotIn("NOT STARTED", out)

    def test_a_crash_is_not_excused(self):
        self.bundle("--target", INTEL, STUB_RUNS="arm64 x86_64", STUB_CRASH="1", ok=False)
        self.bundle(STUB_RUNS="", ok=False)  # 126 of a native program is a failure too

    def test_a_real_program_of_another_processor(self):
        # The stand-ins end with 126 themselves; here macOS refuses a program: the header of a Mach-O
        # file for PowerPC, which no Mac of today runs, with or without Rosetta.
        program = self.repo / "powerpc"
        program.write_bytes(struct.pack(">7I", 0xFEEDFACE, 18, 0, 2, 0, 0, 0) + bytes(4096))
        program.chmod(0o755)
        for arch, code in (("ppc", 0), ("arm64", 1)):  # the Mac's own processor is never excused
            r = subprocess.run(["/bin/sh", "-c", 'set -eu; . scripts/macos-target.sh; '
                                'if cannot_start "$1" "$2"; then exit 0; else exit 1; fi', "sh", arch, str(program)],
                               cwd=self.repo, env=self.env, capture_output=True, text=True)
            self.assertEqual(r.returncode, code, r.stderr)

    def test_intel_toolchain_on_apple_silicon(self):
        out = self.bundle(STUB_HOST=INTEL, STUB_RUNS="arm64 x86_64")
        self.assertIn("built target/bundle/macos/FerrisIDEA.app", out)
        self.assertIn("; checks passed\n", out)

    def test_wrong_architecture_keeps_the_older_bundle(self):
        self.bundle()
        for built in ("x86_64", "x86_64 arm64"):
            out = self.bundle(ok=False, STUB_BUILT=built)
            self.assertIn(f"is built for {built}, not for arm64", out)
        self.assertTrue(self.made("target/bundle/macos/FerrisIDEA.app"))

    def test_other_targets_are_refused(self):
        out = self.bundle("--target", "x86_64-unknown-linux-gnu", ok=False)
        self.assertIn("is no macOS target", out)
        self.assertNotIn("cargo build", self.log.read_text())

    def test_no_build_looks_into_the_folder_of_the_target(self):
        self.bundle()
        self.assertIn(f"no binary at target/{INTEL}/release", self.bundle("--no-build", "--target", INTEL, ok=False))

    def test_minimum_version_of_an_older_load_command(self):
        self.assertIn("macOS 10.12 or later", self.bundle(STUB_LOAD=OLD))

    # --- the release

    def test_release_native(self):
        out = self.release()
        self.assertTrue(self.made("target/release-macos/FerrisIDEA-1.2.3-macos-arm64.dmg.sha256"))
        self.assertNotIn("NOT STARTED", out)
        log = self.log.read_text()
        self.assertIn("built target= minimum= flags=AARCH64_APPLE_DARWIN\n", log)
        self.assertIn("python3 -I scripts/mcpb/conformance.py", log)
        self.assertIn("target/release-macos/work/", log)

    def test_release_intel_beside_arm64(self):
        out = self.release("--upload", "--target", INTEL,
                           STUB_ASSETS="FerrisIDEA-1.2.3-macos-arm64.dmg FerrisIDEA-1.2.3-macos-arm64.dmg.sha256")
        self.assertIn("release v1.2.3 on DamienDrash/ferris-idea is a draft without the x86_64 DMG", out)
        self.assertIn("NOT STARTED: this Mac cannot run x86_64 programs; the version and the MCP server", out)
        log = self.log.read_text()
        self.assertIn(f"built target={INTEL} minimum=11.0 flags=X86_64_APPLE_DARWIN\n", log)
        self.assertNotIn("conformance.py", log)
        dmg = "target/release-macos/FerrisIDEA-1.2.3-macos-x86_64.dmg"
        self.assertIn(f"gh release upload v1.2.3 {dmg} {dmg}.sha256", log)

    def test_release_intel_is_started_where_it_can(self):
        out = self.release("--target", INTEL, STUB_RUNS="arm64 x86_64")
        self.assertNotIn("NOT STARTED", out)
        self.assertIn("python3 -I scripts/mcpb/conformance.py", self.log.read_text())

    def test_release_of_an_intel_toolchain(self):
        self.release(STUB_HOST=INTEL, STUB_RUNS="arm64 x86_64")
        self.assertTrue(self.made("target/release-macos/FerrisIDEA-1.2.3-macos-x86_64.dmg"))

    def test_release_refuses_a_file_that_is_there(self):
        for name in ("FerrisIDEA-1.2.3-macos-x86_64.dmg", "FerrisIDEA-1.2.3-macos-x86_64.dmg.sha256"):
            out = self.release("--check", "--upload", "--target", INTEL, STUB_ASSETS=name, ok=False)
            self.assertIn(f"already has {name}", out)
        self.release("--check", "--upload", STUB_ASSETS="FerrisIDEA-1.2.3-macos-x86_64.dmg")
        self.assertNotIn("cargo build", self.log.read_text())

    def test_release_refuses_a_wrong_architecture(self):
        out = self.release("--target", INTEL, STUB_BUILT="arm64", ok=False)
        self.assertIn("is built for arm64, not for x86_64", out)
        self.assertNotIn("notarytool submit", self.log.read_text())


def step(name):
    """The shell text of one step of the Release workflow."""
    text = WORKFLOW.read_text(encoding="utf-8")
    body = text.split(f"      - name: {name}\n", 1)[1].split("        run: |\n", 1)[1]
    return textwrap.dedent(re.match(r"(?:          .*\n|\n)+", body).group())


class Finalize(unittest.TestCase):
    """The finalize step takes the Intel DMG and its checksum together or not at all."""

    def files(self, add=(), drop=()):
        v = "1.2.3"
        names = [f"FerrisIDEA-{v}-macos-arm64.dmg", f"FerrisIDEA-{v}-macos-arm64.dmg.sha256",
                 f"ferris-idea_{v}_amd64-unsigned.deb", f"ferris-idea_{v}_arm64-unsigned.deb",
                 f"ferris-idea-mcp-{v}.mcpb", f"ferris-idea-mcp-{v}.mcpb.sha256", f"ferris-idea-{v}.intoto.jsonl",
                 f"ferris-idea-mcp-{v}.mcpb.macos-check.json"]
        for a in ("x86_64", "aarch64"):
            names += [f"ferris-idea-{v}-linux-{a}-unsigned.tar.gz", f"ferris-idea-serve-{v}-linux-{a}-unsigned.tar.gz",
                      f"ferris-idea-{v}-{a}-unsigned.AppImage", f"ferris-idea-{v}-{a}-unsigned.AppImage.zsync",
                      f"ferris-idea-{v}-linux-{a}-unsigned.sha256"]
        return (set(names) | {f"FerrisIDEA-{v}-macos-{a}" for a in add}) - {f"FerrisIDEA-{v}-macos-{a}" for a in drop}

    def expected(self, names):
        with tempfile.TemporaryDirectory() as d:
            (pathlib.Path(d) / "assets").mkdir()
            for n in names:
                (pathlib.Path(d) / "assets" / n).touch()
            r = subprocess.run(["bash", "-c", step("Exactly the expected files")], cwd=d, capture_output=True,
                               text=True, env={**os.environ, "VERSION": "1.2.3"})
            return r.returncode, r.stdout + r.stderr

    def test_none_and_both(self):
        for add in ((), ("x86_64.dmg", "x86_64.dmg.sha256")):
            self.assertEqual(self.expected(self.files(add)), (0, ""))

    def test_only_one_of_the_pair(self):
        for there, gone in (("x86_64.dmg", "x86_64.dmg.sha256"), ("x86_64.dmg.sha256", "x86_64.dmg")):
            code, out = self.expected(self.files((there,)))
            self.assertEqual((code, out.strip()), (1, f"::error::missing on the draft: FerrisIDEA-1.2.3-macos-{gone}"))

    def test_arm64_stays_required(self):
        code, out = self.expected(self.files(("x86_64.dmg", "x86_64.dmg.sha256"), ("arm64.dmg", "arm64.dmg.sha256")))
        self.assertEqual(code, 1)
        self.assertIn("missing on the draft: FerrisIDEA-1.2.3-macos-arm64.dmg", out)

    def test_the_result_of_the_check_on_a_mac_is_required(self):
        result = "ferris-idea-mcp-1.2.3.mcpb.macos-check.json"
        code, out = self.expected(self.files() - {result})
        self.assertEqual((code, out.strip()), (1, f"::error::missing on the draft: {result}"))
        self.assertIn('mac_check.py verify "$bundle.macos-check.json" "$bundle" "$VERSION"',
                      step("The MCP Bundle passed its checks on a Mac"))

    def test_no_job_of_a_release_waits_for_a_hosted_mac(self):
        self.assertNotRegex(WORKFLOW.read_text(encoding="utf-8"), r"(runner|runs-on): *macos")

    def test_a_checksum_names_its_own_dmg(self):
        for named, code in (("x86_64", 0), ("arm64", 1)):
            with tempfile.TemporaryDirectory() as d:
                assets = pathlib.Path(d) / "assets"
                assets.mkdir()
                for a in ("arm64", "x86_64"):
                    (assets / f"FerrisIDEA-1.2.3-macos-{a}.dmg").touch()
                for a, n in (("arm64", "arm64"), ("x86_64", named)):
                    (assets / f"FerrisIDEA-1.2.3-macos-{a}.dmg.sha256").write_text(f"0  FerrisIDEA-1.2.3-macos-{n}.dmg\n")
                # The sums themselves are sha256sum's work; here only whose they are.
                r = subprocess.run(["bash", "-c", "sha256sum() { :; }\n" + step("Checksum files")], cwd=d,
                                   capture_output=True, text=True)
                self.assertEqual(r.returncode, code, r.stdout + r.stderr)


if __name__ == "__main__":
    unittest.main()
