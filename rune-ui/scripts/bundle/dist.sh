#!/bin/sh
# Packs the release build for one target into what a release offers, as CI
# and the release workflow run it:
#   sh scripts/bundle/dist.sh <target> <out-dir>
# It builds target/<target>/release first (cargo build --release --locked).
# Linux gives a deb and an AppImage, by deb.sh and appimage.sh. macOS gives
# a dmg that holds lattice-rune.app (macapp.sh) beside the way to
# Applications, and a tar.gz of the program alone. Both are signed ad hoc
# and neither is notarized, so a downloaded copy has to be let through
# Gatekeeper by hand. Windows gives a zip of the exe. Every name carries
# the crate's own version.
set -eu
cd "$(dirname "$0")/../.."
target=$1
out=$2
mkdir -p "$out"
out=$(cd "$out" && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --locked --target "$target"
rel=target/$target/release
case $target in
    x86_64-unknown-linux-gnu)
        fs_bin=${LATTICE_FS_BIN:-}
        if [ -z "$fs_bin" ] && [ -z "${LATTICE_FS_SKIP:-}" ] && [ -f "../lattice-fs-rs/Cargo.toml" ]; then
            cargo build --release --locked --manifest-path ../lattice-fs-rs/Cargo.toml --target "$target"
            fs_bin="../lattice-fs-rs/target/$target/release/lattice-fs"
        fi
        LATTICE_RUNE_BIN=$rel/lattice-rune LATTICE_FS_BIN=$fs_bin sh scripts/bundle/deb.sh
        LATTICE_RUNE_BIN=$rel/lattice-rune LATTICE_FS_BIN=$fs_bin sh scripts/bundle/appimage.sh
        cp "target/bundle/lattice-rune_${version}_amd64.deb" "target/bundle/lattice-rune-$version-x86_64.AppImage" "$out/"
        ;;
    *-apple-darwin)
        arch=${target%%-*}
        stage=target/dist-$target
        rm -rf "$stage" && mkdir -p "$stage"
        cp "$rel/lattice-rune" "$stage/lattice-rune"
        strip "$stage/lattice-rune"
        codesign --force -s - "$stage/lattice-rune"
        COPYFILE_DISABLE=1 tar -C "$stage" -czf "$out/lattice-rune-$version-macos-$arch.tar.gz" lattice-rune
        fs_bin=${LATTICE_FS_BIN:-}
        if [ -z "$fs_bin" ] && [ -z "${LATTICE_FS_SKIP:-}" ] && [ -f "../lattice-fs-rs/Cargo.toml" ]; then
            cargo build --release --locked --manifest-path ../lattice-fs-rs/Cargo.toml --target "$target"
            cp "../lattice-fs-rs/target/$target/release/lattice-fs" "$stage/lattice-fs"
            strip "$stage/lattice-fs"
            codesign --force -s - "$stage/lattice-fs"
            fs_bin="$stage/lattice-fs"
        fi
        # the bundle, signed as one thing after the program inside it
        LATTICE_FS_BIN=$fs_bin sh scripts/bundle/macapp.sh "$stage/lattice-rune" "$version" "$stage"
        codesign --force --deep -s - "$stage/lattice-rune.app"
        codesign --verify --deep --strict "$stage/lattice-rune.app"
        # tar.gz of the signed .app bundle for macOS self-updates
        COPYFILE_DISABLE=1 tar -C "$stage" -czf "$out/lattice-rune-$version-macos-$arch.app.tar.gz" lattice-rune.app
        # the dmg: the bundle, and Applications to drag it to
        rm -rf "$stage/dmg" && mkdir -p "$stage/dmg"
        cp -R "$stage/lattice-rune.app" "$stage/dmg/"
        ln -s /Applications "$stage/dmg/Applications"
        dmg=$out/lattice-rune-$version-macos-$arch.dmg
        rm -f "$dmg"
        # a runner's disk service is now and then busy for a moment
        n=0
        until hdiutil create -quiet -volname lattice-rune -srcfolder "$stage/dmg" -fs HFS+ -format UDZO -ov "$dmg"; do
            n=$((n + 1))
            [ "$n" -lt 4 ] || { echo "dist.sh: hdiutil could not make $dmg" >&2; exit 1; }
            sleep 5
        done
        ;;
    *-pc-windows-msvc)
        arch=${target%%-*}
        stage=target/dist-$target
        rm -rf "$stage" && mkdir -p "$stage"
        cp "$rel/lattice-rune.exe" "$stage/lattice-rune.exe"
        rm -f "$out/lattice-rune-$version-windows-$arch.zip"
        (cd "$stage" && 7z a -bso0 -bsp0 "$out/lattice-rune-$version-windows-$arch.zip" lattice-rune.exe)
        if command -v makensis >/dev/null 2>&1; then
            LATTICE_RUNE_BIN="$stage/lattice-rune.exe" LATTICE_ARCH="$arch" sh scripts/bundle/win.sh
            cp "target/bundle/lattice-rune-$version-windows-$arch-setup.exe" "$out/"
        fi
        ;;
    *)
        echo "dist.sh: no packing for $target" >&2
        exit 1
        ;;
esac
ls -l "$out"
