#!/bin/sh
# Installs localix-twin on a Mac with Apple silicon and macOS 15 or newer: the latest signed and
# notarized release, checked against its SHA-256, into ~/.local/bin (or $TWIN_INSTALL_DIR).
#
#   curl -fsSL https://raw.githubusercontent.com/localixai/localix-twin/main/install.sh | sh
#
# Run it again to update. Nothing is written until the download is whole and checked.
set -eu

base=${TWIN_INSTALL_BASE:-https://github.com/localixai/localix-twin/releases/latest/download}
dir=${TWIN_INSTALL_DIR:-$HOME/.local/bin}
file=twin-macos-arm64.tar.gz
fail() { echo "twin: $*" >&2; exit 1; }

main() {
  [ "$(uname -s)" = Darwin ] || fail "twin runs on macOS only"
  # hw.optional.arm64 tells the machine even from a shell under Rosetta, where uname says x86_64.
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = 1 ] || fail "twin needs Apple silicon"
  os=$(sw_vers -productVersion)
  [ "${os%%.*}" -ge 15 ] || fail "twin needs macOS 15 or newer; this is $os"

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  curl -fsSL "$base/$file" -o "$tmp/$file" || fail "cannot download $base/$file"
  curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS" || fail "cannot download the checksums"
  want=$(awk -v f="$file" '$2 == f || $2 == "*" f { print $1 }' "$tmp/SHA256SUMS")
  got=$(shasum -a 256 "$tmp/$file" | awk '{ print $1 }')
  [ -n "$want" ] && [ "$want" = "$got" ] || fail "the download does not match its published SHA-256"

  mkdir "$tmp/new"
  tar -xzf "$tmp/$file" -C "$tmp/new"
  [ -x "$tmp/new/twin" ] || fail "the release holds no twin"
  mkdir -p "$dir"
  # Moved into place one by one: a twin that is running keeps the file it started from.
  for f in "$tmp"/new/*; do
    cp "$f" "$dir/.$(basename "$f").new"
    mv -f "$dir/.$(basename "$f").new" "$dir/$(basename "$f")"
  done
  echo "installed $("$dir/twin" version) in $dir"

  case ":$PATH:" in
    *":$dir:"*) ;;
    *) printf 'add it to your PATH:\n  export PATH="%s:$PATH"\n' "$dir" ;;
  esac
  printf 'a first desktop:\n  twin create box --os linux && twin up box --wait && twin screenshot box -o box.png\n'
}

main "$@"
