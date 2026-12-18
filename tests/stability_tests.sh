#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"

ensure_in_vm_suite_log
VMLOG="$LOG_DIR/in_vm_suite.log"

if grep -q "STRESS_MEM_64M=67108864" "$VMLOG"; then
  log_status PASS "64 MiB tmpfs memory allocation stress test passed"
else
  log_status FAIL "64 MiB memory allocation stress test failed"
fi

if grep -q "STRESS_FORK_20=PASS" "$VMLOG"; then
  log_status PASS "20-worker CPU/process fork & termination test passed"
else
  log_status FAIL "20-worker CPU/process fork test failed"
fi

if grep -q "KERNEL_DMESG_PANICS=0" "$VMLOG"; then
  log_status PASS "Zero kernel panics/oops/bugs in guest dmesg"
else
  log_status FAIL "Kernel panic/oops/bug detected in guest dmesg"
fi

BOOT_CYCLES_OK=0
for i in 1 2 3; do
  if python3 "$OS_ROOT/tests/vm_run.py" rust-interactive 2>/dev/null | grep -q "ok=True"; then
    BOOT_CYCLES_OK=$((BOOT_CYCLES_OK + 1))
  fi
done
if [ "$BOOT_CYCLES_OK" -eq 3 ]; then
  log_status PASS "3/3 repeated boot & clean shutdown cycles succeeded"
else
  log_status FAIL "Repeated boot cycle check failed ($BOOT_CYCLES_OK/3 succeeded)"
fi

if [ "${RUN_30MIN_STABILITY:-0}" = "1" ]; then
  SOAK_START=$(date +%s)
  SOAK_PASS=0
  SOAK_FAIL=0
  while [ $(( $(date +%s) - SOAK_START )) -lt 1800 ]; do
    if python3 "$OS_ROOT/tests/vm_run.py" rust-suite >/dev/null 2>&1 && grep -q "KERNEL_DMESG_PANICS=0" "$VMLOG"; then
      SOAK_PASS=$((SOAK_PASS + 1))
    else
      SOAK_FAIL=$((SOAK_FAIL + 1))
      break
    fi
  done
  if [ "$SOAK_FAIL" -eq 0 ] && [ "$SOAK_PASS" -gt 0 ]; then
    log_status PASS "30-minute continuous stability soak completed ($SOAK_PASS cycles, 0 failures)"
  else
    log_status FAIL "30-minute stability soak failed after $SOAK_PASS cycles"
  fi
else
  log_status SKIPPED "30-minute continuous stability soak test not executed (set RUN_30MIN_STABILITY=1 to run 1800s soak)"
fi

print_suite_totals
