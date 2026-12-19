#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

if cargo test --manifest-path "$OS_ROOT/Cargo.toml" --workspace --quiet; then
  log_status PASS "Cargo workspace unit tests pass (all 6 crates including xeno-desktop)"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

GUILOG="$LOG_DIR/xeno_phase6_gui.log"
mkdir -p "$OS_ROOT/documentation/screenshots"

# 1. Automated in-VM GUI suite (GRUB entry 1: Phase 6 GUI Autotest)
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase6.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase6_gui.log"
SOCK = "/tmp/xeno_p6_auto.sock"
for p in (LOG, SOCK):
    if os.path.exists(p): os.remove(p)

def mon(cmd):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(SOCK)
        try: s.recv(4096)
        except OSError: pass
        s.sendall((cmd + "\n").encode())
        time.sleep(0.2)

kvm = ["-enable-kvm"] if os.access("/dev/kvm", os.R_OK | os.W_OK) else []
cmd = [
    "qemu-system-x86_64", *kvm, "-m", "2048", "-smp", "2",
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
    while time.monotonic() - start < 45.0:
        if p.poll() is not None: break
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "reboot: Power down" in f.read():
                    time.sleep(0.3)
                    break
        time.sleep(0.25)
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
  "DRM_CARD0=PRESENT:DRM/KMS virtio-gpu node /dev/dri/card0 detected" \
  "DESKTOP_META_COUNT=6:All 6 .desktop application entries staged" \
  "GUI_AUTOTEST_FM_CRUD=PASS:File Manager CRUD, search, cancel-delete & confirm-delete pass" \
  "GUI_AUTOTEST_PASS:In-VM desktop logic & software render autotest passes" \
  "initialized display:xeno-desktop initialized DRM/KMS scanout cleanly" \
  "DRM_LIVE_EXIT=0:xeno-desktop live DRM/KMS event loop exited cleanly" \
  "SECMON_READY=yes:Phase 5 security monitor running alongside GUI" \
  "DMESG_PANICS=0:Zero kernel panics/oopses/bugs during GUI test"
do
  pat="${pair%%:*}"
  desc="${pair#*:}"
  if grep -q "$pat" "$GUILOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

EV_CNT=$(grep -oE 'EVDEV_COUNT=[0-9]+' "$GUILOG" | head -n1 | cut -d= -f2 || echo 0)
if [ "${EV_CNT:-0}" -ge 1 ]; then
  log_status PASS "evdev input devices detected (EVDEV_COUNT=$EV_CNT)"
else
  log_status FAIL "No evdev input devices detected"
fi

PPM_SZ=$(grep -oE 'PPM_SIZE=[0-9]+' "$GUILOG" | head -n1 | cut -d= -f2 || echo 0)
if [ "${PPM_SZ:-0}" -gt 100000 ]; then
  log_status PASS "Software render PPM framebuffer generated (PPM_SIZE=$PPM_SZ bytes)"
else
  log_status FAIL "Software render PPM framebuffer missing or too small ($PPM_SZ)"
fi

# 2. Live Desktop Boot & Interactive Keyboard Screendump Verification (GRUB entry 0)
LIVE_LOG="$LOG_DIR/xeno_phase6_live.log"
python3 - <<'PY'
import os, socket, subprocess, time
from PIL import Image

ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase6.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase6_live.log"
SOCK = "/tmp/xeno_p6_live.sock"
SHOT_DIR = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots"
os.makedirs(SHOT_DIR, exist_ok=True)
for p in (LOG, SOCK):
    if os.path.exists(p): os.remove(p)

def mon(cmd, wait=0.35):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(SOCK)
        try: s.recv(4096)
        except OSError: pass
        s.sendall((cmd + "\n").encode())
        time.sleep(wait)

def grab(name):
    ppm = f"/tmp/xeno_p6_{name}.ppm"
    png = os.path.join(SHOT_DIR, f"xeno_phase6_{name}.png")
    if os.path.exists(ppm): os.remove(ppm)
    mon(f"screendump {ppm}", wait=0.8)
    for _ in range(20):
        if os.path.exists(ppm) and os.path.getsize(ppm) > 10000:
            break
        time.sleep(0.1)
    img = Image.open(ppm)
    img.save(png)
    os.remove(ppm)
    print(f"CAPTURED {png} {img.size}")

kvm = ["-enable-kvm"] if os.access("/dev/kvm", os.R_OK | os.W_OK) else []
cmd = [
    "qemu-system-x86_64", *kvm, "-m", "2048", "-smp", "2",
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
    # Wait for default GRUB entry 0 + kernel + rcS + xeno-desktop DRM launch
    ready = False
    for _ in range(80):
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "Launching Xeno Desktop on /dev/dri/card0" in f.read():
                    ready = True
                    break
        time.sleep(0.25)
    time.sleep(3.5 if ready else 8.0)

    grab("desktop")

    mon("sendkey spc", wait=0.9)
    grab("launcher")

    mon("sendkey esc", wait=0.4)
    mon("sendkey f", wait=0.8)
    grab("files")

    mon("sendkey h", wait=0.4)
    mon("sendkey left", wait=0.3)
    mon("sendkey left", wait=0.6)
    grab("dock_hover")

    mon("sendkey t", wait=0.3)
    mon("sendkey w", wait=0.8)
    grab("theme")

    try: mon("quit", wait=0.2)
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

if grep -q "Launching Xeno Desktop on /dev/dri/card0" "$LIVE_LOG"; then
  log_status PASS "Default boot launched Xeno Desktop automatically on /dev/dri/card0"
else
  log_status FAIL "Default boot did not log Xeno Desktop launch"
fi

for shot in desktop launcher files dock_hover theme; do
  f="$OS_ROOT/documentation/screenshots/xeno_phase6_${shot}.png"
  if [ -s "$f" ]; then
    log_status PASS "Captured QEMU virtio-gpu screenshot: documentation/screenshots/xeno_phase6_${shot}.png"
  else
    log_status FAIL "Missing screenshot: $f"
  fi
done

if python3 - <<'PY'
import sys
paths = [
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase6_desktop.png",
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase6_launcher.png",
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase6_files.png",
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase6_dock_hover.png",
    "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase6_theme.png",
]
from PIL import Image, ImageChops
imgs = [Image.open(p).convert("RGB") for p in paths]
diffs = []
for i in range(len(imgs) - 1):
    d = ImageChops.difference(imgs[i], imgs[i+1])
    bbox = d.getbbox()
    raw = d.tobytes()
    changed = sum(1 for k in range(0, len(raw), 3) if raw[k] | raw[k+1] | raw[k+2]) if bbox else 0
    diffs.append(changed)
print("SCREENSHOT_PIXEL_DIFFS=", diffs)
sys.exit(0 if all(c > 15000 for c in diffs) else 1)
PY
then
  log_status PASS "Interactive XENO glass GUI states (Home, Launcher, Files, Dock Magnification, Theme) verified visually in QEMU"
else
  log_status FAIL "One or more interactive keyboard screenshots did not change significantly"
fi

print_suite_totals
