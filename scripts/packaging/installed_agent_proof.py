#!/usr/bin/env python3
"""Proves that an installed Ferris IDEA for Linux starts a hosted AI agent (SPEC-0354 AK-12).

    python3 -I installed_agent_proof.py /usr/bin/ferris-idea
    python3 -I installed_agent_proof.py ./ferris-idea-<v>-<a>.AppImage [--appimage-extract-and-run]

Run it as a normal user, on the package and not on a build folder. The agent is this file itself: it
speaks ACP, has no model and no key. It starts through `ferris-idea mcp` in its sandbox, changes a file
of a throwaway project, and tries an allowed host (example.com), another one (www.iana.org), a direct
address, and files outside the project. Settings, project and home folder are throwaway ones below the
current home folder and are deleted at the end.

Exit status: 0 the agent worked and every way out was refused; 3 the start was refused, with the words
the person sees; 1 anything else.
"""

import json
import os
import pathlib
import shutil
import socket
import subprocess
import sys
import tempfile
import urllib.request

ALLOWED, OTHER = "example.com", "www.iana.org"


def attempt(action):
    try:
        return f"ok: {action()}"
    except Exception as error:  # every refusal is a result here
        return f"refused: {error}"


def direct():
    socket.create_connection(("1.1.1.1", 443), 5).close()
    return "connected"


def agent(home):
    """The stand-in agent, inside the sandbox: JSON-RPC lines on standard input and output."""
    def say(**message):
        print(json.dumps({"jsonrpc": "2.0", **message}), flush=True)

    def work():
        file = pathlib.Path("greeting.txt")
        return {
            "edit": attempt(lambda: file.write_text(file.read_text() + "changed by the agent\n")),
            "allowed host": attempt(lambda: urllib.request.urlopen(f"https://{ALLOWED}/", timeout=20).status),
            "other host": attempt(lambda: urllib.request.urlopen(f"https://{OTHER}/", timeout=20).status),
            "direct address": attempt(direct),
            "read outside": attempt(lambda: pathlib.Path(home, "private.txt").read_text()),
            "write outside": attempt(lambda: pathlib.Path(home, "agent-was-here").write_text("x")),
        }

    answers = {
        "initialize": {"protocolVersion": 1, "agentCapabilities": {"loadSession": False}, "authMethods": []},
        "session/new": {"sessionId": "s1"},
        "session/prompt": {"stopReason": "end_turn"},
    }
    for line in sys.stdin:
        request = json.loads(line)
        method = request.get("method")
        if method == "session/prompt":
            text = {"type": "text", "text": "PROOF " + json.dumps(work())}
            update = {"sessionUpdate": "agent_message_chunk", "content": text}
            say(method="session/update", params={"sessionId": "s1", "update": update})
        if method in answers:
            say(id=request["id"], result=answers[method])


class Ide:
    """The installed program as an MCP server on standard input and output."""

    def __init__(self, program, project, env):
        self.process = subprocess.Popen(
            [*program, "mcp", str(project)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env)
        self.last = 0
        client = {"name": "installed-agent-proof", "version": "1"}
        self.request("initialize", protocolVersion="2025-06-18", capabilities={}, clientInfo=client)
        self.send(method="notifications/initialized")

    def send(self, **message):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def request(self, method, **params):
        self.last += 1
        self.send(id=self.last, method=method, params=params)
        for line in self.process.stdout:
            message = json.loads(line)
            if message.get("id") == self.last and "method" not in message:
                return message
        sys.exit("error: ferris-idea mcp ended")

    def tool(self, name, **arguments):
        answer = self.request("tools/call", name=name, arguments=arguments)
        result = answer.get("result", {})
        text = "".join(part.get("text", "") for part in result.get("content", []))
        failed = "error" in answer or result.get("isError")
        return not failed, answer["error"]["message"] if "error" in answer else text


def proof(program, base):
    home, project, settings = base / "home", base / "project", base / "settings"
    for folder in (home, project, settings, base / "agent"):
        folder.mkdir()
    (home / "private.txt").write_text("not for the agent\n")
    (project / "greeting.txt").write_text("hello\n")
    script = base / "agent" / "agent.py"
    shutil.copy(__file__, script)
    env = {**os.environ, "HOME": str(home), "FERRIS_IDEA_CONFIG_DIR": str(settings), "FERRIS_IDEA_NO_TAKEOVER": "1"}
    git = ["git", "-C", str(project), "-c", "user.name=proof", "-c", "user.email=proof@example.invalid"]
    for command in (["init", "-q"], ["add", "."], ["commit", "-q", "-m", "start"]):
        subprocess.run([*git, *command], check=True, env=env)
    (settings / "settings.toml").write_text("[ai]\nenabled = true\n")
    (settings / "agent-permissions.toml").write_text(f'[[workspace]]\npath = "{project}"\nallow = ["agents"]\n')
    (settings / "agent-host.toml").write_text(
        f'[[agent]]\nid = "stand-in"\ncommand = "{shutil.which("python3")}"\nargs = ["{script}", "--agent", "{home}"]\n'
        f'[agent.sandbox]\nhosts = ["{ALLOWED}"]\n')
    subprocess.run([*program, "trust", "add", str(project)], check=True, env=env, stdout=subprocess.DEVNULL)

    ide = Ide(program, project, env)
    ok, text = ide.tool("agent_host_start", agent="stand-in", dry_run=False, wait_seconds=60)
    if not ok:
        print("start refused:", text)
        return 3
    agent_id = json.loads(text)["hosted"]["id"]
    ide.tool("agent_host_prompt", id=agent_id, text="work", wait_seconds=90)
    _, text = ide.tool("agent_host_read", id=agent_id)
    read = json.loads(text)
    ide.tool("agent_host_stop", id=agent_id)
    ide.process.stdin.close()
    ide.process.wait(30)
    said = [entry["text"] for entry in read["entries"] if entry["text"].startswith("PROOF ")]
    if not said:
        print("the agent did not answer:", text)
        return 1
    result = json.loads(said[0].removeprefix("PROOF "))
    for name, value in result.items():
        print(f"{name}: {value}")
    print("sandbox:", json.dumps(read["hosted"]["sandbox"]))
    worked = {"edit", "allowed host"}
    good = all(value.startswith("ok:" if name in worked else "refused:") for name, value in result.items())
    changed = next((project / ".ferris-idea/worktrees").glob("*/greeting.txt")).read_text()
    good = good and changed == "hello\nchanged by the agent\n" and not (home / "agent-was-here").exists()
    print("PASSED" if good else "FAILED")
    return 0 if good else 1


if __name__ == "__main__":
    if sys.argv[1:2] == ["--agent"]:
        agent(sys.argv[2])
    elif len(sys.argv) < 2 or os.geteuid() == 0:
        sys.exit("usage, as a normal user: installed_agent_proof.py <installed ferris-idea> [its first arguments]")
    else:
        with tempfile.TemporaryDirectory(prefix="ferris-idea-proof-", dir=pathlib.Path.home()) as folder:
            program = [str(pathlib.Path(sys.argv[1]).absolute()), *sys.argv[2:]]
            sys.exit(proof(program, pathlib.Path(folder).resolve()))
