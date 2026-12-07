#!/bin/sh
# localix-twin's Linux image: the desktop (docs/CONTRACT.md T54). Runs as root through the twin's
# agent (`twin sh --sudo`). Xfce on X11 with LightDM logging twin in by itself: it draws quickly on
# the Virtualization framework's screen, which has no 3D. Only what a desktop needs, without
# recommends; no screen saver, no locker, no power manager, no update notifier are installed.
set -eu
export DEBIAN_FRONTEND=noninteractive
say() { echo "desktop: $*"; }

# apt's own lines go to a log in the guest; on failure its end is shown.
log=/var/log/twin-desktop.log
fail() { tail -30 "$log"; exit 1; }
apt-get update >"$log" 2>&1 || fail
apt-get install -y --no-install-recommends \
  xserver-xorg-core xserver-xorg-input-libinput x11-xserver-utils xauth dbus-x11 dbus-user-session \
  lightdm lightdm-gtk-greeter \
  xfce4-session xfwm4 xfce4-panel xfdesktop4 xfce4-settings xfconf xfce4-notifyd \
  thunar xfce4-terminal mousepad \
  adwaita-icon-theme gnome-themes-extra fonts-dejavu-core fonts-noto-core xdg-utils \
  libgl1-mesa-dri at-spi2-core >>"$log" 2>&1 || fail
say "Xfce, LightDM, X11"

mkdir -p /etc/lightdm/lightdm.conf.d
cat > /etc/lightdm/lightdm.conf.d/50-twin.conf <<'CONF'
[Seat:*]
autologin-user=twin
autologin-user-timeout=0
user-session=xfce
greeter-hide-users=false
CONF
groupadd -f -r autologin
gpasswd -a twin autologin >/dev/null
systemctl set-default graphical.target >/dev/null
say "twin logs in by itself"

# The panel's default layout, given before the first login: otherwise the panel asks which one.
conf=/home/twin/.config/xfce4/xfconf/xfce-perchannel-xml
mkdir -p "$conf"
cp /etc/xdg/xfce4/panel/default.xml "$conf/xfce4-panel.xml"
# Without its web-browser launcher (plugin 19): the image has no browser, and the launcher would
# open a chooser. A style profile's `packages` adds one.
sed -i '/<value type="int" value="19"\/>/d' "$conf/xfce4-panel.xml"
chown -R twin:twin /home/twin/.config
say "panel: the default layout without a browser launcher, no question"
