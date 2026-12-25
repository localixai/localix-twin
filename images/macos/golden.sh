#!/bin/sh
# localix-twin's golden macOS image: the settings every twin starts with. Runs as the guest's
# user (sudo without a password, as the image's setup leaves it), through the twin's agent:
#   twin put <twin> images/macos/wallpaper/localix.heic /tmp/localix.heic
#   twin put <twin> images/macos/golden.sh /tmp/golden.sh && twin sh <twin> -- 'sh /tmp/golden.sh'
# It can run again: every step sets a value or skips what is there.
set -u
say() { echo "golden: $*"; }

# The user's preferences folder is theirs (an image whose setup made it as root keeps no setting).
prefs="$HOME/Library/Preferences"
if [ ! -O "$prefs" ] || [ ! -w "$prefs" ]; then
  sudo -n chown "$(id -un):staff" "$prefs" && sudo -n chmod 700 "$prefs" && say "preferences: made the user's"
fi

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
if [ "$(defaults read com.apple.WindowManager StandardHideWidgets 2>/dev/null)" != 1 ]; then
  say "look: the settings did not stick (is $prefs the user's?)"
  exit 1
fi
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
# macOS 26 still scans about two minutes after every boot whatever these keys say, and the
# daemons ignore `launchctl disable`; `image prepare` locks the follow-up store instead, so a scan
# cannot badge System Settings (docs/CONTRACT.md T43).
say "updates: off"

# Remote Login, for a person's own ssh (twin itself never needs it), by key alone: every image
# has the same password, and the guest is reachable from this Mac. sshd takes the first value it
# reads, so the file's name sorts before macOS's own.
if ! printf 'PasswordAuthentication no\nKbdInteractiveAuthentication no\n' |
  sudo -n tee /etc/ssh/sshd_config.d/000-twin.conf >/dev/null; then
  say "ssh: left off, password login could not be refused"
elif sudo -n launchctl enable system/com.openssh.sshd 2>/dev/null &&
  sudo -n launchctl bootstrap system /System/Library/LaunchDaemons/ssh.plist 2>/dev/null; then
  say "ssh: on, by key"
else
  sudo -n launchctl print system/com.openssh.sshd >/dev/null 2>&1 && say "ssh: on, by key" || say "ssh: could not be turned on"
fi

# No "App Background Activity" banner in pictures: macOS posts one whenever it notices a new
# background item, the agent's LaunchAgent among them (again after each new agent build), and it
# stays on screen until dismissed. The agent that posts them is off from the next login, and what
# is on screen is cleared through Accessibility (the agent has it in a prepared image, T43).
launchctl disable "gui/$(id -u)/com.apple.backgroundtaskmanagement.agent" 2>/dev/null
osascript >/dev/null 2>&1 <<'APPLESCRIPT' && say "notifications: cleared, no background-item banners" ||
on clear(e)
  tell application "System Events"
    repeat with a in (actions of e)
      if name of a contains "Clear All" or name of a contains "Close" then
        perform a
        return
      end if
    end repeat
    repeat with k in (UI elements of e)
      try
        my clear(k)
      end try
    end repeat
  end tell
end clear
tell application "System Events" to tell process "NotificationCenter"
  repeat with w in (get windows)
    try
      my clear(w)
    end try
  end repeat
end tell
APPLESCRIPT
  say "notifications: not cleared (the agent has no Accessibility); dismiss them on the screen"

# What the image's own preparation left behind.
sudo -n rm -f /Library/LaunchDaemons/ai.localix.twin.probe.plist /tmp/twin.new /tmp/twin-probe.txt
killall Dock WindowManager 2>/dev/null
say "done"
