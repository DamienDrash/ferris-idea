"""Tests of the MCP Bundle's launcher packaging/mcpb/ferris-idea-mcp and of scripts/mcpb/build.py.
Run: python3 -I scripts/mcpb/launcher_test.py

The launcher runs under /bin/sh, and under dash and BusyBox when they are on this machine: the
awk and sh of macOS, Debian and Alpine differ."""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import conformance  # noqa: E402

ROOT = HERE.parents[1]
LAUNCHER = ROOT / 'packaging/mcpb/ferris-idea-mcp'
INIT = {'jsonrpc': '2.0', 'id': 1, 'method': 'initialize',
        'params': {'protocolVersion': '2025-11-25', 'capabilities': {}, 'clientInfo': {'name': 't', 'version': '1'}}}


def shells():
    found = [['/bin/sh']]
    if shutil.which('dash'):
        found.append([shutil.which('dash')])
    if shutil.which('busybox'):
        found.append([shutil.which('busybox'), 'sh'])
    return found


def installed():
    return [p for p in conformance.LAUNCHER_PLACES if os.access(p, os.X_OK)]


class Launcher(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = pathlib.Path(tmp.name)
        self.home = self.tmp / 'home'
        self.project = self.tmp / 'project'
        self.home.mkdir()
        self.project.mkdir()
        self.env = {'HOME': str(self.home), 'PATH': '/usr/bin:/bin'}

    def converse(self, lines, shell=('/bin/sh',), folder=None, env=None):
        """Sends the lines as they are, closes stdin, returns (exit code, answers, stderr)."""
        folder = str(self.project if folder is None else folder)
        run = subprocess.run([*shell, str(LAUNCHER), folder], input='\n'.join(lines) + '\n', text=True,
                             capture_output=True, env={**self.env, **(env or {})}, timeout=60)
        answers = [json.loads(line) for line in run.stdout.splitlines()]
        return run.returncode, answers, run.stderr

    def without_ide(self):
        if installed():
            self.skipTest(f'this machine has Ferris IDEA at {installed()[0]}')

    def test_without_the_ide_the_handshake_succeeds_in_every_shell(self):
        self.without_ide()
        for shell in shells():
            with self.subTest(shell=shell):
                code, answers, err = self.converse([json.dumps(INIT),
                                                    '{"jsonrpc":"2.0","method":"notifications/initialized"}',
                                                    '{"jsonrpc":"2.0","id":2,"method":"tools/list"}',
                                                    '{"jsonrpc":"2.0","id":3,"method":"tools/call",'
                                                    '"params":{"name":"list_files","arguments":{}}}'], shell)
                self.assertEqual(code, 0)
                self.assertEqual([a['id'] for a in answers], [1, 2, 3])
                result = answers[0]['result']
                self.assertEqual(result['protocolVersion'], '2025-11-25')
                self.assertEqual(result['serverInfo']['name'], 'ferris-idea')
                self.assertIn('not installed', result['instructions'])
                self.assertEqual(answers[1]['result'], {'tools': []})
                self.assertEqual(answers[2]['error']['code'], -32602)
                self.assertEqual(answers[2]['error']['data'], {'reason': 'not_installed'})
                self.assertIn('brew install --cask damiendrash/tap/ferris-idea', answers[2]['error']['message'])
                self.assertIn('Ferris IDEA is not installed', err)

    def test_the_top_level_id_and_method_count_and_odd_lines_get_json_rpc_errors(self):
        self.without_ide()
        for shell in shells():
            with self.subTest(shell=shell):
                code, answers, _ = self.converse([
                    '',
                    '   ',
                    '{"params":{"id":99,"method":"tools/list","x":[{"id":7}]},"jsonrpc":"2.0","method":"ping","id":"a\\"b}"}',
                    '{"jsonrpc":"2.0","id":0,"method":"resources/list"}',
                    '{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}',
                    '{"jsonrpc":"2.0","id":5,"result":{}}',
                    'not json',
                    '[{"jsonrpc":"2.0","id":6,"method":"ping"}]',
                    '{"jsonrpc":"2.0","id":7,"method":"ping"',
                    '{"jsonrpc":"2.0","id":-12345678901234567890,"method":"initialize","params":'
                    '{"protocolVersion":"2099-01-01","clientInfo":{"name":"\\u00e9\\\\"}}}',
                    '{"jsonrpc":"2.0","id":8,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}',
                ], shell)
                self.assertEqual(code, 0)
                self.assertEqual(answers[0], {'jsonrpc': '2.0', 'id': 'a"b}', 'result': {}})
                self.assertEqual(answers[1]['id'], 0)
                self.assertEqual(answers[1]['error']['code'], -32601)
                self.assertEqual([a['error']['code'] for a in answers[2:5]], [-32700] * 3)
                self.assertEqual([a['id'] for a in answers[2:5]], [None] * 3)
                self.assertEqual(answers[5]['id'], -12345678901234567890)
                self.assertEqual(answers[5]['result']['protocolVersion'], '2025-11-25')
                self.assertEqual(answers[6]['result']['protocolVersion'], '2025-06-18')
                self.assertEqual(len(answers), 7)

    def test_a_missing_project_folder_is_named_even_with_the_ide(self):
        program = self.tmp / 'ferris-idea'
        program.write_text('#!/bin/sh\necho "started $*" >&2\nexit 3\n')
        program.chmod(0o755)
        odd = self.tmp / 'no "such\\ folder'
        code, answers, err = self.converse([json.dumps(INIT),
                                            '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"x"}}'],
                                           folder=odd, env={'FERRIS_IDEA_PROGRAM': str(program)})
        self.assertEqual(code, 0)
        self.assertNotIn('started', err)
        self.assertEqual(answers[1]['error']['data'], {'reason': 'no_project_folder'})
        self.assertIn(str(odd), answers[1]['error']['message'])
        self.assertIn(str(odd), answers[0]['result']['instructions'])

    def test_an_installed_ide_is_started_with_mcp_and_the_folder(self):
        program = self.tmp / 'ferris-idea'
        program.write_text('#!/bin/sh\necho "started $*" >&2\nexit 3\n')
        program.chmod(0o755)
        code, answers, err = self.converse([json.dumps(INIT)], env={'FERRIS_IDEA_PROGRAM': str(program)})
        self.assertEqual((code, answers), (3, []))
        self.assertIn(f'started mcp {self.project}', err)

    def test_a_wrong_number_of_arguments_is_a_usage_error(self):
        run = subprocess.run(['/bin/sh', str(LAUNCHER)], capture_output=True, text=True, env=self.env, timeout=30)
        self.assertEqual(run.returncode, 64)
        self.assertEqual(run.stdout, '')


class Bundle(unittest.TestCase):
    def test_the_built_bundle_passes_the_conformance_checks_without_the_ide(self):
        with tempfile.TemporaryDirectory() as out:
            build = subprocess.run([sys.executable, '-I', str(HERE / 'build.py'), '9.8.7', out],
                                   capture_output=True, text=True, check=True)
            bundle = pathlib.Path(out) / 'ferris-idea-mcp-9.8.7.mcpb'
            self.assertIn(bundle.name, build.stdout)
            with zipfile.ZipFile(bundle) as z:
                manifest = json.loads(z.read('manifest.json'))
                self.assertEqual(z.read('server/ferris-idea-mcp'), LAUNCHER.read_bytes())
            self.assertEqual(manifest['version'], '9.8.7')
            self.assertEqual(manifest['server']['mcp_config']['command'], '/bin/sh')
            self.assertEqual(conformance.check_bundle(bundle), 0)


if __name__ == '__main__':
    unittest.main(verbosity=1)
