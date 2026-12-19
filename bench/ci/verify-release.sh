#!/bin/sh
# Checks a downloaded release: the folder given holds every file of the release (as `gh release
# download <tag> --dir <folder>` leaves them).
#
#   sh bench/ci/verify-release.sh <folder>
#
# 1. every line of SHA256SUMS and every per-file .sha256 matches the file beside it;
# 2. every file in SHA256SUMS has a build-provenance attestation made by this repo's release
#    workflow (`gh attestation verify`, which needs `gh` and a token in GH_TOKEN);
# 3. every archive holds LICENSE and THIRD-PARTY-NOTICES beside the binary;
# 4. install.sh, pointed at the folder, installs this machine's archive and the binary runs
#    `--version` (skipped, with a note, where no archive is made for the machine: Windows).
#
# PRESTO_REPO: the repository the attestations must come from (default marksmayo/presto).
set -eu

dir=${1:?usage: verify-release.sh <folder>}
repo=${PRESTO_REPO:-marksmayo/presto}
here=$(cd "$(dirname "$0")" && pwd)
install_sh="$here/../../install.sh"
dir=$(cd "$dir" && pwd)
cd "$dir"

fail() {
  echo "verify-release: $*" >&2
  exit 1
}

checksum() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum -c "$1"; else shasum -a 256 -c "$1"; fi
}

[ -f SHA256SUMS ] || fail "no SHA256SUMS in $dir"

echo "== checksums"
checksum SHA256SUMS || fail "SHA256SUMS does not match the files"
for f in presto-*.sha256; do
  checksum "$f" || fail "$f does not match its file"
done

echo "== attestations"
command -v gh >/dev/null 2>&1 || fail "gh is needed to verify attestations"
while read -r _ name; do
  gh attestation verify "$name" --repo "$repo" --signer-workflow "$repo/.github/workflows/release.yml" || fail "no valid attestation for $name"
done <SHA256SUMS

echo "== archive contents"
for a in presto-*.tar.gz presto-*.zip; do
  [ -f "$a" ] || continue
  case "$a" in
    *.tar.gz) listing=$(tar -tzf "$a") || fail "cannot list $a" ;;
    *) command -v unzip >/dev/null 2>&1 || fail "unzip is needed to list $a"; listing=$(unzip -Z1 "$a") || fail "cannot list $a" ;;
  esac
  for f in LICENSE THIRD-PARTY-NOTICES; do
    printf '%s\n' "$listing" | grep -qx "$f" || fail "$a has no $f"
  done
  echo "$a: LICENSE and THIRD-PARTY-NOTICES present"
done

echo "== install.sh"
case "$(uname -s)/$(uname -m)" in
  Linux/x86_64 | Linux/amd64) archive=presto-x86_64-unknown-linux-musl.tar.gz ;;
  Darwin/arm64 | Darwin/aarch64) archive=presto-aarch64-apple-darwin.tar.gz ;;
  *) archive="" ;;
esac
if [ -z "$archive" ]; then
  echo "no install.sh archive for $(uname -s)/$(uname -m); skipped (a Windows .zip is unpacked by hand)"
else
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  mkdir -p "$tmp/latest/download"
  cp "$archive" "$archive.sha256" "$tmp/latest/download/"
  PRESTO_RELEASE_BASE="file://$tmp" PRESTO_INSTALL_DIR="$tmp/bin" sh "$install_sh"
  say=$("$tmp/bin/presto" --version)
  echo "$tmp/bin/presto --version: $say"
  case "$say" in "presto "*) ;; *) fail "unexpected --version output: $say" ;; esac
fi
echo "release verified"
