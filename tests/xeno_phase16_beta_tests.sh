#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

VERSION="1.5.0-beta.1"
REL_DIR="$OS_ROOT/releases/beta/v$VERSION"
ISO_NAME="xeno-os-$VERSION-x86_64.iso"
REL_ISO="$REL_DIR/$ISO_NAME"
BAK_ISO="$OS_ROOT/releases/backups/$ISO_NAME"
SHOT_DIR="$OS_ROOT/documentation/screenshots"
ART_DIR="/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"

# 1. Full 12-crate Cargo workspace unit tests
if (cd "$OS_ROOT" && cargo test --workspace --quiet); then
  log_status PASS "Cargo workspace unit tests passed across all 12 crates"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

# 2. GRUB configuration check
if grub-script-check "$OS_ROOT/bootloader/xeno-beta/boot/grub/grub.cfg"; then
  log_status PASS "Beta GRUB configuration validated"
else
  log_status FAIL "Beta GRUB configuration invalid"
fi

# 3. Release checksums & backup verification
if (cd "$REL_DIR" && sha256sum -c SHA256SUMS); then
  log_status PASS "Beta release SHA256SUMS verified (ISO, manifest, notes, known issues)"
else
  log_status FAIL "Beta release SHA256SUMS verification failed"
fi

if cmp -s "$REL_ISO" "$BAK_ISO"; then
  log_status PASS "Release backup copy matches primary ISO byte-for-byte"
else
  log_status FAIL "Release backup mismatch"
fi

# 4. Separate beta vs. stable channel check
if [ ! -f "$OS_ROOT/releases/stable/$ISO_NAME" ] && [ -f "$OS_ROOT/releases/stable/README.md" ]; then
  log_status PASS "Beta and stable release channels cleanly separated"
else
  log_status FAIL "Release channel separation violated"
fi

# 5. Host xeno-bugreport privacy redaction & report check
rm -f /tmp/xeno_b1_host_bug.md
if "$OS_ROOT/target/release/xeno-bugreport" selftest >/dev/null \
   && "$OS_ROOT/target/release/xeno-bugreport" redact-check >/dev/null \
   && "$OS_ROOT/target/release/xeno-bugreport" create --title "Host Beta Check" --severity Low \
      --description "password=TopSecretHost99" --steps "1. Run check" \
      --expected "Redacted" --actual "Redacted" --with-diagnostics \
      --out /tmp/xeno_b1_host_bug.md >/dev/null \
   && ! grep -q "TopSecretHost99" /tmp/xeno_b1_host_bug.md \
   && grep -q "REVIEW BEFORE SHARING" /tmp/xeno_b1_host_bug.md; then
  log_status PASS "Host xeno-bugreport generated redacted diagnostic bug report"
else
  log_status FAIL "Host xeno-bugreport check failed"
fi

# 6. Disposable 2 GiB GPT disk + nvme0n1 host-disk safety guard
rm -f /tmp/xeno_b1_gpt.img
if "$OS_ROOT/target/release/xeno-installer" plan nvme0n1 2>/dev/null; then
  log_status FAIL "xeno-installer failed to block host disk nvme0n1"
else
  log_status PASS "Host disk safety guard blocked nvme0n1"
fi
qemu-img create -f raw /tmp/xeno_b1_gpt.img 2G >/dev/null
sgdisk -o -n 1:2048:+512M -t 1:EF00 -c 1:XENO_EFI -n 2:0:0 -t 2:8300 -c 2:XENO_ROOT /tmp/xeno_b1_gpt.img >/dev/null 2>&1

# 7. Hardened UEFI OVMF verification boot of the exact release ISO
B1_LOG="$LOG_DIR/xeno_phase16_beta_verify.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/releases/beta/v1.5.0-beta.1/xeno-os-1.5.0-beta.1-x86_64.iso"
DISK = "/tmp/xeno_b1_gpt.img"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase16_beta_verify.log"
SOCK = "/tmp/xeno_b1_ver.sock"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_b1_ver_vars.fd"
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
    while time.monotonic() - start < 70.0:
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
  'VERSION_ID="1.5.0-beta.1"|Beta os-release version verified' \
  "KERNEL_RELEASE=7.4.0-rc7|Kernel 7.4.0-rc7 booted inside hardened UEFI QEMU" \
  "SYSBUSD_SELFTEST=PASS|12-service xeno-sysbusd self-test passed" \
  "FIM_CLEAN=PASS|SHA-256 FIM baseline clean (7/7)" \
  "PKG_ROUNDTRIP=PASS|xeno-pkg install & remove roundtrip passed" \
  "INSTALLER_SELFTEST=PASS|Installer selftest passed inside VM" \
  "MEDIA_VERIFY=PASS|Beta ISO media SHA-256 verified" \
  "DISK vda \[VirtIO\] 2048 MiB|Disposable 2 GiB GPT VirtIO disk detected" \
  "RECOVERY_RESTORE=PASS|Recovery config restore verified" \
  "BUGREPORT_SELFTEST=PASS|In-VM xeno-bugreport selftest passed" \
  "REDACT_CHECK=PASS|In-VM secret redaction verified" \
  "BUGREPORT_PRIVACY=PASS|In-VM bug report redacted synthetic password" \
  "DESKTOP_AUTOTEST_EXIT=0|Desktop autotest passed" \
  "sysbus connected=true services=12/12|Desktop connected to 12/12 IPC services" \
  "GUI_EXIT=0|xeno-desktop exited cleanly" \
  "BETA_SVC_RECOVERY=PASS|Service crash auto-recovery verified" \
  "reboot: Power down|Clean VM power-off verified" \
  "DMESG_PANICS=0|Zero kernel panics, oopses, or BUGs"
do
  pat="${pair%%|*}"
  desc="${pair#*|}"
  if grep -qE "$pat" "$B1_LOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

# 8. Capture live UEFI Beta desktop screenshot
python3 - <<'PY'
import os, shutil, socket, subprocess, time
from PIL import Image
ISO = "/home/chandu/os/Custom-Linux-OS/releases/beta/v1.5.0-beta.1/xeno-os-1.5.0-beta.1-x86_64.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase16_beta_uefi.log"
SOCK = "/tmp/xeno_b1_uefi.sock"
SHOT = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots/xeno_phase16_beta_desktop.png"
ART = "/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95/xeno_phase16_beta_desktop.png"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_b1_uefi_vars.fd"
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
                if "Launching Xeno OS 1.5.0-beta.1" in f.read():
                    break
        time.sleep(0.1)
    time.sleep(5.2)
    ppm = "/tmp/xeno_b1_desk.ppm"
    if os.path.exists(ppm): os.remove(ppm)
    mon(f"screendump {ppm}", wait=0.45)
    for _ in range(25):
        if os.path.exists(ppm) and os.path.getsize(ppm) > 10000:
            break
        time.sleep(0.1)
    Image.open(ppm).save(SHOT)
    shutil.copy2(SHOT, ART)
    os.remove(ppm)
    try: mon("quit", wait=0.2)
    except OSError: p.terminate()
    p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    for pth in (SOCK, VARS_TMP):
        if os.path.exists(pth): os.remove(pth)
PY

if [ -s "$SHOT_DIR/xeno_phase16_beta_desktop.png" ]; then
  log_status PASS "Live UEFI Beta 1 desktop screenshot captured"
else
  log_status FAIL "Missing Beta 1 desktop screenshot"
fi

rm -f /tmp/xeno_b1_gpt.img /tmp/xeno_b1_host_bug.md
log_status SKIPPED "Bare-metal laptop boot/install, Wi-Fi/BT/Audio, ACPI S3, and multi-hour soak test require physical tester hardware"
print_suite_totals
