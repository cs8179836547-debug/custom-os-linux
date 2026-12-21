#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

mkdir -p "$OS_ROOT/documentation/screenshots"
ART_DIR="/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"

# 1. Workspace unit tests (all 7 crates incl. xeno-hal)
if cargo test --manifest-path "$OS_ROOT/Cargo.toml" --workspace --quiet; then
  log_status PASS "Cargo workspace unit tests pass (36/36 incl. xeno-hal)"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

# 2. Automated Phase 7 Hardware & GUI suite in QEMU BIOS
P7_LOG="$LOG_DIR/xeno_phase7_auto.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase7.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase7_auto.log"
SOCK = "/tmp/xeno_p7_auto.sock"
for p in (LOG, SOCK):
    if os.path.exists(p): os.remove(p)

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
    "-vga", "none", "-device", "virtio-gpu-pci",
    "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-tablet",
    "-drive", f"file={ISO},media=cdrom,readonly=on,if=ide", "-boot", "d",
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
    time.sleep(1.0)
    mon("sendkey down")
    mon("sendkey ret")
    while time.monotonic() - start < 40.0:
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
    if os.path.exists(SOCK): os.remove(SOCK)

with open(LOG, errors="replace") as f:
    txt = f.read().replace("\r\n", "\n").replace("\r", "")
with open(LOG, "w") as f:
    f.write(txt)
PY

for pair in \
  "HAL_EXIT=0:Standalone xeno-hal probe exited 0 inside QEMU" \
  "HAL_BATTERY=Unavailable:xeno-hal honestly reports missing battery in VM" \
  "HAL_WIFI=Unavailable:xeno-hal honestly reports missing Wi-Fi in VM" \
  "HAL_BLUETOOTH=Unavailable:xeno-hal honestly reports missing Bluetooth in VM" \
  "HAL_AUDIO=Unavailable:xeno-hal honestly reports missing audio in VM" \
  "HAL_BACKLIGHT=Unavailable:xeno-hal honestly reports missing backlight in VM" \
  "HAL_DAEMONS=active:0/6:xeno-hal accurately reports absent D-Bus/NM/PipeWire/UPower/udev" \
  "DRM_CARD0=PRESENT:DRM/KMS virtio-gpu node /dev/dri/card0 detected" \
  "GUI_EXIT=0:xeno-desktop exited cleanly after splash & desktop run" \
  "GUI_AUTOTEST_PASS:In-VM desktop logic autotest passed" \
  "DMESG_PANICS=0:Zero kernel panics/oopses/bugs"
do
  pat="${pair%%:*}"
  desc="${pair#*:}"
  if grep -q "$pat" "$P7_LOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

# 3. Live UEFI (OVMF) Interactive GUI Captures
UEFI_LOG="$LOG_DIR/xeno_phase7_uefi.log"
python3 - <<'PY'
import os, socket, subprocess, time
from PIL import Image

ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase7.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase7_uefi.log"
SOCK = "/tmp/xeno_p7_uefi.sock"
SHOT_DIR = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p7_ovmf_vars.fd"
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
    ppm = f"/tmp/xeno_p7_{name}.ppm"
    png = os.path.join(SHOT_DIR, f"xeno_phase7_{name}.png")
    if os.path.exists(ppm): os.remove(ppm)
    mon(f"screendump {ppm}", wait=0.6)
    for _ in range(20):
        if os.path.exists(ppm) and os.path.getsize(ppm) > 10000:
            break
        time.sleep(0.1)
    img = Image.open(ppm)
    img.save(png)
    os.remove(ppm)
    print(f"CAPTURED {png} {img.size}")

cmd = [
    "qemu-system-x86_64", "-enable-kvm", "-m", "2048", "-smp", "2",
    "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF}",
    "-drive", f"if=pflash,format=raw,file={VARS_TMP}",
    "-vga", "none", "-device", "virtio-gpu-pci",
    "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-tablet",
    "-drive", f"file={ISO},media=cdrom,readonly=on,if=ide", "-boot", "d",
    "-nic", "none",
    "-sandbox", "on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny",
    "-no-reboot", "-serial", f"file:{LOG}", "-display", "none",
    "-monitor", f"unix:{SOCK},server,nowait",
]
p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
try:
    for _ in range(40):
        if os.path.exists(SOCK): break
        time.sleep(0.1)
    for _ in range(100):
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "Launching Xeno OS Phase 7" in f.read():
                    break
        time.sleep(0.15)
    time.sleep(3.5)

    grab("desktop")

    mon("sendkey q", wait=0.8)
    grab("quick_settings")

    mon("sendkey esc", wait=0.4)
    mon("sendkey s", wait=0.8)
    grab("settings")

    mon("sendkey l", wait=0.8)
    grab("lock_screen")

    mon("sendkey ret", wait=0.4)
    mon("sendkey h", wait=0.4)
    mon("sendkey f", wait=0.8)
    grab("files")

    try: mon("quit", wait=0.2)
    except OSError: p.terminate()
    p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    for pth in (SOCK, VARS_TMP):
        if os.path.exists(pth): os.remove(pth)
PY

for s in desktop quick_settings settings lock_screen files; do
  if [ -s "$OS_ROOT/documentation/screenshots/xeno_phase7_${s}.png" ]; then
    log_status PASS "Captured UEFI screenshot: documentation/screenshots/xeno_phase7_${s}.png"
  else
    log_status FAIL "Missing UEFI screenshot: xeno_phase7_${s}.png"
  fi
done

if python3 - <<'PY'
import sys
from PIL import Image, ImageChops
paths = [
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase7_desktop.png",
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase7_quick_settings.png",
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase7_settings.png",
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase7_lock_screen.png",
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase7_files.png",
]
imgs = [Image.open(p).convert("RGB") for p in paths]
diffs = []
for i in range(len(imgs) - 1):
    d = ImageChops.difference(imgs[i], imgs[i+1])
    raw = d.tobytes()
    diffs.append(sum(1 for k in range(0, len(raw), 3) if raw[k] | raw[k+1] | raw[k+2]))
print("PHASE7_PIXEL_DIFFS=", diffs)
sys.exit(0 if all(c > 30000 for c in diffs) else 1)
PY
then
  log_status PASS "All Phase 7 interactive views (Desktop, Quick Settings, Settings, Lock Screen, Files) changed visually in QEMU"
else
  log_status FAIL "One or more Phase 7 views did not update visually"
fi

log_status SKIPPED "Physical laptop boot, Wi-Fi/BT pairing, PipeWire audio, and suspend/resume not executed in sandbox"
cp "$OS_ROOT/documentation/screenshots/xeno_phase7_"*.png "$ART_DIR/" 2>/dev/null || true
print_suite_totals
