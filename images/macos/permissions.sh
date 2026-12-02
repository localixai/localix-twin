#!/bin/sh
# Asks, in one go, for every permission the twin's agent needs on its own screen, so an image holds
# them and its clones never ask (docs/CONTRACT.md T41): Automation of System Events and of Finder,
# Accessibility, and Screen & System Audio Recording with its "bypass the private window picker"
# follow-up. macOS asks a person for each on the screen; nothing here grants one. Runs as the
# guest's user through the agent, while an image is made, in the background so the host can
# answer the dialogs as they come (the password is the guest user's, `twin` in the lab's images):
#   twin put <twin> images/macos/permissions.sh /tmp/permissions.sh
#   twin sh <twin> --timeout 900000 -- 'sh /tmp/permissions.sh' &
#   twin screenshot <twin>, twin click <twin> … on each dialog, then `twin permissions <twin>`
# Every request comes from a program the agent starts, so macOS asks on the agent's behalf. It can
# run again: what is allowed already asks nothing; run it until `twin permissions` shows each
# allowed, then make the image. A new agent binary (another build of twin) is asked anew.
set -u
say() { echo "permissions: $*"; }

# Automation: the first Apple event to an app asks, and waits for the answer.
osascript -e 'tell application "System Events" to get name of first process' >/dev/null 2>&1 &&
  say "automation of System Events: allowed" || say "automation of System Events: not allowed"
osascript -e 'tell application "Finder" to get name of startup disk' >/dev/null 2>&1 &&
  say "automation of Finder: allowed" || say "automation of Finder: not allowed"

# Accessibility: a key through System Events needs it. Refused, macOS shows its dialog once and
# the switch for twin waits in System Settings, Privacy & Security, Accessibility.
osascript -e 'tell application "System Events" to key code 63' >/dev/null 2>&1 &&
  say "accessibility: allowed" || say "accessibility: not allowed; turn twin on in Privacy & Security, Accessibility"

# Screen recording: a first capture asks for it; once it is allowed, the next capture asks to
# bypass the private window picker, so run this again after allowing it.
if screencapture -x /tmp/twin-permissions.png >/dev/null 2>&1 && [ -s /tmp/twin-permissions.png ]; then
  say "screen recording: allowed"
else
  say "screen recording: not allowed; turn twin on in Privacy & Security, Screen & System Audio Recording"
fi
rm -f /tmp/twin-permissions.png
say "done; check with: twin permissions <twin>"
