#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"

ORIG_ISO="$OS_ROOT/custom-linux-os.iso"
ORIG_GRUB="$OS_ROOT/bootloader/boot-image/boot/grub/grub.cfg"

if grub-script-check "$ORIG_GRUB" >/dev/null 2>&1; then
  log_status PASS "Original grub.cfg syntax valid"
else
  log_status FAIL "Original grub.cfg syntax error"
fi

if [ -f "$ORIG_ISO" ] && xorriso -indev "$ORIG_ISO" -ls /boot >/dev/null 2>&1; then
  log_status PASS "Original custom-linux-os.iso readable by xorriso ($(du -h "$ORIG_ISO" | awk '{print $1}'))"
else
  log_status FAIL "Original custom-linux-os.iso missing or unreadable"
fi

python3 "$OS_ROOT/tests/vm_run.py" baseline >/dev/null
BASE_LOG="$LOG_DIR/baseline_boot.log"
if grep -q "Linux version 7.4.0-rc7" "$BASE_LOG"; then
  log_status PASS "Original ISO loads GRUB and boots Linux 7.4.0-rc7"
else
  log_status FAIL "Original ISO failed to boot kernel"
fi

if grep -q "Unable to mount root fs" "$BASE_LOG"; then
  log_status PARTIAL "Original custom-linux-os.iso lacks rootfs/init (expected kernel-only prototype VFS panic)"
else
  log_status PASS "Original custom-linux-os.iso mounted rootfs"
fi

python3 "$OS_ROOT/tests/vm_run.py" busybox >/dev/null
BB_LOG="$LOG_DIR/busybox_boot.log"
if grep -q "BUSYBOX_AUTOTEST_PASS" "$BB_LOG" && grep -q "reboot: Power down" "$BB_LOG"; then
  log_status PASS "Separate BusyBox test ISO boots /init, mounts rootfs, and powers off cleanly"
else
  log_status FAIL "Separate BusyBox test ISO failed"
fi

print_suite_totals
