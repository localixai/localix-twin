#!/bin/sh
# localix-twin's developer macOS image, on top of the golden one: Xcode's command line tools,
# Homebrew, and the usual toolchains. Runs as the guest's user through the twin's agent:
#   twin put <twin> images/macos/dev.sh /tmp/dev.sh
#   twin sh <twin> --timeout 3600000 -- 'sh /tmp/dev.sh'
# It can run again: what is installed is skipped.
set -eu
say() { echo "dev: $*"; }

# Xcode's command line tools, without the dialog: the in-progress file makes softwareupdate
# offer them.
if ! xcode-select -p >/dev/null 2>&1; then
  flag=/tmp/.com.apple.dt.CommandLineTools.installondemand.in-progress
  sudo -n touch "$flag"
  label=$(softwareupdate -l 2>/dev/null |
    sed -n 's/^\* Label: \(Command Line Tools for Xcode.*\)$/\1/p' | sort -V | tail -1)
  [ -n "$label" ] || { echo "dev: softwareupdate offers no command line tools" >&2; exit 1; }
  say "installing $label"
  sudo -n softwareupdate -i "$label" --agree-to-license
  sudo -n rm -f "$flag"
fi
say "command line tools: $(xcode-select -p)"

# Homebrew, then its PATH for every login shell.
if [ ! -x /opt/homebrew/bin/brew ]; then
  say "installing Homebrew"
  NONINTERACTIVE=1 /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
fi
grep -q 'brew shellenv' "$HOME/.zprofile" 2>/dev/null ||
  echo 'eval "$(/opt/homebrew/bin/brew shellenv)"' >> "$HOME/.zprofile"
eval "$(/opt/homebrew/bin/brew shellenv)"
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_ENV_HINTS=1
grep -q HOMEBREW_NO_ANALYTICS "$HOME/.zprofile" ||
  echo 'export HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_ENV_HINTS=1' >> "$HOME/.zprofile"

# The toolchains.
brew install git node pnpm python uv oven-sh/bun/bun jq ripgrep fd gh
brew cleanup --prune=all >/dev/null 2>&1
rm -rf "$HOME/Library/Caches/Homebrew"

say "git $(git --version | awk '{print $3}'), node $(node --version), npm $(npm --version), pnpm $(pnpm --version)"
say "bun $(bun --version), $(python3 --version), uv $(uv --version | awk '{print $2}')"
say "jq $(jq --version), rg $(rg --version | head -1 | awk '{print $2}'), fd $(fd --version | awk '{print $2}'), gh $(gh --version | head -1 | awk '{print $3}')"
say "done"
