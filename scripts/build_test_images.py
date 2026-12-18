#!/usr/bin/env python3
"""Build separate BusyBox and Rust PID 1 test initramfs/ISO images and a 64 MiB ext4 test disk."""

import gzip
import os
import shutil
import stat
import subprocess
import sys

ROOT = "/home/chandu/os/Custom-Linux-OS"
BUILD_DIR = os.path.join(ROOT, "build")
BZIMAGE = os.path.join(ROOT, "kernel/linux-kernel/arch/x86/boot/bzImage")
BUSYBOX_BIN = "/usr/bin/busybox"
RUST_INIT_BIN = os.path.join(ROOT, "userspace/custom-init/target/release/custom-init")

UDHCPC_SCRIPT = """#!/bin/sh
case "$1" in
  deconfig)
    ip addr flush dev "$interface" 2>/dev/null || true
    ;;
  bound|renew)
    ip addr flush dev "$interface" 2>/dev/null || true
    ip addr add "$ip/${mask:-24}" dev "$interface"
    if [ -n "$router" ]; then
      ip route del default 2>/dev/null || true
      for r in $router; do
        ip route add default via "$r" dev "$interface"
        break
      done
    fi
    : > /etc/resolv.conf
    for d in $dns; do
      echo "nameserver $d" >> /etc/resolv.conf
    done
    ;;
esac
exit 0
"""

BUSYBOX_INIT_SCRIPT = """#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
mkdir -p /proc /sys /dev /tmp /run /mnt
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev 2>/dev/null || true
mount -t tmpfs tmpfs /tmp
hostname busybox-test-os

echo "[busybox-init] Rootfs mounted and /init started (PID $$)"
if grep -q 'busybox_autotest=1' /proc/cmdline; then
  echo "BUSYBOX_INIT_PID=$$"
  echo "BUSYBOX_UNAME=$(uname -a)"
  echo "BUSYBOX_MOUNTS_OK=$(grep -cE ' /(proc|sys|tmp) ' /proc/mounts)"
  mkdir -p /tmp/bb_fs_test
  echo "hello-busybox" > /tmp/bb_fs_test/msg.txt
  echo "BUSYBOX_FILE_CONTENT=$(cat /tmp/bb_fs_test/msg.txt)"
  rm -rf /tmp/bb_fs_test
  echo "BUSYBOX_AUTOTEST_PASS"
  sync
  poweroff -f
fi
exec /bin/sh
"""

IN_VM_TEST_SCRIPT = """#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
echo "=== IN_VM_SUITE_START ==="
echo "PID1_COMM=$(cat /proc/1/comm 2>/dev/null || echo missing)"
echo "HOSTNAME=$(hostname)"
echo "UNAME=$(uname -a)"
echo "MOUNTS_BEGIN"
cat /proc/mounts
echo "MOUNTS_END"

# 1. Process management & zombie reaping check
(sleep 0.2) &
CHILD_PID=$!
sh -c 'sleep 0.1 &'
sleep 0.5
ZOMBIES=$(ps | awk '$3 == "Z" {print $0}' | wc -l)
echo "PROC_ZOMBIES=$ZOMBIES"

# 2. Hardware detection
echo "HW_CPUS=$(nproc)"
echo "HW_MEM_TOTAL=$(awk '/MemTotal:/ {print $2, $3}' /proc/meminfo)"
echo "HW_PCI_COUNT=$(ls /sys/bus/pci/devices 2>/dev/null | wc -l)"
echo "HW_PCI_LIST=$(ls /sys/bus/pci/devices 2>/dev/null | tr '\\n' ' ')"
echo "HW_VDA_EXISTS=$( [ -b /dev/vda ] && echo yes || echo no )"
echo "HW_VDA_SECTORS=$(cat /sys/block/vda/size 2>/dev/null || echo 0)"
echo "HW_ETH0_EXISTS=$( [ -d /sys/class/net/eth0 ] && echo yes || echo no )"
echo "HW_SERIAL_DEV=$( [ -c /dev/ttyS0 ] && echo yes || echo no )"
echo "HW_TTY0_DEV=$( [ -c /dev/tty0 ] && echo yes || echo no )"
echo "HW_INPUT_DEVS=$(ls /sys/class/input 2>/dev/null | tr '\\n' ' ')"
echo "HW_INPUT_NAMES=$(cat /sys/class/input/input*/name 2>/dev/null | tr '\\n' ';')"
echo "HW_SOUND_CARDS=$(ls /sys/class/sound 2>/dev/null | wc -l)"

# 3. Filesystem tests (ext4 on /dev/vda + tmpfs)
if [ -b /dev/vda ]; then
  if mount -t ext4 /dev/vda /mnt; then
    echo "FS_EXT4_MOUNT=PASS"
    mkdir -p /mnt/os_test_dir
    echo "rust-linux-fs-ok" > /mnt/os_test_dir/test.txt
    READ_BACK=$(cat /mnt/os_test_dir/test.txt)
    chmod 0640 /mnt/os_test_dir/test.txt
    PERM=$(ls -l /mnt/os_test_dir/test.txt | awk '{print $1}')
    echo "FS_EXT4_READ=$READ_BACK"
    echo "FS_EXT4_PERM=$PERM"
    DF_LINE=$(df -h /mnt | tail -n 1)
    echo "FS_EXT4_DF=$DF_LINE"
    rm -rf /mnt/os_test_dir
    umount /mnt && echo "FS_EXT4_UMOUNT=PASS" || echo "FS_EXT4_UMOUNT=FAIL"
  else
    echo "FS_EXT4_MOUNT=FAIL"
  fi
else
  echo "FS_EXT4_MOUNT=BLOCKED_NO_VDA"
fi

echo "tmpfs-ok" > /tmp/tmpfs_probe.txt
echo "FS_TMPFS_READ=$(cat /tmp/tmpfs_probe.txt)"
rm -f /tmp/tmpfs_probe.txt
echo "FS_ROOT_DF=$(df -h / /tmp | tail -n +2 | tr '\\n' ';')"

# 4. Networking tests
echo "NET_LINKS=$(ip -o link show 2>/dev/null | awk -F': ' '{print $2}' | tr '\\n' ' ')"
ip addr add 127.0.0.1/8 dev lo 2>/dev/null || true
ip link set lo up 2>/dev/null || true
if ping -c 2 -W 1 127.0.0.1 >/dev/null 2>&1; then
  echo "NET_LOOPBACK_PING=PASS"
else
  echo "NET_LOOPBACK_PING=FAIL"
fi

if [ -d /sys/class/net/eth0 ]; then
  ip link set eth0 up
  if udhcpc -i eth0 -n -q -t 3 -T 2 -s /etc/udhcpc/default.script >/tmp/udhcpc.log 2>&1; then
    echo "NET_DHCP=PASS"
    echo "NET_ETH0_ADDR=$(ip -o -4 addr show dev eth0 | awk '{print $4}' | tr '\\n' ' ')"
    echo "NET_ROUTE=$(ip route show | tr '\\n' ';')"
    echo "NET_DNS_CONF=$(cat /etc/resolv.conf 2>/dev/null | tr '\\n' ';')"
  else
    echo "NET_DHCP=FAIL"
    cat /tmp/udhcpc.log
  fi

  if ping -c 2 -W 2 10.0.2.2 >/dev/null 2>&1; then
    echo "NET_GW_PING=PASS"
  else
    echo "NET_GW_PING=FAIL"
  fi

  if nslookup example.com >/tmp/dns.log 2>&1; then
    echo "NET_DNS_LOOKUP=PASS"
  else
    echo "NET_DNS_LOOKUP=FAIL"
    head -n 5 /tmp/dns.log | tr '\\n' ' '; echo ""
  fi

  if ping -c 1 -W 2 1.1.1.1 >/dev/null 2>&1; then
    echo "NET_EXT_PING=PASS"
  else
    echo "NET_EXT_PING=FAIL"
  fi
else
  echo "NET_DHCP=BLOCKED_NO_ETH0"
fi

# 5. Memory allocation & CPU/process stress
if dd if=/dev/zero of=/tmp/mem_stress.bin bs=1M count=64 >/dev/null 2>&1; then
  SIZE_B=$(wc -c < /tmp/mem_stress.bin)
  rm -f /tmp/mem_stress.bin
  echo "STRESS_MEM_64M=$SIZE_B"
else
  echo "STRESS_MEM_64M=FAIL"
fi

i=0
while [ "$i" -lt 20 ]; do
  (j=0; while [ "$j" -lt 500 ]; do j=$((j + 1)); done) &
  i=$((i + 1))
done
wait
echo "STRESS_FORK_20=PASS"

DMESG_ERRS=$(dmesg | grep -E 'Kernel panic|Oops:|BUG:|Call Trace:' | wc -l)
echo "KERNEL_DMESG_PANICS=$DMESG_ERRS"
echo "=== IN_VM_SUITE_END ==="
exit 0
"""


def cpio_header(ino: int, mode: int, uid: int, gid: int, nlink: int,
                mtime: int, filesize: int, devmajor: int, devminor: int,
                rdevmajor: int, rdevminor: int, namesize: int) -> bytes:
    fields = (
        f"070701"
        f"{ino:08x}{mode:08x}{uid:08x}{gid:08x}"
        f"{nlink:08x}{mtime:08x}{filesize:08x}"
        f"{devmajor:08x}{devminor:08x}{rdevmajor:08x}{rdevminor:08x}"
        f"{namesize:08x}00000000"
    )
    return fields.encode("ascii")


def pad4(n: int) -> bytes:
    rem = n % 4
    return b"\x00" * ((4 - rem) % 4)


def pack_cpio_gz(rootfs_dir: str, out_cpio_gz: str) -> None:
    entries = []
    ino = 1
    base_dev = os.stat(rootfs_dir).st_dev

    # Always add root '.' entry and explicit static /dev nodes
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
                target = os.readlink(full).encode("utf-8")
                entries.append((rel, "lnk", 0o120777, target, None))
            elif stat.S_ISREG(st.st_mode):
                mode = 0o100755 if (st.st_mode & 0o111) else 0o100644
                with open(full, "rb") as f:
                    data = f.read()
                entries.append((rel, "reg", mode, data, None))

    # Add essential /dev character nodes before /init runs
    dev_nodes = [
        ("dev/console", 0o20600, (5, 1)),
        ("dev/null", 0o20666, (1, 3)),
        ("dev/tty", 0o20666, (5, 0)),
        ("dev/ttyS0", 0o20660, (4, 64)),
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


def populate_busybox_base(rootfs_dir: str) -> None:
    if os.path.exists(rootfs_dir):
        shutil.rmtree(rootfs_dir)
    for d in [
        "bin", "sbin", "etc", "etc/udhcpc", "etc/tests",
        "proc", "sys", "dev", "dev/pts", "tmp", "run", "mnt", "root",
        "usr/bin", "usr/sbin",
    ]:
        os.makedirs(os.path.join(rootfs_dir, d), exist_ok=True)

    bb_dst = os.path.join(rootfs_dir, "bin/busybox")
    shutil.copy2(BUSYBOX_BIN, bb_dst)
    os.chmod(bb_dst, 0o755)

    applets = subprocess.check_output([BUSYBOX_BIN, "--list"], text=True).splitlines()
    for app in applets:
        app = app.strip()
        if not app or app == "busybox":
            continue
        link_path = os.path.join(rootfs_dir, "bin", app)
        if not os.path.lexists(link_path):
            os.symlink("busybox", link_path)

    udhcpc_path = os.path.join(rootfs_dir, "etc/udhcpc/default.script")
    with open(udhcpc_path, "w") as f:
        f.write(UDHCPC_SCRIPT)
    os.chmod(udhcpc_path, 0o755)


def make_test_iso(stage_dir: str, initramfs_gz: str, iso_out: str, grub_cfg: str) -> None:
    if os.path.exists(stage_dir):
        shutil.rmtree(stage_dir)
    grub_dir = os.path.join(stage_dir, "boot/grub")
    os.makedirs(grub_dir, exist_ok=True)
    shutil.copy2(BZIMAGE, os.path.join(stage_dir, "boot/vmlinuz-custom"))
    shutil.copy2(initramfs_gz, os.path.join(stage_dir, "boot/initramfs.cpio.gz"))
    with open(os.path.join(grub_dir, "grub.cfg"), "w") as f:
        f.write(grub_cfg)

    subprocess.run(["grub-mkrescue", "-o", iso_out, stage_dir], check=True)


def main() -> int:
    os.makedirs(BUILD_DIR, exist_ok=True)

    # 1. BusyBox test initramfs & ISO
    bb_root = os.path.join(BUILD_DIR, "rootfs-busybox")
    populate_busybox_base(bb_root)
    bb_init = os.path.join(bb_root, "init")
    with open(bb_init, "w") as f:
        f.write(BUSYBOX_INIT_SCRIPT)
    os.chmod(bb_init, 0o755)
    bb_cpio = os.path.join(BUILD_DIR, "test-busybox-initramfs.cpio.gz")
    pack_cpio_gz(bb_root, bb_cpio)
    bb_grub = """set timeout=1
set default=0

menuentry "BusyBox Test Autotest" {
    linux /boot/vmlinuz-custom console=tty0 console=ttyS0,115200n8 loglevel=4 busybox_autotest=1
    initrd /boot/initramfs.cpio.gz
}

menuentry "BusyBox Interactive Shell" {
    linux /boot/vmlinuz-custom console=tty0 console=ttyS0,115200n8
    initrd /boot/initramfs.cpio.gz
}
"""
    make_test_iso(
        os.path.join(BUILD_DIR, "stage-busybox"),
        bb_cpio,
        os.path.join(BUILD_DIR, "test-busybox-os.iso"),
        bb_grub,
    )

    # 2. Rust PID 1 custom-init test initramfs & ISO
    rust_root = os.path.join(BUILD_DIR, "rootfs-rust")
    populate_busybox_base(rust_root)
    rust_init_dst = os.path.join(rust_root, "init")
    shutil.copy2(RUST_INIT_BIN, rust_init_dst)
    os.chmod(rust_init_dst, 0o755)
    vm_test_path = os.path.join(rust_root, "etc/tests/in_vm_suite.sh")
    with open(vm_test_path, "w") as f:
        f.write(IN_VM_TEST_SCRIPT)
    os.chmod(vm_test_path, 0o755)
    rust_cpio = os.path.join(BUILD_DIR, "test-rust-initramfs.cpio.gz")
    pack_cpio_gz(rust_root, rust_cpio)
    rust_grub = """set timeout=1
set default=0

menuentry "Custom Linux OS (Rust PID 1 Interactive)" {
    linux /boot/vmlinuz-custom console=tty0 console=ttyS0,115200n8
    initrd /boot/initramfs.cpio.gz
}

menuentry "Custom Linux OS (Rust PID 1 Automated Test Suite)" {
    linux /boot/vmlinuz-custom console=tty0 console=ttyS0,115200n8 loglevel=4 custom_test=/etc/tests/in_vm_suite.sh
    initrd /boot/initramfs.cpio.gz
}
"""
    make_test_iso(
        os.path.join(BUILD_DIR, "stage-rust"),
        rust_cpio,
        os.path.join(BUILD_DIR, "test-rust-init-os.iso"),
        rust_grub,
    )

    # 3. 64 MiB ext4 test disk image
    disk_img = os.path.join(BUILD_DIR, "test-disk.img")
    with open(disk_img, "wb") as f:
        f.truncate(64 * 1024 * 1024)
    subprocess.run(["/sbin/mkfs.ext4", "-F", "-q", disk_img], check=True)

    print("Created all test images cleanly.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
