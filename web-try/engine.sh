#!/bin/sh
# Builds the engine for the browser into web-try/parts/engine.wasm and checks it there.
# Needs, for the toolchain of rust-toolchain.toml, the target wasm32-unknown-unknown and the component llvm-tools
# (the archiver of macOS cannot read wasm objects), a clang that knows wasm32, and Node for the check.
set -eu
cd "$(dirname "$0")/engine"
headers=$(cargo metadata --locked --format-version 1 | python3 -I -c 'import json,sys,os
print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"]=="tree-sitter-language"))')
export CFLAGS_wasm32_unknown_unknown="-Oz -DNDEBUG -include $PWD/c/wchar.h -I$PWD/c -I$headers/wasm/include"
ar=$(ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-ar 2>/dev/null | head -1)
[ -x "$ar" ] || { echo "engine.sh: rustup component add llvm-tools" >&2; exit 1; }
export AR_wasm32_unknown_unknown="$ar"
cargo build --locked --release --target wasm32-unknown-unknown
mkdir -p ../parts
python3 -I exports.py "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/ferris_idea_try.wasm" ../parts/engine.wasm \
  memory start fault reserve call malloc calloc realloc free
node ../test/engine.mjs
