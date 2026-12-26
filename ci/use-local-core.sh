#!/usr/bin/env bash
# Points the open-world dependencies at a sibling checkout (../open-world), so
# both repositories can change together. Undo with: ci/use-local-core.sh off
#
# The override lives in .cargo/config.toml, which is not committed. Commit
# Cargo.lock only with the override off, so it records the pinned revision.
set -euo pipefail
cd "$(dirname "$0")/.."
config=.cargo/config.toml

if [ "${1:-on}" = "off" ]; then
    rm -f "$config"
    echo "Using the pinned open-world revision."
    exit 0
fi

core="$(cd ../open-world && pwd)"
mkdir -p .cargo
{
    echo '[patch."https://github.com/hynding/open-world"]'
    for manifest in "$core"/crates/*/*/Cargo.toml; do
        name="$(basename "$(dirname "$manifest")")"
        echo "$name = { path = \"$(dirname "$manifest")\" }"
    done
} > "$config"
echo "Using open-world from $core."
