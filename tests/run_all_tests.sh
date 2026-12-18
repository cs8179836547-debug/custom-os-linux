#!/usr/bin/env bash
set -u

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
OS_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
LOG_DIR="$SCRIPT_DIR/logs"
SUMMARY_FILE="$LOG_DIR/summary.txt"
mkdir -p "$LOG_DIR"

SUITES=(
  kernel_tests.sh
  boot_tests.sh
  rust_init_tests.sh
  hardware_tests.sh
  filesystem_tests.sh
  network_tests.sh
  stability_tests.sh
)

TOTAL_PASS=0
TOTAL_FAIL=0
TOTAL_BLOCKED=0
TOTAL_SKIPPED=0
TOTAL_PARTIAL=0
OVERALL_EXIT=0

: > "$SUMMARY_FILE"
echo "=== Custom-Linux-OS Full Test Runner ($(date -Iseconds)) ===" | tee -a "$SUMMARY_FILE"

for suite in "${SUITES[@]}"; do
  log_path="$LOG_DIR/${suite%.sh}.log"
  echo "" | tee -a "$SUMMARY_FILE"
  echo "--- Running $suite ---" | tee -a "$SUMMARY_FILE"
  bash "$SCRIPT_DIR/$suite" > "$log_path" 2>&1
  rc=$?
  cat "$log_path" | tee -a "$SUMMARY_FILE"
  echo "[EXIT_CODE] $suite=$rc" | tee -a "$SUMMARY_FILE"

  p=$(grep -c '^\[PASS\]' "$log_path" || true)
  f=$(grep -c '^\[FAIL\]' "$log_path" || true)
  b=$(grep -c '^\[BLOCKED\]' "$log_path" || true)
  s=$(grep -c '^\[SKIPPED\]' "$log_path" || true)
  pt=$(grep -c '^\[PARTIAL\]' "$log_path" || true)

  TOTAL_PASS=$((TOTAL_PASS + p))
  TOTAL_FAIL=$((TOTAL_FAIL + f))
  TOTAL_BLOCKED=$((TOTAL_BLOCKED + b))
  TOTAL_SKIPPED=$((TOTAL_SKIPPED + s))
  TOTAL_PARTIAL=$((TOTAL_PARTIAL + pt))

  if [ "$rc" -ne 0 ] || [ "$f" -gt 0 ]; then
    OVERALL_EXIT=1
  fi
done

echo "" | tee -a "$SUMMARY_FILE"
echo "=== FINAL AGGREGATE COUNTS ===" | tee -a "$SUMMARY_FILE"
printf "PASS=%d FAIL=%d BLOCKED=%d SKIPPED=%d PARTIAL=%d OVERALL_EXIT=%d\n" \
  "$TOTAL_PASS" "$TOTAL_FAIL" "$TOTAL_BLOCKED" "$TOTAL_SKIPPED" "$TOTAL_PARTIAL" "$OVERALL_EXIT" | tee -a "$SUMMARY_FILE"

exit "$OVERALL_EXIT"
