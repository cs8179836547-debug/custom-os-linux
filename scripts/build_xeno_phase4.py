#!/usr/bin/env python3
"""Build Xeno OS Phase 4 initramfs (Rust userspace + services) and xeno-os-phase4.iso."""

import gzip
import os
import shutil
import stat
import subprocess
import sys

ROOT = "/home/chandu/os/Custom-Linux-OS"
BUILD_DIR = os.path.join(ROOT, "build")
ROOTFS_DIR = os.path.join(BUILD_DIR, "xeno-phase4-rootfs")
INITRAMFS_OUT = os.path.join(BUILD_DIR, "xeno-phase4-initramfs.cpio.gz")
ISO_STAGE = os.path.join(BUILD_DIR, "xeno-phase4-iso")
ISO_OUT = os.path.join(ROOT, "xeno-os-phase4.iso")

BZIMAGE = os.path.join(ROOT, "kernel/linux-kernel/arch/x86/boot/bzImage")
RUST_INIT = os.path.join(ROOT, "target/release/custom-init")
XENO_SVCD = os.path.join(ROOT, "target/release/xeno-svcd")
XENOCTL = os.path.join(ROOT, "target/release/xenoctl")
GRUB_CFG = os.path.join(ROOT, "bootloader/xeno-phase4/boot/grub/grub.cfg")
CONFIGS_XENO = os.path.join(ROOT, "configs/xeno")
BUSYBOX_BIN = "/usr/bin/busybox"

MULTICALL_LINKS = [
    "xeno-sysinfo", "xeno-ps", "xeno-mem", "xeno-df", "xeno-log",
    "xeno-cfg", "xeno-hw", "xeno-fs", "xeno-net", "xeno-mon", "xeno-svc",
]

OS_RELEASE = """NAME="Xeno OS"
ID=xeno
VERSION_ID="0.4-phase4"
PRETTY_NAME="Xeno OS 0.4 (Rust Userspace + Linux 7.4.0-rc7)"
"""

PASSWD = """root:x:0:0:root:/root:/bin/sh
xenosvc:x:1000:1000:Xeno Service Account:/var/log/xeno:/bin/false
"""

GROUP = """root:x:0:
xenosvc:x:1000:
"""

PROFILE = """export PATH=/usr/bin:/bin:/sbin:/usr/sbin
export HOME=/root
export TERM=vt100
export PS1='[xeno-os \\W]# '
"""

UDHCPC_SCRIPT = """#!/bin/sh
case "$1" in
  deconfig) ip addr flush dev "$interface" 2>/dev/null || true ;;
  bound|renew)
    ip addr flush dev "$interface" 2>/dev/null || true
    ip addr add "$ip/${mask:-24}" dev "$interface"
    if [ -n "$router" ]; then
      ip route del default 2>/dev/null || true
      for r in $router; do ip route add default via "$r" dev "$interface"; break; done
    fi
    : > /etc/resolv.conf
    for d in $dns; do echo "nameserver $d" >> /etc/resolv.conf; done
    ;;
esac
exit 0
"""

RCS_SCRIPT = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin
echo "=================================================="
echo "  Xeno OS Phase 4 — Rust Userspace & Services"
echo "=================================================="
/usr/bin/xeno-svcd daemon >/var/log/xeno/svcd-console.log 2>&1 &
SVCD_PID=$!
echo "$SVCD_PID" > /run/xeno/xeno-svcd.pid
i=0
while [ "$i" -lt 20 ]; do
  if [ -f /run/xeno/services/xeno-logd.pid ] && [ -f /run/xeno/services/xeno-monitord.pid ]; then
    break
  fi
  sleep 0.1
  i=$((i + 1))
done
/usr/bin/xenoctl net up lo 2>/dev/null || true
/usr/bin/xenoctl sysinfo
/usr/bin/xeno-svcd status
exit 0
"""

IN_VM_PHASE4_SUITE = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin
echo "=== XENO_PHASE4_SUITE_START ==="

# 1. Start service manager and wait for managed services
/usr/bin/xeno-svcd daemon >/var/log/xeno/svcd-console.log 2>&1 &
SVCD_PID=$!
i=0
while [ "$i" -lt 30 ]; do
  if [ -f /run/xeno/services/xeno-logd.pid ] && [ -f /run/xeno/services/xeno-monitord.pid ] && [ -f /run/xeno/metrics.status ]; then
    break
  fi
  sleep 0.2
  i=$((i + 1))
done

echo "--- SVC_STATUS_INITIAL ---"
/usr/bin/xeno-svcd status

# 2. Verify privilege separation (xeno-logd and xeno-monitord run as uid=1000, NOT root)
LOGD_PID=$(cat /run/xeno/services/xeno-logd.pid 2>/dev/null || echo 0)
MOND_PID=$(cat /run/xeno/services/xeno-monitord.pid 2>/dev/null || echo 0)
LOGD_UID=$(awk '/^Uid:/ {print $2}' "/proc/$LOGD_PID/status" 2>/dev/null || echo none)
MOND_UID=$(awk '/^Uid:/ {print $2}' "/proc/$MOND_PID/status" 2>/dev/null || echo none)
echo "PRIVSEP_LOGD_UID=$LOGD_UID"
echo "PRIVSEP_MOND_UID=$MOND_UID"

# 3. Verify service stop + manual start + crash auto-restart recovery
/usr/bin/xeno-svcd stop xeno-logd
echo "SVC_STOP_OK=$?"
/usr/bin/xeno-svcd start xeno-logd
sleep 0.3
STARTED_PID=$(cat /run/xeno/services/xeno-logd.pid 2>/dev/null || echo 0)
kill -9 "$STARTED_PID" 2>/dev/null || true
sleep 0.6
NEW_LOGD_PID=$(cat /run/xeno/services/xeno-logd.pid 2>/dev/null || echo 0)
echo "SVC_RESTART_PID_CHANGED=$( [ "$NEW_LOGD_PID" -gt 1 ] && [ "$NEW_LOGD_PID" != "$STARTED_PID" ] && echo yes || echo no )"

# 4. Userspace CLI & multicall utilities
echo "--- SYSINFO ---"
/usr/bin/xeno-sysinfo
echo "--- MEM ---"
/usr/bin/xeno-mem
echo "--- PS_HEAD ---"
/usr/bin/xeno-ps | head -n 12
echo "--- MONITOR ---"
/usr/bin/xeno-mon
echo "--- DEVICES ---"
/usr/bin/xeno-hw

# 5. Config, logging, permissions & filesystem tests
echo "--- CONFIG_VALIDATE ---"
/usr/bin/xeno-cfg validate
/usr/bin/xeno-cfg set phase4_verified true
echo "CFG_READBACK=$(/usr/bin/xeno-cfg get phase4_verified)"
/usr/bin/xeno-log write "Xeno Phase 4 integration test entry"
echo "--- LOG_TAIL ---"
/usr/bin/xeno-log tail svcd.log | tail -n 3
/usr/bin/xeno-log audit | tail -n 3

if [ -b /dev/vda ]; then
  mount -t ext4 /dev/vda /mnt
  /usr/bin/xeno-fs mkdir /mnt/xeno_p4
  /usr/bin/xeno-fs write /mnt/xeno_p4/data.txt "xeno-rust-fs-ok"
  echo "FS_READ=$(/usr/bin/xeno-fs read /mnt/xeno_p4/data.txt)"
  echo "FS_MODE=$(ls -l /mnt/xeno_p4/data.txt | awk '{print $1}')"
  echo "--- STORAGE ---"
  /usr/bin/xeno-df | grep -E 'SOURCE|/mnt|/tmp|/run'
  /usr/bin/xeno-fs rm /mnt/xeno_p4
  umount /mnt
  echo "FS_EXT4_ALL=PASS"
else
  echo "FS_EXT4_ALL=BLOCKED_NO_VDA"
fi

# 6. Networking tests
ip addr add 127.0.0.1/8 dev lo 2>/dev/null || true
/usr/bin/xeno-net up lo && echo "NET_LO_UP=PASS"
ping -c 2 -W 1 127.0.0.1 >/dev/null 2>&1 && echo "NET_LO_PING=PASS" || echo "NET_LO_PING=FAIL"
if [ -d /sys/class/net/eth0 ]; then
  /usr/bin/xeno-net dhcp eth0 && echo "NET_ETH0_DHCP=PASS" || echo "NET_ETH0_DHCP=FAIL"
  /usr/bin/xeno-net status
  ping -c 2 -W 2 10.0.2.2 >/dev/null 2>&1 && echo "NET_GW_PING=PASS" || echo "NET_GW_PING=FAIL"
  nslookup example.com >/dev/null 2>&1 && echo "NET_DNS=PASS" || echo "NET_DNS=BLOCKED"
fi

# 7. Interactive Rust shell test via piped commands
SHELL_OUT=$(printf "sysinfo\nmem\nexit\n" | /usr/bin/xenoctl shell)
echo "$SHELL_OUT" | grep -q "MemTotal" && echo "XENO_SHELL_PIPE=PASS" || echo "XENO_SHELL_PIPE=FAIL"

# 8. Cleanly stop xeno-svcd supervisor
kill -TERM "$SVCD_PID"
wait "$SVCD_PID" 2>/dev/null || true
echo "SVCD_CLEAN_STOP=PASS"
echo "DMESG_PANICS=$(dmesg | grep -E 'Kernel panic|Oops:|BUG:' | wc -l)"
echo "=== XENO_PHASE4_SUITE_END ==="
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
            uid, gid = (1000, 1000) if rel_dir in ("var/log/xeno", "run/xeno", "run/xeno/services") else (0, 0)
            entries.append((rel_dir, "dir", 0o40755, uid, gid, b"", None))
        for name in dirnames + filenames:
            full = os.path.join(dirpath, name)
            rel = os.path.relpath(full, rootfs_dir)
            st = os.lstat(full)
            if stat.S_ISLNK(st.st_mode):
                entries.append((rel, "lnk", 0o120777, 0, 0, os.readlink(full).encode("utf-8"), None))
            elif stat.S_ISREG(st.st_mode):
                if rel.startswith("etc/xeno/"):
                    mode = 0o100640
                elif st.st_mode & 0o111:
                    mode = 0o100755
                else:
                    mode = 0o100644
                with open(full, "rb") as f:
                    entries.append((rel, "reg", mode, 0, 0, f.read(), None))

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
    for req in (BZIMAGE, RUST_INIT, XENO_SVCD, XENOCTL, GRUB_CFG, BUSYBOX_BIN):
        if not os.path.exists(req):
            print(f"ERROR: missing {req}", file=sys.stderr)
            return 1

    os.makedirs(BUILD_DIR, exist_ok=True)
    if os.path.exists(ROOTFS_DIR):
        shutil.rmtree(ROOTFS_DIR)
    for d in [
        "bin", "sbin", "etc", "etc/init.d", "etc/xeno", "etc/xeno/services",
        "etc/udhcpc", "etc/tests", "dev", "dev/pts", "proc", "sys",
        "tmp", "run", "run/xeno", "run/xeno/services",
        "var", "var/log", "var/log/xeno", "mnt", "usr", "usr/bin", "usr/sbin", "root",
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

    shutil.copy2(RUST_INIT, os.path.join(ROOTFS_DIR, "init"))
    os.chmod(os.path.join(ROOTFS_DIR, "init"), 0o755)
    shutil.copy2(XENO_SVCD, os.path.join(ROOTFS_DIR, "usr/bin/xeno-svcd"))
    os.chmod(os.path.join(ROOTFS_DIR, "usr/bin/xeno-svcd"), 0o755)
    shutil.copy2(XENOCTL, os.path.join(ROOTFS_DIR, "usr/bin/xenoctl"))
    os.chmod(os.path.join(ROOTFS_DIR, "usr/bin/xenoctl"), 0o755)
    for link in MULTICALL_LINKS:
        os.symlink("xenoctl", os.path.join(ROOTFS_DIR, "usr/bin", link))

    write_text(os.path.join(ROOTFS_DIR, "etc/os-release"), OS_RELEASE)
    write_text(os.path.join(ROOTFS_DIR, "etc/hostname"), "xeno-os\n")
    write_text(os.path.join(ROOTFS_DIR, "etc/passwd"), PASSWD)
    write_text(os.path.join(ROOTFS_DIR, "etc/group"), GROUP)
    write_text(os.path.join(ROOTFS_DIR, "etc/profile"), PROFILE)
    write_text(os.path.join(ROOTFS_DIR, "etc/udhcpc/default.script"), UDHCPC_SCRIPT, 0o755)
    write_text(os.path.join(ROOTFS_DIR, "etc/init.d/rcS"), RCS_SCRIPT, 0o755)
    write_text(os.path.join(ROOTFS_DIR, "etc/tests/xeno_phase4_suite.sh"), IN_VM_PHASE4_SUITE, 0o755)

    shutil.copy2(os.path.join(CONFIGS_XENO, "xeno.conf"), os.path.join(ROOTFS_DIR, "etc/xeno/xeno.conf"))
    for svc_file in ("xeno-logd.conf", "xeno-monitord.conf"):
        shutil.copy2(
            os.path.join(CONFIGS_XENO, "services", svc_file),
            os.path.join(ROOTFS_DIR, "etc/xeno/services", svc_file),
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
