"""Writes and checks the page of notices: every third-party part of the download with its licence (SPEC-0390
behaviour 28). Run by build.sh after the engine was built; reads the engine's lock file, the packages in the local
Cargo registry and what the Rust toolchain says about its standard library.

    python3 -I notices.py write <page> <folder with compiled packages>...
    python3 -I notices.py check <page> <folder with compiled packages>...
"""
import html
import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
FILE = re.compile(r"^(licen[sc]e|copying|notice|copyright)", re.I)
# Code of others inside a package: the package, what it is, its licence, and the file its text begins or is.
# "head" takes the comment the file begins with.
INSIDE = [
    ("sqlite-wasm-rs", "SQLite", "public domain", "sqlite3/sqlite3.h", "head"),
    ("sqlite-wasm-rs", "musl (parts of its C library)", "MIT", HERE / "notices/musl.txt", "file"),
    ("sqlite-wasm-rs", "smoothsort, in musl", "MIT", "shim/musl/stdlib/qsort.c", "head"),
    ("sqlite-wasm-rs", "printf by Marco Paland", "MIT", "shim/printf/printf.c", "head"),
    ("tree-sitter", "ICU headers", "Unicode-3.0", "src/unicode/LICENSE", "file"),
]
# What the desktop's files have from others (docs/legal/PROVENANCE.md, NOTICE).
DESKTOP = [
    ("IntelliJ IDEA Community (rules of editor commands, names of colours)", "Apache-2.0", "LICENSES/Apache-2.0.txt",
     "This software includes code from IntelliJ IDEA\nCopyright (C) JetBrains s.r.o.\nhttps://www.jetbrains.com/idea/\n\n"
     "The files that take from it were changed.\n\n"),
    ("Nord (palette of the themes)", "MIT", "crates/ui/themes/LICENSE-Nord.txt", ""),
]
# The crates of the standard library's own repository; its other parts are found by name.
STANDARD = set("std core alloc compiler_builtins panic_abort panic_unwind unwind proc_macro test std_detect sysroot "
               "rustc_std_workspace_core rustc_std_workspace_alloc rustc_std_workspace_std".split())


def stop(why):
    sys.exit("notices.py: " + why)


def run(*command):
    return subprocess.run(command, cwd=HERE / "engine", capture_output=True, text=True, check=True).stdout


def packages():
    """The packages of the lock file that are compiled into the module, as cargo describes them."""
    tree = run("cargo", "tree", "--locked", "--target", "wasm32-unknown-unknown", "-e", "normal,no-proc-macro",
               "--prefix", "none", "--format", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines()}
    known = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))["packages"]
    found = [p for p in known if (p["name"], "v" + p["version"]) in used]
    if len(found) != len(used):
        stop("cargo tree and cargo metadata name different packages")
    return sorted((p for p in found if p["source"]), key=lambda p: p["name"]), {p["name"] for p in found if not p["source"]}


def compiled(folders):
    """The crates that were compiled for the module, by their files."""
    names = {m[1] for folder in folders for f in pathlib.Path(folder).rglob("*.rlib") if (m := re.match(r"lib(.+)-[0-9a-f]+\.rlib", f.name))}
    if "std" not in names:
        stop("no compiled standard library in " + " ".join(folders))
    return names


def head(path):
    """The comment a C file begins with, without its signs."""
    out = []
    for line in path.read_text("utf-8").splitlines():
        if not re.match(r"\s*(//|/\*|\*)", line) and not (out and not line.strip()):
            break
        out.append(re.sub(r"^\s*(//+|/\*+|\*+/?)\s?|\*+/\s*$|^/{9,}$", "", line).rstrip())
        if line.rstrip().endswith("*/"):
            break
    text = "\n".join(out).strip()
    return text or stop(f"{path} does not begin with a notice")


def shipped(package):
    folder = pathlib.Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and FILE.match(f.name))
    # Offered under MIT or another licence, a package is used under MIT.
    if any(f.name == "LICENSE-MIT" for f in files):
        files = [f for f in files if f.name == "LICENSE-MIT" or f.name.upper().startswith("NOTICE")]
    if not files:
        files = [HERE / "notices" / (package["name"] + ".txt")]
        if not files[0].is_file():
            stop(f"{package['name']} {package['version']} ships no licence text: put its own into {files[0]}")
    return "\n\n".join(f.read_text("utf-8").strip() for f in files)


def standard(names):
    """The standard library and the packages inside it, from the toolchain's own notices."""
    docs = pathlib.Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust"
    page = (docs / "COPYRIGHT-library.html").read_text("utf-8")
    licences = [(docs / "licenses" / (name + ".txt")).read_text("utf-8").strip() for name in ("MIT", "Unicode-3.0", "LLVM-exception")]
    yield "Rust standard library", "MIT OR Apache-2.0, parts Unicode-3.0 and Apache-2.0 WITH LLVM-exception", \
        "The Rust Project Developers (see https://thanks.rust-lang.org)\n\n" + "\n\n".join(licences)
    for name in sorted(names):
        sections = re.findall(rf"<h3>[^<]*\b{name.replace('_', '[-_]')}-\d[^<]*</h3>(.*?)(?=<h3>|</body>)", page, re.S)
        text = HERE / "notices" / (name + ".txt")
        if not sections and text.is_file():
            yield f"{name} (in the Rust standard library)", "MIT", text.read_text("utf-8").strip()
            continue
        if not sections:
            stop(f"{name} was compiled for the module, but is neither in Cargo.lock nor in the notices of the standard library")
        section = sections[-1]  # the newest of several versions, which differ in nothing said here
        licence = re.search(r"License:</b>\s*([^<]*)", section)[1]
        texts = re.findall(r"<code>([^<]*)</code></summary>\s*<pre>(.*?)</pre>", section, re.S)
        texts = [t for t in texts if "MIT" in t[0].upper()] or texts
        if not texts:
            stop(f"the notices of the standard library have no text for {name}")
        yield f"{name} (in the Rust standard library)", html.unescape(licence), "\n\n".join(html.unescape(t[1]).strip() for t in texts)


def entries(folders):
    """All parts as (name, licence, text)."""
    found, own = packages()
    known = {p["name"].replace("-", "_") for p in found} | {name.replace("-", "_") for name in own} | {"ferris_idea_try"}
    for p in found:
        yield f"{p['name']} {p['version']}", p["license"], shipped(p)
        for package, what, licence, file, how in INSIDE:
            if package == p["name"]:
                path = pathlib.Path(p["manifest_path"]).parent / file
                yield f"{what}, in {package}", licence, head(path) if how == "head" else path.read_text("utf-8").strip()
    if gone := {i[0] for i in INSIDE} - {p["name"] for p in found}:
        stop(f"INSIDE names packages that are not in the module: {sorted(gone)}")
    for what, licence, file, before in DESKTOP:
        yield what, licence, before + (ROOT / file).read_text("utf-8").strip()
    yield from standard(compiled(folders) - known - STANDARD)


def title(name):
    return f"<summary>{html.escape(name)} "


def main(what, page, *folders):
    parts = list(entries(folders))
    page = pathlib.Path(page)
    if what == "check":
        text = page.read_text("utf-8")
        if missing := [name for name, _, licence in parts if title(name) not in text or html.escape(licence) not in text]:
            stop("not on the page: " + ", ".join(missing))
        return
    rows = "".join(f"<details>{title(name)}<span>{html.escape(licence)}</span></summary><pre>{html.escape(text)}</pre></details>\n"
                   for name, licence, text in parts)
    page.write_text((HERE / "page/notices.html").read_text("utf-8").replace("<!-- entries -->\n", rows), "utf-8")


main(*sys.argv[1:])
