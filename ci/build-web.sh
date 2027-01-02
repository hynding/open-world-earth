#!/usr/bin/env bash
# Builds the browser client.
#
#   ci/build-web.sh          optimised build into apps/client-web/dist
#   ci/build-web.sh dev      faster, larger build into the same folder
#   ci/build-web.sh check    compile only, to prove the browser target builds
#
# Needs the wasm32-unknown-unknown target and, except for "check", the
# wasm-bindgen command at the version recorded in Cargo.lock:
#   cargo install wasm-bindgen-cli --version <that version> --locked
# The optimised build is much smaller with wasm-opt 120 or newer on the path:
#   npm install -g binaryen
set -euo pipefail
cd "$(dirname "$0")/.."

mode="${1:-release}"
target=wasm32-unknown-unknown
case "$mode" in
    check) cargo check --quiet --target "$target" -p earth-client-web; exit 0 ;;
    dev) profile=dev; folder=debug ;;
    release) profile=web-release; folder=web-release ;;
    *) echo "usage: ci/build-web.sh [dev|check]" >&2; exit 2 ;;
esac

wanted="$(awk '/^name = "wasm-bindgen"$/ {getline; gsub(/[^0-9.]/, ""); print; exit}' Cargo.lock)"
have="$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)"
if [ "$have" != "$wanted" ]; then
    echo "wasm-bindgen $wanted is needed (found: ${have:-none})." >&2
    echo "Install it with: cargo install wasm-bindgen-cli --version $wanted --locked" >&2
    exit 1
fi

# Every browser with WebGPU also has the 128-bit vector instructions.
export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128"
cargo build --target "$target" --profile "$profile" -p earth-client-web
out=apps/client-web/dist
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
    "target/$target/$folder/earth_client_web.wasm"
# Shrink the module. Old releases of wasm-opt break the function table that
# wasm-bindgen writes, so anything before version 120 is skipped.
if [ "$mode" = "release" ]; then
    optimiser_version="$(wasm-opt --version 2>/dev/null | awk '{print $3}' || true)"
    if [ "${optimiser_version:-0}" -ge 120 ]; then
        # It takes up to 40 minutes, so its result is kept, under a name made of what went in:
        # the module, the options and the optimiser's version. Only the newest is kept.
        module="$out/earth_client_web_bg.wasm"
        options=(-Os --strip-debug --strip-producers)
        came_from="$({ echo "$optimiser_version ${options[*]}"; cat "$module"; } | sha256sum | cut -c1-64)"
        kept="target/web-optimised"
        if [ -s "$kept/$came_from.wasm" ]; then
            echo "The module is the one optimised before; using that."
        else
            mkdir -p "$kept"
            wasm-opt "${options[@]}" -o "$kept/unfinished" "$module"
            find "$kept" -name '*.wasm' -delete
            mv "$kept/unfinished" "$kept/$came_from.wasm"
        fi
        cp "$kept/$came_from.wasm" "$module"
    else
        echo "wasm-opt 120 or newer not found (npm install -g binaryen); the module is left unoptimised." >&2
    fi
fi
cp apps/client-web/index.html "$out/"
ls -l "$out"
