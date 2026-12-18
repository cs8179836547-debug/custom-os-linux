#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"

ensure_in_vm_suite_log
VMLOG="$LOG_DIR/in_vm_suite.log"

for kv in \
  "FS_EXT4_MOUNT=PASS:ext4 /dev/vda mount" \
  "FS_EXT4_READ=rust-linux-fs-ok:ext4 directory/file creation and readback" \
  "FS_EXT4_PERM=-rw-r-----:ext4 chmod permissions" \
  "FS_EXT4_UMOUNT=PASS:ext4 clean unmount" \
  "FS_TMPFS_READ=tmpfs-ok:tmpfs creation/read/delete"
do
  expect="${kv%%:*}"
  desc="${kv#*:}"
  if grep -q "$expect" "$VMLOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc"
  fi
done

if grep -q "FS_EXT4_DF=/dev/vda" "$VMLOG" && grep -q "FS_ROOT_DF=tmpfs" "$VMLOG"; then
  log_status PASS "df disk space reporting verified on ext4 and tmpfs"
else
  log_status FAIL "df disk space reporting failed"
fi

print_suite_totals
