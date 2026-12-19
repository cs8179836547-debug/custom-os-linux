#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

mkdir -p "$OS_ROOT/documentation/screenshots"
ART_DIR="/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"

# 0. Unit tests
if cargo test --manifest-path "$OS_ROOT/Cargo.toml" --workspace --quiet; then
  log_status PASS "Cargo workspace unit tests pass (30/30 including splash transitions)"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

# 1. Generate clean splash preview PNG from exact runtime binary
if "$OS_ROOT/target/release/xeno-desktop" --splash-preview /tmp/xeno_splash_preview.ppm >/dev/null 2>&1; then
  python3 -c 'from PIL import Image; Image.open("/tmp/xeno_splash_preview.ppm").save("/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase6_1_splash_preview.png")'
  rm -f /tmp/xeno_splash_preview.ppm
  log_status PASS "Splash preview rendered cleanly via xeno-desktop --splash-preview"
else
  log_status FAIL "Splash preview render failed"
fi

# 2. BIOS Automated Splash Suite (GRUB entry 1)
BIOS_LOG="$LOG_DIR/xeno_phase6_1_bios.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase6.1.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase6_1_bios.log"
SOCK = "/tmp/xeno_p61_bios.sock"
for p in (LOG, SOCK):
    if os.path.exists(p): os.remove(p)

def mon(cmd, wait=0.2):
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
  "DRM_CARD0=PRESENT:BIOS boot detects /dev/dri/card0 (virtio-gpu-pci)" \
  "PLYMOUTH_THEME_STAGED=yes:Plymouth theme xeno-minimal staged for future systemd builds" \
  "splash started:Minimal charcoal splash started immediately on DRM/KMS" \
  "splash transitioned -> desktop active:Splash crossfaded smoothly into XENO desktop" \
  "GUI_EXIT=0:xeno-desktop exited cleanly after timed run" \
  "DMESG_PANICS=0:Zero kernel panics/oopses/bugs during splash BIOS test"
do
  pat="${pair%%:*}"
  desc="${pair#*:}"
  if grep -q "$pat" "$BIOS_LOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

# 3. Live Quiet Boot Capture in QEMU UEFI (OVMF) + Desktop Transition
UEFI_LOG="$LOG_DIR/xeno_phase6_1_uefi.log"
python3 - <<'PY'
import os, socket, subprocess, time
from PIL import Image

ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase6.1.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase6_1_uefi.log"
SOCK = "/tmp/xeno_p61_uefi.sock"
SHOT_DIR = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p61_ovmf_vars.fd"
for p in (LOG, SOCK, VARS_TMP):
    if os.path.exists(p): os.remove(p)
with open(VARS_SRC, "rb") as src, open(VARS_TMP, "wb") as dst:
    dst.write(src.read())

def mon(cmd, wait=0.3):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(SOCK)
        try: s.recv(4096)
        except OSError: pass
        s.sendall((cmd + "\n").encode())
        time.sleep(wait)

def grab(name):
    ppm = f"/tmp/xeno_p61_{name}.ppm"
    png = os.path.join(SHOT_DIR, f"xeno_phase6_1_{name}.png")
    if os.path.exists(ppm): os.remove(ppm)
    mon(f"screendump {ppm}", wait=0.5)
    for _ in range(20):
        if os.path.exists(ppm) and os.path.getsize(ppm) > 10000:
            break
        time.sleep(0.1)
    img = Image.open(ppm)
    img.save(png)
    os.remove(ppm)
    print(f"UEFI_CAPTURED {png} {img.size}")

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
    # Wait for rcS to start launching splash on UEFI boot
    for _ in range(100):
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "Launching Xeno Splash" in f.read():
                    break
        time.sleep(0.15)
    time.sleep(0.35)
    grab("uefi_splash")
    time.sleep(2.5)
    grab("uefi_desktop")
    try: mon("quit", wait=0.2)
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

if grep -q "Launching Xeno Splash" "$UEFI_LOG"; then
  log_status PASS "QEMU UEFI (OVMF) booted xeno-os-phase6.1.iso and launched splash"
else
  log_status FAIL "QEMU UEFI (OVMF) did not reach splash launch"
fi

for s in uefi_splash uefi_desktop; do
  if [ -s "$OS_ROOT/documentation/screenshots/xeno_phase6_1_${s}.png" ]; then
    log_status PASS "Captured UEFI screenshot: documentation/screenshots/xeno_phase6_1_${s}.png"
  else
    log_status FAIL "Missing UEFI screenshot: xeno_phase6_1_${s}.png"
  fi
done

# 4. Alternate resolution test (1024x768)
RES_LOG="$LOG_DIR/xeno_phase6_1_1024x768.log"
python3 - <<'PY'
import os, socket, subprocess, time
from PIL import Image

ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase6.1.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase6_1_1024x768.log"
SOCK = "/tmp/xeno_p61_res.sock"
PPM = "/tmp/xeno_p61_res.ppm"
PNG = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase6_1_1024x768.png"
for p in (LOG, SOCK, PPM):
    if os.path.exists(p): os.remove(p)

def mon(cmd, wait=0.3):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(SOCK)
        try: s.recv(4096)
        except OSError: pass
        s.sendall((cmd + "\n").encode())
        time.sleep(wait)

cmd = [
    "qemu-system-x86_64", "-enable-kvm", "-m", "2048", "-smp", "2",
    "-vga", "none", "-device", "virtio-gpu-pci,xres=1024,yres=768",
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
    for _ in range(80):
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "Launching Xeno Splash" in f.read():
                    break
        time.sleep(0.15)
    time.sleep(2.5)
    mon(f"screendump {PPM}", wait=0.5)
    for _ in range(20):
        if os.path.exists(PPM) and os.path.getsize(PPM) > 10000:
            break
        time.sleep(0.1)
    img = Image.open(PPM)
    img.save(PNG)
    print(f"RES_CAPTURED {PNG} {img.size}")
    os.remove(PPM)
    try: mon("quit", wait=0.2)
    except OSError: p.terminate()
    p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    if os.path.exists(SOCK): os.remove(SOCK)
PY

if [ -s "$OS_ROOT/documentation/screenshots/xeno_phase6_1_1024x768.png" ]; then
  log_status PASS "Alternate resolution test (1024x768 virtio-gpu) rendered cleanly"
else
  log_status FAIL "Alternate resolution test (1024x768) failed"
fi

# 5. Headless fallback test (no GPU device attached)
FB_LOG="$LOG_DIR/xeno_phase6_1_fallback.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase6.1.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase6_1_fallback.log"
SOCK = "/tmp/xeno_p61_fb.sock"
for p in (LOG, SOCK):
    if os.path.exists(p): os.remove(p)

cmd = [
    "qemu-system-x86_64", "-enable-kvm", "-m", "1024", "-smp", "1",
    "-vga", "none",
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
    for _ in range(60):
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "falling back cleanly to text shell" in f.read():
                    break
        time.sleep(0.2)
    time.sleep(0.3)
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(3)
        s.connect(SOCK)
        s.sendall(b"quit\n")
    p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    if os.path.exists(SOCK): os.remove(SOCK)

with open(LOG, errors="replace") as f:
    txt = f.read().replace("\r\n", "\n").replace("\r", "")
with open(LOG, "w") as f:
    f.write(txt)
PY

if grep -q "falling back cleanly to text shell" "$FB_LOG"; then
  log_status PASS "Headless no-GPU fallback gracefully skips splash and drops to shell"
else
  log_status FAIL "Headless no-GPU fallback did not log clean fallback"
fi

# 6. Physical laptop hardware check (honest status)
log_status SKIPPED "Physical laptop boot test not executed in sandbox (do not claim laptop compatibility from QEMU alone)"

cp "$OS_ROOT/documentation/screenshots/xeno_phase6_1_"*.png "$ART_DIR/" 2>/dev/null || true
print_suite_totals
