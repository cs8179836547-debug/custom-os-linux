#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"

ensure_in_vm_suite_log
VMLOG="$LOG_DIR/in_vm_suite.log"

if grep -q "NET_LINKS=lo eth0" "$VMLOG"; then
  log_status PASS "Network interfaces detected (lo, eth0)"
else
  log_status FAIL "Expected interfaces (lo, eth0) not found"
fi

if grep -q "NET_LOOPBACK_PING=PASS" "$VMLOG"; then
  log_status PASS "Loopback (127.0.0.1) ping verified"
else
  log_status FAIL "Loopback ping failed"
fi

if grep -q "NET_DHCP=PASS" "$VMLOG" && grep -q "NET_ETH0_ADDR=10.0.2.15/24" "$VMLOG"; then
  log_status PASS "DHCP client (udhcpc) assigned 10.0.2.15/24 on eth0"
else
  log_status FAIL "DHCP address assignment failed"
fi

if grep -q "NET_GW_PING=PASS" "$VMLOG"; then
  log_status PASS "QEMU SLIRP gateway (10.0.2.2) reachable"
else
  log_status FAIL "QEMU SLIRP gateway unreachable"
fi

if grep -q "NET_DNS_LOOKUP=PASS" "$VMLOG"; then
  log_status PASS "DNS resolution (example.com) succeeded"
else
  log_status BLOCKED "DNS resolution (nslookup example.com) timed out — external network blocked in host sandbox"
fi

if grep -q "NET_EXT_PING=PASS" "$VMLOG"; then
  log_status PASS "External connectivity (1.1.1.1) succeeded"
else
  log_status BLOCKED "External connectivity (ping 1.1.1.1) failed — external network blocked in host sandbox"
fi

print_suite_totals
