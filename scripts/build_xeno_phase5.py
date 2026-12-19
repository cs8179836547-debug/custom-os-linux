#!/usr/bin/env python3
"""Build Xeno OS Phase 5 initramfs (security architecture) and xeno-os-phase5.iso."""

import gzip
import os
import shutil
import stat
import subprocess
import sys

ROOT = "/home/chandu/os/Custom-Linux-OS"
BUILD_DIR = os.path.join(ROOT, "build")
ROOTFS_DIR = os.path.join(BUILD_DIR, "xeno-phase5-rootfs")
INITRAMFS_OUT = os.path.join(BUILD_DIR, "xeno-phase5-initramfs.cpio.gz")
ISO_STAGE = os.path.join(BUILD_DIR, "xeno-phase5-iso")
ISO_OUT = os.path.join(ROOT, "xeno-os-phase5.iso")

BZIMAGE = os.path.join(ROOT, "kernel/linux-kernel/arch/x86/boot/bzImage")
RUST_INIT = os.path.join(ROOT, "target/release/custom-init")
XENO_SVCD = os.path.join(ROOT, "target/release/xeno-svcd")
XENOCTL = os.path.join(ROOT, "target/release/xenoctl")
XENO_SEC = os.path.join(ROOT, "target/release/xeno-sec")
GRUB_CFG = os.path.join(ROOT, "bootloader/xeno-phase5/boot/grub/grub.cfg")
CONFIGS_XENO = os.path.join(ROOT, "configs/xeno")
BUSYBOX_BIN = "/usr/bin/busybox"

MULTICALL_LINKS = [
    "xeno-sysinfo", "xeno-ps", "xeno-mem", "xeno-df", "xeno-log",
    "xeno-cfg", "xeno-hw", "xeno-fs", "xeno-net", "xeno-mon", "xeno-svc",
]

OS_RELEASE = """NAME="Xeno OS"
ID=xeno
VERSION_ID="0.5-phase5"
PRETTY_NAME="Xeno OS 0.5 (Security Hardened + Rust + Linux 7.4.0-rc7)"
"""

PASSWD = """root:x:0:0:root:/root:/bin/sh
xenosvc:x:1000:1000:Xeno Service Account:/var/log/xeno:/bin/false
alice:x:1001:1001:Standard User:/home/alice:/bin/sh
"""

GROUP = """root:x:0:
xenosvc:x:1000:
alice:x:1001:
"""

PROFILE = """export PATH=/usr/bin:/bin:/sbin:/usr/sbin
export HOME=/root
export TERM=vt100
export PS1='[xeno-os \\W]# '
"""

RCS_SCRIPT = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin
/usr/bin/xeno-svcd daemon >/var/log/xeno/svcd-console.log 2>&1 &
i=0
while [ "$i" -lt 25 ]; do
  if [ -f /run/xeno/services/xeno-logd.pid ] && [ -f /run/xeno/services/xeno-monitord.pid ] && [ -f /run/xeno/services/xeno-secmon.pid ]; then
    break
  fi
  sleep 0.1
  i=$((i + 1))
done
/usr/bin/xenoctl net up lo 2>/dev/null || true
/usr/bin/xeno-svcd status
exit 0
"""

IN_VM_SECURITY_SUITE = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin
echo "=== XENO_PHASE5_SEC_START ==="

# 1. Start managed services (including xeno-secmon)
/usr/bin/xeno-svcd daemon >/var/log/xeno/svcd-console.log 2>&1 &
SVCD_PID=$!
i=0
while [ "$i" -lt 30 ]; do
  if [ -f /run/xeno/services/xeno-logd.pid ] && [ -f /run/xeno/services/xeno-monitord.pid ] && [ -f /run/xeno/services/xeno-secmon.pid ]; then
    break
  fi
  sleep 0.2
  i=$((i + 1))
done
sleep 0.5
/usr/bin/xeno-svcd status

LOGD_UID=$(awk '/^Uid:/ {print $2}' "/proc/$(cat /run/xeno/services/xeno-logd.pid)/status" 2>/dev/null || echo none)
MOND_UID=$(awk '/^Uid:/ {print $2}' "/proc/$(cat /run/xeno/services/xeno-monitord.pid)/status" 2>/dev/null || echo none)
SECD_UID=$(awk '/^Uid:/ {print $2}' "/proc/$(cat /run/xeno/services/xeno-secmon.pid)/status" 2>/dev/null || echo none)
echo "SVC_UID_LOGD=$LOGD_UID"
echo "SVC_UID_MOND=$MOND_UID"
echo "SVC_UID_SECD=$SECD_UID"

# 2. Authentication & password hashing (yescrypt via libxcrypt, zero plaintext)
echo 'XenoTestPass#2026' | /usr/bin/xeno-sec auth set-password alice
SHADOW_MODE=$(ls -l /etc/xeno/shadow.db | awk '{print $1}')
echo "SHADOW_PERM=$SHADOW_MODE"
grep -q 'XenoTestPass#2026' /etc/xeno/shadow.db && echo "PLAINTEXT_FOUND=yes" || echo "PLAINTEXT_FOUND=no"
grep -q '\\$y\\$' /etc/xeno/shadow.db && echo "YESCRYPT_HASH=yes" || echo "YESCRYPT_HASH=no"

LOGIN_OUT=$(echo 'XenoTestPass#2026' | /usr/bin/xeno-sec auth login alice)
echo "AUTH_VALID=$(echo "$LOGIN_OUT" | grep -q 'LOGIN_OK' && echo PASS || echo FAIL)"
SESS_TOK=$(echo "$LOGIN_OUT" | sed -n 's/.*session=//p')
/usr/bin/xeno-sec auth verify-session "$SESS_TOK" | grep -q 'username=alice' && echo "SESSION_VERIFY=PASS" || echo "SESSION_VERIFY=FAIL"
/usr/bin/xeno-sec auth logout "$SESS_TOK"
/usr/bin/xeno-sec auth verify-session "$SESS_TOK" >/dev/null 2>&1 && echo "SESSION_LOGOUT=FAIL" || echo "SESSION_LOGOUT=PASS"

# 3 failed attempts -> auto lockout
echo 'wrong1' | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1 || true
echo 'wrong2' | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1 || true
echo 'wrong3' | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1 || true
echo 'XenoTestPass#2026' | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1 && echo "LOCKOUT_ENFORCED=FAIL" || echo "LOCKOUT_ENFORCED=PASS"
/usr/bin/xeno-sec auth unlock alice
echo 'XenoTestPass#2026' | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1 && echo "UNLOCK_RESTORE=PASS" || echo "UNLOCK_RESTORE=FAIL"

# 3. User & group management
/usr/bin/xeno-sec user add bob 1002 1002 /home/bob /bin/sh
grep -q '^bob:x:1002:1002:' /etc/passwd && echo "USER_ADD=PASS" || echo "USER_ADD=FAIL"
grep -q '^bob:x:1002:' /etc/group && echo "GROUP_ADD=PASS" || echo "GROUP_ADD=FAIL"

# 4. Unauthorized access prevention (standard user alice uid=1001)
/usr/bin/xeno-sec sandbox --uid 1001 --gid 1001 -- /bin/sh -c 'cat /etc/xeno/shadow.db' >/dev/null 2>&1 && echo "UNAUTH_SHADOW_READ=FAIL" || echo "UNAUTH_SHADOW_READ=PASS"
/usr/bin/xeno-sec sandbox --uid 1001 --gid 1001 -- /bin/sh -c 'cat /etc/xeno/xeno.conf' >/dev/null 2>&1 && echo "UNAUTH_CFG_READ=FAIL" || echo "UNAUTH_CFG_READ=PASS"
/usr/bin/xeno-sec sandbox --uid 1001 --gid 1001 -- /usr/bin/xeno-sec sandbox kill "$SVCD_PID" >/dev/null 2>&1 && echo "UNAUTH_KILL_ROOT=FAIL" || echo "UNAUTH_KILL_ROOT=PASS"

# 5. Process isolation (NoNewPrivs + UTS namespace + UID drop)
SANDBOX_NNP=$(/usr/bin/xeno-sec sandbox --uid 1001 --gid 1001 -- /bin/sh -c "awk '/^NoNewPrivs:/ {print \\$2}' /proc/self/status")
echo "SANDBOX_NONEWPRIVS=$SANDBOX_NNP"
SANDBOX_UID=$(/usr/bin/xeno-sec sandbox --uid 1001 --gid 1001 -- /bin/id -u)
echo "SANDBOX_UID=$SANDBOX_UID"
/usr/bin/xeno-sec sandbox --uts -- /bin/sh -c 'hostname isolated-ns && [ "$(hostname)" = "isolated-ns" ]' && echo "SANDBOX_UTS_NS=PASS" || echo "SANDBOX_UTS_NS=FAIL"
echo "HOST_HOSTNAME_AFTER_NS=$(hostname)"

# 6. Filesystem security audit
echo "--- FS_AUDIT ---"
/usr/bin/xeno-sec fs-audit && echo "FS_AUDIT_PASS=yes" || echo "FS_AUDIT_PASS=no"

# 7. Network security & kernel security audit
echo "--- FW_STATUS ---"
/usr/bin/xeno-sec fw status
/usr/bin/xeno-sec fw sockets
echo "--- KERNEL_AUDIT ---"
/usr/bin/xeno-sec kernel-audit

# 8. Security monitor verification (wait for next 2s scan)
sleep 2.3
echo "--- SECMON_STATUS ---"
cat /run/xeno/secmon.status
grep -q 'auth_failure' /var/log/xeno/security.log && echo "SECLOG_HAS_FAILURES=yes" || echo "SECLOG_HAS_FAILURES=no"
grep -q 'XenoTestPass#2026' /var/log/xeno/security.log /var/log/xeno/audit.log && echo "CRED_LEAK_IN_LOGS=yes" || echo "CRED_LEAK_IN_LOGS=no"

kill -TERM "$SVCD_PID"
wait "$SVCD_PID" 2>/dev/null || true
echo "DMESG_PANICS=$(dmesg | grep -E 'Kernel panic|Oops:|BUG:' | wc -l)"
echo "=== XENO_PHASE5_SEC_END ==="
exit 0
"""


def cpio_header(ino: int, mode: int, uid: int, gid: int, nlink: int,
                mtime: int, filesize: int, devmajor: int, devminor: int,
                rdevmajor: int, rdevminor: int, namesize: int) -> bytes:
    return (
        f"070701"
        f"{ino:08x}{mode:08x}{uid:08x}{gid:08x}"
        f"{nlink:08x}{mtime:08x}{filesize:08x}"
        f"{devmajor:08x}{devminor:08x}{rdevmajor:08x}{rdevminor:08x}"
        f"{namesize:08x}00000000"
    ).encode("ascii")


def pad4(n: int) -> bytes:
    return b"\x00" * ((4 - (n % 4)) % 4)


def pack_cpio_gz(rootfs_dir: str, out_cpio_gz: str) -> None:
    entries = []
    ino = 1
    base_dev = os.stat(rootfs_dir).st_dev

    for dirpath, dirnames, filenames in os.walk(rootfs_dir, followlinks=False):
        dirnames.sort()
        filenames.sort()
        rel_dir = os.path.relpath(dirpath, rootfs_dir)
        if rel_dir != ".":
            if rel_dir == "tmp":
                mode, uid, gid = 0o41777, 0, 0
            elif rel_dir in ("etc/xeno", "etc/xeno/services", "etc/xeno/firewall"):
                mode, uid, gid = 0o40750, 0, 1000
            elif rel_dir == "run/xeno/sessions":
                mode, uid, gid = 0o40700, 0, 0
            elif rel_dir == "var/log/xeno":
                mode, uid, gid = 0o40750, 1000, 1000
            elif rel_dir in ("run/xeno", "run/xeno/services"):
                mode, uid, gid = 0o40755, 1000, 1000
            elif rel_dir == "home/alice":
                mode, uid, gid = 0o40700, 1001, 1001
            else:
                mode, uid, gid = 0o40755, 0, 0
            entries.append((rel_dir, "dir", mode, uid, gid, b"", None))

        for name in dirnames + filenames:
            full = os.path.join(dirpath, name)
            rel = os.path.relpath(full, rootfs_dir)
            st = os.lstat(full)
            if stat.S_ISLNK(st.st_mode):
                entries.append((rel, "lnk", 0o120777, 0, 0, os.readlink(full).encode("utf-8"), None))
            elif stat.S_ISREG(st.st_mode):
                if rel == "etc/xeno/shadow.db":
                    mode, uid, gid = 0o100600, 0, 0
                elif rel.startswith("etc/xeno/"):
                    mode, uid, gid = 0o100640, 0, 1000
                elif st.st_mode & 0o111:
                    mode, uid, gid = 0o100755, 0, 0
                else:
                    mode, uid, gid = 0o100644, 0, 0
                with open(full, "rb") as f:
                    entries.append((rel, "reg", mode, uid, gid, f.read(), None))

    dev_nodes = [
        ("dev/console", 0o20600, (5, 1)),
        ("dev/null", 0o20666, (1, 3)),
        ("dev/zero", 0o20666, (1, 5)),
        ("dev/tty", 0o20666, (5, 0)),
        ("dev/tty0", 0o20620, (4, 0)),
        ("dev/ttyS0", 0o20660, (4, 64)),
        ("dev/random", 0o20666, (1, 8)),
        ("dev/urandom", 0o20666, (1, 9)),
    ]
    for rel, mode, rdev in dev_nodes:
        entries.append((rel, "chr", mode, 0, 0, b"", rdev))

    with gzip.open(out_cpio_gz, "wb") as gz:
        for rel, kind, mode, uid, gid, data, rdev in entries:
            name_bytes = rel.encode("utf-8") + b"\x00"
            nlink = 2 if kind == "dir" else 1
            rmaj, rmin = rdev if rdev else (0, 0)
            hdr = cpio_header(ino, mode, uid, gid, nlink, 0, len(data), 0, base_dev & 0xff, rmaj, rmin, len(name_bytes))
            gz.write(hdr)
            gz.write(name_bytes)
            gz.write(pad4(len(hdr) + len(name_bytes)))
            if data:
                gz.write(data)
                gz.write(pad4(len(data)))
            ino += 1
        trailer = b"TRAILER!!!\x00"
        hdr = cpio_header(0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, len(trailer))
        gz.write(hdr)
        gz.write(trailer)
        gz.write(pad4(len(hdr) + len(trailer)))


def write_text(path: str, content: str, mode: int = 0o644) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(content)
    os.chmod(path, mode)


def main() -> int:
    for req in (BZIMAGE, RUST_INIT, XENO_SVCD, XENOCTL, XENO_SEC, GRUB_CFG, BUSYBOX_BIN):
        if not os.path.exists(req):
            print(f"ERROR: missing {req}", file=sys.stderr)
            return 1

    os.makedirs(BUILD_DIR, exist_ok=True)
    if os.path.exists(ROOTFS_DIR):
        shutil.rmtree(ROOTFS_DIR)
    for d in [
        "bin", "sbin", "etc", "etc/init.d", "etc/xeno", "etc/xeno/services",
        "etc/xeno/firewall", "etc/tests", "dev", "dev/pts", "proc", "sys",
        "tmp", "run", "run/xeno", "run/xeno/services", "run/xeno/sessions",
        "var", "var/log", "var/log/xeno", "mnt", "usr", "usr/bin", "usr/sbin",
        "root", "home", "home/alice",
    ]:
        os.makedirs(os.path.join(ROOTFS_DIR, d), exist_ok=True)

    bb_dst = os.path.join(ROOTFS_DIR, "bin/busybox")
    shutil.copy2(BUSYBOX_BIN, bb_dst)
    os.chmod(bb_dst, 0o755)
    for app in subprocess.check_output([BUSYBOX_BIN, "--list"], text=True).splitlines():
        app = app.strip()
        if not app or app == "busybox":
            continue
        dst = os.path.join(ROOTFS_DIR, "bin", app)
        if not os.path.lexists(dst):
            os.symlink("busybox", dst)

    for src, rel in [
        (RUST_INIT, "init"),
        (XENO_SVCD, "usr/bin/xeno-svcd"),
        (XENOCTL, "usr/bin/xenoctl"),
        (XENO_SEC, "usr/bin/xeno-sec"),
    ]:
        dst = os.path.join(ROOTFS_DIR, rel)
        shutil.copy2(src, dst)
        os.chmod(dst, 0o755)
    for link in MULTICALL_LINKS:
        os.symlink("xenoctl", os.path.join(ROOTFS_DIR, "usr/bin", link))

    write_text(os.path.join(ROOTFS_DIR, "etc/os-release"), OS_RELEASE)
    write_text(os.path.join(ROOTFS_DIR, "etc/hostname"), "xeno-os\n")
    write_text(os.path.join(ROOTFS_DIR, "etc/passwd"), PASSWD)
    write_text(os.path.join(ROOTFS_DIR, "etc/group"), GROUP)
    write_text(os.path.join(ROOTFS_DIR, "etc/profile"), PROFILE)
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/shadow.db"), "", 0o600)
    write_text(os.path.join(ROOTFS_DIR, "etc/init.d/rcS"), RCS_SCRIPT, 0o755)
    write_text(os.path.join(ROOTFS_DIR, "etc/tests/xeno_phase5_suite.sh"), IN_VM_SECURITY_SUITE, 0o755)

    shutil.copy2(os.path.join(CONFIGS_XENO, "xeno.conf"), os.path.join(ROOTFS_DIR, "etc/xeno/xeno.conf"))
    shutil.copy2(os.path.join(CONFIGS_XENO, "firewall/xeno.nft"), os.path.join(ROOTFS_DIR, "etc/xeno/firewall/xeno.nft"))
    for svc in ("xeno-logd.conf", "xeno-monitord.conf", "xeno-secmon.conf"):
        shutil.copy2(
            os.path.join(CONFIGS_XENO, "services", svc),
            os.path.join(ROOTFS_DIR, "etc/xeno/services", svc),
        )

    pack_cpio_gz(ROOTFS_DIR, INITRAMFS_OUT)

    if os.path.exists(ISO_STAGE):
        shutil.rmtree(ISO_STAGE)
    os.makedirs(os.path.join(ISO_STAGE, "boot/grub"), exist_ok=True)
    shutil.copy2(BZIMAGE, os.path.join(ISO_STAGE, "boot/vmlinuz-xeno"))
    shutil.copy2(INITRAMFS_OUT, os.path.join(ISO_STAGE, "boot/initramfs-xeno.cpio.gz"))
    shutil.copy2(GRUB_CFG, os.path.join(ISO_STAGE, "boot/grub/grub.cfg"))
    subprocess.run(["grub-mkrescue", "-o", ISO_OUT, ISO_STAGE], check=True)
    print(f"Built {INITRAMFS_OUT} and {ISO_OUT} cleanly.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
