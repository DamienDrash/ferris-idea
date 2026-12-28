"""Tests of scripts/mcpb/mac_check.py: what a result must say to count, and that a skipped, red or
impossible check never becomes a green one. Uploads nothing; gh is a stand-in.
Run: python3 -I scripts/mcpb/mac_check_test.py"""
import contextlib
import io
import json
import pathlib
import platform
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build  # noqa: E402
import conformance  # noqa: E402
import mac_check  # noqa: E402

V = json.loads((mac_check.ROOT / 'server.json').read_text())['version']
MAC = f'{platform.system()} {platform.machine()}' == mac_check.SYSTEM


class MacCheck(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = pathlib.Path(tmp.name)
        with contextlib.redirect_stdout(io.StringIO()):
            build.main([V, str(self.tmp)])
        self.bundle = self.tmp / f'ferris-idea-mcp-{V}.mcpb'
        self.result = self.tmp / 'result.json'

    def quiet(self, call, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = call(*args)
        return code, out.getvalue()

    def verify(self, bundle=None, version=V, **change):
        """Verifies a green result with some of its values changed (None: taken out)."""
        said = {**mac_check.expected(self.bundle, V), **change}
        self.result.write_text(json.dumps({k: v for k, v in said.items() if v is not None}))
        return self.quiet(mac_check.verify, self.result, bundle or self.bundle, version)

    def on_a_mac(self, installed=(), machine='arm64'):
        for patch in (mock.patch.object(mac_check.platform, 'system', lambda: 'Darwin'),
                      mock.patch.object(mac_check.platform, 'machine', lambda: machine),
                      mock.patch.object(conformance, 'LAUNCHER_PLACES', installed)):
            patch.start()
            self.addCleanup(patch.stop)

    # --- verify

    def test_a_green_result_counts(self):
        self.assertEqual(self.verify()[0], 0)

    def test_a_missing_or_unreadable_result_does_not(self):
        for text in (None, '', '[]', '{'):
            if text is not None:
                self.result.write_text(text)
            code, out = self.quiet(mac_check.verify, self.result, self.bundle, V)
            self.assertEqual(code, 1)
            self.assertIn('::error::no readable result', out)

    def test_another_bundle_version_state_or_system_does_not_count(self):
        other = self.tmp / 'other.mcpb'
        other.write_bytes(self.bundle.read_bytes() + b'x')
        self.assertIn('sha256 is', self.verify(bundle=other)[1])
        self.assertIn('version is', self.verify(version='0.0.1')[1])
        sources = mac_check.expected(self.bundle, V)['sources']
        green = mac_check.expected(self.bundle, V)['checks']
        for change in ({'sha256': '0' * 64}, {'version': '0.0.1'}, {'system': 'Linux x86_64'}, {'format': 2},
                       {'sources': {**sources, 'server.json': '0' * 64}}, {'sources': None}, {'checks': None},
                       {'checks': {}}, {'checks': {**green, 'launcher tests': 'failed'}}):
            code, out = self.verify(**change)
            self.assertEqual(code, 1, change)
            self.assertIn(f'does not count for this release: {next(iter(change))} is', out)

    # --- run

    def test_a_failed_or_skipped_check_is_red(self):
        self.on_a_mac()
        for output, code in (('OK', 1), ('OK (skipped=1)', 0), ('skip  without Ferris IDEA: here', 0)):
            done = mock.Mock(returncode=code, stdout=output, stderr='')
            with mock.patch.object(mac_check.subprocess, 'run', return_value=done):
                self.assertEqual(self.quiet(mac_check.run, self.bundle, V, self.result)[0], 1, output)
            self.assertEqual(self.quiet(mac_check.verify, self.result, self.bundle, V)[0], 1, output)

    def test_no_result_beside_an_installed_ide_or_on_another_system(self):
        for case in ({'installed': ('/bin/sh',)}, {'machine': 'x86_64'}):
            self.on_a_mac(**case)
            with self.assertRaises(SystemExit):
                mac_check.run(self.bundle, V, self.result)
            self.assertFalse(self.result.exists())

    @unittest.skipUnless(MAC and not any(pathlib.Path(p).exists() for p in conformance.LAUNCHER_PLACES),
                         'needs a Mac with Apple silicon and without Ferris IDEA')
    def test_the_real_checks_give_a_result_that_counts(self):
        code, out = self.quiet(mac_check.run, self.bundle, V, self.result)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.quiet(mac_check.verify, self.result, self.bundle, V)[0], 0)

    # --- draft

    def test_the_draft_gets_the_result_also_a_red_one(self):
        for code in (0, 1):
            calls = []

            def gh(*args):
                calls.append(args)
                return 'true'
            with mock.patch.object(mac_check, 'gh', gh), mock.patch.object(mac_check, 'run', return_value=code):
                self.assertEqual(self.quiet(mac_check.draft, f'v{V}')[0], code)
            self.assertEqual([c[0] for c in calls], ['view', 'download', 'upload'])
            self.assertTrue(calls[2][2].endswith(f'/ferris-idea-mcp-{V}.mcpb.macos-check.json'))

    def test_a_published_release_is_refused(self):
        with mock.patch.object(mac_check, 'gh', return_value='false') as gh, self.assertRaises(SystemExit):
            mac_check.draft(f'v{V}')
        gh.assert_called_once()


if __name__ == '__main__':
    unittest.main()
