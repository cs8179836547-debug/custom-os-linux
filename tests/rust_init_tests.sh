#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

CRATE_DIR="$OS_ROOT/userspace/custom-init"
BIN="$CRATE_DIR/target/release/custom-init"

if cargo test --manifest-path "$CRATE_DIR/Cargo.toml" --quiet; then
  log_status PASS "custom-init Cargo unit tests pass"
else
  log_status FAIL "custom-init Cargo unit tests failed"
fi

if [ -x "$BIN" ] && file "$BIN" | grep -q "x86-64" && file "$BIN" | grep -q "static"; then
  log_status PASS "custom-init binary is executable static-pie x86-64 ($(du -h "$BIN" | awk '{print $1}'))"
else
  log_status FAIL "custom-init binary missing, non-executable, or wrong target/linking"
fi

if "$BIN" 2>&1 | grep -q "refusing privileged PID 1 setup"; then
  log_status PASS "custom-init non-PID-1 safety guard verified"
else
  log_status FAIL "custom-init non-PID-1 safety guard failed"
fi

python3 "$OS_ROOT/tests/vm_run.py" rust-interactive >/dev/null
RI_LOG="$LOG_DIR/rust_interactive.log"
if grep -q "Custom Linux OS Rust init starting (pid=1)" "$RI_LOG" && grep -q "PID1_COMM=init" "$RI_LOG"; then
  log_status PASS "Rust custom-init starts as PID 1 inside QEMU"
else
  log_status FAIL "Rust custom-init failed to start as PID 1"
fi

if grep -q "INTERACTIVE_SHELL_OK" "$RI_LOG"; then
  log_status PASS "Interactive /bin/sh operational under Rust PID 1"
else
  log_status FAIL "Interactive /bin/sh failed under Rust PID 1"
fi

if grep -q "shutting down cleanly" "$RI_LOG" && grep -q "reboot: Power down" "$RI_LOG"; then
  log_status PASS "PID 1 handled SIGTERM and performed clean poweroff"
else
  log_status FAIL "PID 1 shutdown signal handling failed"
fi

ensure_in_vm_suite_log
if grep -q "PROC_ZOMBIES=0" "$LOG_DIR/in_vm_suite.log"; then
  log_status PASS "PID 1 child process reaping verified (0 zombies)"
else
  log_status FAIL "Zombie processes detected under PID 1"
fi

print_suite_totals
