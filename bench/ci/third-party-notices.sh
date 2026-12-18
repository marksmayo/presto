#!/bin/sh
# Writes THIRD-PARTY-NOTICES: the licence of every crate the release binary is built from
# (cargo-about, from Cargo.lock), then what no crate carries: QuickJS and the Datafaker word
# lists (packaging/third-party-assets.md and the Datafaker licence file).
#
#   sh bench/ci/third-party-notices.sh <output file>
#
# Needs cargo-about (the release workflow installs a pinned version). The Android agent and the
# iOS agent are presto's own sources (MIT, see LICENSE) and bundle no other code.
set -eu

out=${1:?usage: third-party-notices.sh <output file>}
here=$(cd "$(dirname "$0")" && pwd)
root="$here/../.."
case "$out" in /*) ;; *) out="$PWD/$out" ;; esac

cd "$root"
cargo about generate --locked --manifest-path crates/presto/Cargo.toml -c about.toml about.hbs -o "$out"
cat packaging/third-party-assets.md crates/presto/src/datafaker/LICENSE >> "$out"
[ -s "$out" ] || { echo "third-party-notices: $out is empty" >&2; exit 1; }
echo "wrote $out ($(wc -l < "$out" | tr -d ' ') lines, $(grep -c '^- ' "$out") crate entries)"
