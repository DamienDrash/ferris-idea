#!/usr/bin/env python3
"""Self test of check-serve-archive.sh (SPEC-0354 AK-10), with a stub server.

    python3 -I scripts/packaging/serve_archive_test.py
"""

import io
import pathlib
import subprocess
import tarfile
import tempfile
import unittest

CHECK = pathlib.Path(__file__).resolve().parent / "check-serve-archive.sh"
TOP = "ferris-idea-serve-1.2.3-linux-x86_64"
STUB = """#!/bin/sh
case "$1" in
  --version) echo "ferris-idea 1.2.3 (Experimental)" ;;
  selfhost) echo "error: no project to serve: add a project folder" >&2; exit 2 ;;
esac
"""
FILES = {
    "bin/ferris-idea-serve": STUB,
    "bin/ferris-idea-sandbox-launch": STUB,
    "README.md": "readme",
    "selfhost.toml": 'data_dir = "/var/lib/ferris-idea"',
    "LICENSE.md": "licence",
    "NOTICE": "notice",
    "THIRD-PARTY-NOTICES.md": "notices",
    "LICENSES/Apache-2.0.txt": "apache",
}


class ServeArchive(unittest.TestCase):
    def check(self, files=None, mode=0o755, version="1.2.3"):
        files = FILES if files is None else files
        with tempfile.TemporaryDirectory() as folder:
            archive = pathlib.Path(folder) / f"{TOP}-unsigned.tar.gz"
            with tarfile.open(archive, "w:gz") as tar:
                for name, text in files.items():
                    data = text.encode()
                    info = tarfile.TarInfo(f"{TOP}/{name}")
                    info.size = len(data)
                    info.mode = mode if name.startswith("bin/") else 0o644
                    tar.addfile(info, io.BytesIO(data))
            return subprocess.run(["sh", str(CHECK), str(archive), version], capture_output=True, text=True)

    def refused(self, part, **case):
        run = self.check(**case)
        self.assertNotEqual(run.returncode, 0, run.stdout)
        self.assertIn(part, run.stderr)

    def test_a_well_formed_archive_passes(self):
        run = self.check()
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_missing_and_extra_files(self):
        self.refused("the files are", files={k: v for k, v in FILES.items() if k != "selfhost.toml"})
        self.refused("the files are", files={**FILES, "bin/ferris-idea": STUB})
        self.refused("LICENSES/", files={k: v for k, v in FILES.items() if not k.startswith("LICENSES/")})

    def test_not_executable(self):
        self.refused("not executable", mode=0o644)

    def test_another_version(self):
        self.refused("expected 'ferris-idea 9.9.9'", version="9.9.9")

    def test_a_server_that_does_not_refuse_the_empty_data_folder(self):
        stub = STUB.replace("exit 2", "exit 0")
        self.refused("expected the refusal", files={**FILES, "bin/ferris-idea-serve": stub})


if __name__ == "__main__":
    unittest.main()
