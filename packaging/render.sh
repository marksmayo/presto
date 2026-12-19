#!/bin/sh
# Fills the packaging templates for a release: the version and each archive's SHA-256, read from
# the `presto-<target>.<ext>.sha256` files the release publishes.
#
#   sh packaging/render.sh 0.1.0 [out-dir]     (out-dir defaults to packaging/out)
#
# PRESTO_RELEASE_BASE: where releases are served (default the project's GitHub releases); a
# folder of `download/v<version>/` files as file:// works for a trial. Winget wants the
# checksums in capitals, Homebrew in lowercase: both are written the way each expects.
set -eu

version=${1:?usage: render.sh <version> [out-dir]}
version=${version#v}
here=$(cd "$(dirname "$0")" && pwd)
out=${2:-$here/out}
base=${PRESTO_RELEASE_BASE:-https://github.com/marksmayo/presto/releases}

mkdir -p "$out/homebrew" "$out/winget"
rm -f "$out"/homebrew/* "$out"/winget/*
cp "$here"/homebrew/presto.rb "$out/homebrew/"
cp "$here"/winget/*.yaml "$out/winget/"

for target in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-apple-darwin aarch64-apple-darwin x86_64-pc-windows-msvc aarch64-pc-windows-msvc; do
  case "$target" in *windows*) ext=zip ;; *) ext=tar.gz ;; esac
  sum=$(curl -fsSL "$base/download/v$version/presto-$target.$ext.sha256" | cut -d ' ' -f 1) || { echo "render: no checksum for $target" >&2; exit 1; }
  [ ${#sum} -eq 64 ] || { echo "render: the checksum for $target is not a SHA-256: $sum" >&2; exit 1; }
  key=$(echo "$target" | tr 'a-z-' 'A-Z_')
  case "$target" in
    *windows*) value=$(echo "$sum" | tr 'a-f' 'A-F') ;;
    *) value=$sum ;;
  esac
  sed -i.bak "s/@SHA256_$key@/$value/g" "$out"/homebrew/presto.rb "$out"/winget/*.yaml
done
sed -i.bak -e "s/@VERSION@/$version/g" -e "s/@RELEASE_DATE@/$(date -u +%Y-%m-%d)/g" "$out"/homebrew/presto.rb "$out"/winget/*.yaml
rm -f "$out"/homebrew/*.bak "$out"/winget/*.bak
if grep -l '@[A-Z0-9_]*@' "$out"/homebrew/* "$out"/winget/*; then echo "render: a placeholder is left unfilled" >&2; exit 1; fi
echo "rendered presto $version into $out"
