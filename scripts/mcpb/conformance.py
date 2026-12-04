"""Starts the MCP server of a Ferris IDEA release the way an MCP client or a registry monitor does,
and checks what it answers. Python standard library only; with the `jsonschema` package installed,
tool input schemas and server.json are also checked against JSON Schema.

    python3 -I scripts/mcpb/conformance.py bundle <file.mcpb> [--program <ferris-idea>]
        A fresh copy of the bundle in an empty folder, an empty HOME, PATH=/usr/bin:/bin and no
        other variable, started by its manifest's server.mcp_config as a client starts it:
        - without a Ferris IDEA: the handshake succeeds, no tools, tools/call names the reason
          (not_installed); skipped when this machine has Ferris IDEA in a place the launcher looks;
        - with --program and an empty project folder: the IDE's own server, its tools and their
          input schemas, a tool call, an unknown tool;
        - with --program and a project folder that does not exist: the reason no_project_folder.
        Each start: initialize with the protocol versions 2025-11-25 and 2025-06-18, the
        notification initialized, tools/list, tools/call, ping, an unknown method; standard output
        only JSON-RPC; exit code 0 after standard input closes, and after SIGTERM.
    python3 -I scripts/mcpb/conformance.py server -- <command> [<arg> ...]
        The same checks for any stdio server command (for example `ferris-idea mcp <folder>`).
    python3 -I scripts/mcpb/conformance.py release <server.json> <file.mcpb> <version>
            [--schema <server.schema.json>] [--require-jsonschema]
        server.json, the bundle and the release agree: the version everywhere, the bundle URL of
        the tag, the SHA-256 of the file, the platforms the manifest names; server.json against
        the MCP Registry's schema.

Exit code 0 when every check passed, 1 otherwise; each failed check is printed with its reason.
"""
import hashlib
import json
import os
import pathlib
import re
import select
import signal
import subprocess
import sys
import tempfile
import time
import zipfile

PROTOCOLS = ('2025-11-25', '2025-06-18')
TIMEOUT = 20.0
TOOL_NAME = re.compile(r'^[A-Za-z0-9_.-]{1,128}$')
LAUNCHER_PLACES = ('/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea', '/opt/homebrew/bin/ferris-idea',
                   '/usr/local/bin/ferris-idea', '/usr/bin/ferris-idea')
PLATFORMS = {'darwin', 'linux'}

try:
    import jsonschema
except ImportError:
    jsonschema = None


class Failed(Exception):
    pass


class Session:
    """One server process, spoken to over stdin and stdout, newline-delimited JSON-RPC."""

    def __init__(self, cmd, env=None, cwd=None):
        self.proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                     env=env, cwd=cwd)
        self.buffer = b''
        self.next_id = 0

    def send(self, message):
        try:
            self.proc.stdin.write((json.dumps(message) + '\n').encode())
            self.proc.stdin.flush()
        except BrokenPipeError:
            raise Failed(f'the server closed its input; stderr: {self.stderr_tail()}') from None

    def read_line(self, deadline):
        while b'\n' not in self.buffer:
            left = deadline - time.monotonic()
            if left <= 0:
                raise Failed('no answer within the time limit')
            ready, _, _ = select.select([self.proc.stdout], [], [], left)
            if not ready:
                continue
            chunk = os.read(self.proc.stdout.fileno(), 65536)
            if not chunk:
                code = self.proc.wait(5)
                raise Failed(f'the server exited with code {code} before it answered; stderr: {self.stderr_tail()}')
            self.buffer += chunk
        line, _, self.buffer = self.buffer.partition(b'\n')
        return line

    def message(self, deadline):
        """The next message; anything on stdout that is not a JSON-RPC 2.0 message fails."""
        line = self.read_line(deadline)
        try:
            message = json.loads(line)
        except ValueError:
            raise Failed(f'standard output holds a line that is not JSON: {line[:200]!r}') from None
        if not isinstance(message, dict) or message.get('jsonrpc') != '2.0':
            raise Failed(f'standard output holds a message that is not JSON-RPC 2.0: {line[:200]!r}')
        return message

    def request(self, method, params=None):
        self.next_id += 1
        rid = self.next_id
        message = {'jsonrpc': '2.0', 'id': rid, 'method': method}
        if params is not None:
            message['params'] = params
        self.send(message)
        deadline = time.monotonic() + TIMEOUT
        while True:
            answer = self.message(deadline)
            if 'method' in answer and 'id' not in answer:
                continue  # a notification of the server, such as a log message
            if 'method' in answer:
                # A request of the server (roots/list, sampling): this client offers none of them.
                self.send({'jsonrpc': '2.0', 'id': answer['id'], 'error': {'code': -32601, 'message': 'not offered'}})
                continue
            if answer.get('id') != rid:
                raise Failed(f'{method}: an answer with id {answer.get("id")!r}, asked with {rid}')
            if ('result' in answer) == ('error' in answer):
                raise Failed(f'{method}: the answer needs exactly one of result and error: {answer}')
            if 'error' in answer:
                error = answer['error']
                if not isinstance(error, dict) or not isinstance(error.get('code'), int) \
                        or not isinstance(error.get('message'), str):
                    raise Failed(f'{method}: a malformed error: {error}')
            return answer

    def notify(self, method):
        self.send({'jsonrpc': '2.0', 'method': method})

    def close(self, how='eof'):
        """Ends the session by closing stdin (eof) or with SIGTERM; returns the exit code."""
        if how == 'eof':
            try:
                self.proc.stdin.close()
            except BrokenPipeError:
                pass
        else:
            self.proc.send_signal(signal.SIGTERM)
        try:
            code = self.proc.wait(TIMEOUT)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
            raise Failed(f'the server did not exit within {TIMEOUT:.0f} s after {how}') from None
        rest = self.buffer + self.proc.stdout.read()
        for line in rest.splitlines():
            if line.strip():
                try:
                    json.loads(line)
                except ValueError:
                    raise Failed(f'standard output holds a line that is not JSON at exit: {line[:200]!r}') from None
        return code

    def stderr_tail(self):
        if self.proc.poll() is None:
            return '(still running)'
        return self.proc.stderr.read().decode(errors='replace')[-600:].strip()

    def kill(self):
        if self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait()
        for stream in (self.proc.stdin, self.proc.stdout, self.proc.stderr):
            try:
                stream.close()
            except OSError:
                pass


def check_tool(tool):
    """The fields of one tool of tools/list, and its input schema as JSON Schema."""
    name = tool.get('name')
    if not isinstance(name, str) or not TOOL_NAME.match(name):
        raise Failed(f'a tool name that MCP does not allow: {name!r}')
    if not isinstance(tool.get('description', ''), str):
        raise Failed(f'{name}: the description is not a text')
    schema = tool.get('inputSchema')
    if not isinstance(schema, dict) or schema.get('type') != 'object':
        raise Failed(f'{name}: inputSchema is not a JSON Schema of type object')
    if not isinstance(schema.get('properties', {}), dict):
        raise Failed(f'{name}: inputSchema.properties is not an object')
    required = schema.get('required', [])
    if not isinstance(required, list) or not all(isinstance(r, str) for r in required):
        raise Failed(f'{name}: inputSchema.required is not a list of names')
    if jsonschema is not None:
        try:
            jsonschema.validators.validator_for(schema, default=jsonschema.Draft202012Validator).check_schema(schema)
        except jsonschema.exceptions.SchemaError as e:
            raise Failed(f'{name}: inputSchema is not valid JSON Schema: {e.message}') from None
    if 'outputSchema' in tool and (not isinstance(tool['outputSchema'], dict)
                                   or tool['outputSchema'].get('type') != 'object'):
        raise Failed(f'{name}: outputSchema is not a JSON Schema of type object')


def session(cmd, env, cwd, protocol, expect, how='eof'):
    """One start of the server. `expect` is 'tools' (the IDE's server) or a reason code of the
    launcher. Returns a line for the report."""
    s = Session(cmd, env, cwd)
    try:
        init = s.request('initialize', {'protocolVersion': protocol, 'capabilities': {},
                                        'clientInfo': {'name': 'ferris-idea-conformance', 'version': '1'}})
        if 'error' in init:
            raise Failed(f'initialize failed: {init["error"]}')
        result = init['result']
        if result.get('protocolVersion') not in PROTOCOLS + ('2025-03-26', '2024-11-05'):
            raise Failed(f'initialize: an unknown protocol version {result.get("protocolVersion")!r}')
        if result.get('protocolVersion') != protocol:
            raise Failed(f'initialize: asked for {protocol}, the server chose {result.get("protocolVersion")}')
        info = result.get('serverInfo') or {}
        if not isinstance(info.get('name'), str) or not isinstance(info.get('version'), str):
            raise Failed(f'initialize: serverInfo needs a name and a version: {info}')
        if not isinstance(result.get('capabilities'), dict) or 'tools' not in result['capabilities']:
            raise Failed('initialize: the capabilities do not offer tools')
        s.notify('notifications/initialized')
        tools, cursor = [], None
        for _ in range(100):
            page = s.request('tools/list', {'cursor': cursor} if cursor else {})
            if 'error' in page:
                raise Failed(f'tools/list failed: {page["error"]}')
            tools += page['result'].get('tools', [])
            cursor = page['result'].get('nextCursor')
            if not cursor:
                break
        for tool in tools:
            check_tool(tool)
        names = [t['name'] for t in tools]
        if len(set(names)) != len(names):
            raise Failed('tools/list names a tool twice')
        unknown = s.request('tools/call', {'name': 'no_such_tool_conformance', 'arguments': {}})
        if expect == 'tools':
            if not tools:
                raise Failed('the IDE\'s server lists no tools')
            if 'error' not in unknown and not unknown['result'].get('isError'):
                raise Failed('a call of an unknown tool did not fail')
            # A tool that only reads: the IDE answers it without a running window.
            if 'list_files' in names:
                listed = s.request('tools/call', {'name': 'list_files', 'arguments': {}})
                if 'error' in listed or listed['result'].get('isError'):
                    raise Failed(f'list_files failed in an empty project: {listed}')
        else:
            if tools:
                raise Failed(f'the launcher without the IDE lists tools: {names[:5]}')
            error = unknown.get('error') or {}
            if error.get('code') != -32602 or (error.get('data') or {}).get('reason') != expect:
                raise Failed(f'tools/call should fail with -32602 and the reason {expect}: {unknown}')
            if expect not in ('no_project_folder',) and 'install' not in error.get('message', '').lower():
                raise Failed(f'the error does not say how to install Ferris IDEA: {error.get("message")}')
        if 'error' in s.request('ping'):
            raise Failed('ping failed')
        odd = s.request('conformance/no_such_method')
        if (odd.get('error') or {}).get('code') != -32601:
            raise Failed(f'an unknown method should fail with -32601: {odd}')
        code = s.close(how)
        # After SIGTERM a server may also end by the signal itself; what counts is that it ends.
        if code != 0 and not (how == 'sigterm' and code in (-signal.SIGTERM, 128 + signal.SIGTERM)):
            raise Failed(f'exit code {code} after {how}; stderr: {s.stderr_tail()}')
        return f'{protocol}: {info.get("name")} {info.get("version")}, {len(tools)} tools, exit 0 after {how}'
    finally:
        s.kill()


def run_checks(label, cmd, env, cwd, expect):
    failures = 0
    for protocol in PROTOCOLS:
        for how in ('eof', 'sigterm') if protocol == PROTOCOLS[0] else ('eof',):
            try:
                print(f'ok    {label}: {session(cmd, env, cwd, protocol, expect, how)}')
            except Failed as e:
                failures += 1
                print(f'FAIL  {label} ({protocol}, {how}): {e}')
    return failures


def clean_env(home):
    return {'HOME': str(home), 'PATH': '/usr/bin:/bin', 'LANG': 'C'}


def bundle_command(folder, manifest, project, program):
    """server.mcp_config with the variables an MCPB client fills in (MANIFEST.md, "Variable Substitution")."""
    config = dict(manifest['server']['mcp_config'])
    config.update((config.get('platform_overrides') or {}).get(sys.platform, {}))
    values = {'__dirname': str(folder), 'user_config.project_folder': str(project),
              'user_config.ferris_idea_program': program or ''}

    def fill(text):
        return re.sub(r'\$\{([^}]+)\}', lambda m: values.get(m.group(1), ''), text)
    return [fill(config['command'])] + [fill(a) for a in config.get('args', [])], \
        {k: fill(str(v)) for k, v in (config.get('env') or {}).items()}


def check_bundle(path, program=None):
    failures = 0
    with tempfile.TemporaryDirectory(prefix='ferris-mcpb-') as tmp:
        tmp = pathlib.Path(tmp)
        folder, home, project = tmp / 'bundle', tmp / 'home', tmp / 'project'
        for d in (home, project):
            d.mkdir()
        with zipfile.ZipFile(path) as z:
            for info in z.infolist():
                target = (folder / info.filename).resolve()
                if folder.resolve() not in target.parents:
                    raise SystemExit(f'{path}: {info.filename} leaves the bundle folder')
            z.extractall(folder)
            for info in z.infolist():
                mode = (info.external_attr >> 16) & 0o777
                if mode:
                    os.chmod(folder / info.filename, mode)
        manifest = json.loads((folder / 'manifest.json').read_text())
        installed = [p for p in LAUNCHER_PLACES if os.access(p, os.X_OK)]
        if installed:
            print(f'skip  without Ferris IDEA: this machine has {installed[0]}')
        else:
            cmd, extra = bundle_command(folder, manifest, project, '')
            failures += run_checks('bundle without Ferris IDEA', cmd, {**clean_env(home), **extra}, tmp, 'not_installed')
        if program:
            program = str(pathlib.Path(program).resolve())
            cmd, extra = bundle_command(folder, manifest, project, program)
            failures += run_checks('bundle with Ferris IDEA', cmd, {**clean_env(home), **extra}, tmp, 'tools')
            cmd, extra = bundle_command(folder, manifest, tmp / 'missing-project', program)
            failures += run_checks('bundle, project folder missing', cmd, {**clean_env(home), **extra}, tmp,
                                   'no_project_folder')
    return failures


def check_release(server_path, bundle_path, version, schema_path=None, require_jsonschema=False):
    errors = []
    server = json.loads(pathlib.Path(server_path).read_text())
    data = pathlib.Path(bundle_path).read_bytes()
    sha = hashlib.sha256(data).hexdigest()
    with zipfile.ZipFile(bundle_path) as z:
        manifest = json.loads(z.read('manifest.json'))
    if server.get('version') != version:
        errors.append(f'server.json version {server.get("version")}, release {version}')
    if manifest.get('version') != version:
        errors.append(f'manifest.json version {manifest.get("version")}, release {version}')
    packages = server.get('packages') or []
    if len(packages) != 1:
        errors.append(f'server.json lists {len(packages)} packages, expected the one bundle')
    for p in packages:
        url = f'https://github.com/DamienDrash/ferris-idea/releases/download/v{version}/ferris-idea-mcp-{version}.mcpb'
        if p.get('registryType') != 'mcpb' or p.get('identifier') != url:
            errors.append(f'server.json package {p.get("registryType")} {p.get("identifier")}, expected mcpb {url}')
        if p.get('fileSha256') != sha:
            errors.append(f'server.json fileSha256 {p.get("fileSha256")}, the bundle has {sha}')
        if (p.get('transport') or {}).get('type') != 'stdio':
            errors.append('server.json transport is not stdio')
    if len(server.get('description', '')) > 100:
        errors.append('server.json description over 100 characters')
    if server.get('description') != manifest.get('description'):
        errors.append('server.json and manifest.json describe the server differently')
    platforms = set((manifest.get('compatibility') or {}).get('platforms') or [])
    if platforms != PLATFORMS:
        errors.append(f'manifest.json platforms {sorted(platforms)}, expected {sorted(PLATFORMS)}')
    if schema_path:
        if jsonschema is None:
            if require_jsonschema:
                errors.append('the jsonschema package is not installed')
            else:
                print('skip  server.json against the schema: no jsonschema package')
        else:
            schema = json.loads(pathlib.Path(schema_path).read_text())
            if server.get('$schema') != schema.get('$id', server.get('$schema')):
                errors.append(f'server.json names the schema {server.get("$schema")}, checked against {schema.get("$id")}')
            validator = jsonschema.validators.validator_for(schema)(schema)
            for e in sorted(validator.iter_errors(server), key=lambda e: list(e.path)):
                errors.append(f'server.json {"/".join(map(str, e.path)) or "(root)"}: {e.message}')
    for e in errors:
        print(f'FAIL  release: {e}')
    if not errors:
        print(f'ok    release {version}: server.json, manifest.json and {pathlib.Path(bundle_path).name} '
              f'(sha256 {sha}) agree')
    return len(errors)


def main(argv):
    if argv[:1] == ['bundle'] and len(argv) in (2, 4) and (len(argv) == 2 or argv[2] == '--program'):
        failures = check_bundle(argv[1], argv[3] if len(argv) == 4 else None)
    elif argv[:1] == ['server'] and len(argv) > 2 and argv[1] == '--':
        with tempfile.TemporaryDirectory(prefix='ferris-mcp-home-') as home:
            failures = run_checks('server', argv[2:], clean_env(home), home, 'tools')
    elif argv[:1] == ['release'] and len(argv) >= 4:
        rest = argv[4:]
        schema = rest[rest.index('--schema') + 1] if '--schema' in rest else None
        failures = check_release(argv[1], argv[2], argv[3], schema, '--require-jsonschema' in rest)
    else:
        sys.exit(__doc__)
    if jsonschema is None and argv[:1] != ['release']:
        print('note  tool input schemas were checked by shape only: no jsonschema package')
    return 1 if failures else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
