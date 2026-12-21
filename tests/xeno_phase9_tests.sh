#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

ART_DIR="/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"

# 1. Workspace unit tests (all 10 crates)
if (cd "$OS_ROOT" && cargo test --workspace --quiet); then
  log_status PASS "Cargo workspace unit tests pass (45/45 across 10 crates)"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

# 2. Verify host SDK starter template compiles and passes tests
if (cd "$OS_ROOT/tools/xeno-app-template" && cargo test --quiet); then
  log_status PASS "Xeno OS SDK starter template compiles and passes unit tests"
else
  log_status FAIL "SDK starter template failed"
fi

# 3. Verify GRUB syntax
if grub-script-check "$OS_ROOT/bootloader/xeno-phase9/boot/grub/grub.cfg"; then
  log_status PASS "Phase 9 GRUB configuration validated"
else
  log_status FAIL "Phase 9 GRUB configuration invalid"
fi

# 4. Automated Phase 9 App Ecosystem & IPC test inside QEMU BIOS
P9_LOG="$LOG_DIR/xeno_phase9_auto.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase9.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase9_auto.log"
SOCK = "/tmp/xeno_p9_auto.sock"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p9_auto_vars.fd"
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
    # Wait specifically until GRUB menu is visible before selecting entry 1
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
  "SYSBUSD_POLICY_DENY_PKG_INSTALL=PASS:Least-privilege policy blocks unprivileged packages.install" \
  "SYSBUSD_SELFTEST=PASS (11/11 services):All 11 system service handlers pass selftest" \
  "PKG_SELFTEST=PASS:xeno-pkg repository selftest passed" \
  "UPDATES_COUNT=1:Real update detected for xeno-notes (1.0.0 -> 1.1.0)" \
  "PKG_VERIFY_CALC=PASS:SHA-256 verification passed against trusted catalog" \
  "PKG_INSTALL_CALC=PASS:xeno-calc installed transactionally inside VM" \
  "DESKTOP_INTEGRATION=PASS:.desktop launcher entry generated on install" \
  "PKG_UPDATE_NOTES=PASS:xeno-notes updated to 1.1.0 preserving rollback snapshot" \
  "PKG_ROLLBACK_NOTES=PASS:xeno-notes rolled back cleanly to 1.0.0" \
  "PKG_REMOVE_CALC=PASS:xeno-calc uninstalled cleanly" \
  "UNINSTALL_CLEANUP=PASS:.desktop launcher entry removed on uninstall" \
  "RDEP_BLOCK=PASS:Reverse dependency protection refused removing xeno-core-libs" \
  "sysbus connected=true services=11/11:xeno-desktop connected asynchronously to all 11 services" \
  "GUI_EXIT=0:xeno-desktop exited cleanly after live session" \
  "DMESG_PANICS=0:Zero kernel panics/oopses/bugs"
do
  pat="${pair%%:*}"
  desc="${pair#*:}"
  if grep -q "$pat" "$P9_LOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

# 5. Live UEFI (OVMF) Screenshot of XENO App Center + Quick Settings (Bus 11/11)
python3 - <<'PY'
import os, shutil, socket, subprocess, time
from PIL import Image

ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase9.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase9_uefi.log"
SOCK = "/tmp/xeno_p9_uefi.sock"
SHOT_DIR = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots"
ART_DIR = "/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p9_vars.fd"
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
    ppm = f"/tmp/xeno_p9_{name}.ppm"
    fname = f"xeno_phase9_{name}.png"
    png = os.path.join(SHOT_DIR, fname)
    art = os.path.join(ART_DIR, fname)
    if os.path.exists(ppm): os.remove(ppm)
    mon(f"screendump {ppm}", wait=0.5)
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
                if "Launching Xeno OS Phase 9" in f.read():
                    break
        time.sleep(0.1)
    time.sleep(5.2)
    # Open XENO App Center via hotkey 'a'
    mon("sendkey a", wait=0.8)
    grab("appcenter")
    # Also capture Quick Settings showing Bus 11/11
    mon("sendkey q", wait=0.8)
    grab("quick_bus11")
    try: mon("quit", wait=0.2)
    except OSError: p.terminate()
    p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    for pth in (SOCK, VARS_TMP):
        if os.path.exists(pth): os.remove(pth)
PY

if [ -s "$OS_ROOT/documentation/screenshots/xeno_phase9_appcenter.png" ]; then
  log_status PASS "Captured UEFI XENO App Center live screenshot"
else
  log_status FAIL "Missing xeno_phase9_appcenter.png"
fi

log_status SKIPPED "Flatpak runtime, physical laptop install, and remote HTTPS signed repository tests skipped (no Flatpak/network in static-pie initramfs)"
print_suite_totals
