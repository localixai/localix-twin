#!/bin/sh
# The first step after Setup Assistant: puts the agent in place and lets the image run without a
# person (sudo without a password, automatic login). Runs as root once, from a folder holding
# the guest's `twin` binary beside it; after it, everything goes through `twin sh`.
set -u
log() { echo "setup: $*"; }
mkdir -p /usr/local/bin && install -m 755 "$(dirname "$0")/twin" /usr/local/bin/twin && log "twin installed: $(/usr/local/bin/twin version 2>&1 | head -1)"
echo 'twin ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/twin && chmod 440 /etc/sudoers.d/twin && log "sudo without a password"
sysadminctl -autologin set -userName twin -password twin 2>&1 | sed 's/^/setup: autologin: /'
pmset -a sleep 0 displaysleep 0 disksleep 0 && log "no sleep"
softwareupdate --schedule off >/dev/null 2>&1
defaults write /Library/Preferences/com.apple.SoftwareUpdate AutomaticDownload -bool false
defaults write /Library/Preferences/com.apple.SoftwareUpdate AutomaticallyInstallMacOSUpdates -bool false
defaults write /Library/Preferences/com.apple.commerce AutoUpdate -bool false
log "no automatic updates"
cat > /Library/LaunchAgents/ai.localix.twin.agent.plist <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>ai.localix.twin.agent</string>
  <key>ProgramArguments</key><array>
    <string>/usr/local/bin/twin</string><string>guest</string><string>serve</string>
    <string>--listen</string><string>vsock:7000</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardErrorPath</key><string>/tmp/twin-agent.log</string>
</dict></plist>
PLIST
chmod 644 /Library/LaunchAgents/ai.localix.twin.agent.plist && log "agent installed as a LaunchAgent (vsock:7000)"
sudo -u twin defaults -currentHost write com.apple.screensaver idleTime 0
sudo -u twin launchctl bootstrap gui/$(id -u twin) /Library/LaunchAgents/ai.localix.twin.agent.plist 2>&1 | sed 's/^/setup: launchctl: /'
log "done"
