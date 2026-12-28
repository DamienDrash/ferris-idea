#!/usr/bin/env python3
"""A Git server over TLS on this Mac for the phone apps' tests (SPEC-0326 v15, AK-93 and AK-94).

It makes a certificate authority, the certificates below it, a bare repository and a user with a
random token, all in one scratch folder, and answers with the real `git http-backend`. Nothing
listens beyond 127.0.0.1 and no key or token is in this repository.

usage: mobile-git-server.py <scratch folder> [<host name in the certificates>, default localhost]

It writes `server.json` into the folder once it listens: `url`, `user`, `token`, `control`,
`ca` (the authority's certificate, PEM), and `untrusted`, `expired`: the same repository behind a
certificate of an unknown authority and behind one that is out of date. A test trusts the
authority on a throwaway simulator (`xcrun simctl keychain <UDID> add-root-cert <ca>`) or
emulator, never in the app. `GET <control>/…` changes the server's side: `commit` adds a commit,
`decline` and `accept` switch a hook that refuses pushes with a text that repeats the token, and
`log` answers the messages on `main`, newest first. `chains` holds what each listener shows, for
tests of the platform's certificate check alone.

A desktop `git` that talks to it needs GIT_CONFIG_NOSYSTEM=1: the Git of macOS otherwise puts the
token into the login keychain.
"""
import base64
import gzip
import hmac
import json
import os
import re
import secrets
import ssl
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit

USER = "ada"
PEOPLE = {"GIT_AUTHOR_NAME": "Server", "GIT_AUTHOR_EMAIL": "server@example.invalid",
          "GIT_COMMITTER_NAME": "Server", "GIT_COMMITTER_EMAIL": "server@example.invalid",
          "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}


def run(*command, cwd=None, **more):
    return subprocess.run(command, cwd=cwd, check=True, capture_output=True, text=True,
                          env={**os.environ, **PEOPLE}, **more).stdout.strip()


def authority(folder, name):
    key, cert = os.path.join(folder, name + ".key"), os.path.join(folder, name + ".pem")
    run("openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-sha256", "-days", "30",
        "-subj", f"/CN=Ferris IDEA test {name}", "-keyout", key, "-out", cert)
    return key, cert


def leaf(folder, name, issuer, host, expired=False):
    """A server certificate as the phones' systems ask for one: SAN, server use, a short life."""
    key, request, cert, ext = (os.path.join(folder, name + end) for end in (".key", ".csr", ".pem", ".ext"))
    run("openssl", "req", "-new", "-newkey", "rsa:2048", "-nodes", "-subj", f"/CN={host}",
        "-keyout", key, "-out", request)
    with open(ext, "w") as f:
        f.write(f"subjectAltName=DNS:{host}\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n")
    if expired:
        # `x509` of the LibreSSL that macOS has knows no dates; `ca` does.
        config, new = os.path.join(folder, name + ".conf"), os.path.join(folder, name + "-ca")
        os.mkdir(new)
        open(os.path.join(new, "index"), "w").close()
        with open(os.path.join(new, "serial"), "w") as f:
            f.write(secrets.token_hex(8) + "\n")
        with open(config, "w") as f:
            f.write(f"[ca]\ndefault_ca=own\n[own]\ndatabase={new}/index\nnew_certs_dir={new}\n"
                    f"serial={new}/serial\ndefault_md=sha256\npolicy=any\n[any]\ncommonName=supplied\n")
        run("openssl", "ca", "-batch", "-notext", "-config", config, "-in", request, "-cert", issuer[1],
            "-keyfile", issuer[0], "-extfile", ext, "-out", cert,
            "-startdate", "20260101000000Z", "-enddate", "20260201000000Z")
    else:
        run("openssl", "x509", "-req", "-sha256", "-in", request, "-CA", issuer[1], "-CAkey", issuer[0],
            "-set_serial", str(secrets.randbits(62)), "-days", "20", "-extfile", ext, "-out", cert)
    return key, cert


def der(certificate):
    with open(certificate[1]) as f:
        return base64.b64encode(ssl.PEM_cert_to_DER_cert(f.read())).decode()


def repository(folder):
    bare, work = os.path.join(folder, "srv", "demo.git"), os.path.join(folder, "work")
    run("git", "init", "-q", "--bare", "-b", "main", bare)
    run("git", "config", "http.receivepack", "true", cwd=bare)
    run("git", "init", "-q", "-b", "main", work)
    run("git", "remote", "add", "origin", bare, cwd=work)
    with open(os.path.join(work, "README.md"), "w") as f:
        f.write("# Demo\n")
    run("git", "add", "-A", cwd=work)
    run("git", "commit", "-q", "-m", "first", cwd=work)
    run("git", "push", "-q", "origin", "main", cwd=work)
    return bare, work


def handler(folder, bare, work, token, controls):
    backend = os.path.join(run("git", "--exec-path"), "git-http-backend")
    right = "Basic " + base64.b64encode(f"{USER}:{token}".encode()).decode()
    turn = threading.Lock()
    hook = os.path.join(bare, "hooks", "pre-receive")

    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, *_):
            pass  # no request and so no credential in a log

        def answer(self, status, body=b"", headers=()):
            self.send_response(status)
            for name, value in headers:
                self.send_header(name, value)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def control(self, what):
            with turn:
                if what == "commit":
                    run("git", "fetch", "-q", "origin", cwd=work)
                    run("git", "reset", "-q", "--hard", "origin/main", cwd=work)
                    with open(os.path.join(work, "from-server.txt"), "a") as f:
                        f.write("a line of the server\n")
                    run("git", "add", "-A", cwd=work)
                    run("git", "commit", "-q", "-m", "from the server", cwd=work)
                    run("git", "push", "-q", "origin", "main", cwd=work)
                elif what == "decline":
                    with open(hook, "w") as f:
                        f.write(f'#!/bin/sh\necho "not today, {USER}:{token}" >&2\nexit 1\n')
                    os.chmod(hook, 0o700)
                elif what == "accept":
                    if os.path.exists(hook):
                        os.unlink(hook)
                elif what != "log":
                    return self.answer(404)
                self.answer(200, run("git", "log", "--format=%s", "main", cwd=bare).encode())

        def body(self):
            if "chunked" in self.headers.get("Transfer-Encoding", ""):
                data = b""
                while size := int(self.rfile.readline().split(b";")[0], 16):
                    data += self.rfile.read(size)
                    self.rfile.readline()
                self.rfile.readline()
            else:
                data = self.rfile.read(int(self.headers.get("Content-Length") or 0))
            return gzip.decompress(data) if self.headers.get("Content-Encoding") == "gzip" else data

        def serve(self):
            url, data = urlsplit(self.path), self.body()
            if controls and url.path.startswith("/control/"):
                return self.control(url.path.removeprefix("/control/"))
            if not hmac.compare_digest(self.headers.get("Authorization") or "", right):
                return self.answer(401, headers=[("WWW-Authenticate", 'Basic realm="test"')])
            env = {**os.environ, **PEOPLE, "GIT_PROJECT_ROOT": os.path.join(folder, "srv"),
                   "GIT_HTTP_EXPORT_ALL": "1", "REMOTE_USER": USER, "REMOTE_ADDR": "127.0.0.1",
                   "REQUEST_METHOD": self.command, "PATH_INFO": url.path, "QUERY_STRING": url.query,
                   "CONTENT_TYPE": self.headers.get("Content-Type") or "",
                   "CONTENT_LENGTH": str(len(data)),
                   "GIT_PROTOCOL": self.headers.get("Git-Protocol") or ""}
            with turn:
                out = subprocess.run([backend], input=data, env=env, capture_output=True).stdout
            head, _, rest = out.partition(b"\r\n\r\n")
            headers = [tuple(line.split(": ", 1)) for line in head.decode().split("\r\n") if ": " in line]
            status = next((int(v.split()[0]) for n, v in headers if n == "Status"), 200)
            self.answer(status, rest, [h for h in headers if h[0] not in ("Status", "Content-Length")])

        do_GET = do_POST = serve

    return Handler


def listen(answers, certificate):
    server = ThreadingHTTPServer(("127.0.0.1", 0), answers)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = ssl.TLSVersion.TLSv1_2
    context.load_cert_chain(certificate[1], certificate[0])
    # The handshake belongs to the connection's own thread, not to the one that accepts.
    server.socket = context.wrap_socket(server.socket, server_side=True, do_handshake_on_connect=False)
    server.handle_error = lambda *_: None  # a phone that refuses the certificate hangs up
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server.server_address[1]


def main():
    if len(sys.argv) not in (2, 3) or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    folder = os.path.abspath(sys.argv[1])
    host = sys.argv[2] if len(sys.argv) == 3 else "localhost"
    if not re.fullmatch(r"[a-z0-9.-]+", host):
        sys.exit("not a host name")
    os.makedirs(folder, mode=0o700)
    os.umask(0o077)
    token = "test-" + secrets.token_hex(16)
    trusted, unknown = authority(folder, "ca"), authority(folder, "unknown")
    bare, work = repository(folder)
    answers = handler(folder, bare, work, token, True)
    server = leaf(folder, "server", trusted, host)
    port = listen(answers, server)
    no_control = handler(folder, bare, work, token, False)
    others = {"untrusted": leaf(folder, "untrusted", unknown, host),
              "expired": leaf(folder, "expired", trusted, host, expired=True)}
    said = {"url": f"https://{host}:{port}/demo.git", "user": USER, "token": token,
            "second": f"https://{host}:{listen(no_control, server)}/demo.git",
            "control": f"https://{host}:{port}/control", "ca": trusted[1],
            "chains": {name: der(cert) for name, cert in {"trusted": server, **others}.items()},
            **{name: f"https://{host}:{listen(no_control, cert)}/demo.git" for name, cert in others.items()}}
    part = os.path.join(folder, "server.json.part")
    with open(part, "w") as f:
        json.dump(said, f)
    os.rename(part, os.path.join(folder, "server.json"))
    print("listening", flush=True)
    threading.Event().wait()


if __name__ == "__main__":
    main()
