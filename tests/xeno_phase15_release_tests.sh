#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

SHOT_DIR="$OS_ROOT/documentation/screenshots"
ART_DIR="/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"
mkdir -p "$SHOT_DIR" "$ART_DIR"

# 1. Full Cargo workspace unit tests (11 crates)
if (cd "$OS_ROOT" && cargo test --workspace --quiet); then
  log_status PASS "Cargo workspace unit tests passed across all 11 crates"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

# 2. GRUB syntax validation for Phase 15 Beta RC
if grub-script-check "$OS_ROOT/bootloader/xeno-phase15/boot/grub/grub.cfg"; then
  log_status PASS "Phase 15 Beta RC GRUB configuration validated"
else
  log_status FAIL "Phase 15 Beta RC GRUB configuration invalid"
fi

# 3. Multi-resolution responsiveness test (1366x768, 1920x1080, 2560x1440, 3840x2160)
rm -rf /tmp/xeno_p15_res /tmp/xeno_p15_themes
if "$OS_ROOT/target/release/xeno-desktop" --multi-res-test /tmp/xeno_p15_res | tee "$LOG_DIR/xeno_phase15_multires.log"; then
  log_status PASS "Multi-resolution rendering passed (1366x768, 1920x1080, 2560x1440, 4K)"
else
  log_status FAIL "Multi-resolution rendering failed"
fi

# 4. Theme showcase (HyperCharcoal About, HyperLight Personalization, HighContrast Compatibility)
if "$OS_ROOT/target/release/xeno-desktop" --theme-showcase /tmp/xeno_p15_themes | tee "$LOG_DIR/xeno_phase15_themes.log"; then
  log_status PASS "Theme showcase rendered (Dark, Light, High-Contrast)"
else
  log_status FAIL "Theme showcase failed"
fi

python3 - <<'PY'
import os, shutil
from PIL import Image
SHOT_DIR = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots"
ART_DIR = "/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"
for src_dir, mapping in [
    ("/tmp/xeno_p15_themes", {
        "theme_dark_about.ppm": "xeno_phase15_dark_about.png",
        "theme_light_personalization.ppm": "xeno_phase15_light_settings.png",
        "theme_highcontrast_compat.ppm": "xeno_phase15_highcontrast_compat.png",
    }),
    ("/tmp/xeno_p15_res", {
        "res_1366x768.ppm": "xeno_phase15_res_1366x768.png",
        "res_1920x1080.ppm": "xeno_phase15_res_1920x1080.png",
    }),
]:
    for src, dst in mapping.items():
        p = os.path.join(src_dir, src)
        if os.path.exists(p):
            out = os.path.join(SHOT_DIR, dst)
            Image.open(p).save(out)
            shutil.copy2(out, os.path.join(ART_DIR, dst))
            print(f"CONVERTED {dst}")
PY

# 5. Automated RC verification inside hardened UEFI OVMF QEMU
P15_LOG="$LOG_DIR/xeno_phase15_rc.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase15-rc.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase15_rc.log"
SOCK = "/tmp/xeno_p15_rc.sock"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p15_rc_vars.fd"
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
    for _ in range(80):
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "GNU GRUB" in f.read():
                    break
        time.sleep(0.1)
    time.sleep(0.4)
    mon("sendkey down", wait=0.35)
    mon("sendkey ret", wait=0.25)
    while time.monotonic() - start < 65.0:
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
  "KERNEL_RELEASE=7.4.0-rc7|Kernel 7.4.0-rc7 booted inside hardened UEFI QEMU" \
  "SYSBUSD_SELFTEST=PASS|12-service xeno-sysbusd self-test passed" \
  "FIM_CLEAN=PASS|SHA-256 FIM baseline clean (7/7)" \
  "MEDIA_VERIFY=PASS|RC installation media integrity verified" \
  "PKG_SELFTEST=PASS|xeno-pkg self-test passed" \
  "DESKTOP_AUTOTEST_EXIT=0|Desktop autotest passed" \
  "sysbus connected=true services=12/12|Desktop connected to 12/12 IPC services" \
  "GUI_EXIT=0|xeno-desktop exited cleanly" \
  "RC_SVC_RECOVERY=PASS|Service crash auto-recovery verified in RC" \
  "reboot: Power down|Clean VM power-off verified" \
  "DMESG_PANICS=0|Zero kernel panics, oopses, or BUGs"
do
  pat="${pair%%|*}"
  desc="${pair#*|}"
  if grep -qE "$pat" "$P15_LOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

# 6. Live UEFI RC visual captures (Dark Desktop, Light Desktop, Settings 13-cat, Compat, Lock)
python3 - <<'PY'
import os, shutil, socket, subprocess, time
from PIL import Image

ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase15-rc.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase15_uefi.log"
SOCK = "/tmp/xeno_p15_uefi.sock"
SHOT_DIR = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots"
ART_DIR = "/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p15_uefi_vars.fd"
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
    ppm = f"/tmp/xeno_p15_{name}.ppm"
    fname = f"xeno_phase15_{name}.png"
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
                if "Launching Xeno OS 1.5 Beta" in f.read():
                    break
        time.sleep(0.1)
    time.sleep(5.2)
    grab("desktop_dark")
    # Open Settings (13-category rail) + Tab to About & Updates? hotkey 's' -> Personalization
    mon("sendkey s", wait=0.7)
    grab("settings_dark")
    # Press 't' to switch live to HyperLight!
    mon("sendkey t", wait=0.7)
    grab("settings_light")
    # Press 'd' for Compatibility (verifying "VirtIO (Red Hat)" not truncated!)
    mon("sendkey d", wait=0.7)
    grab("compat_light")
    # Press 't' again -> High Contrast!
    mon("sendkey t", wait=0.7)
    grab("highcontrast")
    # Back to HyperCharcoal ('t' x4) and show Lock Screen ('l')
    mon("sendkey t", wait=0.25)
    mon("sendkey t", wait=0.25)
    mon("sendkey t", wait=0.25)
    mon("sendkey t", wait=0.35)
    mon("sendkey l", wait=0.7)
    grab("lock_rc")
    try: mon("quit", wait=0.2)
    except OSError: p.terminate()
    p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    for pth in (SOCK, VARS_TMP):
        if os.path.exists(pth): os.remove(pth)
PY

if [ -s "$SHOT_DIR/xeno_phase15_desktop_dark.png" ] && [ -s "$SHOT_DIR/xeno_phase15_settings_light.png" ]; then
  log_status PASS "Live UEFI RC visual showcase captured (Dark, Light, High-Contrast, Lock)"
else
  log_status FAIL "Missing live UEFI RC screenshots"
fi

rm -rf /tmp/xeno_p15_res /tmp/xeno_p15_themes
log_status SKIPPED "Screen-reader (AT-SPI2/Orca), system sound effects (no audio device/PipeWire), and external physical monitor hotplug not bundled in static initramfs"
print_suite_totals
