#!/bin/sh
# The first step of a macOS image, as root (docs/CONTRACT.md T43): makes the user `twin` (password
# `twin`, an administrator) when there is none, logs it in by itself, puts the agent in place to
# start at login, and lets the image run without a person (sudo without a password, no sleep, no
# updates, no Setup Assistant, no background-item banners). `twin image prepare` writes it with
# the agent into /Users/Shared/localix-twin on a stopped fresh install and has it run once at the
# first boot; by hand it runs from any folder holding the guest's `twin` beside it, after Setup
# Assistant. It can run again.
set -u
here=$(cd "$(dirname "$0")" && pwd)
log() { echo "setup: $*"; }

# A first boot under `twin image prepare`: the system daemon that started this was rewritten in
# place to do so (it keeps its owner, root, that way); it is put back as it was.
first_boot=no
[ "${1:-}" = --first-boot ] && first_boot=yes
if [ -f "$here/postfixsetup.plist" ]; then
  cat "$here/postfixsetup.plist" > /Library/LaunchDaemons/com.apple.postfixsetup.plist
  rm -f "$here/postfixsetup.plist"
  log "the borrowed daemon is put back"
fi

if ! id twin >/dev/null 2>&1; then
  sysadminctl -addUser twin -fullName twin -password twin -admin 2>&1 | sed 's/^/setup: adduser: /'
  createhomedir -c -u twin >/dev/null 2>&1
  log "user twin made"
fi
touch /private/var/db/.AppleSetupDone

mkdir -p /usr/local/bin && install -m 755 "$here/twin" /usr/local/bin/twin && log "twin installed: $(/usr/local/bin/twin version 2>&1 | head -1)"
# lean.sh stays in the guest: a style profile's `services` turns its groups back on (T45).
if [ -f "$here/lean.sh" ]; then
  mkdir -p /usr/local/share/localix-twin && install -m 755 "$here/lean.sh" /usr/local/share/localix-twin/lean.sh
fi
echo 'twin ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/twin && chmod 440 /etc/sudoers.d/twin && log "sudo without a password"
sysadminctl -autologin set -userName twin -password twin 2>&1 | sed 's/^/setup: autologin: /'
# At the first boot sysadminctl may refuse (error 22) before the system is up: the same two
# things it writes, the user's name and the password `twin` obscured as macOS reads it.
if [ ! -s /etc/kcpassword ]; then
  printf '\011\376\073\115\322\333\033\203\320\350\340\067' > /etc/kcpassword
  chmod 600 /etc/kcpassword
  defaults write /Library/Preferences/com.apple.loginwindow autoLoginUser twin
fi
log "logs in as twin by itself"
pmset -a sleep 0 displaysleep 0 disksleep 0 powernap 0 && log "no sleep"
softwareupdate --schedule off >/dev/null 2>&1
for key in AutomaticDownload AutomaticCheckEnabled AutomaticallyInstallMacOSUpdates \
  CriticalUpdateInstall ConfigDataInstall; do
  defaults write /Library/Preferences/com.apple.SoftwareUpdate "$key" -bool false
done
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

# The user's own Setup Assistant (Apple Account, Siri, Screen Time, appearance and the rest)
# counts as seen, for this version of macOS.
uid=$(id -u twin)
# The folder is the user's: made here by root, it would be root's, and the user could keep no
# setting of their own (dark, widgets, the Dock).
install -d -o twin -g staff -m 700 /Users/twin/Library /Users/twin/Library/Preferences
prefs=/Users/twin/Library/Preferences/com.apple.SetupAssistant
version=$(sw_vers -productVersion)
build=$(sw_vers -buildVersion)
for key in DidSeeCloudSetup DidSeeSiriSetup DidSeePrivacy DidSeeScreenTime DidSeeAppearanceSetup \
  DidSeeTrueTonePrivacy DidSeeTouchIDSetup DidSeeActivationLock DidSeeAccessibility \
  DidSeeApplePaySetup DidSeeSyncSetup DidSeeSyncSetup2 DidSeeTermsOfAddress DidSeeIntelligence \
  DidSeeLockdownMode DidSeeAvatarSetup DidSeeWalletSetup DidSeeiCloudLoginForStorageServices; do
  defaults write "$prefs" "$key" -bool true
done
for key in LastSeenCloudProductVersion LastSeenDiagnosticsProductVersion \
  LastSeenSiriProductVersion LastSeenIntelligenceProductVersion; do
  defaults write "$prefs" "$key" "$version"
done
defaults write "$prefs" LastSeenBuddyBuildVersion "$build"
defaults write "$prefs" SkipFirstLoginOptimization -bool true
chown twin:staff "$prefs.plist"
log "Setup Assistant seen"

# No "App Background Activity" banners: the agent that posts them is off for twin (golden.sh
# does it too, as the user, where this one cannot yet), so a new agent build never puts one in a
# picture.
launchctl disable "gui/$uid/com.apple.backgroundtaskmanagement.agent" 2>/dev/null

if [ "$first_boot" = yes ]; then
  log "done; restarting to log in"
  shutdown -r now
elif launchctl print "gui/$uid" >/dev/null 2>&1; then
  launchctl bootstrap "gui/$uid" /Library/LaunchAgents/ai.localix.twin.agent.plist 2>/dev/null
  log "done"
fi
