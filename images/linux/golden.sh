#!/bin/sh
# localix-twin's golden Linux image: the settings every twin starts with, the macOS image's
# counterpart (docs/CONTRACT.md T54). Runs as root through the twin's agent (`twin sh --sudo`)
# once the desktop runs, with the lab's wallpaper put in beside it as /tmp/localix.jpg. Dark, the
# wallpaper, no desktop icons; never asleep, never blank, never locked; no notifications, no
# update checks or downloads, nothing that asks a question at the screen; a quick boot. It can
# run again: every step sets a value or skips what is there.
set -u
export DEBIAN_FRONTEND=noninteractive
say() { echo "golden: $*"; }
as_twin() { sudo -u twin -H env DISPLAY=:0 XAUTHORITY=/home/twin/.Xauthority \
  DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u twin)/bus" "$@"; }
xq() { as_twin xfconf-query --create "$@"; }

# The look pictures are taken in.
install -D -m 644 /tmp/localix.jpg /usr/share/backgrounds/localix.jpg
xq -c xsettings -p /Net/ThemeName -t string -s Adwaita-dark
xq -c xsettings -p /Net/IconThemeName -t string -s Adwaita
xq -c xsettings -p /Gtk/FontName -t string -s 'Noto Sans 10'
xq -c xfwm4 -p /general/theme -t string -s Default
xq -c xfwm4 -p /general/title_font -t string -s 'Noto Sans Bold 10'
xq -c xfce4-desktop -p /desktop-icons/style -t int -s 0
for p in $(as_twin xfconf-query -c xfce4-desktop -l | grep '/last-image$'); do
  xq -c xfce4-desktop -p "$p" -t string -s /usr/share/backgrounds/localix.jpg
  xq -c xfce4-desktop -p "${p%/last-image}/image-style" -t int -s 5
done
say "look: dark, the lab's wallpaper, no desktop icons"

# Keys: no auto-repeat, so a key-up that arrives late repeats nothing; never blank, never asleep.
mkdir -p /etc/X11/xorg.conf.d /etc/xdg/autostart
cat > /etc/X11/xorg.conf.d/10-twin.conf <<'CONF'
Section "ServerFlags"
  Option "BlankTime" "0"
  Option "StandbyTime" "0"
  Option "SuspendTime" "0"
  Option "OffTime" "0"
EndSection
CONF
cat > /etc/xdg/autostart/twin-screen.desktop <<'CONF'
[Desktop Entry]
Type=Application
Name=twin screen
Exec=sh -c "xset s off -dpms; xset r off"
NoDisplay=true
CONF
as_twin xset s off -dpms 2>/dev/null
as_twin xset r off 2>/dev/null
systemctl mask sleep.target suspend.target hibernate.target hybrid-sleep.target >/dev/null 2>&1
say "screen: never blank, never asleep; keys: no auto-repeat"

# No notifications on the screen, no session saved on logout, no tips.
xq -c xfce4-notifyd -p /do-not-disturb -t bool -s true
xq -c xfce4-session -p /general/SaveOnExit -t bool -s false
xq -c xfce4-session -p /general/PromptOnLogout -t bool -s false
say "quiet: no notifications, no saved session"

# No update checks, downloads or installs: a twin changes only when its image does.
apt-get purge -y -q unattended-upgrades update-notifier update-manager snapd >/dev/null 2>&1
systemctl disable --now apt-daily.timer apt-daily-upgrade.timer motd-news.timer \
  fwupd-refresh.timer man-db.timer >/dev/null 2>&1
cat > /etc/apt/apt.conf.d/20auto-upgrades <<'CONF'
APT::Periodic::Update-Package-Lists "0";
APT::Periodic::Unattended-Upgrade "0";
CONF
sed -i 's/^ENABLED=1/ENABLED=0/' /etc/default/motd-news 2>/dev/null
say "updates: off"

# A quick boot: no menu, no waiting for a network that is always there, no crash reporter.
mkdir -p /etc/default/grub.d
printf 'GRUB_TIMEOUT=0\nGRUB_TIMEOUT_STYLE=hidden\nGRUB_RECORDFAIL_TIMEOUT=0\n' > /etc/default/grub.d/90-twin.cfg
update-grub >/dev/null 2>&1
systemctl mask systemd-networkd-wait-online.service apport.service >/dev/null 2>&1
say "boot: no menu, no waits"

apt-get autoremove -y -q >/dev/null 2>&1
apt-get clean
say "done"
