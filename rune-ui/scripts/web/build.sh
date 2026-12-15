#!/bin/sh
# Builds the browser version into target/web: app.js, app_bg.wasm and
# index.html, a folder any static host can serve.
#   sh scripts/web/build.sh          the release build
#   sh scripts/web/build.sh check    only whether it compiles for wasm32
# Uses local cargo (+1.98.0 when installed) + wasm32-unknown-unknown (+ matching
# wasm-bindgen for full builds) when available, and falls back to the Docker
# toolchain described in scripts/web/Dockerfile otherwise.
set -eu
cd "$(dirname "$0")/../.."
mode=${1:-build}

find_rune() {
    if [ -n "${RUNE_SRC:-}" ] && [ -f "$RUNE_SRC/scripts/web-build.sh" ]; then
        echo "$RUNE_SRC"
        return 0
    fi
    if [ -f "$HOME/.cache/rune-src/rune/scripts/web-build.sh" ]; then
        echo "$HOME/.cache/rune-src/rune"
        return 0
    fi
    for cand in "$HOME/.cargo/git/checkouts"/rune-*/*; do
        if [ -f "$cand/scripts/web-build.sh" ]; then
            echo "$cand"
            return 0
        fi
    done
    echo "${RUNE_SRC:-$HOME/.cache/rune-src/rune}"
}

pick_local_cargo() {
    if command -v rustup >/dev/null 2>&1 && rustup target list --installed --toolchain 1.98.0 2>/dev/null | grep -qx wasm32-unknown-unknown; then
        echo "+1.98.0"
        return 0
    fi
    if command -v rustup >/dev/null 2>&1 && rustup target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown; then
        echo "default"
        return 0
    fi
    return 1
}

export RUST_MIN_STACK="${RUST_MIN_STACK:-33554432}"
if [ "${USE_DOCKER:-0}" != "1" ] && tc=$(pick_local_cargo); then
    if [ "$mode" = check ]; then
        if [ "$tc" = "+1.98.0" ]; then
            cargo +1.98.0 check --lib --target wasm32-unknown-unknown --locked >&2
        else
            cargo check --lib --target wasm32-unknown-unknown --locked >&2
        fi
        exit 0
    fi
    wb_ver=$(python3 -c 'import tomllib; print(next(p["version"] for p in tomllib.load(open("Cargo.lock","rb"))["package"] if p["name"]=="wasm-bindgen"))')
    rune=$(find_rune)
    if command -v wasm-bindgen >/dev/null 2>&1 && [ "$(wasm-bindgen --version)" = "wasm-bindgen $wb_ver" ] && [ -f "$rune/scripts/web-build.sh" ]; then
        if [ "$tc" = "+1.98.0" ]; then
            export RUSTUP_TOOLCHAIN=1.98.0
        fi
        rm -rf target/web
        mkdir -p target/web
        bash "$rune/scripts/web-build.sh" lattice-rune --out target/web >&2
        python3 -c '
import pathlib, sys
p = pathlib.Path("target/web/index.html")
s = p.read_text()
old_imp = "import init from '\''./app.js'\'';"
new_imp = "import init, { boot } from '\''./app.js'\'';"
old_call = "await init();\n    document.querySelector('\''#status'\'').remove();"
new_call = "if (typeof WebAssembly.Suspending !== '\''function'\'') {\n        document.querySelector('\''#status'\'').innerHTML = '\''This browser lacks WebAssembly JSPI. <a href=\"/apps/lattice/app\">Open the classic web client</a>.'\'';\n    } else {\n        await init();\n        await boot();\n        document.querySelector('\''#status'\'').remove();\n    }"
if old_imp not in s or old_call not in s:
    sys.exit("build.sh: expected Rune index.html template markers not found")
s = s.replace(old_imp, new_imp, 1).replace(old_call, new_call, 1)
p.write_text(s)
'
        echo target/web
        exit 0
    fi
fi

rune=$(find_rune)
docker image inspect lattice-rune-web >/dev/null 2>&1 || docker build -q -t lattice-rune-web scripts/web >&2
name=lattice-rune-web-$$
trap 'docker rm -f "$name" >/dev/null 2>&1 || true' EXIT
docker run --name "$name" -e MODE="$mode" -e RUST_MIN_STACK="$RUST_MIN_STACK" \
    -v "$(cd .. && pwd):/src:ro" -v "$rune/scripts:/rune-scripts:ro" -v lattice-rune-web-cache:/cache \
    lattice-rune-web sh -ec '
    mkdir -p /cache/build/rune-ui /cache/build/ui-src/sheet /cache/build/ui-src/writer /cache/build/ui-src/scad /cache/build/desktop/ui-reader
    rm -rf /cache/build/rune-ui/src /cache/build/rune-ui/vendor
    cp -p /src/rune-ui/Cargo.toml /src/rune-ui/Cargo.lock /cache/build/rune-ui/
    cp -rp /src/rune-ui/src /src/rune-ui/vendor /cache/build/rune-ui/
    cp -p /src/ui-src/sheet/blank.fods /cache/build/ui-src/sheet/
    cp -p /src/ui-src/writer/blank.fodt /cache/build/ui-src/writer/
    cp -p /src/ui-src/scad/blank.scad /cache/build/ui-src/scad/
    cp -p /src/desktop/ui-reader/start.gmi /cache/build/desktop/ui-reader/
    cd /cache/build/rune-ui
    export CARGO_HOME=/cache/cargo CARGO_TARGET_DIR=/cache/target
    if [ "$MODE" = check ]; then
        cargo check --lib --target wasm32-unknown-unknown --locked
    else
        rm -rf /cache/web
        bash /rune-scripts/web-build.sh lattice-rune --out /cache/web
        rm -rf /out && cp -r /cache/web /out
    fi' >&2
if [ "$mode" != check ]; then
    rm -rf target/web
    mkdir -p target
    docker cp "$name:/out" target/web >&2
    python3 -c '
import pathlib, sys
p = pathlib.Path("target/web/index.html")
if not p.exists():
    sys.exit("build.sh: target/web/index.html missing")
s = p.read_text()
old_imp = "import init from '\''./app.js'\'';"
new_imp = "import init, { boot } from '\''./app.js'\'';"
old_call = "await init();\n    document.querySelector('\''#status'\'').remove();"
new_call = "if (typeof WebAssembly.Suspending !== '\''function'\'') {\n        document.querySelector('\''#status'\'').innerHTML = '\''This browser lacks WebAssembly JSPI. <a href=\"/apps/lattice/app\">Open the classic web client</a>.'\'';\n    } else {\n        await init();\n        await boot();\n        document.querySelector('\''#status'\'').remove();\n    }"
if old_imp not in s or old_call not in s:
    sys.exit("build.sh: expected Rune index.html template markers not found")
s = s.replace(old_imp, new_imp, 1).replace(old_call, new_call, 1)
p.write_text(s)
'
    echo target/web
fi
