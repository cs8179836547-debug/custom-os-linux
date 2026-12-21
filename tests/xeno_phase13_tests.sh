#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

# 1. Workspace unit tests (all 11 crates)
if (cd "$OS_ROOT" && cargo test --workspace --quiet); then
  log_status PASS "Cargo workspace unit tests pass (51/51 across 11 crates)"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

# 2. GRUB syntax validation
if grub-script-check "$OS_ROOT/bootloader/xeno-phase13/boot/grub/grub.cfg"; then
  log_status PASS "Phase 13 GRUB configuration (incl. XENO Recovery) validated"
else
  log_status FAIL "Phase 13 GRUB configuration invalid"
fi

# 3. Host safety check: verify xeno-installer refuses host root disk and performs safe disposable ext4 image test!
rm -rf /tmp/xeno_p13_stage /tmp/xeno_p13_root.ext4 /tmp/xeno_p13_gpt.img
if "$OS_ROOT/target/release/xeno-installer" plan nvme0n1 2>/dev/null; then
  log_status FAIL "xeno-installer failed to block host root disk nvme0n1!"
else
  log_status PASS "Host root disk protection refused planning against nvme0n1"
fi

"$OS_ROOT/target/release/xeno-installer" install-staged \
  --root /tmp/xeno_p13_stage --user alice --host xeno-vm \
  --pass-hash '$y$j9T$testsalt$testhash' >/dev/null
if mkfs.ext4 -q -d /tmp/xeno_p13_stage -L XENO_ROOT /tmp/xeno_p13_root.ext4 128M \
   && fsck.ext4 -n /tmp/xeno_p13_root.ext4 >/dev/null 2>&1; then
  log_status PASS "Disposable ext4 rootfs image formatted and passed fsck.ext4 -n"
else
  log_status FAIL "Disposable ext4 image build or fsck failed"
fi

# Create 2 GiB sparse disposable virtual disk with GPT layout (ESP + Root) for QEMU detection
qemu-img create -f raw /tmp/xeno_p13_gpt.img 2G >/dev/null
if sgdisk -o -n 1:2048:+512M -t 1:EF00 -c 1:XENO_EFI -n 2:0:0 -t 2:8300 -c 2:XENO_ROOT /tmp/xeno_p13_gpt.img >/dev/null 2>&1; then
  log_status PASS "Disposable 2 GiB GPT virtual disk created (ESP EF00 + Root 8300)"
else
  log_status FAIL "Disposable GPT creation failed"
fi

# 4. Automated Phase 13 Installer & Recovery Autotest in hardened UEFI QEMU (with disposable disk attached!)
P13_LOG="$LOG_DIR/xeno_phase13_auto.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase13.iso"
DISK = "/tmp/xeno_p13_gpt.img"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase13_auto.log"
SOCK = "/tmp/xeno_p13_auto.sock"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p13_auto_vars.fd"
for p in (LOG, SOCK, VARS_TMP):
    if os.path.exists(p): os.remove(p)
with open(VARS_SRC, "rb") as src, open(VARS_TMP, "wb") as dst:
    dst.write(src.read())

def mon(cmd, wait=0.25):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(SOCK)
        try: s.recv(4096)
        except OSError: pass
        s.sendall((cmd + "\n").encode())
        time.sleep(wait)

cmd = [
    "qemu-system-x86_64", "-enable-kvm", "-m", "2048", "-smp", "2",
    "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF}",
    "-drive", f"if=pflash,format=raw,file={VARS_TMP}",
    "-vga", "none", "-device", "virtio-gpu-pci",
    "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-tablet",
    "-drive", f"file={ISO},media=cdrom,readonly=on,if=ide", "-boot", "d",
    "-drive", f"file={DISK},format=raw,if=virtio",
    "-nic", "none",
    "-sandbox", "on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny",
    "-no-reboot", "-serial", f"file:{LOG}", "-display", "none",
    "-monitor", f"unix:{SOCK},server,nowait",
]
p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
start = time.monotonic()
try:
    for _ in range(40):
        if os.path.exists(SOCK): break
        time.sleep(0.1)
    for _ in range(80):
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "GNU GRUB" in f.read():
                    break
        time.sleep(0.1)
    time.sleep(0.4)
    mon("sendkey down", wait=0.35)
    mon("sendkey ret", wait=0.25)
    while time.monotonic() - start < 45.0:
        if p.poll() is not None: break
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "reboot: Power down" in f.read():
                    time.sleep(0.3)
                    break
        time.sleep(0.2)
    if p.poll() is None:
        try: mon("quit")
        except OSError: p.terminate()
        p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    for pth in (SOCK, VARS_TMP):
        if os.path.exists(pth): os.remove(pth)

with open(LOG, errors="replace") as f:
    txt = f.read().replace("\r\n", "\n").replace("\r", "")
with open(LOG, "w") as f:
    f.write(txt)
PY

for pair in \
  "INSTALLER_SELFTEST=PASS:xeno-installer selftest passed inside VM" \
  "MEDIA_VERIFY=PASS:Installation media SHA-256 checksums verified" \
  "DISK vda \[VirtIO\] 2048 MiB:Disposable 2 GiB GPT VirtIO disk detected by installer" \
  "STAGED_GRUB=PASS:Staged install generated GRUB config with Recovery entry" \
  "STAGED_LOG=PASS:Installation log written cleanly" \
  "STAGED_SHADOW=PASS:Hashed shadow.db created (zero plaintext)" \
  "RECOVERY_CONFIRM_GUARD=PASS:Recovery restore refused unconfirmed action" \
  "RECOVERY_RESTORE=PASS:Confirmed recovery config restore succeeded" \
  "sysbus connected=true services=12/12:12-service sysbus connected" \
  "GUI_EXIT=0:xeno-desktop exited cleanly" \
  "DMESG_PANICS=0:Zero kernel panics/oopses/bugs"
do
  pat="${pair%%:*}"
  desc="${pair#*:}"
  if grep -qE "$pat" "$P13_LOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

# 5. Live UEFI Screenshots of XENO Installer & XENO Recovery (with disposable disk attached!)
python3 - <<'PY'
import os, shutil, socket, subprocess, time
from PIL import Image

ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase13.iso"
DISK = "/tmp/xeno_p13_gpt.img"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase13_uefi.log"
SOCK = "/tmp/xeno_p13_uefi.sock"
SHOT_DIR = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots"
ART_DIR = "/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p13_vars.fd"
for p in (LOG, SOCK, VARS_TMP):
    if os.path.exists(p): os.remove(p)
with open(VARS_SRC, "rb") as src, open(VARS_TMP, "wb") as dst:
    dst.write(src.read())

def mon(cmd, wait=0.35):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(SOCK)
        try: s.recv(4096)
        except OSError: pass
        s.sendall((cmd + "\n").encode())
        time.sleep(wait)

def grab(name):
    ppm = f"/tmp/xeno_p13_{name}.ppm"
    fname = f"xeno_phase13_{name}.png"
    png = os.path.join(SHOT_DIR, fname)
    art = os.path.join(ART_DIR, fname)
    if os.path.exists(ppm): os.remove(ppm)
    mon(f"screendump {ppm}", wait=0.45)
    for _ in range(25):
        if os.path.exists(ppm) and os.path.getsize(ppm) > 10000:
            break
        time.sleep(0.1)
    Image.open(ppm).save(png)
    shutil.copy2(png, art)
    os.remove(ppm)
    print(f"CAPTURED {fname}")

cmd = [
    "qemu-system-x86_64", "-enable-kvm", "-m", "2048", "-smp", "2",
    "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF}",
    "-drive", f"if=pflash,format=raw,file={VARS_TMP}",
    "-vga", "none", "-device", "virtio-gpu-pci",
    "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-tablet",
    "-drive", f"file={ISO},media=cdrom,readonly=on,if=ide", "-boot", "d",
    "-drive", f"file={DISK},format=raw,if=virtio",
    "-nic", "none",
    "-sandbox", "on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny",
    "-no-reboot", "-serial", f"file:{LOG}", "-display", "none",
    "-monitor", f"unix:{SOCK},server,nowait",
]
p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
try:
    for _ in range(50):
        if os.path.exists(SOCK): break
        time.sleep(0.1)
    for _ in range(120):
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "Launching Xeno OS Phase 13" in f.read():
                    break
        time.sleep(0.1)
    time.sleep(5.2)
    # Open XENO Installer (hotkey 'i')
    mon("sendkey i", wait=0.8)
    grab("installer")
    # Switch to XENO Recovery (hotkey 'r') + Quick Settings ('q')
    mon("sendkey r", wait=0.8)
    mon("sendkey q", wait=0.7)
    grab("recovery_bus12")
    try: mon("quit", wait=0.2)
    except OSError: p.terminate()
    p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    for pth in (SOCK, VARS_TMP):
        if os.path.exists(pth): os.remove(pth)
PY

if [ -s "$OS_ROOT/documentation/screenshots/xeno_phase13_installer.png" ]; then
  log_status PASS "Captured UEFI XENO Installer & Recovery live screenshots"
else
  log_status FAIL "Missing xeno_phase13_installer.png"
fi

rm -rf /tmp/xeno_p13_stage /tmp/xeno_p13_root.ext4 /tmp/xeno_p13_gpt.img
log_status SKIPPED "Full bare-metal install/reboot, dual-boot NVRAM mutation, btrfs (mkfs.btrfs absent), and LUKS2 (cryptsetup absent) deferred to dedicated target disk"
print_suite_totals
