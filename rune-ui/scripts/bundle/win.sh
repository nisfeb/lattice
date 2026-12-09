#!/bin/sh
# Builds target/bundle/lattice-rune-<version>-windows-<arch>-setup.exe via NSIS
# (win.nsi), bundling lattice-rune.exe and registering the HKCU\Software\Classes\urb
# URL protocol handler.
set -eu
cd "$(dirname "$0")/../.."
bin=${LATTICE_RUNE_BIN:-target/release/lattice-rune.exe}
arch=${LATTICE_ARCH:-x86_64}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=target/bundle
mkdir -p "$out"
if [ ! -f "$bin" ]; then
    echo "win.sh: binary not found at $bin" >&2
    exit 1
fi
if ! command -v makensis >/dev/null 2>&1; then
    echo "win.sh: makensis not found on PATH" >&2
    exit 1
fi
installer="$out/lattice-rune-$version-windows-$arch-setup.exe"
rm -f "$installer"
bin_abs="$(cd "$(dirname "$bin")" && pwd)/$(basename "$bin")"
out_abs="$(pwd)/$installer"
if command -v cygpath >/dev/null 2>&1; then
    bin_abs=$(cygpath -w "$bin_abs")
    out_abs=$(cygpath -w "$out_abs")
fi
makensis -V2 \
    -DVERSION="$version" \
    -DBIN_PATH="$bin_abs" \
    -DOUT_FILE="$out_abs" \
    scripts/bundle/win.nsi
echo "$installer"
