#!/system/bin/sh
# localix-twin's golden Android settings, the macOS and Linux images' counterpart (docs/CONTRACT.md
# T60): run once, on a twin's first start, as adb's shell user, before the twin is ready. Dark,
# never asleep, and no lesson in writing with a stylus over the first field that is typed in. Every
# step is best effort and says what it did; the runner ignores how this ends, so nothing here can
# stop a twin.
say() { echo "golden: $*"; }

cmd uimode night yes >/dev/null 2>&1 && say "dark"
svc power stayon true >/dev/null 2>&1 &&
  settings put system screen_off_timeout 2147483647 && say "never asleep"
settings put secure stylus_handwriting_enabled 0 && say "no stylus lesson"
exit 0
