#!/usr/bin/env python3
"""Pairs the debug iOS or Android app with a real `ferris-idea-serve serve --pair` (SPEC-0326).

Since v4 (behaviour 28) the app also searches, edits and saves <file in it>: the host grants
`view,edit`, and when the app says `change-host-file` this script appends a line to the file on the
host so that the app sees a conflict. The file is changed: use a throwaway project folder.
Since v5 (behaviour 40) the host also grants `run,debug,vcs-write,push`, trusts the folder for
this host process only (`FERRIS_IDEA_TRUST_PROJECTS`, nothing is remembered), and the script adds
a test and a debug configuration and `selftest_debug.py` to the folder, commits it (a Git
repository is created if there is none) and points its `origin` at a bare repository in the scratch
folder; the app opens a terminal, runs the tests, pushes a new branch, which the script looks for
in the bare repository, and debugs the Python program (needs `debugpy` for the host's `python3`).

The host runs under a pseudo-terminal, as `serve --pair` confirms digits only at a terminal. On
macOS `--key-file` is ignored and a release build uses the login keychain, so this needs a debug
build: only those keep the host's key in a file, here in a scratch folder.
Prints the app's SELFTEST lines; exits 0 only when the app passed and both sides showed the same
digits.

usage: mobile-selftest.py <ferris-idea-serve binary> <simulator UDID> <project folder> <file in it>
       [<screenshot.png>]
       mobile-selftest.py --android <adb serial> <ferris-idea-serve binary> <project folder>
       <file in it> [<screenshot.png>]

On Android the app reaches the host's loopback listener as 10.0.2.2, the emulator's address for
the Mac, and gets its inputs as intent extras; its SELFTEST lines come from logcat. The pairing
code is on adb's command line for the moment of the launch.
"""
import os
import pty
import shlex
import re
import select
import socket
import atexit
import subprocess
import sys
import shutil
import tempfile
import time

BUNDLE = "dev.ferrisidea.mobile"
DEADLINE = 180
DEBUGGED = """def add(a, b):
    total = a + b
    return total


print("debug result", add(2, 3))
"""
TESTS = """
[[run]]
name = "selftest-debug"
command = ["python3", "selftest_debug.py"]

[[run]]
name = "selftest-tests"
kind = "test"
report = "tap"
command = ["sh", "-c", "echo 1..3; echo ok 1 - adds; echo not ok 2 - divides; echo ok 3 - parses"]
"""


def git(folder, *args):
    env = {**os.environ, "GIT_AUTHOR_NAME": "Self-test", "GIT_AUTHOR_EMAIL": "selftest@example.invalid",
           "GIT_COMMITTER_NAME": "Self-test", "GIT_COMMITTER_EMAIL": "selftest@example.invalid"}
    return subprocess.run(["git", *args], cwd=folder, env=env, capture_output=True, text=True)


def prepare(folder, remote):
    """Adds the v5 configurations, a Python program to debug and a Git repository whose `origin`
    is the bare repository `remote` (in the scratch folder) to the throwaway project, once."""
    config = os.path.join(folder, ".ferris-idea", "run.toml")
    os.makedirs(os.path.dirname(config), exist_ok=True)
    text = open(config).read() if os.path.exists(config) else ""
    if 'name = "selftest-tests"' not in text:
        with open(config, "a") as f:
            f.write(TESTS)
    with open(os.path.join(folder, "selftest_debug.py"), "w") as f:
        f.write(DEBUGGED)
    if not os.path.isdir(os.path.join(folder, ".git")):
        git(folder, "init", "-q", "-b", "main")
    git(folder, "add", "-A")
    git(folder, "commit", "-q", "-m", "self-test")
    subprocess.run(["git", "init", "-q", "--bare", remote], check=True, capture_output=True)
    git(folder, "remote", "remove", "origin")
    git(folder, "remote", "add", "origin", remote)


def launch_ios(udid, address, code, folder, file_name, branch, log):
    env = {
        **os.environ,
        "SIMCTL_CHILD_FERRIS_IDEA_SELFTEST_ADDRESS": address,
        "SIMCTL_CHILD_FERRIS_IDEA_SELFTEST_CODE": code,
        "SIMCTL_CHILD_FERRIS_IDEA_SELFTEST_FILE": file_name,
        "SIMCTL_CHILD_FERRIS_IDEA_SELFTEST_BRANCH": branch,
    }
    return subprocess.Popen(
        ["xcrun", "simctl", "launch", "--console-pty",
         "--terminate-running-process", udid, BUNDLE],
        stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, env=env,
    )


def launch_android(serial, address, code, folder, file_name, branch, log):
    adb = ["adb", "-s", serial]
    subprocess.run(adb + ["shell", "am", "force-stop", BUNDLE], check=True)
    subprocess.run(adb + ["logcat", "-c"], check=True)
    logcat = subprocess.Popen(
        adb + ["logcat", "-v", "raw", "-s", "FerrisIDEASelfTest:I", "AndroidRuntime:E"],
        stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
    )
    extras = []
    for key, value in [("address", address), ("code", code), ("file", file_name),
                       ("branch", branch)]:
        extras += ["--es", f"selftest_{key}", shlex.quote(value)]
    subprocess.run(adb + ["shell", "am", "start", "-n", f"{BUNDLE}/.MainActivity"] + extras,
                   check=True, stdout=subprocess.DEVNULL)
    return logcat


def screenshot(android, device, path):
    if android:
        with open(path, "wb") as f:
            subprocess.run(["adb", "-s", device, "exec-out", "screencap", "-p"], stdout=f,
                           check=False)
    else:
        subprocess.run(["xcrun", "simctl", "io", device, "screenshot", path], check=False)


def main():
    args = sys.argv[1:]
    android = args[:1] == ["--android"]
    if android:
        device, serve, folder, file_name = args[1:5]
        shot = args[5] if len(args) > 5 else None
    else:
        serve, device, folder, file_name = args[0:4]
        shot = args[4] if len(args) > 4 else None
    if "/debug/" not in os.path.realpath(serve):
        sys.exit("refused: only a debug build keeps its key out of the login keychain")
    branch = f"selftest-{int(time.time())}"
    state = tempfile.mkdtemp(prefix="ferris-idea-selftest-")
    os.chmod(state, 0o700)
    # The folder holds the test host's key: it goes when the script ends, also on failure.
    atexit.register(shutil.rmtree, state, True)
    remote = os.path.join(state, "remote.git")
    prepare(folder, remote)
    # A pin belongs to an address, and each run's host has a new key: a new port for each run.
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = str(probe.getsockname()[1])
    master, slave = pty.openpty()
    host = subprocess.Popen(
        [serve, "serve", "--pair", "--listen", f"127.0.0.1:{port}", "--key-file",
         "--grant", "view,edit,run,debug,vcs-write,push", folder],
        stdin=slave, stdout=slave, stderr=slave, close_fds=True,
        env={**os.environ, "FERRIS_IDEA_CONFIG_DIR": state,
             "FERRIS_IDEA_TRUST_PROJECTS": os.path.realpath(folder)},
    )
    os.close(slave)
    output = ""
    app = None
    host_digits = None
    answered = False
    log = tempfile.NamedTemporaryFile("w+", prefix="app-", suffix=".log", dir=state, delete=False)
    start = time.time()
    code = None
    lines = []
    host_file = os.path.join(folder, file_name)
    host_changed = False
    try:
        while time.time() - start < DEADLINE:
            if select.select([master], [], [], 0.2)[0]:
                try:
                    chunk = os.read(master, 4096).decode(errors="replace")
                except OSError:
                    break
                output += chunk
            if code is None:
                m = re.search(r"address \S+ and code (\w+)", output)
                if m:
                    code = m.group(1)
                    launch = launch_android if android else launch_ios
                    host_address = "10.0.2.2" if android else "127.0.0.1"
                    app = launch(device, f"{host_address}:{port}", code,
                                 os.path.realpath(folder), file_name, branch, log)
            m = re.search(r"Digits: (\d{6})", output)
            if m and not answered:
                host_digits = m.group(1)
                os.write(master, b"y\n")
                answered = True
            log.flush()
            with open(log.name) as f:
                lines = [l.strip() for l in f if "SELFTEST" in l or "FATAL" in l]
            if not host_changed and any(l.endswith("change-host-file") for l in lines):
                with open(host_file, "a") as f:
                    f.write("changed on the host\n")
                host_changed = True
            if any("PASS" in l or " FAIL" in l or "FATAL" in l for l in lines):
                break
        if shot and any(l.endswith("PASS") for l in lines):
            time.sleep(3)
            screenshot(android, device, shot)
    finally:
        with open(log.name) as f:
            lines = [l.strip() for l in f if "SELFTEST" in l]
        host.terminate()
        if app:
            app.terminate()
        # The host must be gone before its folder is removed, or it could write its key again.
        try:
            host.wait(timeout=10)
        except subprocess.TimeoutExpired:
            host.kill()
            host.wait()
    if not any(l.endswith("PASS") for l in lines):
        shown = output.replace(code or "\0", "<code>")
        print("host said:", shown[-800:])
        with open(log.name) as f:
            print("app said:", f.read()[-800:])
    # The pairing code and any line carrying it stay out of the output.
    for line in lines:
        print(line)
    digits = next((re.search(r"digits=(\d+)", l).group(1) for l in lines if "digits=" in l), None)
    same = digits is not None and digits == host_digits
    print(f"host digits match app digits: {same}")
    with open(host_file) as f:
        saved = f.read()
    kept = saved.endswith("changed on the host\nafter reload\noffline\n")
    print(f"host file has the edits, the host's line and the line typed offline: {kept}")
    terminal = any("terminal output=selftest-42" in l for l in lines)
    tests = any(" passed=2 failed=1 " in l and "failing=divides" in l for l in lines)
    print(f"terminal and test report (v5): {terminal and tests}")
    arrived = subprocess.run(["git", "--git-dir", remote, "rev-parse", "--verify", "-q",
                              f"refs/heads/{branch}"], capture_output=True).returncode == 0
    print(f"pushed branch is in the host's remote (v5): {arrived}")
    debugged = any("debug stopped=2 a=2 stepped=3 total=5 exit=0 output=true" in l.lower()
                   for l in lines)
    print(f"debugged to the breakpoint, stepped and ended (v5): {debugged}")
    passed = (any(l.endswith("PASS") for l in lines) and same and kept and terminal and tests
              and arrived and debugged)
    print("RESULT", "PASS" if passed else "FAIL")
    sys.exit(0 if passed else 1)


main()
