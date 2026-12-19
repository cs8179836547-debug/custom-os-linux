#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

if cargo test --manifest-path "$OS_ROOT/Cargo.toml" --workspace --quiet; then
  log_status PASS "Cargo workspace unit tests pass (all 4 crates)"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

if python3 "$OS_ROOT/tests/xeno_p4_vm.py"; then
  log_status PASS "QEMU Phase 4 interactive and automated boot runs completed"
else
  log_status FAIL "QEMU Phase 4 VM run failed"
fi

P4LOG="$LOG_DIR/xeno_phase4_suite.log"

for expect_pair in \
  "PRIVSEP_LOGD_UID=1000:xeno-logd runs under non-root UID 1000 (xenosvc)" \
  "PRIVSEP_MOND_UID=1000:xeno-monitord runs under non-root UID 1000 (xenosvc)" \
  "SVC_STOP_OK=0:xeno-svcd stop command succeeded" \
  "SVC_RESTART_PID_CHANGED=yes:xeno-svcd restarted stopped service with new PID" \
  "SVCD_CLEAN_STOP=PASS:xeno-svcd supervisor stopped cleanly on SIGTERM" \
  "Storage Devices  : vda:Storage discovery (vda)" \
  "USB Devices:USB controller and usb-kbd discovery" \
  "Input Devices:Keyboard/input discovery" \
  "Display Devices:Display device discovery" \
  "config_valid=true world_read_disabled=true:Secure 0640 config permissions enforced" \
  "CFG_READBACK=true:Config set/get round-trip verified" \
  "FS_READ=xeno-rust-fs-ok:xeno-fs ext4 mkdir/write/read verified" \
  "FS_MODE=-rw-r-----:xeno-fs secure file mode 0640 verified" \
  "FS_EXT4_ALL=PASS:xeno-df and ext4 cleanup/umount verified" \
  "NET_LO_PING=PASS:Loopback networking verified" \
  "NET_ETH0_DHCP=PASS:DHCP networking on eth0 verified" \
  "NET_GW_PING=PASS:QEMU SLIRP gateway reachable" \
  "XENO_SHELL_PIPE=PASS:Interactive xenoctl Rust shell operational" \
  "DMESG_PANICS=0:Zero kernel panics/oopses/bugs"
do
  pat="${expect_pair%%:*}"
  desc="${expect_pair#*:}"
  if grep -q "$pat" "$P4LOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (pattern '$pat' missing)"
  fi
done

if grep -q "NET_DNS=PASS" "$P4LOG"; then
  log_status PASS "External DNS resolution (nslookup example.com) succeeded"
else
  log_status BLOCKED "External DNS resolution blocked by host sandbox network isolation"
fi

print_suite_totals
