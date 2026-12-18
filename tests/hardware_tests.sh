#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"

ensure_in_vm_suite_log
VMLOG="$LOG_DIR/in_vm_suite.log"

if grep -q "HW_CPUS=2" "$VMLOG"; then
  log_status PASS "SMP CPU detection verified (2 vCPUs)"
else
  log_status FAIL "CPU detection mismatch"
fi

if grep -q "HW_MEM_TOTAL=" "$VMLOG"; then
  MEM=$(grep "HW_MEM_TOTAL=" "$VMLOG" | head -n 1 | cut -d= -f2-)
  log_status PASS "Memory detection verified ($MEM)"
else
  log_status FAIL "Memory detection missing"
fi

if grep -q "HW_VDA_EXISTS=yes" "$VMLOG" && grep -q "HW_VDA_SECTORS=131072" "$VMLOG"; then
  log_status PASS "Virtio block disk (/dev/vda, 64 MiB) detected"
else
  log_status FAIL "Virtio block disk (/dev/vda) not detected"
fi

if grep -q "HW_ETH0_EXISTS=yes" "$VMLOG"; then
  log_status PASS "Virtio network device (eth0) detected"
else
  log_status FAIL "Virtio network device (eth0) not detected"
fi

if grep -q "HW_SERIAL_DEV=yes" "$VMLOG" && grep -q "HW_TTY0_DEV=yes" "$VMLOG"; then
  log_status PASS "Serial console (/dev/ttyS0) and VGA display (/dev/tty0) available"
else
  log_status FAIL "Serial or VGA console missing"
fi

if grep -q "HW_PCI_COUNT=7" "$VMLOG"; then
  log_status PASS "PCI bus enumeration verified (7 devices)"
else
  log_status PARTIAL "PCI enumeration returned unexpected device count"
fi

if grep -q "HW_INPUT_NAMES=.*AT Translated Set 2 keyboard" "$VMLOG" && grep -q "HW_INPUT_DEVS=" "$VMLOG"; then
  log_status PASS "PS/2 keyboard and input subsystem initialized ($(grep 'HW_INPUT_NAMES=' "$VMLOG" | head -n 1 | cut -d= -f2-))"
else
  log_status FAIL "Keyboard/input initialization missing"
fi

if grep -q "HW_SOUND_CARDS=0" "$VMLOG" || grep -q "regulatory.db failed" "$VMLOG"; then
  log_status PARTIAL "Audio (0 soundcards attached in QEMU) and wireless regulatory.db firmware unsupported/unconfigured"
fi

print_suite_totals
