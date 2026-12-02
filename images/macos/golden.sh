#!/bin/sh
# localix-twin's golden macOS image: the settings every twin starts with. Runs as the guest's
# user (sudo without a password, as the image's setup leaves it), through the twin's agent:
#   twin put <twin> images/macos/wallpaper/localix.heic /tmp/localix.heic
#   twin put <twin> images/macos/golden.sh /tmp/golden.sh && twin sh <twin> -- 'sh /tmp/golden.sh'
# It can run again: every step sets a value or skips what is there.
set -u
say() { echo "golden: $*"; }

# Keys: no auto-repeat and no accent popup, so a key-up that arrives late repeats nothing.
defaults write -g ApplePressAndHoldEnabled -bool false
defaults write -g InitialKeyRepeat -int 300
defaults write -g KeyRepeat -int 300
say "keys: no auto-repeat"

# The look pictures are taken in: dark, no desktop widgets, no recent apps in the Dock.
defaults write -g AppleInterfaceStyle Dark
defaults write com.apple.WindowManager StandardHideWidgets -bool true
defaults write com.apple.WindowManager StageManagerHideWidgets -bool true
defaults write com.apple.WindowManager EnableStandardClickToShowDesktop -bool false
defaults write com.apple.dock show-recents -bool false
# WindowManager keeps its settings in memory and writes them back when it quits: it is stopped so
# it starts again reading these.
killall WindowManager 2>/dev/null
# The lab's wallpaper, the LOCALIX wordmark over dark ribbons (images/macos/wallpaper/localix.heic,
# 6144×3840, put in as /tmp/localix.heic beside this script), or black without it. System Events
# asks once whether twin may control it; the image's setup allows that, and clones keep the answer.
picture="/System/Library/Desktop Pictures/Solid Colors/Black.png"
if [ -f /tmp/localix.heic ] && sudo -n mkdir -p "/Library/Desktop Pictures" &&
  sudo -n install -m 644 /tmp/localix.heic "/Library/Desktop Pictures/Localix.heic"; then
  picture="/Library/Desktop Pictures/Localix.heic"
fi
osascript -e "tell application \"System Events\" to tell every desktop to set picture to \"$picture\"" >/dev/null 2>&1 ||
  say "wallpaper: System Events is not allowed yet; allow twin on the twin's screen, then run again"
say "look: dark, no widgets, the wallpaper ${picture##*/}"

# Never asleep, never a screen saver.
defaults -currentHost write com.apple.screensaver idleTime 0
sudo -n pmset -a sleep 0 displaysleep 0 disksleep 0 powernap 0 >/dev/null
say "power: never sleeps"

# No update downloads, checks or installs: a twin changes only when its image does.
sudo -n softwareupdate --schedule off >/dev/null 2>&1
for key in AutomaticDownload AutomaticCheckEnabled AutomaticallyInstallMacOSUpdates \
  CriticalUpdateInstall ConfigDataInstall; do
  sudo -n defaults write /Library/Preferences/com.apple.SoftwareUpdate "$key" -bool false
done
sudo -n defaults write /Library/Preferences/com.apple.commerce AutoUpdate -bool false
say "updates: off"

# Remote Login, for tools that want ssh (twin itself never needs it).
if sudo -n launchctl enable system/com.openssh.sshd 2>/dev/null &&
  sudo -n launchctl bootstrap system /System/Library/LaunchDaemons/ssh.plist 2>/dev/null; then
  say "ssh: on"
else
  sudo -n launchctl print system/com.openssh.sshd >/dev/null 2>&1 && say "ssh: on" || say "ssh: could not be turned on"
fi

# What the image's own preparation left behind.
sudo -n rm -f /Library/LaunchDaemons/ai.localix.twin.probe.plist /tmp/twin.new /tmp/twin-probe.txt
killall Dock WindowManager 2>/dev/null
say "done"
