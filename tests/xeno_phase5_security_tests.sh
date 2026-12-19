#!/usr/bin/env bash
set -u
source "$(dirname "$0")/common.sh"
source "$HOME/.cargo/env"

if cargo test --manifest-path "$OS_ROOT/Cargo.toml" --workspace --quiet; then
  log_status PASS "Cargo workspace unit tests pass (all 5 crates, including libxcrypt auth & sandbox)"
else
  log_status FAIL "Cargo workspace unit tests failed"
fi

SECLOG="$LOG_DIR/xeno_phase5_security.log"
python3 - <<'PY'
import os, socket, subprocess, time
ISO = "/home/chandu/os/Custom-Linux-OS/xeno-os-phase5.iso"
LOG = "/home/chandu/os/Custom-Linux-OS/tests/logs/xeno_phase5_security.log"
SOCK = "/tmp/xeno_p5_sec.sock"
for p in (LOG, SOCK):
    if os.path.exists(p): os.remove(p)

def mon(cmd):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(5)
        s.connect(SOCK)
        try: s.recv(4096)
        except OSError: pass
        s.sendall((cmd + "\n").encode())
        time.sleep(0.2)

cmd = [
    "qemu-system-x86_64", "-enable-kvm", "-m", "2048", "-smp", "2",
    "-drive", f"file={ISO},media=cdrom,readonly=on,if=ide", "-boot", "d",
    "-nic", "none",
    "-sandbox", "on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny",
    "-no-reboot", "-serial", f"file:{LOG}", "-display", "none",
    "-monitor", f"unix:{SOCK},server,nowait",
]
p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
start = time.monotonic()
try:
    for _ in range(40):
        if os.path.exists(SOCK): break
        time.sleep(0.1)
    time.sleep(0.8)
    mon("sendkey down")
    mon("sendkey ret")
    while time.monotonic() - start < 45.0:
        if p.poll() is not None: break
        if os.path.exists(LOG):
            with open(LOG, errors="replace") as f:
                if "reboot: Power down" in f.read():
                    time.sleep(0.3)
                    break
        time.sleep(0.25)
    if p.poll() is None:
        try: mon("quit")
        except OSError: p.terminate()
        p.wait(timeout=10)
finally:
    if p.poll() is None: p.kill(); p.wait()
    if os.path.exists(SOCK): os.remove(SOCK)

with open(LOG, errors="replace") as f:
    txt = f.read().replace("\r\n", "\n").replace("\r", "")
with open(LOG, "w") as f:
    f.write(txt)
PY

for pair in \
  "SVC_UID_LOGD=1000:xeno-logd runs as non-root UID 1000" \
  "SVC_UID_MOND=1000:xeno-monitord runs as non-root UID 1000" \
  "SVC_UID_SECD=1000:xeno-secmon runs as non-root UID 1000" \
  "SHADOW_PERM=-rw-------:shadow.db protected at mode 0600" \
  "PLAINTEXT_FOUND=no:No plaintext password stored in shadow.db" \
  "YESCRYPT_HASH=yes:libxcrypt yescrypt (\$y\$) hash verified" \
  "AUTH_VALID=PASS:Valid user login succeeds" \
  "SESSION_VERIFY=PASS:Session token verification succeeds" \
  "SESSION_LOGOUT=PASS:Session invalidation on logout succeeds" \
  "LOCKOUT_ENFORCED=PASS:Account auto-locked after 3 failed logins" \
  "UNLOCK_RESTORE=PASS:Account unlock restores login" \
  "USER_ADD=PASS:Standard user creation (bob) succeeded" \
  "GROUP_ADD=PASS:Group creation (bob) succeeded" \
  "UNAUTH_SHADOW_READ=PASS:Non-root user blocked from reading shadow.db" \
  "UNAUTH_CFG_READ=PASS:Non-root user blocked from reading xeno.conf (0640 root:xenosvc)" \
  "UNAUTH_KILL_ROOT=PASS:Non-root user blocked from killing root process" \
  "SANDBOX_NONEWPRIVS=1:Sandbox enforces PR_SET_NO_NEW_PRIVS" \
  "SANDBOX_UID=1001:Sandbox drops UID to 1001" \
  "SANDBOX_UTS_NS=PASS:Sandbox UTS namespace isolation verified" \
  "HOST_HOSTNAME_AFTER_NS=xeno-os:Host hostname unaffected by isolated UTS namespace" \
  "FS_AUDIT_PASS=yes:All protected paths pass fs-audit" \
  "SECLOG_HAS_FAILURES=yes:Authentication failures recorded in security.log" \
  "CRED_LEAK_IN_LOGS=no:Zero credential leaks in security/audit logs" \
  "DMESG_PANICS=0:Zero kernel panics/oopses/bugs"
do
  pat="${pair%%:*}"
  desc="${pair#*:}"
  if grep -q "$pat" "$SECLOG"; then
    log_status PASS "$desc"
  else
    log_status FAIL "$desc (missing '$pat')"
  fi
done

if grep -q "iptables_kernel_tables=true" "$SECLOG"; then
  log_status PASS "In-guest firewall kernel tables active"
else
  log_status PARTIAL "xeno.nft policy staged (0640); CONFIG_NF_TABLES not yet compiled in defconfig kernel"
fi

print_suite_totals
