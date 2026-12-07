#!/bin/sh
# localix-twin's Linux image, last step before it is kept (docs/CONTRACT.md T54): runs as root
# through the twin's agent. Every clone must be its own machine: the machine identifier is emptied
# (systemd makes a new one at the clone's first boot, and DHCP gives it its own address), and so
# are the logs and what cloud-init kept.
set -u
rm -rf /var/lib/cloud/instances /var/lib/cloud/instance /var/log/cloud-init*.log /var/log/twin-seed.log
journalctl --rotate >/dev/null 2>&1
journalctl --vacuum-time=1s >/dev/null 2>&1
truncate -s 0 /etc/machine-id
rm -f /var/lib/dbus/machine-id
ln -s /etc/machine-id /var/lib/dbus/machine-id
sync
echo "finish: a new machine identifier at each clone's first boot"
