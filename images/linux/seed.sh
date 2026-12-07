#!/bin/sh
# localix-twin's Linux image, first boot (docs/CONTRACT.md T54): runs as root from the seed disk
# cloud-init mounted at /mnt/seed. The user twin (password twin, sudo without a password), the
# agent (`twin guest serve` on vsock 7000, a system service that runs as twin, with the desktop
# session's display and bus), shared folders at /mnt/shared, and cloud-init off for good. Once
# the agent starts it announces itself to the host, and the host takes it from there.
set -eu
say() { echo "seed: $*"; }

if ! id twin >/dev/null 2>&1; then
  useradd --create-home --shell /bin/bash --groups sudo,adm,video,audio,input,plugdev twin
fi
echo 'twin:twin' | chpasswd
echo 'twin ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/90-twin
chmod 440 /etc/sudoers.d/90-twin
hostnamectl set-hostname twin 2>/dev/null || echo twin > /etc/hostname
say "user twin"

install -m 755 /mnt/seed/twin /usr/local/bin/twin
uid=$(id -u twin)
cat > /etc/systemd/system/twin-agent.service <<UNIT
[Unit]
Description=localix-twin guest agent
After=local-fs.target

[Service]
User=twin
WorkingDirectory=/home/twin
Environment=HOME=/home/twin DISPLAY=:0 XAUTHORITY=/home/twin/.Xauthority
Environment=XDG_RUNTIME_DIR=/run/user/$uid DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$uid/bus
ExecStart=/usr/local/bin/twin guest serve --listen vsock:7000
Restart=always
RestartSec=1

[Install]
WantedBy=multi-user.target
UNIT
echo vmw_vsock_virtio_transport > /etc/modules-load.d/twin-vsock.conf
modprobe vmw_vsock_virtio_transport 2>/dev/null || true
say "agent"

# Folders `twin up --share` gives, under /mnt/shared/<name>; nothing waits for them.
mkdir -p /mnt/shared
grep -q 'virtio-fs.automount' /etc/fstab ||
  echo 'com.apple.virtio-fs.automount /mnt/shared virtiofs rw,nofail 0 0' >> /etc/fstab
say "shared folders at /mnt/shared"

# The network of any clone: cloud-init's netplan matches this first boot's MAC address, and every
# clone gets a new one. DHCP on whatever wired card there is, identified by its own MAC address.
cat > /etc/netplan/90-twin.yaml <<'NET'
network:
  version: 2
  ethernets:
    wired:
      match:
        name: "en*"
      dhcp4: true
      dhcp-identifier: mac
NET
chmod 600 /etc/netplan/90-twin.yaml
rm -f /etc/netplan/50-cloud-init.yaml
echo 'network: {config: disabled}' > /etc/cloud/cloud.cfg.d/99-twin-network.cfg
say "network: DHCP on any wired card"

touch /etc/cloud/cloud-init.disabled
systemctl daemon-reload
systemctl enable --now twin-agent.service
say "done"
