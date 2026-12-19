#!/usr/bin/env python3
"""Build Xeno OS Phase 6.1 initramfs (minimal charcoal boot splash + quiet boot) and xeno-os-phase6.1.iso."""

import gzip
import os
import shutil
import stat
import subprocess
import sys

ROOT = "/home/chandu/os/Custom-Linux-OS"
BUILD_DIR = os.path.join(ROOT, "build")
ROOTFS_DIR = os.path.join(BUILD_DIR, "xeno-phase6.1-rootfs")
INITRAMFS_OUT = os.path.join(BUILD_DIR, "xeno-phase6.1-initramfs.cpio.gz")
ISO_STAGE = os.path.join(BUILD_DIR, "xeno-phase6.1-iso")
ISO_OUT = os.path.join(ROOT, "xeno-os-phase6.1.iso")

BZIMAGE = os.path.join(ROOT, "kernel/linux-kernel/arch/x86/boot/bzImage")
RUST_INIT = os.path.join(ROOT, "target/release/custom-init")
XENO_SVCD = os.path.join(ROOT, "target/release/xeno-svcd")
XENOCTL = os.path.join(ROOT, "target/release/xenoctl")
XENO_SEC = os.path.join(ROOT, "target/release/xeno-sec")
XENO_DESKTOP = os.path.join(ROOT, "target/release/xeno-desktop")
GRUB_CFG = os.path.join(ROOT, "bootloader/xeno-phase6.1/boot/grub/grub.cfg")
CONFIGS_XENO = os.path.join(ROOT, "configs/xeno")
APPS_SRC = os.path.join(CONFIGS_XENO, "applications")
PLYMOUTH_SRC = os.path.join(CONFIGS_XENO, "plymouth/xeno-minimal")
BUSYBOX_BIN = "/usr/bin/busybox"

MULTICALL_LINKS = [
    "xeno-sysinfo", "xeno-ps", "xeno-mem", "xeno-df", "xeno-log",
    "xeno-cfg", "xeno-hw", "xeno-fs", "xeno-net", "xeno-mon", "xeno-svc",
]

OS_RELEASE = """NAME="Xeno OS"
ID=xeno
VERSION_ID="0.6.1-phase6.1"
PRETTY_NAME="Xeno OS 0.6.1 (Minimal Splash + Rust Desktop + Linux 7.4.0-rc7)"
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

# Start splash + desktop IMMEDIATELY in parallel with xeno-svcd so splash appears without delay
# and crossfades seamlessly into the desktop the instant services come online.
RCS_SCRIPT = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin

if [ -e /dev/dri/card0 ]; then
  echo "[rcS] Launching Xeno Splash & Desktop on /dev/dri/card0..."
  /usr/bin/xeno-desktop >/var/log/xeno/desktop.log 2>&1 &
else
  # Brief retry in case DRM device node appears right after init starts
  d=0
  while [ "$d" -lt 10 ] && [ ! -e /dev/dri/card0 ]; do
    sleep 0.1
    d=$((d + 1))
  done
  if [ -e /dev/dri/card0 ]; then
    echo "[rcS] Launching Xeno Splash & Desktop on /dev/dri/card0..."
    /usr/bin/xeno-desktop >/var/log/xeno/desktop.log 2>&1 &
  else
    echo "[rcS] No /dev/dri/card0 found; falling back cleanly to text shell."
  fi
fi

/usr/bin/xeno-svcd daemon >/var/log/xeno/svcd-console.log 2>&1 &
/usr/bin/xenoctl net up lo 2>/dev/null || true

# Wait briefly for services to report ready (non-blocking for splash display)
i=0
while [ "$i" -lt 30 ]; do
  if [ -f /run/xeno/services/xeno-logd.pid ] && [ -f /run/xeno/services/xeno-monitord.pid ] && [ -f /run/xeno/services/xeno-secmon.pid ]; then
    break
  fi
  sleep 0.1
  i=$((i + 1))
done
/usr/bin/xeno-svcd status
exit 0
"""

IN_VM_SPLASH_SUITE = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin
echo "=== XENO_PHASE6_1_SPLASH_START ==="

# Check DRM & Plymouth theme staging
d=0
while [ "$d" -lt 20 ] && [ ! -e /dev/dri/card0 ]; do
  sleep 0.2
  d=$((d + 1))
done
[ -e /dev/dri/card0 ] && echo "DRM_CARD0=PRESENT" || echo "DRM_CARD0=MISSING"
[ -f /usr/share/plymouth/themes/xeno-minimal/xeno-minimal.plymouth ] && echo "PLYMOUTH_THEME_STAGED=yes" || echo "PLYMOUTH_THEME_STAGED=no"

# Launch splash & services in parallel, measure real splash-to-desktop transition
/usr/bin/xeno-desktop --duration-secs 3 >/tmp/p61_desktop.log 2>&1 &
GUI_PID=$!
sleep 0.15
/usr/bin/xeno-svcd daemon >/var/log/xeno/svcd-console.log 2>&1 &
SVCD_PID=$!
wait "$GUI_PID"
echo "GUI_EXIT=$?"
cat /tmp/p61_desktop.log

# Preview PPM test
/usr/bin/xeno-desktop --splash-preview /tmp/xeno_splash_preview.ppm
[ -s /tmp/xeno_splash_preview.ppm ] && echo "SPLASH_PPM_SIZE=$(wc -c < /tmp/xeno_splash_preview.ppm)" || echo "SPLASH_PPM_SIZE=0"
rm -f /tmp/xeno_splash_preview.ppm

kill -TERM "$SVCD_PID" 2>/dev/null || true
wait "$SVCD_PID" 2>/dev/null || true
echo "DMESG_PANICS=$(dmesg | grep -E 'Kernel panic|Oops:|BUG:' | wc -l)"
echo "=== XENO_PHASE6_1_SPLASH_END ==="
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
    for req in (BZIMAGE, RUST_INIT, XENO_SVCD, XENOCTL, XENO_SEC, XENO_DESKTOP, GRUB_CFG, BUSYBOX_BIN, APPS_SRC, PLYMOUTH_SRC):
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
        "usr/share", "usr/share/applications", "usr/share/xeno",
        "usr/share/plymouth/themes/xeno-minimal", "root", "home", "home/alice",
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
        (XENO_DESKTOP, "usr/bin/xeno-desktop"),
    ]:
        dst = os.path.join(ROOTFS_DIR, rel)
        shutil.copy2(src, dst)
        os.chmod(dst, 0o755)
    for link in MULTICALL_LINKS:
        os.symlink("xenoctl", os.path.join(ROOTFS_DIR, "usr/bin", link))

    for fname in sorted(os.listdir(APPS_SRC)):
        if fname.endswith(".desktop"):
            shutil.copy2(
                os.path.join(APPS_SRC, fname),
                os.path.join(ROOTFS_DIR, "usr/share/applications", fname),
            )
    for fname in sorted(os.listdir(PLYMOUTH_SRC)):
        shutil.copy2(
            os.path.join(PLYMOUTH_SRC, fname),
            os.path.join(ROOTFS_DIR, "usr/share/plymouth/themes/xeno-minimal", fname),
        )
    wp_src = os.path.join(CONFIGS_XENO, "assets/xeno_wave_1280x800.ppm")
    if os.path.exists(wp_src):
        shutil.copy2(wp_src, os.path.join(ROOTFS_DIR, "usr/share/xeno/wallpaper.ppm"))

    write_text(os.path.join(ROOTFS_DIR, "etc/os-release"), OS_RELEASE)
    write_text(os.path.join(ROOTFS_DIR, "etc/hostname"), "xeno-os\n")
    write_text(os.path.join(ROOTFS_DIR, "etc/passwd"), PASSWD)
    write_text(os.path.join(ROOTFS_DIR, "etc/group"), GROUP)
    write_text(os.path.join(ROOTFS_DIR, "etc/profile"), PROFILE)
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/shadow.db"), "", 0o600)
    write_text(os.path.join(ROOTFS_DIR, "etc/init.d/rcS"), RCS_SCRIPT, 0o755)
    write_text(os.path.join(ROOTFS_DIR, "etc/tests/xeno_phase6_1_suite.sh"), IN_VM_SPLASH_SUITE, 0o755)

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
