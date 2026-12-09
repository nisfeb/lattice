#!/bin/sh
# Packs the release build for one target into what a release offers, as CI
# and the release workflow run it:
#   sh scripts/bundle/dist.sh <target> <out-dir>
# It builds target/<target>/release first (cargo build --release --locked).
# Linux gives a deb and an AppImage, by deb.sh and appimage.sh. macOS gives
# a dmg that holds lattice-rune.app (macapp.sh) beside the way to
# Applications, a .app.tar.gz for macOS self-updates, and a tar.gz of the
# program alone. When APPLE_SIGNING_IDENTITY is set, macOS artifacts are
# signed with Developer ID (hardened runtime + desktop/Entitlements.plist)
# and, when notarization credentials are present, notarized and stapled;
# otherwise they are signed ad hoc for local or CI verification. Windows
# gives a zip of the exe (and an NSIS installer when makensis is available).
# Every name carries the crate's own version.
set -eu
cd "$(dirname "$0")/../.."
target=$1
out=$2
mkdir -p "$out"
out=$(cd "$out" && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --locked --target "$target"
rel=target/$target/release

sign_macos_code() {
    _ent=$1
    _path=$2
    if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
        set -- --force --options runtime --timestamp
        if [ -n "$_ent" ]; then
            set -- "$@" --entitlements "$_ent"
        fi
        if [ -n "${APPLE_KEYCHAIN_PATH:-}" ]; then
            set -- "$@" --keychain "$APPLE_KEYCHAIN_PATH"
        fi
        codesign "$@" -s "$APPLE_SIGNING_IDENTITY" "$_path"
    else
        codesign --force -s - "$_path"
    fi
}

sign_macos_dmg() {
    _dmg=$1
    if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
        if [ -n "${APPLE_KEYCHAIN_PATH:-}" ]; then
            codesign --force --timestamp --keychain "$APPLE_KEYCHAIN_PATH" \
                -s "$APPLE_SIGNING_IDENTITY" "$_dmg"
        else
            codesign --force --timestamp -s "$APPLE_SIGNING_IDENTITY" "$_dmg"
        fi
        codesign --verify --strict "$_dmg"
    fi
}

can_notarize_macos() {
    [ -n "${APPLE_SIGNING_IDENTITY:-}" ] || return 1
    if [ -n "${APPLE_API_KEY:-}" ] && [ -n "${APPLE_API_ISSUER:-}" ] && [ -n "${APPLE_API_KEY_PATH:-}" ]; then
        return 0
    fi
    if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_PASSWORD:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ]; then
        return 0
    fi
    return 1
}

notarize_macos() {
    _artifact=$1
    _log_json=$(mktemp)
    if [ -n "${APPLE_API_KEY:-}" ]; then
        xcrun notarytool submit "$_artifact" \
            --key "$APPLE_API_KEY_PATH" \
            --key-id "$APPLE_API_KEY" \
            --issuer "$APPLE_API_ISSUER" \
            --wait --timeout 20m --output-format json > "$_log_json" || true
    else
        xcrun notarytool submit "$_artifact" \
            --apple-id "$APPLE_ID" \
            --password "$APPLE_PASSWORD" \
            --team-id "$APPLE_TEAM_ID" \
            --wait --timeout 20m --output-format json > "$_log_json" || true
    fi
    _status=$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d.get("status",""))' "$_log_json" 2>/dev/null || true)
    _sub_id=$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d.get("id",""))' "$_log_json" 2>/dev/null || true)
    if [ "$_status" != "Accepted" ]; then
        echo "dist.sh: notarization failed for $_artifact (status=${_status:-unknown}, id=${_sub_id:-none})" >&2
        cat "$_log_json" >&2
        if [ -n "$_sub_id" ]; then
            if [ -n "${APPLE_API_KEY:-}" ]; then
                xcrun notarytool log "$_sub_id" \
                    --key "$APPLE_API_KEY_PATH" \
                    --key-id "$APPLE_API_KEY" \
                    --issuer "$APPLE_API_ISSUER" >&2 || true
            else
                xcrun notarytool log "$_sub_id" \
                    --apple-id "$APPLE_ID" \
                    --password "$APPLE_PASSWORD" \
                    --team-id "$APPLE_TEAM_ID" >&2 || true
            fi
        fi
        rm -f "$_log_json"
        exit 1
    fi
    echo "notarized $_artifact (id=$_sub_id)"
    rm -f "$_log_json"
}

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
        entitlements=../desktop/Entitlements.plist
        rm -rf "$stage" && mkdir -p "$stage"
        cp "$rel/lattice-rune" "$stage/lattice-rune"
        strip "$stage/lattice-rune"
        fs_bin=${LATTICE_FS_BIN:-}
        if [ -z "$fs_bin" ] && [ -z "${LATTICE_FS_SKIP:-}" ] && [ -f "../lattice-fs-rs/Cargo.toml" ]; then
            cargo build --release --locked --manifest-path ../lattice-fs-rs/Cargo.toml --target "$target"
            cp "../lattice-fs-rs/target/$target/release/lattice-fs" "$stage/lattice-fs"
            strip "$stage/lattice-fs"
            fs_bin="$stage/lattice-fs"
        fi
        # Sign the standalone CLI binary on its own (without bundle Info.plist/CodeResources
        # sealed into it, and keeping library validation enabled) so untarring it passes
        # strict Gatekeeper verification.
        sign_macos_code "" "$stage/lattice-rune"
        codesign --verify --strict "$stage/lattice-rune"
        COPYFILE_DISABLE=1 tar -C "$stage" -czf "$out/lattice-rune-$version-macos-$arch.tar.gz" lattice-rune
        # Assemble .app and sign inside-out: only lattice-fs links macFUSE's libfuse and
        # needs disable-library-validation; lattice-rune.app keeps full library validation.
        LATTICE_FS_BIN=$fs_bin sh scripts/bundle/macapp.sh "$stage/lattice-rune" "$version" "$stage"
        if [ -x "$stage/lattice-rune.app/Contents/MacOS/lattice-fs" ]; then
            sign_macos_code "$entitlements" "$stage/lattice-rune.app/Contents/MacOS/lattice-fs"
        fi
        if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
            sign_macos_code "" "$stage/lattice-rune.app"
        else
            codesign --force --deep -s - "$stage/lattice-rune.app"
        fi
        codesign --verify --deep --strict "$stage/lattice-rune.app"
        if can_notarize_macos; then
            # Submit both lattice-rune.app and the standalone CLI binary together so Apple
            # records notarization tickets for both CDHashes in one round trip.
            rm -rf "$stage/notarize-in" && mkdir -p "$stage/notarize-in"
            cp -R "$stage/lattice-rune.app" "$stage/notarize-in/"
            cp "$stage/lattice-rune" "$stage/notarize-in/lattice-rune-cli"
            ditto -c -k "$stage/notarize-in" "$stage/notarize-app.zip"
            notarize_macos "$stage/notarize-app.zip"
            rm -rf "$stage/notarize-in" "$stage/notarize-app.zip"
            xcrun stapler staple "$stage/lattice-rune.app"
            xcrun stapler validate "$stage/lattice-rune.app"
        fi
        # Pack the stapled .app bundle for macOS self-updates.
        COPYFILE_DISABLE=1 tar -C "$stage" -czf "$out/lattice-rune-$version-macos-$arch.app.tar.gz" lattice-rune.app
        # the dmg: the stapled bundle, and Applications to drag it to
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
        sign_macos_dmg "$dmg"
        if can_notarize_macos; then
            notarize_macos "$dmg"
            xcrun stapler staple "$dmg"
            xcrun stapler validate "$dmg"
        fi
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
