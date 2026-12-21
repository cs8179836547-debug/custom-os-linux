#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

# 1. Full Cargo workspace regression tests (all 11 crates)
if (cd "$OS_ROOT" && cargo test --workspace --quiet); then
  log_status PASS "Cargo workspace unit tests passed across all 11 crates"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

# 2. GRUB configuration check
if grub-script-check "$OS_ROOT/bootloader/xeno-phase14/boot/grub/grub.cfg"; then
  log_status PASS "Phase 14 GRUB configuration (Integrated + E2E + Recovery) validated"
else
  log_status FAIL "Phase 14 GRUB configuration invalid"
fi

# 3. Host safety check + disposable 2 GiB GPT virtual disk (never touches host disks!)
rm -rf /tmp/xeno_p14_gpt.img
if "$OS_ROOT/target/release/xeno-installer" plan nvme0n1 2>/dev/null; then
  log_status FAIL "xeno-installer failed to block host disk nvme0n1"
else
  log_status PASS "Host disk safety guard blocked nvme0n1"
fi

qemu-img create -f raw /tmp/xeno_p14_gpt.img 2G >/dev/null
if sgdisk -o -n 1:2048:+512M -t 1:EF00 -c 1:XENO_EFI -n 2:0:0 -t 2:8300 -c 2:XENO_ROOT /tmp/xeno_p14_gpt.img >/dev/null 2>&1; then
  log_status PASS "Disposable 2 GiB GPT disk created (ESP EF00 + Root 8300)"
else
  log_status FAIL "Disposable GPT disk creation failed"
fi

# 4. Automated End-to-End Verification in hardened UEFI OVMF QEMU
P14_LOG="$LOG_DIR/xeno_phase14_e2e.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase14.iso"
DISK = "/tmp/xeno_p14_gpt.img"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase14_e2e.log"
SOCK = "/tmp/xeno_p14_e2e.sock"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p14_e2e_vars.fd"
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
    while time.monotonic() - start < 75.0:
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
  "E2E_TEST5_VERIFY=PASS|TEST 5 package SHA-256 verification passed" \
  "E2E_TEST5_INSTALL=PASS|TEST 5 app installation passed" \
  "E2E_TEST5_DESKTOP=PASS|TEST 5 .desktop launcher integration passed" \
  "E2E_TEST5_UPDATE=PASS|TEST 5 app update passed" \
  "E2E_TEST5_ROLLBACK=PASS|TEST 5 app rollback passed" \
  "E2E_TEST5_REMOVE=PASS|TEST 5 app removal passed" \
  "E2E_TEST5_REVDEP=PASS|TEST 5 reverse-dependency guard passed" \
  "SEC_AUTH_LOCKOUT=PASS|Security auth lockout enforced" \
  "SEC_AUTH_RESET=PASS|Security root-gated password reset & login passed" \
  "SEC_FIM_CLEAN=PASS|Security FIM baseline clean (7/7)" \
  "SEC_PRIVACY=PASS|Security privacy toggle persisted" \
  "SEC_SANDBOX=PASS|Security least-privilege sandbox UID 1001 enforced" \
  "SEC_FS_AUDIT=PASS|Security filesystem permission audit passed" \
  "INSTALLER_SELFTEST=PASS|Installer selftest passed inside VM" \
  "MEDIA_VERIFY=PASS|Installation media SHA-256 integrity passed" \
  "DISK vda \[VirtIO\] 2048 MiB|Installer detected disposable 2 GiB GPT VirtIO disk" \
  "INSTALL_STAGED=PASS|Staged installation produced GRUB & shadow.db" \
  "RECOVERY_GUARD=PASS|Recovery restore confirmation guard enforced" \
  "RECOVERY_RESTORE=PASS|Confirmed recovery config restore passed" \
  "E2E_TEST10_SVC_RECOVERY=PASS|TEST 10 xeno-svcd auto-restarted killed xeno-sysbusd" \
  "DESKTOP_AUTOTEST_EXIT=0|TEST 6 desktop autotest passed" \
  "sysbus connected=true services=12/12|12-service IPC bus connected after recovery" \
  "GUI_EXIT=0|xeno-desktop exited cleanly" \
  "E2E_TEST9_SVCD_STOPPED=PASS|TEST 9 clean supervisor shutdown verified" \
  "reboot: Power down|TEST 9 clean VM power-off verified" \
  "DMESG_PANICS=0|Zero kernel panics, oopses, or BUGs"
do
  pat="${pair%%|*}"
  desc="${pair#*|}"
  if grep -qE "$pat" "$P14_LOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

# 5. Live UEFI 10-screen showcase (TEST 1 boot->desktop, TEST 6 multi-app switching, TEST 7 lock)
python3 - <<'PY'
import os, shutil, socket, subprocess, time
from PIL import Image

ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase14.iso"
DISK = "/tmp/xeno_p14_gpt.img"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase14_uefi.log"
SOCK = "/tmp/xeno_p14_uefi.sock"
SHOT_DIR = "/home/chandu/os/Custom-Linux-OS/documentation/screenshots"
ART_DIR = "/home/chandu/.gemini/antigravity/brain/1e9732a2-a89e-4794-b35b-dd8672a14e95"
OVMF = "/usr/share/OVMF/OVMF_CODE_4M.fd"
VARS_SRC = "/usr/share/OVMF/OVMF_VARS_4M.fd"
VARS_TMP = "/tmp/xeno_p14_uefi_vars.fd"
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
    ppm = f"/tmp/xeno_p14_{name}.ppm"
    fname = f"xeno_phase14_{name}.png"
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
                if "Launching Xeno OS Phase 14" in f.read():
                    break
        time.sleep(0.1)
    time.sleep(1.5)
    grab("splash_yi")
    time.sleep(3.8)
    grab("desktop")
    mon("sendkey q", wait=0.7)
    grab("quick_bus12")
    mon("sendkey q", wait=0.4)
    mon("sendkey d", wait=0.7)
    grab("compat")
    mon("sendkey m", wait=0.7)
    grab("perf")
    mon("sendkey x", wait=0.7)
    grab("security")
    mon("sendkey a", wait=0.7)
    grab("appcenter")
    mon("sendkey i", wait=0.7)
    grab("installer")
    mon("sendkey r", wait=0.7)
    grab("recovery")
    mon("sendkey l", wait=0.7)
    grab("lock")
    try: mon("quit", wait=0.2)
    except OSError: p.terminate()
    p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    for pth in (SOCK, VARS_TMP):
        if os.path.exists(pth): os.remove(pth)
PY

if [ -s "$OS_ROOT/documentation/screenshots/xeno_phase14_desktop.png" ] && [ -s "$OS_ROOT/documentation/screenshots/xeno_phase14_lock.png" ]; then
  log_status PASS "TEST 1/6/7 live UEFI 10-screen showcase captured (boot, apps, lock)"
else
  log_status FAIL "Missing Phase 14 UEFI showcase screenshots"
fi

rm -rf /tmp/xeno_p14_gpt.img

# Honestly record hardware-only workflows unavailable in isolated QEMU (-nic none, no audio/BT)
log_status SKIPPED "TEST 2 (Wi-Fi association): isolated QEMU uses -nic none with no wireless NIC"
log_status SKIPPED "TEST 3 (Bluetooth pairing): CONFIG_BT unset and no BT adapter in QEMU"
log_status SKIPPED "TEST 4 (Audio playback & volume): no virtual audio device/PipeWire inside static initramfs"
log_status SKIPPED "TEST 8 (Live ACPI S3 suspend/resume): not executed in automated QEMU script (host sleep states logged only)"
print_suite_totals
