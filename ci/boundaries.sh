#!/usr/bin/env bash
# Enforces where third-party libraries may be named.
#
#   - Apps, composition and content crates and the pipeline depend only on ow-* and earth-* crates.
#     The one exception is wasm-bindgen in the browser client, which must be
#     in the crate that exports the start function (decision record 0002).
#   - Each third-party library is named by exactly one adapter crate.
#     Bevy is also named by the Avian physics adapter (decision record 0012).
#   - Every adapter crate is listed in docs/ports-and-adapters.md.
#   - There are no hosted workflow files.
set -euo pipefail
cd "$(dirname "$0")/.."
failed=0

# Prints the dependency names declared in a manifest.
dependencies() {
    awk '
        /^\[/ { in_deps = ($0 ~ /dependencies\]$/) ; next }
        in_deps && /^[A-Za-z0-9_-]+([ .]|=)/ { sub(/[ .=].*/, ""); print }
    ' "$1"
}

for manifest in apps/*/Cargo.toml crates/composition/*/Cargo.toml crates/content/*/Cargo.toml pipeline/*/Cargo.toml; do
    for name in $(dependencies "$manifest"); do
        case "$name" in
            ow-*|earth-*) ;;
            wasm-bindgen)
                if [ "$manifest" != "apps/client-web/Cargo.toml" ]; then
                    echo "$manifest names $name; only apps/client-web may"; failed=1
                fi ;;
            *) echo "$manifest names the third-party library $name; wrap it in an adapter crate"; failed=1 ;;
        esac
    done
done

# Libraries that several browser-facing adapters legitimately share: they
# are the browser's own interface, not a replaceable library.
shared="wasm-bindgen web-sys js-sys"
third_party="$(for manifest in crates/adapters/*/Cargo.toml; do
    for name in $(dependencies "$manifest"); do
        case "$name" in ow-*|earth-*) ;; *) echo "$name $manifest" ;; esac
    done
done | sort -u)"
# Avian keeps its bodies in Bevy's entity store, so the Avian adapter must
# name Bevy as well as the renderer does (decision record 0012). That one
# crate is let through; anywhere else a second naming still fails.
third_party="$(echo "$third_party" | grep -v '^bevy crates/adapters/earth-physics-avian/Cargo.toml$')"
for name in $(echo "$third_party" | awk '{print $1}' | sort | uniq -d); do
    case " $shared " in *" $name "*) continue ;; esac
    echo "$name is named by more than one adapter crate:"
    echo "$third_party" | awk -v n="$name" '$1 == n {print "  " $2}'
    failed=1
done

for adapter in crates/adapters/*/; do
    name="$(basename "$adapter")"
    if ! grep -q "\`$name\`" docs/ports-and-adapters.md; then
        echo "$name is not listed in docs/ports-and-adapters.md"; failed=1
    fi
done

if [ -d .github/workflows ]; then
    echo ".github/workflows exists; checks run from ci/check.sh only"; failed=1
fi

if [ "$failed" -ne 0 ]; then exit 1; fi
echo "no violations"
