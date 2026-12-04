#!/bin/sh
# Runs inside the Debian container started by build-backends.sh: installs the cross toolchains from
# Debian packages and builds `ferris-idea-serve` for each of $TARGETS. The output lands in
# $OUT/<target>/ (default: dist/backends in the mounted source folder). With CHECK_ONLY=1 it runs
# `cargo check` only, for machines too small to link a release build.
set -eu

OUT=${OUT:-dist/backends}
apt-get update -q >/dev/null
apt-get install -y -q --no-install-recommends \
  gcc-aarch64-linux-gnu g++-aarch64-linux-gnu gcc-x86-64-linux-gnu g++-x86-64-linux-gnu \
  gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 cmake lld >/dev/null

export CARGO_TARGET_DIR=/tmp/backends-target
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc
# MinGW's POSIX thread model: Debian's default `x86_64-w64-mingw32-g++` (win32 model, GCC 12) has
# no `std::mutex`, which DuckDB of the `mcp` feature needs.
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
export CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix
export CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++
export CXX_x86_64_unknown_linux_gnu=x86_64-linux-gnu-g++
export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix
# The C++ parts link libstdc++ statically: a Windows host has no libstdc++-6.dll (nor the
# libgcc_s_seh-1.dll and libwinpthread-1.dll it needs), and the backend is one uploaded file (the
# same as libc++ for aarch64 below). `CXXSTDLIB` covers crates built with `cc`; DuckDB asks for
# `dylib=stdc++` itself on windows-gnu, so a folder with only the static `libstdc++.a`, searched
# first, makes that `-lstdc++` static too (checked 2026-12-04: without it the exe imported
# libstdc++-6.dll).
export CXXSTDLIB_x86_64_pc_windows_gnu=static=stdc++
mingw_static=/tmp/mingw-static-cxx
mkdir -p "$mingw_static"
ln -sf "$(x86_64-w64-mingw32-g++-posix -print-file-name=libstdc++.a)" "$mingw_static/libstdc++.a"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-L native=$mingw_static -C link-arg=-static-libgcc"

for t in $TARGETS; do
  rustup target add "$t" >/dev/null
  if [ "$t" = aarch64-pc-windows-gnullvm ]; then
    # llvm-mingw: a release of mstorsjo/llvm-mingw (Apache-2.0 with LLVM exception).
    if [ ! -d /opt/llvm-mingw ]; then
      arch=$(uname -m)
      url="https://github.com/mstorsjo/llvm-mingw/releases/download/$LLVM_MINGW_VERSION/llvm-mingw-$LLVM_MINGW_VERSION-ucrt-ubuntu-22.04-$arch.tar.xz"
      echo "fetching $url"
      apt-get install -y -q --no-install-recommends curl xz-utils >/dev/null
      curl -fsSL "$url" -o /tmp/llvm-mingw.tar.xz
      mkdir /opt/llvm-mingw
      tar -xJf /tmp/llvm-mingw.tar.xz -C /opt/llvm-mingw --strip-components=1
    fi
    PATH=/opt/llvm-mingw/bin:$PATH
    export CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER=aarch64-w64-mingw32-clang
    export CC_aarch64_pc_windows_gnullvm=aarch64-w64-mingw32-clang
    export CXX_aarch64_pc_windows_gnullvm=aarch64-w64-mingw32-clang++
    # The C++ parts of the dependencies (DuckDB and others of the `mcp` feature) link llvm-mingw's
    # libc++ statically: a Windows host has no libc++.dll, and the backend is one uploaded file
    # (fourth VM run, 2026-12-03: exit 0xC0000135 at start).
    export CXXSTDLIB_aarch64_pc_windows_gnullvm=static=c++
    libcxx_dir=$(dirname "$(aarch64-w64-mingw32-clang -print-file-name=libc++.a)")
    export CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-L native=$libcxx_dir"
  fi
  echo "== $t"
  # Every target with the host's MCP tools (`mcp.*`: search, terminals, runs; SPEC-0321 behaviour 2).
  features=
  if [ "${CHECK_ONLY:-0}" = 1 ]; then
    cargo check --locked -p ferris-idea-serve $features --target "$t"
    continue
  fi
  cargo build --locked --release -p ferris-idea-serve $features --target "$t"
  mkdir -p "$OUT/$t"
  case "$t" in
    *windows*)
      exe="$CARGO_TARGET_DIR/$t/release/ferris-idea-serve.exe"
      # The backend must start on a bare Windows host: no DLL of the C or C++ toolchain may be
      # imported (fourth VM run, 2026-12-03: libc++.dll, exit 0xC0000135).
      case "$t" in
        aarch64*) dump=llvm-objdump ;;
        *) dump=x86_64-w64-mingw32-objdump ;;
      esac
      toolchain_dlls=$("$dump" -p "$exe" | grep 'DLL Name' | grep -iE 'libstdc\+\+|libgcc|winpthread|libc\+\+|libunwind' || true)
      if [ -n "$toolchain_dlls" ]; then
        echo "$exe imports toolchain DLLs a Windows host does not have:" >&2
        echo "$toolchain_dlls" >&2
        exit 1
      fi
      cp "$exe" "$OUT/$t/" ;;
    *) cp "$CARGO_TARGET_DIR/$t/release/ferris-idea-serve" "$OUT/$t/" ;;
  esac
done
