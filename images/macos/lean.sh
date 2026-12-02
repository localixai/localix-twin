#!/bin/sh
# localix-twin's lean macOS guest: turns off what a machine with no person, no Apple Account and
# no photos never needs (Siri and speech, Spotlight, widgets, Home, calls, photo and media
# analysis, suggestions, Apple Intelligence, Time Machine; asset downloads stay, as fonts,
# dictionaries and developer tools fetch through them). Runs as the guest's
# user, like golden.sh, after it; takes effect from the next boot:
#   twin put <twin> images/macos/lean.sh /tmp/lean.sh && twin sh <twin> -- 'sh /tmp/lean.sh'
# It can run again. `launchctl enable` with the same labels undoes it.
set -u
say() { echo "lean: $*"; }
uid=$(id -u)

# The user's agents: what the person at the screen would have used.
for label in \
  com.apple.siriactionsd com.apple.assistantd com.apple.siriinferenced \
  com.apple.siri.localspeechrecognitionbridge.xpc com.apple.Siri.agent \
  com.apple.corespotlightservice com.apple.managedcorespotlightd \
  com.apple.chronod com.apple.homed com.apple.telephonyutilities.callservicesd \
  com.apple.mediaanalysisd com.apple.photoanalysisd com.apple.photolibraryd \
  com.apple.cloudphotod com.apple.suggestd com.apple.knowledge-agent \
  com.apple.generativeexperiencesd com.apple.intelligenceplatformd \
  com.apple.accessibility.axassetsd com.apple.tipsd com.apple.weatherd \
  com.apple.newsd com.apple.ScreenTimeAgent; do
  launchctl disable "gui/$uid/$label" 2>/dev/null
done
say "agents: Siri, Spotlight UI, widgets, Home, calls, photos, suggestions off"

# The system's: indexing, trials, Time Machine.
sudo -n mdutil -a -i off >/dev/null 2>&1
sudo -n launchctl disable system/com.apple.triald.system 2>/dev/null
sudo -n tmutil disable 2>/dev/null
defaults write com.apple.assistant.support "Assistant Enabled" -bool false
defaults write com.apple.Siri StatusMenuVisible -bool false
say "system: no indexing, trials or Time Machine"
say "done (from the next boot)"
