#!/system/bin/sh
# localix-twin's golden Android settings, the macOS and Linux images' counterpart (docs/CONTRACT.md
# T60): run once, on a twin's first start, as adb's shell user, before the twin is ready. Dark and
# never asleep. Every step is best effort and says what it did; the runner ignores how this ends,
# so nothing here can stop a twin.
say() { echo "golden: $*"; }

cmd uimode night yes >/dev/null 2>&1 && say "dark"
svc power stayon true >/dev/null 2>&1 &&
  settings put system screen_off_timeout 2147483647 && say "never asleep"
exit 0
