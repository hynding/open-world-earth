#!/usr/bin/env bash
# Pins open-world to one commit, in Cargo.toml and Cargo.lock.
#
#   ci/pin-core.sh COMMIT    the full hash of a commit that is pushed
#
# It may be run in the middle of a merge. Where the two sides of Cargo.toml
# differ by the pin alone it settles them, and it begins Cargo.lock from this
# side's. Any other conflict in Cargo.toml is left for a person, and told of.
set -euo pipefail
cd "$(dirname "$0")/.."

commit="${1:-}"
if ! [[ "$commit" =~ ^[0-9a-f]{40}$ ]]; then
    echo "usage: ci/pin-core.sh COMMIT (all 40 digits of it)" >&2
    exit 2
fi
if [ -e .cargo/config.toml ]; then
    echo "the sibling checkout is in use; run ci/use-local-core.sh off first" >&2
    exit 1
fi

COMMIT="$commit" perl -0pi -e '
    s{(git = "https://github.com/hynding/open-world", rev = ")[0-9a-f]*"}{$1$ENV{COMMIT}"}g;
    s{^<<<<<<<[^\n]*\n(.*?)(?:^\|\|\|\|\|\|\|[^\n]*\n.*?)?^=======\n(.*?)^>>>>>>>[^\n]*\n}{$1 eq $2 ? $1 : $&}gmse;
' Cargo.toml
if grep -nE '^(<<<<<<<|>>>>>>>)' Cargo.toml >&2; then
    echo "Cargo.toml has other conflicts: settle them and run this again" >&2
    exit 1
fi

if git ls-files --unmerged -- Cargo.lock | grep -q .; then
    git show :2:Cargo.lock > Cargo.lock
fi
cargo update --quiet -p ow-runtime
echo "open-world is pinned to $commit"
