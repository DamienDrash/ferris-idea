#!/usr/bin/env python3
"""Git of a project on an Android emulator, tapped as a person taps it (SPEC-0326 v15.2, AK-93): clone
with a sign-in, commit, push, fetch, pull and forgetting the token, against `mobile-git-server.py`.

usage: mobile-git-touch.py <adb serial of a throwaway emulator> [<screenshot.png>]

Every control is found in the accessibility tree, the one a screen reader reads, and tapped at its
place on the screen. The debug app must be installed. Exits 0 only when every step was done.
"""
import importlib.util
import json
import os
import re
import shutil
import ssl
import subprocess
import sys
import tempfile
import time
import urllib.request
from xml.etree import ElementTree

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("selftest", os.path.join(HERE, "mobile-git-selftest.py"))
selftest = importlib.util.module_from_spec(spec)
spec.loader.exec_module(selftest)


class Phone:
    def __init__(self, serial):
        self.adb = [shutil.which("adb") or os.path.expanduser("~/Library/Android/sdk/platform-tools/adb"),
                    "-s", serial]

    def shell(self, command, check=True):
        return subprocess.run(self.adb + ["shell", command], check=check, capture_output=True, text=True).stdout

    def nodes(self):
        for _ in range(8):
            self.shell("uiautomator dump /sdcard/window.xml", check=False)
            text = self.shell("cat /sdcard/window.xml", check=False)
            try:
                return list(ElementTree.fromstring(text[text.index("<?xml"):]).iter("node"))
            except (ValueError, ElementTree.ParseError):
                time.sleep(1)
        sys.exit("FAIL no accessibility tree")

    @staticmethod
    def says(node):
        """What a screen reader says for `node`: its own words, else those inside it."""
        words = [n.get("content-desc") or n.get("text") for n in node.iter("node")]
        return " ".join(w for w in words if w)

    def tap_at(self, node):
        x0, y0, x1, y1 = map(int, re.findall(r"\d+", node.get("bounds")))
        self.shell(f"input tap {(x0 + x1) // 2} {(y0 + y1) // 2}")
        time.sleep(1)

    def wait(self, what, matches, seconds=30, scroll=False):
        end = time.time() + seconds
        while True:
            nodes = self.nodes()
            found = [n for n in nodes if matches(n)]
            if found:
                return found[-1]
            if time.time() > end:
                sys.exit(f"FAIL no {what}; on the screen: {[self.says(n) for n in nodes if n.get('text')]}")
            if scroll:
                self.shell("input swipe 500 1500 500 900 300")
            time.sleep(0.5)

    def tap(self, name, **how):
        """Taps the enabled control that says `name`; never the open tool's button, which would close it."""
        self.tap_at(self.wait(
            f"control {name!r}",
            lambda n: n.get("clickable") == "true" and n.get("enabled") == "true"
            and n.get("selected") != "true" and self.says(n) == name, **how))

    def reads(self, part, seconds=60):
        self.wait(f"text {part!r}", lambda n: part in (n.get("text") or ""), seconds, scroll=False)
        print("ok", part, flush=True)

    def quiet(self):
        """Waits until the emulator is idle for more than half of a second. While it is busy, as when
        the keyboard starts for the first time, Android drops and doubles typed letters in every app."""
        for _ in range(60):
            a, b = (list(map(int, line.split()[1:9])) for line in
                    self.shell("head -1 /proc/stat; sleep 1; head -1 /proc/stat").splitlines())
            if (b[3] - a[3]) * 2 > sum(b) - sum(a):
                return
        sys.exit("FAIL the emulator does not come to rest")

    def type(self, field, text):
        """Types into the field with the label `field`, which must then show what was typed."""
        def is_field(n):
            return n.get("class") == "android.widget.EditText" and field in self.says(n)

        self.tap_at(self.wait(f"field {field!r}", is_field, scroll=False))
        self.quiet()
        self.shell("input text '" + text.replace(" ", "%s") + "'")
        time.sleep(1)
        shown = self.says(self.wait(f"field {field!r}", is_field, scroll=False))
        if text not in shown and "\u2022" * len(text) not in shown:
            sys.exit(f"FAIL the field {field!r} does not show what was typed, but {len(shown)} characters")
        if "mInputShown=true" in self.shell("dumpsys input_method", check=False):
            self.shell("input keyevent 111")  # only hides the keyboard
            time.sleep(1)


def walk(phone, said, control, shot):
    name = f"touch{int(time.time())}"
    control("accept")
    phone.tap("Clone a repository", scroll=True)
    phone.type("https://example.com/project.git", said["url"])
    phone.type("Project name", name)  # behind the proposed one
    phone.tap("Clone")
    phone.type("User name", said["user"])
    phone.type("Token", "wrong")
    phone.tap("Sign in")
    phone.reads("refused")
    phone.type("User name", said["user"])
    phone.type("Token", said["token"])
    phone.tap("Sign in")
    phone.reads("README.md")

    phone.tap("New")
    phone.tap("New file")
    phone.tap_at(phone.wait("the name's field", lambda n: n.get("class") == "android.widget.EditText"))
    phone.shell("input text touched.txt")
    phone.tap("OK")
    phone.reads("touched.txt")
    phone.tap("Commit")
    phone.reads("main")
    phone.tap("touched.txt  added")
    row = phone.wait("the chosen file", lambda n: n.get("checked") == "true")
    assert row.get("checkable") == "true", "a screen reader does not hear that the file is chosen"
    phone.type("Commit message", "tapped")
    phone.type("Your name", "Ada")
    phone.type("Your e-mail address", "ada@example.invalid")
    phone.tap("Commit", scroll=True)
    phone.reads("Committed")
    phone.reads("main, 1 to push")
    phone.tap("Push", scroll=True)
    phone.reads("sent to origin/main")
    assert control("log")[0] == "tapped", "the server has no commit"
    control("commit")
    phone.tap("Fetch", scroll=True)
    phone.reads("main, 1 to pull")
    phone.tap("Pull", scroll=True)
    phone.reads("from origin/main")
    if shot:
        with open(shot, "wb") as f:
            subprocess.run(phone.adb + ["exec-out", "screencap", "-p"], stdout=f, check=True)
    phone.tap("Forget the token of this host", scroll=True)
    phone.tap("Fetch", scroll=True)
    phone.wait("the sign-in after forgetting", lambda n: "User name" in (n.get("text") or ""))
    phone.tap("Cancel")
    print("RESULT PASS")


def main():
    if len(sys.argv) not in (2, 3) or not sys.argv[1].startswith("emulator-"):
        sys.exit(__doc__)
    phone = Phone(sys.argv[1])
    folder = tempfile.mkdtemp(prefix="ferris-idea-git-")
    server = subprocess.Popen([sys.executable, "-I", os.path.join(HERE, "mobile-git-server.py"),
                               os.path.join(folder, "srv")])
    try:
        path = os.path.join(folder, "srv", "server.json")
        while not os.path.exists(path):
            if server.poll() is not None:
                sys.exit("the test server ended")
            time.sleep(0.5)
        with open(path) as f:
            said = json.load(f)
        selftest.trust(phone.adb, phone.shell, said["ca"])
        port = re.search(r":(\d+)/", said["url"]).group(1)
        subprocess.run(phone.adb + ["reverse", f"tcp:{port}", f"tcp:{port}"], check=True, stdout=subprocess.DEVNULL)
        context = ssl.create_default_context(cafile=said["ca"])

        def control(what):
            with urllib.request.urlopen(f"{said['control']}/{what}", context=context) as answer:
                return answer.read().decode().splitlines()

        phone.shell(f"am force-stop {selftest.BUNDLE}")
        phone.shell(f"am start -W -n {selftest.BUNDLE}/.MainActivity")
        walk(phone, said, control, sys.argv[2] if len(sys.argv) == 3 else None)
    finally:
        server.terminate()
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main()
