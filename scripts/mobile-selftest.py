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

Since v8 (behaviour 58), `--local` runs the iOS app's local-mode self-test instead: no host, a
new project on the phone, its files checked in the app's container afterwards and then removed.
Since v9 (behaviour 61) the same with `--local --android` in an Android emulator.

Since SPEC-0378, `--all` runs every mode (remote, local and the SQLite steps of the local
self-test) on each given device in turn and writes a JSON result file: the date, the commit, who
ran it, and per run the platform, the device, the app build, each step and pass or fail. A step
that fails is recorded as failed; a mode a build does not have is `absent`, never `pass`.

usage: mobile-selftest.py --all --by agent|person --serve <debug ferris-idea-serve>
       [--ios <simulator UDID>] [--android <adb serial>] [--ios-app <FerrisIDEA.app>]
       [--apk <debug APK>] [--out <result.json>]
       mobile-selftest.py selftest
       mobile-selftest.py --local <simulator UDID> [<screenshot.png>]
       mobile-selftest.py --local --android <adb serial> [<screenshot.png>]
       mobile-selftest.py <ferris-idea-serve binary> <simulator UDID> <project folder> <file in it>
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
PROBLEMS = """def f():
    try:
        pass
    except:
        pass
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
    with open(os.path.join(folder, "selftest_problems.py"), "w") as f:
        f.write(PROBLEMS)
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


def adb_path():
    sdk = os.environ.get("ANDROID_HOME", os.path.expanduser("~/Library/Android/sdk"))
    found = shutil.which("adb") or os.path.join(sdk, "platform-tools", "adb")
    return found


def main_local(device, shot, android):
    """The local mode on an iOS simulator (SPEC-0326 v8 behaviour 58) or an Android emulator (v9
    behaviour 61): no host and no network."""
    name = f"selftest-{int(time.time())}"
    log = tempfile.NamedTemporaryFile("w+", prefix="ferris-idea-local-", suffix=".log",
                                      delete=False)
    atexit.register(os.unlink, log.name)
    adb = [adb_path(), "-s", device]
    if android:
        subprocess.run(adb + ["shell", "am", "force-stop", BUNDLE], check=True)
        subprocess.run(adb + ["logcat", "-c"], check=True)
        app = subprocess.Popen(
            adb + ["logcat", "-v", "raw", "-s", "FerrisIDEASelfTest:I", "AndroidRuntime:E"],
            stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        subprocess.run(adb + ["shell", "am", "start", "-n", f"{BUNDLE}/.MainActivity", "--es",
                              "selftest_local", name], check=True, stdout=subprocess.DEVNULL)
    else:
        env = {**os.environ, "SIMCTL_CHILD_FERRIS_IDEA_SELFTEST_LOCAL": name}
        app = subprocess.Popen(
            ["xcrun", "simctl", "launch", "--console-pty", "--terminate-running-process", device,
             BUNDLE], stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, env=env)
    lines = []
    start = time.time()
    try:
        while time.time() - start < DEADLINE:
            time.sleep(0.5)
            with open(log.name) as f:
                lines = [l.strip() for l in f if "SELFTEST" in l or "FATAL" in l]
            if any(l.endswith("PASS") or " FAIL" in l or "FATAL" in l for l in lines):
                break
        if shot and any(l.endswith("PASS") for l in lines):
            time.sleep(2)
            screenshot(android, device, shot)
    finally:
        app.terminate()
    for line in lines:
        print(line)
    expected = {
        "replaced=2 text=bye phone|bye again|": "replace all in the editor",
        "history versions=": "a save's version restored",
        "conflict reported, reloaded": "another app's change is a conflict",
        "search matches=1 find-files=src/notes.md": "search and find by name",
        "replace-in-files files=1 replacements=1": "replace in chosen files",
        "after delete entries=copy.md kept-deleted=true": "folder deleted into the history",
        "database read-only-refused=true tables=notes body=from the phone":
            "a database read-only until changes are allowed (v11)",
    }
    passed = any(l.endswith("PASS") for l in lines)
    for needle, what in expected.items():
        seen = any(needle in l for l in lines)
        print(f"{what}: {seen}")
        passed = passed and seen
    word = "Android" if android else "iPhone"
    want = f"hello {word}\nHello again\n"
    if android:
        # A debug build is debuggable, so `run-as` reads the app's own files folder.
        def app_shell(command):
            return subprocess.run(adb + ["shell", "run-as", BUNDLE, "sh", "-c",
                                         shlex.quote(command)], capture_output=True, text=True)
        project = f"files/Projects/{name}"
        history = f"files/LocalHistory/{name}"
        saved = app_shell(f"cat {project}/copy.md").stdout == want
        gone = app_shell(f"test -e {project}/src").returncode != 0
        kept = app_shell(f"test -d {history}/history").returncode == 0
        sqlite = app_shell(f"head -c 15 {project}/data.db").stdout == "SQLite format 3"
        app_shell(f"rm -rf {project} {history}")
    else:
        data = subprocess.run(["xcrun", "simctl", "get_app_container", device, BUNDLE, "data"],
                              capture_output=True, text=True, check=True).stdout.strip()
        project = os.path.join(data, "Documents", "Projects", name)
        history = os.path.join(data, "Library", "Application Support", "LocalHistory", name)
        try:
            with open(os.path.join(project, "copy.md")) as f:
                saved = f.read() == want
        except OSError:
            saved = False
        gone = not os.path.exists(os.path.join(project, "src"))
        kept = os.path.isdir(os.path.join(history, "history"))
        try:
            with open(os.path.join(project, "data.db"), "rb") as f:
                sqlite = f.read(16) == b"SQLite format 3\0"
        except OSError:
            sqlite = False
        # The throwaway project and its history go again.
        shutil.rmtree(project, True)
        shutil.rmtree(history, True)
    print(f"files on the phone as the app left them: {saved and gone}")
    print(f"local history beside the project, not in it: {kept}")
    print(f"the database is a SQLite file in the project: {sqlite}")
    passed = passed and saved and gone and kept and sqlite
    print("RESULT", "PASS" if passed else "FAIL")
    sys.exit(0 if passed else 1)


def main():
    args = sys.argv[1:]
    if args[:1] == ["--all"]:
        return main_all(args[1:])
    if args[:1] == ["selftest"]:
        return selftest()
    if args[:1] == ["--local"]:
        android = args[1:2] == ["--android"]
        rest = args[2:] if android else args[1:]
        return main_local(rest[0], rest[1] if len(rest) > 1 else None, android)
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
    noticed = any("notices push=true problems bare-except-line=4" in l.lower() for l in lines)
    print(f"the push's notice and the file's problems (v10): {noticed}")
    passed = (any(l.endswith("PASS") for l in lines) and same and kept and terminal and tests
              and arrived and debugged and noticed)
    print("RESULT", "PASS" if passed else "FAIL")
    sys.exit(0 if passed else 1)


# --- SPEC-0378: all modes on both platforms, one result file --------------------------------

RESULT_SCHEMA = 1
# The local self-test's SQLite steps (SPEC-0326 v11) are reported as a mode of their own.
SQLITE_STEP = re.compile(r"database|sqlite", re.IGNORECASE)
REMOTE_FILE = "notes.txt"
REMOTE_TEXT = "hello from the host\n"


def parse_run(output, code):
    """Turns one mode's output into steps. Only the script's own `<step>: True|False` lines, the
    app's SELFTEST lines and the RESULT line count; nothing else of the output is kept (the host's
    and the app's raw output stay out of the result file)."""
    steps, app = [], []
    for raw in output.splitlines():
        line = raw.strip()
        if "SELFTEST" in line or "FATAL" in line:
            app.append(line[line.find("SELFTEST"):] if "SELFTEST" in line else line)
            continue
        head, sep, tail = line.rpartition(": ")
        if sep and tail in ("True", "False") and head and not head.startswith(("host said",
                                                                                "app said")):
            steps.append({"name": head, "passed": tail == "True"})
    ended = any(l.endswith("PASS") for l in app)
    failed_in_app = [l for l in app if " FAIL" in l or "FATAL" in l]
    steps.insert(0, {"name": "the app's self-test ran to its end", "passed": ended})
    for line in failed_in_app:
        steps.append({"name": f"the app reported: {line}", "passed": False})
    said_pass = any(l.strip() == "RESULT PASS" for l in output.splitlines())
    result = "pass" if said_pass and code == 0 and all(s["passed"] for s in steps) else "fail"
    return {"result": result, "steps": steps, "app_lines": app}


def split_sqlite(local):
    """The SQLite steps of a local run as their own mode; `absent` when the build has none."""
    mine = [s for s in local["steps"] if SQLITE_STEP.search(s["name"])]
    if not mine:
        return {"result": "absent", "steps": [],
                "note": "this build's local self-test has no SQLite step (SPEC-0326 v11)"}
    return {"result": "pass" if all(s["passed"] for s in mine) else "fail", "steps": mine}


def overall(runs, platforms_missing):
    results = [r["result"] for r in runs]
    if "fail" in results:
        return "fail"
    if "absent" in results or platforms_missing or not runs:
        return "incomplete"
    return "pass"


def run_command(command, timeout):
    """Runs one mode as its own process; a hang is a failure, not a wait without end."""
    try:
        done = subprocess.run(command, capture_output=True, text=True, timeout=timeout,
                              stdin=subprocess.DEVNULL)
        return done.stdout + done.stderr, done.returncode, None
    except subprocess.TimeoutExpired as e:
        out = (e.stdout or b"")
        out = out.decode(errors="replace") if isinstance(out, bytes) else out
        return out, -1, f"no result after {timeout} s"


def git_state():
    root = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
    head = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], capture_output=True,
                          text=True).stdout.strip()
    dirty = subprocess.run(["git", "-C", root, "status", "--porcelain", "--untracked-files=no"],
                           capture_output=True, text=True).stdout.strip() != ""
    return root, {"commit": head or None, "uncommitted_changes": dirty}


def sha256_file(path):
    import hashlib
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def ios_info(udid):
    import json
    import plistlib
    device = {"udid": udid}
    listed = json.loads(subprocess.run(["xcrun", "simctl", "list", "devices", "-j"],
                                       capture_output=True, text=True).stdout or "{}")
    for runtime, devices in listed.get("devices", {}).items():
        for d in devices:
            if d.get("udid") == udid:
                version = runtime.rsplit(".", 1)[-1].replace("-", " ", 1).replace("-", ".")
                device.update(name=d.get("name"), os=version, state=d.get("state"),
                              kind="simulator")
    app = {"bundle": BUNDLE}
    path = subprocess.run(["xcrun", "simctl", "get_app_container", udid, BUNDLE, "app"],
                          capture_output=True, text=True).stdout.strip()
    if path and os.path.isdir(path):
        with open(os.path.join(path, "Info.plist"), "rb") as f:
            info = plistlib.load(f)
        app.update(version=info.get("CFBundleShortVersionString"),
                   build=info.get("CFBundleVersion"))
        exe = os.path.join(path, info.get("CFBundleExecutable", ""))
        if os.path.isfile(exe):
            app["executable_sha256"] = sha256_file(exe)
    else:
        app["installed"] = False
    return device, app


def android_info(serial):
    adb = [adb_path(), "-s", serial]

    def shell(*command):
        return subprocess.run(adb + ["shell", *command], capture_output=True,
                              text=True).stdout.strip()
    device = {"serial": serial, "name": shell("getprop", "ro.product.model"),
              "os": f"Android {shell('getprop', 'ro.build.version.release')}",
              "api": shell("getprop", "ro.build.version.sdk"),
              "abi": shell("getprop", "ro.product.cpu.abi"),
              "kind": "emulator" if shell("getprop", "ro.kernel.qemu") == "1"
              or serial.startswith("emulator-") else "device"}
    app = {"bundle": BUNDLE}
    dump = shell("dumpsys", "package", BUNDLE)
    for key in ("versionName", "versionCode"):
        m = re.search(rf"{key}=(\S+)", dump)
        if m:
            app[key] = m.group(1)
    app["debuggable"] = "DEBUGGABLE" in dump
    apk = shell("pm", "path", BUNDLE).replace("package:", "").splitlines()
    if apk:
        digest = shell("sha256sum", apk[0]).split()
        if digest:
            app["apk_sha256"] = digest[0]
    else:
        app["installed"] = False
    return device, app


def run_mode(platform, device, mode, serve):
    """One mode on one device, through this script's own entry for it."""
    me = [sys.executable, "-I", os.path.realpath(__file__)]
    started = time.time()
    if mode == "local":
        command = me + ["--local"] + (["--android"] if platform == "android" else []) + [device]
        output, code, error = run_command(command, DEADLINE + 120)
    else:
        # A throwaway project per run, private, removed afterwards.
        folder = tempfile.mkdtemp(prefix="ferris-idea-selftest-project-")
        os.chmod(folder, 0o700)
        try:
            with open(os.path.join(folder, REMOTE_FILE), "w") as f:
                f.write(REMOTE_TEXT)
            if platform == "android":
                command = me + ["--android", device, serve, folder, REMOTE_FILE]
            else:
                command = me + [serve, device, folder, REMOTE_FILE]
            output, code, error = run_command(command, DEADLINE + 180)
        finally:
            shutil.rmtree(folder, True)
    run = parse_run(output, code)
    if error:
        run["result"] = "fail"
        run["steps"].append({"name": error, "passed": False})
    if code not in (0, 1) and not error:
        run["steps"].append({"name": f"the mode's process ended with code {code}",
                             "passed": False})
        run["result"] = "fail"
    run["seconds"] = round(time.time() - started, 1)
    return run


def main_all(args):
    import argparse
    import datetime
    import json
    p = argparse.ArgumentParser(prog="mobile-selftest.py --all")
    p.add_argument("--by", choices=["agent", "person"], required=True,
                   help="who ran it: an agent's run is marked as one")
    p.add_argument("--serve", required=True, help="a debug build of ferris-idea-serve")
    p.add_argument("--ios", help="UDID of a booted iOS simulator")
    p.add_argument("--android", help="adb serial of a running Android emulator")
    p.add_argument("--ios-app", help="install this debug FerrisIDEA.app first")
    p.add_argument("--apk", help="uninstall the app, then install this debug APK first")
    p.add_argument("--out", help="result file (default target/mobile-selftest/<time>.json)")
    o = p.parse_args(args)
    if not (o.ios or o.android):
        sys.exit("give --ios, --android or both")
    if "/debug/" not in os.path.realpath(o.serve):
        sys.exit("refused: only a debug build keeps its key out of the login keychain")
    # The remote mode's Android launch calls `adb` by name.
    os.environ["PATH"] = os.path.dirname(adb_path()) + os.pathsep + os.environ.get("PATH", "")
    root, source = git_state()
    now = datetime.datetime.now(datetime.timezone.utc)
    out = o.out or os.path.join(root, "target", "mobile-selftest",
                                now.strftime("%Y%m%dT%H%M%SZ") + ".json")
    platforms = [(name, dev) for name, dev in (("ios", o.ios), ("android", o.android)) if dev]
    runs = []
    for platform, device in platforms:
        if platform == "ios" and o.ios_app:
            subprocess.run(["xcrun", "simctl", "install", device, o.ios_app], check=True)
        if platform == "android" and o.apk:
            # Each APK build signs with a new throwaway key: the old app must go first.
            subprocess.run([adb_path(), "-s", device, "uninstall", BUNDLE], capture_output=True)
            subprocess.run([adb_path(), "-s", device, "install", o.apk], check=True,
                           capture_output=True)
        info, app = (ios_info if platform == "ios" else android_info)(device)
        for mode in ("remote", "local"):
            print(f"== {platform} {mode}", flush=True)
            run = run_mode(platform, device, mode, o.serve)
            entry = {"platform": platform, "device": info, "app": app, "mode": mode, **run}
            runs.append(entry)
            if mode == "local":
                sqlite = split_sqlite(run)
                entry["steps"] = [s for s in run["steps"] if s not in sqlite["steps"]]
                runs.append({"platform": platform, "device": info, "app": app,
                             "mode": "sqlite", **sqlite})
    missing = [name for name in ("ios", "android") if name not in dict(platforms)]
    result = {
        "schema": RESULT_SCHEMA,
        "spec": "SPEC-0378",
        "date": now.isoformat(timespec="seconds"),
        "ran_by": o.by,
        "source": source,
        "host": {"serve_sha256": sha256_file(o.serve)},
        "platforms_not_run": missing,
        "runs": runs,
        "result": overall(runs, missing),
    }
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, "w") as f:
        json.dump(result, f, indent=2)
        f.write("\n")
    for run in runs:
        print(f"{run['platform']:8} {run['mode']:7} {run['result'].upper()}")
        for step in run["steps"]:
            print(f"    {'pass' if step['passed'] else 'FAIL'}  {step['name']}")
    print(f"RESULT {result['result'].upper()} ({o.by} run) -> {out}")
    sys.exit(0 if result["result"] == "pass" else 1)


def selftest():
    """Checks the result logic on fixed outputs (run by scripts/check-docs.sh)."""
    remote = ("SELFTEST digits=123456 host=abc\nSELFTEST PASS\n"
              "host digits match app digits: True\nterminal and test report (v5): True\n"
              "RESULT PASS\n")
    r = parse_run(remote, 0)
    assert r["result"] == "pass", r
    assert [s["name"] for s in r["steps"]][1:] == ["host digits match app digits",
                                                   "terminal and test report (v5)"], r
    # One failed step fails the run even if the app said PASS.
    r = parse_run(remote.replace("(v5): True", "(v5): False").replace("RESULT PASS",
                                                                       "RESULT FAIL"), 1)
    assert r["result"] == "fail" and not r["steps"][2]["passed"], r
    # A step the app failed is named; host and app dumps stay out.
    r = parse_run("host said: secret: True\nSELFTEST FAIL save nope\nRESULT FAIL\n", 1)
    assert r["result"] == "fail" and r["steps"][-1]["name"].endswith("FAIL save nope"), r
    assert all("secret" not in s["name"] for s in r["steps"]), r
    # A RESULT PASS with a non-zero exit is no pass.
    assert parse_run(remote, 1)["result"] == "fail"
    local = parse_run("SELFTEST local PASS\nsearch and find by name: True\n"
                      "the database is a SQLite file in the project: True\nRESULT PASS\n", 0)
    s = split_sqlite(local)
    assert s["result"] == "pass" and len(s["steps"]) == 1, s
    s = split_sqlite(parse_run("SELFTEST local PASS\nsearch and find by name: True\n"
                               "RESULT PASS\n", 0))
    assert s["result"] == "absent", s
    ok = {"result": "pass"}
    assert overall([ok, ok], []) == "pass"
    assert overall([ok, {"result": "absent"}], []) == "incomplete"
    assert overall([ok], ["android"]) == "incomplete"
    assert overall([ok, {"result": "fail"}, {"result": "absent"}], []) == "fail"
    assert overall([], []) == "incomplete"
    print("mobile-selftest.py selftest: ok")


main()
