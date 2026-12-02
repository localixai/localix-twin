#!/bin/sh
# localix-twin's lean macOS guest: turns off what a machine with no person, no Apple Account and
# no photos never needs, a group at a time (Siri and speech, Spotlight, widgets, Home, calls,
# photo and media analysis, suggestions, Apple Intelligence, Time Machine; asset downloads stay,
# as fonts, dictionaries and developer tools fetch through them). `image prepare` runs it as the
# guest's user after golden.sh and keeps it at /usr/local/share/localix-twin/lean.sh, where a
# style profile's `services` turns a group back on (docs/CONTRACT.md T43, T45):
#   sh lean.sh                 every group off (from the next boot)
#   sh lean.sh on spotlight …  those groups back on
# It can run again.
set -u
say() { echo "lean: $*"; }
uid=$(id -u)

# The groups and their user agents; a group's system part is in `system` below.
labels() {
  case "$1" in
    siri) echo com.apple.siriactionsd com.apple.assistantd com.apple.siriinferenced \
      com.apple.siri.localspeechrecognitionbridge.xpc com.apple.Siri.agent ;;
    spotlight) echo com.apple.corespotlightservice com.apple.managedcorespotlightd ;;
    widgets) echo com.apple.chronod com.apple.weatherd com.apple.newsd ;;
    home) echo com.apple.homed ;;
    calls) echo com.apple.telephonyutilities.callservicesd ;;
    photos) echo com.apple.mediaanalysisd com.apple.photoanalysisd com.apple.photolibraryd \
      com.apple.cloudphotod ;;
    suggestions) echo com.apple.suggestd com.apple.knowledge-agent com.apple.tipsd \
      com.apple.ScreenTimeAgent ;;
    intelligence) echo com.apple.generativeexperiencesd com.apple.intelligenceplatformd \
      com.apple.accessibility.axassetsd ;;
    timeMachine) echo ;;
    *) return 1 ;;
  esac
}
all="siri spotlight widgets home calls photos suggestions intelligence timeMachine"

# What a group changes beyond its agents, `off` or `on`.
system() {
  case "$1:$2" in
    spotlight:off) sudo -n mdutil -a -i off >/dev/null 2>&1 ;;
    spotlight:on) sudo -n mdutil -a -i on >/dev/null 2>&1 ;;
    siri:off) defaults write com.apple.assistant.support "Assistant Enabled" -bool false
      defaults write com.apple.Siri StatusMenuVisible -bool false ;;
    siri:on) defaults write com.apple.assistant.support "Assistant Enabled" -bool true ;;
    timeMachine:off) sudo -n tmutil disable 2>/dev/null ;;
    timeMachine:on) sudo -n tmutil enable 2>/dev/null ;;
  esac
  return 0
}

if [ "${1:-}" = on ]; then
  shift
  for g in "$@"; do
    list=$(labels "$g") || { echo "lean: no group $g (one of: $all)" >&2; exit 2; }
    for label in $list; do launchctl enable "gui/$uid/$label" 2>/dev/null; done
    system "$g" on
    say "$g on (its agents from the next login)"
  done
  exit 0
fi

for g in $all; do
  for label in $(labels "$g"); do launchctl disable "gui/$uid/$label" 2>/dev/null; done
  system "$g" off
done
sudo -n launchctl disable system/com.apple.triald.system 2>/dev/null
say "off: $all, and trials"
say "done (from the next boot)"
