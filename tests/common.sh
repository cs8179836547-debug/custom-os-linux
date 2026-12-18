#!/usr/bin/env bash
set -u

export OS_ROOT="/home/chandu/os/Custom-Linux-OS"
export LOG_DIR="$OS_ROOT/tests/logs"
mkdir -p "$LOG_DIR"

PASS_COUNT=0
FAIL_COUNT=0
BLOCKED_COUNT=0
SKIPPED_COUNT=0
PARTIAL_COUNT=0

log_status() {
  local status="$1"
  local msg="$2"
  printf "[%s] %s\n" "$status" "$msg"
  case "$status" in
    PASS) PASS_COUNT=$((PASS_COUNT + 1)) ;;
    FAIL) FAIL_COUNT=$((FAIL_COUNT + 1)) ;;
    BLOCKED) BLOCKED_COUNT=$((BLOCKED_COUNT + 1)) ;;
    SKIPPED) SKIPPED_COUNT=$((SKIPPED_COUNT + 1)) ;;
    PARTIAL) PARTIAL_COUNT=$((PARTIAL_COUNT + 1)) ;;
  esac
}

ensure_in_vm_suite_log() {
  local log_file="$LOG_DIR/in_vm_suite.log"
  if [ ! -f "$log_file" ] || ! grep -q "=== IN_VM_SUITE_END ===" "$log_file"; then
    python3 "$OS_ROOT/tests/vm_run.py" rust-suite >/dev/null
  fi
}

print_suite_totals() {
  printf "TOTALS: PASS=%d FAIL=%d BLOCKED=%d SKIPPED=%d PARTIAL=%d\n" \
    "$PASS_COUNT" "$FAIL_COUNT" "$BLOCKED_COUNT" "$SKIPPED_COUNT" "$PARTIAL_COUNT"
  if [ "$FAIL_COUNT" -gt 0 ]; then
    return 1
  fi
  return 0
}
