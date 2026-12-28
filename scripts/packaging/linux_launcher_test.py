#!/usr/bin/env python3
"""Self test of check-linux-launcher.sh (SPEC-0347 AK-11, SPEC-0354 AK-11), with stub programs.

    python3 -I scripts/packaging/linux_launcher_test.py

The Debian cases need dpkg-deb and are skipped without it.
"""

import pathlib
import shutil
import subprocess
import tarfile
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
CHECK = HERE / "check-linux-launcher.sh"
NAME = "ferris-idea-sandbox-launch"
PROFILE = (HERE.parents[1] / "packaging/linux/apparmor" / NAME).read_text()
STUB = "#!/bin/sh\necho 'user_namespaces=0 landlock_abi=8 seccomp=1'\n"
CONTROL = "Package: ferris-idea\nVersion: 1.2.3\nArchitecture: all\nMaintainer: x\nDescription: x\n"


class Launcher(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = pathlib.Path(folder.name)

    def write(self, path, text, mode=0o644):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(mode)

    def tree(self, top, launcher=STUB, mode=0o755, program="ferris-idea"):
        self.write(top / "bin" / program, STUB, 0o755)
        if launcher is not None:
            self.write(top / "bin" / NAME, launcher, mode)

    def archive(self, **case):
        self.tree(self.dir / "tree", **case)
        package = self.dir / "ferris-idea-1.2.3-linux-x86_64.tar.gz"
        with tarfile.open(package, "w:gz") as tar:
            tar.add(self.dir / "tree", "ferris-idea-1.2.3-linux-x86_64")
        return package

    def appimage(self, **case):
        """A script that does what the AppImage runtime does for `--appimage-extract`."""
        self.tree(self.dir / "usr", **case)
        package = self.dir / "ferris-idea-1.2.3-x86_64.AppImage"
        self.write(package, f"#!/bin/sh\nmkdir squashfs-root && cp -R '{self.dir}/usr' squashfs-root/\n", 0o755)
        return package

    def deb(self, profile=PROFILE, conffiles=f"/etc/apparmor.d/{NAME}\n", extra=None, **case):
        if not shutil.which("dpkg-deb"):
            self.skipTest("dpkg-deb not found")
        top = self.dir / "deb"
        self.tree(top / "usr", **case)
        self.write(top / "DEBIAN/control", CONTROL)
        if profile is not None:
            self.write(top / "etc/apparmor.d" / NAME, profile)
        if conffiles:
            self.write(top / "DEBIAN/conffiles", conffiles)
        if extra:
            self.write(top / extra, "x\n")
        package = self.dir / "ferris-idea_1.2.3_all.deb"
        subprocess.run(["dpkg-deb", "--root-owner-group", "--build", top, package], check=True, capture_output=True)
        return package

    def check(self, package):
        return subprocess.run(["sh", str(CHECK), str(package)], capture_output=True, text=True)

    def passes(self, package):
        run = self.check(package)
        self.assertEqual(run.returncode, 0, run.stderr)

    def refused(self, part, package):
        run = self.check(package)
        self.assertNotEqual(run.returncode, 0, run.stdout)
        self.assertIn(part, run.stderr)

    def test_archives_with_the_launcher_pass(self):
        self.passes(self.archive())

    def test_the_server_archive_needs_it_too(self):
        self.refused("is missing", self.archive(program="ferris-idea-serve", launcher=None))

    def test_an_archive_without_it(self):
        self.refused("is missing", self.archive(launcher=None))

    def test_one_that_is_not_executable_or_answers_wrongly(self):
        self.refused("not executable", self.archive(mode=0o644))
        self.refused("says 'hello'", self.archive(launcher="#!/bin/sh\necho hello\n"))
        self.refused("does not start", self.archive(launcher="#!/bin/sh\nexit 125\n"))

    def test_appimage_with_it(self):
        self.passes(self.appimage())

    def test_appimage_without_it(self):
        self.refused("is missing", self.appimage(launcher=None))

    def test_deb_with_launcher_and_profile(self):
        self.passes(self.deb())

    def test_deb_without_launcher(self):
        self.refused("is missing", self.deb(launcher=None))

    def test_deb_without_profile(self):
        self.refused("apparmor.d", self.deb(profile=None, conffiles=None))

    def test_deb_with_a_wider_profile(self):
        self.refused("exactly", self.deb(profile=PROFILE.replace(f"/usr/bin/{NAME}", "/usr/bin/*")))

    def test_the_profile_loads_under_apparmor_3(self):
        """AppArmor 3 has no ABI 4.0 and no `userns` rule; its service fails over a file with either."""
        rules = [line.strip() for line in PROFILE.splitlines() if not line.startswith("#")]
        self.assertIn("abi <abi/3.0>,", rules)
        self.assertNotIn("userns,", rules)

    def test_deb_with_a_profile_only_apparmor_4_reads(self):
        four = PROFILE.replace("abi <abi/3.0>,", "abi <abi/4.0>,")
        self.refused("exactly", self.deb(profile=four))

    def test_deb_that_changes_more_of_the_system(self):
        self.refused("more than", self.deb(extra="etc/sysctl.d/90-userns.conf"))

    def test_deb_whose_profile_is_no_conffile(self):
        self.refused("conffile", self.deb(conffiles=None))


if __name__ == "__main__":
    unittest.main()
