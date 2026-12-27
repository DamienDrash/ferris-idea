"""The check of the notices refuses a page on which any one entry is missing (SPEC-0390 AK-24). Run by build.sh."""
import pathlib
import re
import subprocess
import sys
import tempfile

here = pathlib.Path(__file__).resolve().parent.parent
page = (here / "parts/notices.html").read_text("utf-8")
entries = re.findall(r"<details>.*?</details>\n", page, re.S)
assert len(entries) > 40, len(entries)
# One of each kind: a package, C code inside one, a part of the desktop's files, one of the standard library.
for name in ["tree-sitter-java ", "rusqlite ", "SQLite, ", "musl ", "IntelliJ ", "Nord ", "Rust standard ", "dlmalloc "]:
    entry = next(e for e in entries if e.startswith("<details><summary>" + name))
    with tempfile.NamedTemporaryFile("w", suffix=".html", encoding="utf-8") as short:
        short.write(page.replace(entry, ""))
        short.flush()
        got = subprocess.run([sys.executable, "-I", here / "notices.py", "check", short.name, *sys.argv[1:]], capture_output=True, text=True)
    assert got.returncode and "not on the page: " + name in got.stderr, (name, got.stderr)
print(f"notices: ok, {len(entries)} entries")
