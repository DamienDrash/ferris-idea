#!/usr/bin/env python3
"""Git of a project on an Android emulator against `mobile-git-server.py` over TLS (SPEC-0326 v15.2,
AK-93 and AK-94). The iPhone's side are the app's own unit and UI tests.

usage: mobile-git-selftest.py <adb serial of a throwaway emulator> [<screenshot.png>]

The debug app must be installed. The emulator (an image without Play, so `adb root` works) gets the
test's certificate authority into its system store for as long as it runs; the app itself has no
switch for it. Exits 0 only when every step says what it must and the token is in no file, no
message and no log of the app.
"""
import base64
import json
import os
import re
import shlex
import shutil
import ssl
import subprocess
import sys
import tempfile
import time
import urllib.request

BUNDLE = "dev.ferrisidea.mobile"
HERE = os.path.dirname(os.path.abspath(__file__))
STORE = "/system/etc/security/cacerts"
APEX = "/apex/com.android.conscrypt/cacerts"
EXPECTED = [
    (r"certificates trusted=true other-host=false unknown-authority=false expired=false rubbish=false none=false$",
     "the system trusts exactly the right certificate"),
    (r"clone untrusted: .*certificate.*No request was sent", "an unknown authority is refused"),
    (r"clone expired: .*certificate.*No request was sent", "an expired certificate is refused"),
    (r"clone without a token: sign-in: ", "a host that asks leads to the sign-in"),
    (r"clone with a wrong token: sign-in: .*refused", "a wrong token is named"),
    (r"cloned entries=.*README\.md", "clone"),
    (r"status main files=phone\.txt added$", "status"),
    (r"committed main, 1 to push$", "commit"),
    (r"push: 1 commit sent to origin/main", "push"),
    (r"fetched main, 1 to pull$", "fetch"),
    (r"pull: 1 commit from origin/main", "pull"),
    (r"pulled main file=true$", "the pulled file is there"),
    (r"declined: .*not today", "the server's reason of a declined push"),
    (r"stored true$", "the token is in the vault"),
    (r"stored false$", "the token is forgotten"),
    (r"PASS$", "the app's own verdict"),
]


def main():
    if len(sys.argv) not in (2, 3) or not sys.argv[1].startswith("emulator-"):
        sys.exit(__doc__)
    adb = [shutil.which("adb") or os.path.expanduser("~/Library/Android/sdk/platform-tools/adb"),
           "-s", sys.argv[1]]

    def device(command, check=True):
        return subprocess.run(adb + ["shell", command], check=check, capture_output=True, text=True).stdout

    folder = tempfile.mkdtemp(prefix="ferris-idea-git-")
    server = subprocess.Popen([sys.executable, "-I", os.path.join(HERE, "mobile-git-server.py"),
                               os.path.join(folder, "srv")])
    log = open(os.path.join(folder, "log"), "w+")
    reader = None
    try:
        path = os.path.join(folder, "srv", "server.json")
        for _ in range(120):
            if os.path.exists(path) or server.poll() is not None:
                break
            time.sleep(0.5)
        with open(path) as f:
            text = f.read()
        said = json.loads(text)
        trust(adb, device, said["ca"])
        for key in ("url", "untrusted", "expired"):
            port = re.search(r":(\d+)/", said[key]).group(1)
            subprocess.run(adb + ["reverse", f"tcp:{port}", f"tcp:{port}"], check=True, stdout=subprocess.DEVNULL)
        context = ssl.create_default_context(cafile=said["ca"])

        def control(what):
            with urllib.request.urlopen(f"{said['control']}/{what}", context=context) as answer:
                return answer.read().decode().splitlines()

        device(f"am force-stop {BUNDLE}")
        subprocess.run(adb + ["logcat", "-c"], check=True)
        reader = subprocess.Popen(adb + ["logcat", "-v", "raw", "-s", "FerrisIDEASelfTest:I", "AndroidRuntime:E"],
                                  stdout=log, stdin=subprocess.DEVNULL)
        # Without `ca`: a path of this Mac is no business of the app.
        given = base64.b64encode(json.dumps({k: v for k, v in said.items() if k != "ca"}).encode()).decode()
        device(f"am start -n {BUNDLE}/.MainActivity --es selftest_git {given}")
        lines, asked, leaks, start = [], set(), [], time.time()
        while time.time() - start < 240:
            time.sleep(0.5)
            with open(log.name) as f:
                lines = [line.strip() for line in f if "SELFTEST" in line or "FATAL" in line]
            for line in lines:
                step = line.removeprefix("SELFTEST ")
                if step in asked:
                    continue
                if step in ("server-commit", "server-decline"):
                    asked.add(step)
                    control(step.removeprefix("server-"))
                if step == "look":
                    asked.add(step)
                    secret = shlex.quote(said["token"])
                    leaks = device(f"grep -rlF {secret} /data/data/{BUNDLE}", check=False).split()
                    if len(sys.argv) == 3:
                        with open(sys.argv[2], "wb") as f:
                            subprocess.run(adb + ["exec-out", "screencap", "-p"], stdout=f, check=True)
            if any(line.endswith("PASS") or " FAIL" in line or "FATAL" in line for line in lines):
                break
        messages = control("accept")
        everything = subprocess.run(adb + ["logcat", "-d"], capture_output=True, text=True, errors="replace").stdout
        # Android itself logs the start of an activity, never its extras.
        logged = said["token"] in everything
        good = True
        for line in lines:
            print(line)
        for pattern, what in EXPECTED:
            seen = any(re.search(pattern, line) for line in lines)
            good = good and seen
            print(f"{what}: {seen}")
        print(f"the server has the commit and not the declined one: {messages[:2] == ['from the server', 'from the phone']}")
        print(f"files of the app with the token: {leaks}, the token in a log: {logged}")
        good = good and messages[:2] == ["from the server", "from the phone"]
        good = good and "look" in asked and not leaks and not logged
        print("RESULT", "PASS" if good else "FAIL")
        return 0 if good else 1
    finally:
        if reader:
            reader.terminate()
        server.terminate()
        log.close()
        shutil.rmtree(folder, ignore_errors=True)


def trust(adb, device, ca):
    """Puts `ca` into the emulator's system store, over a folder in memory, so a restart ends it."""
    subprocess.run(adb + ["root"], check=True, stdout=subprocess.DEVNULL)
    subprocess.run(adb + ["wait-for-device"], check=True)
    # Conscrypt looks for a certificate by this name.
    name = subprocess.run(["openssl", "x509", "-noout", "-subject_hash_old", "-in", ca], check=True,
                          capture_output=True, text=True).stdout.split()[0]
    copy = "/data/local/tmp/ferris-idea-cacerts"
    subprocess.run(adb + ["push", ca, f"/data/local/tmp/{name}.0"], check=True, stdout=subprocess.DEVNULL)
    device(f"""set -e
if ! mount | grep -q ' {STORE} type tmpfs'; then
  rm -rf {copy}; mkdir {copy}
  cp $(ls -d {APEX} 2>/dev/null || echo {STORE})/* {copy}/
  mount -t tmpfs tmpfs {STORE}
  cp {copy}/* {STORE}/
  rm -rf {copy}
fi
mv /data/local/tmp/{name}.0 {STORE}/{name}.0
chown root:root {STORE}/*
chmod 644 {STORE}/*
chcon u:object_r:system_security_cacerts_file:s0 {STORE}/* || chcon u:object_r:system_file:s0 {STORE}/*
if [ -d {APEX} ]; then
  for pid in 1 $(pidof zygote64 zygote); do
    nsenter --mount=/proc/$pid/ns/mnt -- mount --bind {STORE} {APEX}
  done
fi""")


if __name__ == "__main__":
    sys.exit(main())
