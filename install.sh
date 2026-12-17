#!/bin/sh
# Installs presto: the latest release for this machine, or the one PRESTO_VERSION names.
#
#   curl -fsSL https://raw.githubusercontent.com/marksmayo/presto/main/install.sh | sh
#   PRESTO_VERSION=0.1.0 sh install.sh
#
# PRESTO_INSTALL_DIR: where the binary goes (default ~/.local/bin).
# PRESTO_RELEASE_BASE: where releases are served (default the project's GitHub releases).
# PRESTO_TARGET: the release's target, when this machine's cannot be told (testing).
set -eu

base=${PRESTO_RELEASE_BASE:-https://github.com/marksmayo/presto/releases}
dir=${PRESTO_INSTALL_DIR:-$HOME/.local/bin}

fail() {
  echo "presto install: $*" >&2
  exit 1
}

target=${PRESTO_TARGET:-}
if [ -z "$target" ]; then
  os=${PRESTO_UNAME_S:-$(uname -s)}
  arch=${PRESTO_UNAME_M:-$(uname -m)}
  case "$os/$arch" in
    Linux/x86_64 | Linux/amd64) target=x86_64-unknown-linux-musl ;;
    Linux/aarch64 | Linux/arm64) target=aarch64-unknown-linux-musl ;;
    Darwin/arm64 | Darwin/aarch64) target=aarch64-apple-darwin ;;
    Darwin/x86_64)
      # A shell running under Rosetta says x86_64 on an Apple silicon Mac: the arm build is right.
      if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
        target=aarch64-apple-darwin
      else
        target=x86_64-apple-darwin
      fi
      ;;
    *) fail "no release for $os on $arch (releases: Linux x86_64 and arm64, macOS arm64 and x86_64; on Windows use the .zip from the releases page)" ;;
  esac
fi

if [ -n "${PRESTO_VERSION:-}" ]; then
  url="$base/download/v${PRESTO_VERSION#v}"
else
  url="$base/latest/download"
fi
name="presto-$target.tar.gz"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# The real server: https only (a redirect to http is refused too), TLS 1.2 or later. A server
# named in PRESTO_RELEASE_BASE (a test's file:// folder) is the caller's own choice.
get() {
  if [ -n "${PRESTO_RELEASE_BASE:-}" ]; then
    curl -fsSL "$1" -o "$2"
  else
    curl -fsSL --proto '=https' --tlsv1.2 "$1" -o "$2"
  fi
}

get "$url/$name" "$tmp/$name" || fail "could not download $url/$name"
get "$url/$name.sha256" "$tmp/$name.sha256" || fail "could not download $url/$name.sha256"

want=$(cut -d ' ' -f 1 "$tmp/$name.sha256")
if command -v sha256sum >/dev/null 2>&1; then
  have=$(sha256sum "$tmp/$name" | cut -d ' ' -f 1)
elif command -v shasum >/dev/null 2>&1; then
  have=$(shasum -a 256 "$tmp/$name" | cut -d ' ' -f 1)
else
  fail "need sha256sum or shasum to check the download"
fi
[ "$want" = "$have" ] || fail "the download does not match its checksum (wanted $want, got $have)"

tar -xzf "$tmp/$name" -C "$tmp" presto
mkdir -p "$dir"
chmod +x "$tmp/presto"
# Moved into place, not copied over: a running presto keeps its inode.
mv -f "$tmp/presto" "$dir/presto"
echo "presto installed to $dir/presto"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "add $dir to your PATH" ;;
esac
