#!/usr/bin/env python3
"""Smoke test of the container image (docs/PACKAGING.md, "Container image").

    python3 -I packaging/container/smoke.py <version> <command…>

<command…> starts the MCP server over stdio, for example
`docker run -i --rm ghcr.io/damiendrash/ferris-idea:1.6.0`. The test sends `initialize`,
`notifications/initialized` and `tools/list`, one message at a time, and checks that the server
names itself `ferris-idea` in <version> and lists at least one tool. Exit 0 when it does, 1 when it
does not, 2 for wrong arguments. Standard library only.
"""

import json
import subprocess
import sys
import threading

TIMEOUT = 120


def main(argv):
    if len(argv) < 3:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    version, command = argv[1], argv[2:]
    proc = subprocess.Popen(
        command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1
    )
    timer = threading.Timer(TIMEOUT, proc.kill)
    timer.start()

    def send(message):
        proc.stdin.write(json.dumps(message) + "\n")
        proc.stdin.flush()

    def answer(want_id):
        for line in proc.stdout:
            line = line.strip()
            if not line:
                continue
            message = json.loads(line)
            if message.get("id") == want_id:
                if "error" in message:
                    raise RuntimeError(f"request {want_id} failed: {message['error']}")
                return message["result"]
        raise RuntimeError(f"the server ended before it answered request {want_id}")

    try:
        send({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "container-smoke-test", "version": "1"},
            },
        })
        info = answer(1).get("serverInfo", {})
        if info.get("name") != "ferris-idea" or info.get("version") != version:
            raise RuntimeError(f"unexpected serverInfo {info}, want ferris-idea {version}")
        send({"jsonrpc": "2.0", "method": "notifications/initialized"})
        send({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        tools = answer(2).get("tools", [])
        if not tools:
            raise RuntimeError("tools/list returned no tools")
        print(f"ok: ferris-idea {version} over MCP, {len(tools)} tools listed")
        return 0
    except (RuntimeError, ValueError, OSError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    finally:
        timer.cancel()
        try:
            proc.stdin.close()
        except OSError:
            pass
        try:
            proc.wait(timeout=30)
        except subprocess.TimeoutExpired:
            proc.kill()


if __name__ == "__main__":
    sys.exit(main(sys.argv))
