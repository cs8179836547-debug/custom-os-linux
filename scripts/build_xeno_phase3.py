#!/usr/bin/env python3
"""Build Xeno OS Phase 3 initramfs and bootable xeno-os-phase3.iso."""

import gzip
import os
import shutil
import stat
import subprocess
import sys

ROOT = "/home/chandu/os/Custom-Linux-OS"
BUILD_DIR = os.path.join(ROOT, "build")
ROOTFS_DIR = os.path.join(BUILD_DIR, "xeno-phase3-rootfs")
INITRAMFS_OUT = os.path.join(BUILD_DIR, "xeno-phase3-initramfs.cpio.gz")
ISO_STAGE = os.path.join(BUILD_DIR, "xeno-phase3-iso")
ISO_OUT = os.path.join(ROOT, "xeno-os-phase3.iso")

BZIMAGE = os.path.join(ROOT, "kernel/linux-kernel/arch/x86/boot/bzImage")
RUST_INIT = os.path.join(ROOT, "target/release/custom-init")
GRUB_CFG = os.path.join(ROOT, "bootloader/xeno-phase3/boot/grub/grub.cfg")
BUSYBOX_BIN = "/usr/bin/busybox"

OS_RELEASE = """NAME="Xeno OS"
ID=xeno
VERSION_ID="0.3-phase3"
PRETTY_NAME="Xeno OS 0.3 (Rust + Linux 7.4.0-rc7)"
HOME_URL="https://github.com/cs8179836547-debug/custom-os-linux"
"""

PROFILE = """export PATH=/bin:/sbin:/usr/bin:/usr/sbin
export HOME=/root
export TERM=vt100
export PS1='[xeno-os \\W]# '
"""

RCS_SCRIPT = """#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
echo "=========================================="
echo "  Welcome to Xeno OS (Phase 3)"
echo "  Kernel : $(uname -r) ($(uname -m))"
echo "  PID 1  : $(cat /proc/1/comm 2>/dev/null || echo init)"
echo "=========================================="
ip addr add 127.0.0.1/8 dev lo 2>/dev/null || true
ip link set lo up 2>/dev/null || true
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
            entries.append((rel_dir, "dir", 0o40755, b"", None))
        for name in dirnames + filenames:
            full = os.path.join(dirpath, name)
            rel = os.path.relpath(full, rootfs_dir)
            st = os.lstat(full)
            if stat.S_ISLNK(st.st_mode):
                entries.append((rel, "lnk", 0o120777, os.readlink(full).encode("utf-8"), None))
            elif stat.S_ISREG(st.st_mode):
                mode = 0o100755 if (st.st_mode & 0o111) else 0o100644
                with open(full, "rb") as f:
                    entries.append((rel, "reg", mode, f.read(), None))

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
        entries.append((rel, "chr", mode, b"", rdev))

    with gzip.open(out_cpio_gz, "wb") as gz:
        for rel, kind, mode, data, rdev in entries:
            name_bytes = rel.encode("utf-8") + b"\x00"
            nlink = 2 if kind == "dir" else 1
            rmaj, rmin = rdev if rdev else (0, 0)
            hdr = cpio_header(ino, mode, 0, 0, nlink, 0, len(data), 0, base_dev & 0xff, rmaj, rmin, len(name_bytes))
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
    with open(path, "w") as f:
        f.write(content)
    os.chmod(path, mode)


def main() -> int:
    for req in (BZIMAGE, RUST_INIT, GRUB_CFG, BUSYBOX_BIN):
        if not os.path.exists(req):
            print(f"ERROR: missing required file: {req}", file=sys.stderr)
            return 1

    os.makedirs(BUILD_DIR, exist_ok=True)
    if os.path.exists(ROOTFS_DIR):
        shutil.rmtree(ROOTFS_DIR)
    for d in [
        "bin", "sbin", "etc", "etc/init.d", "dev", "dev/pts",
        "proc", "sys", "tmp", "run", "mnt", "usr", "usr/bin", "usr/sbin", "root",
    ]:
        os.makedirs(os.path.join(ROOTFS_DIR, d), exist_ok=True)

    bb_dst = os.path.join(ROOTFS_DIR, "bin/busybox")
    shutil.copy2(BUSYBOX_BIN, bb_dst)
    os.chmod(bb_dst, 0o755)
    applets = subprocess.check_output([BUSYBOX_BIN, "--list"], text=True).splitlines()
    for app in applets:
        app = app.strip()
        if not app or app == "busybox":
            continue
        dst = os.path.join(ROOTFS_DIR, "bin", app)
        if not os.path.lexists(dst):
            os.symlink("busybox", dst)

    init_dst = os.path.join(ROOTFS_DIR, "init")
    shutil.copy2(RUST_INIT, init_dst)
    os.chmod(init_dst, 0o755)

    write_text(os.path.join(ROOTFS_DIR, "etc/os-release"), OS_RELEASE)
    write_text(os.path.join(ROOTFS_DIR, "etc/hostname"), "xeno-os\n")
    write_text(os.path.join(ROOTFS_DIR, "etc/passwd"), "root:x:0:0:root:/root:/bin/sh\n")
    write_text(os.path.join(ROOTFS_DIR, "etc/group"), "root:x:0:\n")
    write_text(os.path.join(ROOTFS_DIR, "etc/profile"), PROFILE)
    write_text(os.path.join(ROOTFS_DIR, "etc/init.d/rcS"), RCS_SCRIPT, mode=0o755)

    pack_cpio_gz(ROOTFS_DIR, INITRAMFS_OUT)

    if os.path.exists(ISO_STAGE):
        shutil.rmtree(ISO_STAGE)
    grub_dir = os.path.join(ISO_STAGE, "boot/grub")
    os.makedirs(grub_dir, exist_ok=True)
    shutil.copy2(BZIMAGE, os.path.join(ISO_STAGE, "boot/vmlinuz-xeno"))
    shutil.copy2(INITRAMFS_OUT, os.path.join(ISO_STAGE, "boot/initramfs-xeno.cpio.gz"))
    shutil.copy2(GRUB_CFG, os.path.join(grub_dir, "grub.cfg"))

    subprocess.run(["grub-mkrescue", "-o", ISO_OUT, ISO_STAGE], check=True)
    print(f"Built {INITRAMFS_OUT} and {ISO_OUT} successfully.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
