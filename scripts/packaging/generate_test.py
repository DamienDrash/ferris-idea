"""Tests of scripts/packaging/generate.py without network. Run: python3 -I scripts/packaging/generate_test.py"""
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import generate as g  # noqa: E402


def h(n):
    return f"{n:064x}"


def release(names, sums_file=None, extra=None, draft=False):
    """A fake GitHub release object and its asset reader. `sums_file` is SHA256SUMS' text;
    `extra` maps further asset names to their text (for .sha256 files)."""
    texts = dict(extra or {})
    if sums_file is not None:
        texts["SHA256SUMS"] = sums_file
    assets = [{"name": n, "id": i} for i, n in enumerate(sorted(set(names) | set(texts)))]
    rel = {"draft": draft, "published_at": "2026-12-01T09:00:00Z", "assets": assets}
    return rel, (lambda a: texts[a["name"]])


def sums(**files):
    return "".join(f"{v}  {k}\n" for k, v in files.items())


V = "1.5.0"
LIN_X = f"ferris-idea-{V}-linux-x86_64-unsigned.tar.gz"
LIN_A = f"ferris-idea-{V}-linux-aarch64-unsigned.tar.gz"
DMG = f"FerrisIDEA-{V}-macos-arm64.dmg"


def typical():
    """The release planned for v1.5.0: Linux from the workflow, the macOS DMG uploaded by hand."""
    names = [LIN_X, LIN_A, DMG]
    rel, read = release(names, sums_file=sums(**{LIN_X: h(1), LIN_A: h(2)}),
                        extra={f"{DMG}.sha256": f"{h(3)}  {DMG}\n"})
    return g.Release.read(f"v{V}", rel, read)


class ReadRelease(unittest.TestCase):
    def test_joins_sha256sums_and_sha256_files(self):
        r = typical()
        self.assertEqual(r.sha(LIN_X), h(1))
        self.assertEqual(r.sha(DMG), h(3))
        self.assertEqual((r.version, r.date), (V, "2026-12-01"))

    def test_star_and_upper_case_hashes(self):
        rel, read = release([LIN_X], sums_file=f"{h(10).upper()} *{LIN_X}\n")
        self.assertEqual(g.Release.read(f"v{V}", rel, read).sha(LIN_X), h(10))

    def test_conflicting_checksums_stop(self):
        rel, read = release([LIN_X], sums_file=sums(**{LIN_X: h(1)}),
                            extra={f"{LIN_X}.sha256": f"{h(9)}  {LIN_X}\n"})
        with self.assertRaisesRegex(g.Stop, "two different checksums"):
            g.Release.read(f"v{V}", rel, read)

    def test_draft_stops(self):
        rel, read = release([LIN_X], sums_file=sums(**{LIN_X: h(1)}), draft=True)
        with self.assertRaisesRegex(g.Stop, "draft"):
            g.Release.read(f"v{V}", rel, read)

    def test_bad_tag_and_bad_line_stop(self):
        rel, read = release([LIN_X], sums_file=sums(**{LIN_X: h(1)}))
        with self.assertRaisesRegex(g.Stop, "unexpected tag"):
            g.Release.read("1.5.0", rel, read)
        rel, read = release([LIN_X], sums_file="not a checksum\n")
        with self.assertRaisesRegex(g.Stop, "not a checksum line"):
            g.Release.read(f"v{V}", rel, read)

    def test_file_without_checksum_stops_when_used(self):
        rel, read = release([LIN_X, DMG], sums_file=sums(**{LIN_X: h(1)}))
        with self.assertRaisesRegex(g.Stop, DMG):
            g.generate(g.Release.read(f"v{V}", rel, read))


class Typical(unittest.TestCase):
    """macOS arm64 DMG and unsigned Linux archives, no Windows: what exists today."""

    def setUp(self):
        self.files, self.notes = g.generate(typical())

    def test_channels(self):
        self.assertEqual(sorted(self.files), sorted([
            "homebrew/Casks/ferris-idea.rb", "aur/PKGBUILD", "aur/.SRCINFO",
            f"flatpak/{g.FLATPAK_ID}.json", f"flatpak/{g.FLATPAK_ID}.desktop", f"flatpak/{g.FLATPAK_ID}.metainfo.xml"]))
        joined = "\n".join(self.notes)
        for skipped in ("Homebrew formula skipped", "Scoop and Chocolatey skipped", "winget skipped",
                        "-unsigned build"):
            self.assertIn(skipped, joined)
        self.assertNotIn("warning", joined)

    def test_cask(self):
        c = self.files["homebrew/Casks/ferris-idea.rb"]
        self.assertIn(f'version "{V}"', c)
        self.assertIn(f'sha256 "{h(3)}"', c)
        self.assertIn('url "https://github.com/DamienDrash/ferris-idea/releases/download/'
                      'v#{version}/FerrisIDEA-#{version}-macos-arm64.dmg"', c)
        self.assertIn("depends_on arch: :arm64", c)
        # Homebrew style: macOS only, and depends_on sorted by key (arch before macos).
        self.assertIn("  depends_on arch: :arm64\n  depends_on :macos\n", c)
        self.assertIn('app "FerrisIDEA.app"', c)
        self.assertIn('binary "#{appdir}/FerrisIDEA.app/Contents/MacOS/ferris-idea"', c)

    def test_pkgbuild_and_srcinfo(self):
        p, s = self.files["aur/PKGBUILD"], self.files["aur/.SRCINFO"]
        self.assertIn(f"pkgver={V}\n", p)
        self.assertIn("arch=('x86_64' 'aarch64')", p)
        self.assertIn('source_x86_64=("ferris-idea-${pkgver}-linux-x86_64-unsigned.tar.gz::'
                      '$url/releases/download/v$pkgver/ferris-idea-${pkgver}-linux-x86_64-unsigned.tar.gz")', p)
        self.assertIn(f"sha256sums_aarch64=('{h(2)}')", p)
        self.assertTrue(s.startswith("pkgbase = ferris-idea-bin\n\tpkgdesc = "))
        self.assertTrue(s.endswith("\n\npkgname = ferris-idea-bin\n"))
        self.assertIn(f"\tsource_x86_64 = {LIN_X}::https://github.com/DamienDrash/ferris-idea/"
                      f"releases/download/v{V}/{LIN_X}\n\tsha256sums_x86_64 = {h(1)}\n", s)
        lines = s.splitlines()
        self.assertLess(lines.index("\tarch = aarch64"), lines.index(f"\tlicense = {g.LICENSE}"))
        self.assertLess(lines.index("\toptions = !debug"), lines.index(f"\tsource_x86_64 = {LIN_X}::"
                                                                         + typical().url(LIN_X)))

    def test_flatpak(self):
        m = json.loads(self.files[f"flatpak/{g.FLATPAK_ID}.json"])
        self.assertEqual(m["id"], g.FLATPAK_ID)
        self.assertNotIn("--talk-name=org.freedesktop.Flatpak", m["finish-args"])
        self.assertNotIn("--filesystem=host", m["finish-args"])
        src = m["modules"][0]["sources"]
        self.assertEqual([s.get("only-arches") for s in src[:2]], [["x86_64"], ["aarch64"]])
        self.assertEqual(src[0]["sha256"], h(1))
        d = self.files[f"flatpak/{g.FLATPAK_ID}.desktop"]
        self.assertIn(f"\nIcon={g.FLATPAK_ID}\n", d)
        meta = self.files[f"flatpak/{g.FLATPAK_ID}.metainfo.xml"]
        self.assertIn(f'<release version="{V}" date="2026-12-01"/>', meta)
        self.assertIn(f"<launchable type=\"desktop-id\">{g.FLATPAK_ID}.desktop</launchable>", meta)
        # Flathub's ID, not the one of the macOS bundle and the other Linux packages.
        self.assertIn(f"<id>{g.FLATPAK_ID}</id>", meta)
        self.assertNotIn(g.APP_ID, meta)
        self.assertNotIn(g.APP_ID, self.files[f"flatpak/{g.FLATPAK_ID}.json"])
        self.assertNotIn("@", meta.split("<releases>")[1])


class Everything(unittest.TestCase):
    """A later release: universal DMG, signed Linux archives, Windows ZIP and MSI on both arches."""

    def setUp(self):
        names = {f"FerrisIDEA-{V}-macos-universal.dmg": 1, f"FerrisIDEA-{V}-macos-arm64.dmg": 2,
                 f"ferris-idea-{V}-linux-x86_64.tar.gz": 3, f"ferris-idea-{V}-linux-x86_64-unsigned.tar.gz": 4,
                 f"ferris-idea-{V}-windows-x86_64.zip": 5, f"ferris-idea-{V}-windows-aarch64.zip": 6,
                 f"ferris-idea-{V}-windows-x86_64.msi": 7}
        rel, read = release(list(names), sums_file=sums(**{n: h(i) for n, i in names.items()}))
        self.files, self.notes = g.generate(g.Release.read(f"v{V}", rel, read))

    def test_universal_dmg_alone(self):
        c = self.files["homebrew/Casks/ferris-idea.rb"]
        self.assertIn(f'sha256 "{h(1)}"', c)
        self.assertNotIn("depends_on arch", c)
        self.assertIn("  depends_on :macos\n", c)
        self.assertIn("macos-universal.dmg", c)

    def test_signed_archive_before_unsigned(self):
        self.assertIn(f"sha256sums_x86_64=('{h(3)}')", self.files["aur/PKGBUILD"])
        self.assertIn("arch=('x86_64')", self.files["aur/PKGBUILD"])

    def test_scoop(self):
        s = json.loads(self.files["scoop/ferris-idea.json"])
        self.assertEqual(s["version"], V)
        self.assertEqual(s["architecture"]["64bit"]["hash"], h(5))
        self.assertEqual(s["architecture"]["arm64"]["extract_dir"], f"ferris-idea-{V}-windows-aarch64")
        self.assertEqual(s["autoupdate"]["architecture"]["64bit"]["url"],
                         "https://github.com/DamienDrash/ferris-idea/releases/download/v$version/"
                         "ferris-idea-$version-windows-x86_64.zip")
        self.assertEqual(s["autoupdate"]["hash"], {"url": "$baseurl/SHA256SUMS"})

    def test_chocolatey(self):
        n, ps = self.files["chocolatey/ferris-idea.nuspec"], self.files["chocolatey/tools/chocolateyinstall.ps1"]
        self.assertIn(f"<version>{V}</version>", n)
        self.assertIn(f"checksum64     = '{h(5)}'", ps)
        self.assertIn("Install-ChocolateyZipPackage", ps)

    def test_winget_prefers_msi(self):
        d = f"winget/{V}/{g.WINGET_ID}"
        self.assertEqual(sorted(k for k in self.files if k.startswith("winget/")), sorted(
            [f"{d}.yaml", f"{d}.installer.yaml", f"{d}.locale.en-US.yaml", f"{d}.locale.de-DE.yaml"]))
        inst = self.files[f"{d}.installer.yaml"]
        self.assertIn("InstallerType: wix\nScope: user\n", inst)
        self.assertIn(f"InstallerSha256: {h(7).upper()}", inst)
        self.assertNotIn("arm64", inst)  # no MSI for arm64
        self.assertIn("PackageLocale: de-DE", self.files[f"{d}.locale.de-DE.yaml"])


class WingetZip(unittest.TestCase):
    def test_portable_zip_without_msi(self):
        name = f"ferris-idea-{V}-windows-x86_64-unsigned.zip"
        rel, read = release([name], sums_file=sums(**{name: h(8)}))
        files, _ = g.generate(g.Release.read(f"v{V}", rel, read))
        inst = files[f"winget/{V}/{g.WINGET_ID}.installer.yaml"]
        self.assertIn("InstallerType: zip\nNestedInstallerType: portable\n", inst)
        self.assertIn(f"RelativeFilePath: ferris-idea-{V}-windows-x86_64\\ferris-idea.exe", inst)
        self.assertIn("PortableCommandAlias: ferris-idea", inst)


class TwoDmgs(unittest.TestCase):
    def test_arch_stanza(self):
        a, x = f"FerrisIDEA-{V}-macos-arm64.dmg", f"FerrisIDEA-{V}-macos-x86_64.dmg"
        rel, read = release([a, x], sums_file=sums(**{a: h(1), x: h(2)}))
        files, _ = g.generate(g.Release.read(f"v{V}", rel, read))
        c = files["homebrew/Casks/ferris-idea.rb"]
        self.assertIn('arch arm: "arm64", intel: "x86_64"', c)
        self.assertIn(f'sha256 arm:   "{h(1)}",\n         intel: "{h(2)}"', c)
        self.assertIn("macos-#{arch}.dmg", c)
        self.assertNotIn("depends_on arch", c)
        self.assertIn("  depends_on :macos\n", c)


class Write(unittest.TestCase):
    def test_removes_channels_the_release_lacks(self):
        with tempfile.TemporaryDirectory() as d:
            out = pathlib.Path(d)
            (out / "scoop").mkdir()
            (out / "scoop/ferris-idea.json").write_text("{}")
            (out / "winget/1.4.0").mkdir(parents=True)
            (out / "winget/1.4.0/x.yaml").write_text("old")
            files, _ = g.generate(typical())
            g.write(files, out)
            self.assertFalse((out / "scoop/ferris-idea.json").exists())
            self.assertTrue((out / "winget/1.4.0/x.yaml").exists())  # winget keeps one folder per version
            self.assertTrue((out / "aur/.SRCINFO").exists())


if __name__ == "__main__":
    unittest.main(verbosity=1)
