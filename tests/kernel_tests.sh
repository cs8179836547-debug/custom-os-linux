#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

KDIR="$OS_ROOT/kernel/linux-kernel"

if [ -f "$KDIR/arch/x86/boot/bzImage" ] && file "$KDIR/arch/x86/boot/bzImage" | grep -q "Linux kernel x86 boot executable"; then
  log_status PASS "bzImage exists and is a valid x86 boot executable ($(du -h "$KDIR/arch/x86/boot/bzImage" | awk '{print $1}'))"
else
  log_status FAIL "bzImage missing or invalid"
fi

if [ -f "$KDIR/vmlinux" ] && readelf -h "$KDIR/vmlinux" | grep -q "Advanced Micro Devices X86-64"; then
  log_status PASS "vmlinux is ELF64 x86-64 ($(du -h "$KDIR/vmlinux" | awk '{print $1}'))"
else
  log_status FAIL "vmlinux missing or not x86-64 ELF64"
fi

if nm -n "$KDIR/vmlinux" | grep -q "_RNv"; then
  log_status PASS "vmlinux contains linked Rust core symbols"
else
  log_status FAIL "No Rust symbols found in vmlinux"
fi

if make -C "$KDIR" LLVM=1 rustavailable >/dev/null 2>&1; then
  log_status PASS "make LLVM=1 rustavailable succeeds"
else
  log_status FAIL "make LLVM=1 rustavailable failed"
fi

for opt in CONFIG_RUST CONFIG_HAVE_RUST CONFIG_RUST_IS_AVAILABLE CONFIG_BLK_DEV_INITRD CONFIG_EXT4_FS CONFIG_VIRTIO CONFIG_DEVTMPFS; do
  if grep -q "^${opt}=y" "$KDIR/.config"; then
    log_status PASS "$opt=y enabled in .config"
  else
    log_status FAIL "$opt not enabled in .config"
  fi
done

KO_COUNT=$(find "$KDIR" -name '*.ko' | wc -l)
if [ "$KO_COUNT" -gt 0 ]; then
  log_status PASS "Built $KO_COUNT kernel modules (.ko)"
else
  log_status FAIL "No .ko modules found"
fi

print_suite_totals
