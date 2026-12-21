#!/usr/bin/env bash
# CPython for the Android app's local mode (ROADMAP M17.3, SPEC-0379): the official python.org
# Android release at a pinned version, checked against pinned SHA-256 digests, laid out for Gradle.
#   scripts/fetch-android-python.sh                     fetch (once), check, lay out
#   scripts/fetch-android-python.sh --verify-signature  also check the release's Sigstore signature
#
# Downloads come only from python.org and the upstream projects' own repositories, at pinned
# versions and tags, into a folder of their own ($FERRIS_IDEA_DOWNLOADS, default
# ~/.cache/ferris-idea/downloads/python-android-<version>); nothing is installed on the system.
# The pinned digest of the release was taken after its Sigstore signature had been verified for the
# release manager's identity (hugo@python.org, issuer https://github.com/login/oauth) with
# sigstore-python 4.6.0, as python.org's Sigstore page asks; --verify-signature repeats that check
# with the same pinned tool in a throwaway virtual environment (needs `uv`).
#
# Output (ignored by Git), read by mobile/android/app/build.gradle.kts:
#   mobile/android/generated/python/jniLibs/arm64-v8a/   libpython3.15.so, OpenSSL and SQLite as
#       the release names them (lib*_python.so), and every extension module of the standard
#       library as libpyext_<module>.so, so that Android installs all executable code in the
#       app's native-library folder and nothing executable is written to the app's data
#   mobile/android/generated/python/assets/python/stdlib.zip   the standard library's Python
#       files, without the test suite, Tk, IDLE, ensurepip and the test extension modules
#   mobile/android/generated/python/assets/python/licenses/    the licence texts of CPython and
#       of every library the release contains (shown in the app's licences screen)
set -euo pipefail
cd "$(dirname "$0")/.."

version=3.15.3
abi=aarch64-linux-android
release="python-$version-$abi.tar.gz"
release_sha256=d15c5fd798d5e159754a75ac7a20af3915a6204f2afa49fbc82b49eb367dbdeb
bundle_sha256=d8b6632a8ecb41ae37d95f8466910b077ec5c4cfe93d2bbe9546b6b0a95042e5
base="https://www.python.org/ftp/python/$version"

# The libraries the release contains (its android.py pins bzip2-1.0.8, libffi-3.4.4,
# openssl-3.5.10, sqlite-3.53.4, xz-5.4.6 and zstd-1.6.0; expat 2.11.0 is CPython's own copy),
# each licence text from the project's repository at that release's tag. SQLite is in the public
# domain and has no licence text; its notice is written below.
licences=(
  "CPython-LICENSE.txt b0e25a78cffb43f4d92de8b61ccfa1f1f98ecbc22330b54b5251e7b6ba010231 https://raw.githubusercontent.com/python/cpython/v$version/LICENSE"
  "CPython-incorporated-software.rst 0d4c04850f7320219853c3c9d20cf9d2c6916524030e147f220f2b96b5ae8aeb https://raw.githubusercontent.com/python/cpython/v$version/Doc/license.rst"
  "OpenSSL-3.5.10-LICENSE.txt 7d5450cb2d142651b8afa315b5f238efc805dad827d91ba367d8516bc9d49e7a https://raw.githubusercontent.com/openssl/openssl/openssl-3.5.10/LICENSE.txt"
  "libffi-3.4.4-LICENSE.txt 2c9c2acb9743e6b007b91350475308aee44691d96aa20eacef8e199988c8c388 https://raw.githubusercontent.com/libffi/libffi/v3.4.4/LICENSE"
  "bzip2-1.0.8-LICENSE.txt c6dbbf828498be844a89eaa3b84adbab3199e342eb5cb2ed2f0d4ba7ec0f38a3 https://sourceware.org/git/?p=bzip2.git;a=blob_plain;f=LICENSE;hb=bzip2-1.0.8"
  "xz-5.4.6-COPYING.txt 29a1e305b2e34eefe5d4602d00cde1d528b71c5d9f2eec5106972cf6ddb6f73f https://raw.githubusercontent.com/tukaani-project/xz/v5.4.6/COPYING"
  "zstd-1.6.0-LICENSE.txt 7055266497633c9025b777c78eb7235af13922117480ed5c674677adc381c9d8 https://raw.githubusercontent.com/facebook/zstd/v1.6.0/LICENSE"
  "expat-2.11.0-COPYING.txt 31b15de82aa19a845156169a17a5488bf597e561b2c318d159ed583139b25e87 https://raw.githubusercontent.com/libexpat/libexpat/R_2_11_0/expat/COPYING"
)

cache="${FERRIS_IDEA_DOWNLOADS:-$HOME/.cache/ferris-idea/downloads}/python-android-$version"
mkdir -p "$cache"
chmod 700 "$cache"

fetch() { # name sha256 url: downloads once into the cache, always checks the digest
  local file="$cache/$1"
  if [ ! -f "$file" ] || ! echo "$2  $file" | shasum -a 256 -c - >/dev/null 2>&1; then
    curl -fsSL --proto '=https' --tlsv1.2 "$3" -o "$file.part"
    mv "$file.part" "$file"
  fi
  echo "$2  $file" | shasum -a 256 -c - >/dev/null || {
    echo "error: $1 does not match its pinned SHA-256; removed" >&2
    rm -f "$file"
    exit 1
  }
}

fetch "$release" "$release_sha256" "$base/$release"
fetch "$release.sigstore" "$bundle_sha256" "$base/$release.sigstore"
for entry in "${licences[@]}"; do
  read -r name sum url <<<"$entry"
  fetch "$name" "$sum" "$url"
done

if [ "${1:-}" = "--verify-signature" ]; then
  command -v uv >/dev/null || { echo "error: --verify-signature needs uv" >&2; exit 1; }
  venv="$(mktemp -d "${TMPDIR:-/tmp}/ferris-idea-sigstore.XXXXXX")"
  trap 'rm -rf "$venv"' EXIT
  UV_CACHE_DIR="$venv/cache" uv venv -q --python 3.13 "$venv/env"
  UV_CACHE_DIR="$venv/cache" uv pip install -q --python "$venv/env/bin/python" "sigstore==4.6.0"
  "$venv/env/bin/python" -m sigstore verify identity --bundle "$cache/$release.sigstore" \
    --cert-identity hugo@python.org --cert-oidc-issuer https://github.com/login/oauth \
    "$cache/$release"
fi

out=mobile/android/generated/python
rm -rf "$out"
work="$(mktemp -d "${TMPDIR:-/tmp}/ferris-idea-python.XXXXXX")"
trap 'rm -rf "$work" ${venv:+"$venv"}' EXIT
tar -xzf "$cache/$release" -C "$work" prefix/lib
lib="$work/prefix/lib"
stdlib="$lib/python${version%.*}"

libs="$out/jniLibs/arm64-v8a"
mkdir -p "$libs" "$out/assets/python/licenses"
cp "$lib/libpython${version%.*}.so" "$lib/libssl_python.so" "$lib/libcrypto_python.so" \
  "$lib/libsqlite3_python.so" "$libs/"
# Extension modules under names Android installs (lib*.so); the app's import hook maps a module's
# name to libpyext_<name>.so. Test modules and the examples (xx*) are left out.
for so in "$stdlib"/lib-dynload/*.so; do
  module="$(basename "$so")"
  module="${module%%.*}"
  case "$module" in
    _test* | _ctypes_test | _xxtestfuzz | xx*) continue ;;
  esac
  cp "$so" "$libs/libpyext_$module.so"
done

# The standard library as one zip, read by Python's zipimport.
(
  cd "$stdlib"
  zip -qr -X "$OLDPWD/$out/assets/python/stdlib.zip" . \
    -x 'lib-dynload/*' 'test/*' 'idlelib/*' 'tkinter/*' 'turtledemo/*' 'ensurepip/*' \
       '*/__pycache__/*' 'site-packages/*' 'config-*/*' 'LICENSE.txt'
)

for entry in "${licences[@]}"; do
  read -r name _ _ <<<"$entry"
  cp "$cache/$name" "$out/assets/python/licenses/$name"
done
cat >"$out/assets/python/licenses/SQLite-3.53.4-NOTICE.txt" <<'EOF'
SQLite 3.53.4 is in the public domain. Its authors have dedicated the code to the public domain
(https://sqlite.org/copyright.html); no licence is required to use, copy or distribute it.
EOF
cat >"$out/assets/python/licenses/README.txt" <<EOF
CPython $version for Android ($abi), the official python.org release
$base/$release
SHA-256 $release_sha256, Sigstore-signed by hugo@python.org.

It contains: CPython $version (PSF-2.0), OpenSSL 3.5.10 (Apache-2.0), SQLite 3.53.4 (public
domain), libffi 3.4.4 (MIT), bzip2 1.0.8 (bzip2-1.0.6), xz 5.4.6 liblzma (public domain),
zstd 1.6.0 (BSD-3-Clause), expat 2.11.0 (MIT), and the code CPython itself incorporates, listed with
its licences in CPython-incorporated-software.rst.
EOF
echo "python $version: $(ls "$libs" | wc -l | tr -d ' ') native libraries, stdlib.zip $(du -h "$out/assets/python/stdlib.zip" | cut -f1) -> $out"
