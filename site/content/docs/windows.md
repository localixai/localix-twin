# Windows, by its screen

twin drives any machine whose screen speaks VNC, Windows included: screenshots, clicks, typing,
key combinations, waits and recordings work on it as on any twin. twin does not install Windows
and runs no agent inside it, so you set the machine up once yourself. This page does it with
Windows 11 on Arm under QEMU on Apple's hypervisor on this Mac; any VM with a VNC server, or a
PC on the network, is attached the same way (step 3).

## 1. What you need

- QEMU: `brew install qemu`.
- Windows 11 for Arm64 as an ISO, from Microsoft's download page
  (`https://www.microsoft.com/software-download/windows11arm64`).
- The virtio drivers for the network and the display, `virtio-win.iso` from the virtio-win
  project's stable downloads (0.1.302 is the one this page was tried with).

## 2. The machine

One folder holds it, with `virtio-win.iso` put in it. The disk is NVMe, which Windows Setup reads
with no extra driver; the screen is QEMU's VNC on this Mac's loopback, port 5905.

```sh
mkdir -p ~/VMs/win11 && cd ~/VMs/win11
qemu-img create -f qcow2 win11.qcow2 64G
truncate -s 64m vars.fd
cat > start.sh <<'EOF'
#!/bin/sh
# Starts the machine; with an ISO as $1, the installer comes with it.
cd "$(dirname "$0")"
media=""
[ -n "${1:-}" ] && media="-drive if=none,id=inst,media=cdrom,file=$1 -device usb-storage,drive=inst,bootindex=0
  -drive if=none,id=drv,media=cdrom,file=virtio-win.iso -device usb-storage,drive=drv"
exec qemu-system-aarch64 -name win11 -M virt,highmem=on -accel hvf -cpu host -smp 4 -m 6144 \
  -drive if=pflash,format=raw,readonly=on,file=/opt/homebrew/share/qemu/edk2-aarch64-code.fd \
  -drive if=pflash,format=raw,file=vars.fd \
  -device virtio-gpu-pci,xres=2560,yres=1600 -device qemu-xhci -device usb-kbd -device usb-tablet \
  -drive if=none,id=disk,file=win11.qcow2,format=qcow2,discard=unmap \
  -device nvme,drive=disk,serial=win,bootindex=1 $media \
  -nic user,model=virtio-net-pci \
  -vnc 127.0.0.1:5,password=on -monitor unix:monitor.sock,server,nowait
EOF
chmod +x start.sh
./start.sh ~/Downloads/Win11_arm64.iso
```

From another terminal, give the screen a password (at most 8 characters):

```sh
echo 'set_password vnc twin1234' | nc -U ~/VMs/win11/monitor.sock
```

## 3. Attach it

```sh
twin attach win --screen 'vnc://:twin1234@127.0.0.1:5905'
twin screenshot win
```

From here twin, or an agent through `twin mcp`, drives it: `twin click`, `twin type`, `twin key`
(`cmd` is the Windows key, `ctrl+c` is Control), `twin wait`, `twin record`.

Keep Windows' keyboard layout English (US). QEMU's screen turns each character into the key that
types it on a US keyboard, so another layout types some symbols wrong (on English (UK), `@` comes
out as `"` and `#` as `£`). Only ASCII can be typed: QEMU drops other characters (Cyrillic,
`é`), so text like that goes in through a file over SSH (section 5).

## 4. Install Windows

Through the attached screen. If the firmware says "Press any key to boot from CD", press one
(`twin key win space`). Choose "I don't have a product key" and an edition. If Setup says this PC
cannot run Windows 11, press Shift+F10 and run these, then close the window and go back one page:

```bat
reg add HKLM\SYSTEM\Setup\LabConfig /v BypassTPMCheck /t REG_DWORD /d 1 /f
reg add HKLM\SYSTEM\Setup\LabConfig /v BypassSecureBootCheck /t REG_DWORD /d 1 /f
reg add HKLM\SYSTEM\Setup\LabConfig /v BypassRAMCheck /t REG_DWORD /d 1 /f
```

When the first-run pages ask for a network, press Shift+F10, run `OOBE\BYPASSNRO`, and after the
restart choose "I don't have internet" and a local account. On the desktop, open PowerShell as
administrator and install the drivers from the virtio disc (its letter may differ); the network
comes up and the display takes any size:

```powershell
pnputil /add-driver D:\*.inf /subdirs /install
```

From then on start it with `./start.sh` (no ISO) and set the screen's password again after every
start.

## 5. Commands and files

twin runs no agent on Windows. Windows has an OpenSSH server built in; turn it on in PowerShell
as administrator, then forward a port to it by adding `,hostfwd=tcp:127.0.0.1:2222-:22` to the
`-nic` line of `start.sh`:

```powershell
Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0
Set-Service sshd -StartupType Automatic; Start-Service sshd
```

Then `ssh -p 2222 <user>@127.0.0.1` runs commands and `scp -P 2222` copies files.

To get back to a clean state quickly, shut Windows down and keep a snapshot of its disk:
`qemu-img snapshot -c clean win11.qcow2`; `qemu-img snapshot -a clean win11.qcow2` returns to it.
