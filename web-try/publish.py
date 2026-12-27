"""Puts the page together: python3 -I publish.py <folder of parts>... <folder to publish>

Every file but the pages gets a hash of its content into its name, and the names in quotes in the others follow
(SPEC-0390 behaviour 29). Prints the compressed sizes and fails above 1.5 MB together (behaviour 19).
"""
import gzip
import hashlib
import pathlib
import re
import shutil
import sys

LIMIT = 1_500_000
*sources, target = map(pathlib.Path, sys.argv[1:])
files = {f.name: f for folder in sources for f in folder.iterdir() if f.is_file()}
done = {}


def published(name, above=()):
    """The name of a file on the server and its content, both after the files it names."""
    if name in above:
        sys.exit("publish.py: files name each other in a circle: " + " ".join([*above, name]))
    if name not in done:
        data = files[name].read_bytes()
        if name.endswith((".js", ".html")):
            def renamed(match):
                other = match[1]
                return f'"{published(other, (*above, name))[0]}"' if other in files else match[0]
            data = re.sub(r'"([\w-]+\.\w+)"', renamed, data.decode()).encode()
        stem, dot, kind = name.rpartition(".")
        done[name] = (name if kind == "html" else f"{stem}.{hashlib.sha256(data).hexdigest()[:10]}.{kind}", data)
    return done[name]


for name in sorted(files):
    published(name)
if target.exists():
    shutil.rmtree(target)
target.mkdir()
total = 0
for name, data in done.values():
    (target / name).write_bytes(data)
    size = len(gzip.compress(data, 9))
    total += size
    print(f"{size:8} {name}")
print(f"{total:8} together")
if total > LIMIT:
    sys.exit("publish.py: over 1.5 MB compressed")
