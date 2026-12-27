#!/bin/sh
# Builds the page into web-try/dist: static files, nothing else is needed to serve them. What the engine needs is
# said in engine.sh. The parts are made in web-try/parts; notices.py and publish.py say what they add and refuse.
set -eu
cd "$(dirname "$0")"
./engine.sh
cp ../docs/site/public/favicon.svg parts/
python3 -I - <<'P'
import json, pathlib
root = pathlib.Path("sample")
files = {p.relative_to(root).as_posix(): p.read_text("utf-8") for p in sorted(root.rglob("*")) if p.is_file()}
pathlib.Path("parts/sample.json").write_text(json.dumps(files, ensure_ascii=False), "utf-8")
P
# What was compiled for the module: the packages, and the standard library from there or from the toolchain.
compiled="${CARGO_TARGET_DIR:-engine/target}/wasm32-unknown-unknown/release"
standard=$(cd engine && rustc --print target-libdir --target wasm32-unknown-unknown)
for what in write check; do python3 -I notices.py "$what" parts/notices.html "$compiled" "$standard"; done
python3 -I test/notices.py "$compiled" "$standard"
python3 -I publish.py page parts dist
