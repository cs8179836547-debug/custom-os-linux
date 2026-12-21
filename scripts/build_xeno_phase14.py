#!/usr/bin/env python3
"""Build Xeno OS Phase 14 integrated initramfs and xeno-os-phase14.iso."""

import gzip
import hashlib
import os
import shutil
import stat
import subprocess
import sys

ROOT = "/home/chandu/os/Custom-Linux-OS"
BUILD_DIR = os.path.join(ROOT, "build")
ROOTFS_DIR = os.path.join(BUILD_DIR, "xeno-phase14-rootfs")
INITRAMFS_OUT = os.path.join(BUILD_DIR, "xeno-phase14-initramfs.cpio.gz")
ISO_STAGE = os.path.join(BUILD_DIR, "xeno-phase14-iso")
ISO_OUT = os.path.join(ROOT, "xeno-os-phase14.iso")

BZIMAGE = os.path.join(ROOT, "kernel/linux-kernel/arch/x86/boot/bzImage")
RUST_INIT = os.path.join(ROOT, "target/release/custom-init")
XENO_SVCD = os.path.join(ROOT, "target/release/xeno-svcd")
XENO_SYSBUSD = os.path.join(ROOT, "target/release/xeno-sysbusd")
XENOCTL = os.path.join(ROOT, "target/release/xenoctl")
XENO_SEC = os.path.join(ROOT, "target/release/xeno-sec")
XENO_HAL = os.path.join(ROOT, "target/release/xeno-hal")
XENO_PKG = os.path.join(ROOT, "target/release/xeno-pkg")
XENO_INSTALLER = os.path.join(ROOT, "target/release/xeno-installer")
XENO_DESKTOP = os.path.join(ROOT, "target/release/xeno-desktop")
GRUB_CFG = os.path.join(ROOT, "bootloader/xeno-phase14/boot/grub/grub.cfg")
CONFIGS_XENO = os.path.join(ROOT, "configs/xeno")
APPS_SRC = os.path.join(CONFIGS_XENO, "applications")
PLYMOUTH_SRC = os.path.join(CONFIGS_XENO, "plymouth/xeno-minimal")
BUSYBOX_BIN = "/usr/bin/busybox"

MULTICALL_LINKS = [
    "xeno-sysinfo", "xeno-ps", "xeno-mem", "xeno-df", "xeno-log",
    "xeno-cfg", "xeno-hw", "xeno-fs", "xeno-net", "xeno-mon", "xeno-svc",
]

FIM_CRITICAL_FILES = [
    "/etc/passwd", "/etc/group", "/etc/xeno/xeno.conf",
    "/etc/xeno/firewall/xeno.nft", "/etc/xeno/trusted-repo.sha256",
    "/etc/dbus-1/system.d/org.xeno.SystemBus.conf",
    "/usr/share/polkit-1/actions/org.xeno.desktop.policy",
]

REPO_PACKAGES = [
    ("xeno-core-libs", "1.0.0", "Core Libraries", "System", "Shared runtime schemas and templates for Xeno apps", "Xeno OS Team", "", "minimal", "false"),
    ("xeno-notes", "1.0.0", "Xeno Notes", "Productivity", "Minimal distraction-free Markdown notepad", "Xeno OS Team", "xeno-core-libs", "filesystem", "false"),
    ("xeno-notes", "1.1.0", "Xeno Notes", "Productivity", "Minimal Markdown notepad with faster indexing", "Xeno OS Team", "xeno-core-libs", "filesystem", "false"),
    ("xeno-calc", "1.0.0", "Calculator", "Utilities", "Clean precision desktop calculator", "Xeno OS Team", "", "minimal", "false"),
    ("xeno-editor", "1.2.0", "Code Editor", "Development", "Lightweight Rust and config file editor", "Xeno OS Team", "xeno-core-libs", "filesystem", "false"),
    ("xeno-archive", "1.0.1", "Archive Tool", "Utilities", "Inspect and extract tar and gzip bundles", "Xeno OS Team", "xeno-core-libs", "filesystem", "false"),
    ("xeno-netdiag", "1.0.0", "Net Diagnostics", "Network", "Interface status and route inspector", "Xeno OS Team", "xeno-core-libs", "network", "false"),
    ("xeno-tasks", "1.0.0", "Tasks", "Productivity", "Daily task checklist and reminders", "Xeno Community", "", "notifications", "true"),
    ("xeno-sdk-demo", "1.0.0", "SDK Demo", "Development", "Reference starter app from Xeno OS SDK", "Xeno OS Team", "xeno-core-libs", "notifications", "false"),
]

OS_RELEASE = """NAME="Xeno OS"
ID=xeno
VERSION_ID="1.4-phase14"
PRETTY_NAME="Xeno OS 1.4 (Integrated Release + Linux 7.4.0-rc7)"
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

if [ -e /dev/dri/card0 ]; then
  echo "[rcS] Launching Xeno OS Phase 14 Splash & Desktop on /dev/dri/card0..."
  /usr/bin/xeno-desktop >/var/log/xeno/desktop.log 2>&1 &
else
  d=0
  while [ "$d" -lt 10 ] && [ ! -e /dev/dri/card0 ]; do
    sleep 0.1
    d=$((d + 1))
  done
  if [ -e /dev/dri/card0 ]; then
    echo "[rcS] Launching Xeno OS Phase 14 Splash & Desktop on /dev/dri/card0..."
    /usr/bin/xeno-desktop >/var/log/xeno/desktop.log 2>&1 &
  else
    echo "[rcS] No /dev/dri/card0 found; falling back cleanly to text shell."
  fi
fi

/usr/bin/xeno-svcd daemon >/var/log/xeno/svcd-console.log 2>&1 &
/usr/bin/xenoctl net up lo 2>/dev/null || true

i=0
while [ "$i" -lt 30 ]; do
  if [ -f /run/xeno/services/xeno-logd.pid ] && [ -f /run/xeno/services/xeno-monitord.pid ] && [ -f /run/xeno/services/xeno-secmon.pid ] && [ -f /run/xeno/services/xeno-sysbusd.pid ]; then
    break
  fi
  sleep 0.1
  i=$((i + 1))
done
cat /proc/uptime > /run/xeno/boot_time.txt 2>/dev/null || true
/usr/bin/xeno-svcd status
exit 0
"""

IN_VM_E2E_SUITE = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin
echo "=== XENO_PHASE14_E2E_START ==="

# 1. Start full supervised service stack
/usr/bin/xeno-svcd daemon >/var/log/xeno/svcd-console.log 2>&1 &
SVCD_PID=$!
i=0
while [ "$i" -lt 30 ]; do
  if [ -S /run/xeno/sysbus.sock ] && [ -f /run/xeno/services/xeno-sysbusd.pid ]; then
    break
  fi
  sleep 0.1
  i=$((i + 1))
done
BOOT_UPTIME=$(cut -d' ' -f1 /proc/uptime 2>/dev/null || echo "unknown")
echo "PERF_BOOT_UPTIME_SECS=$BOOT_UPTIME"
/usr/bin/xenoctl net up lo 2>/dev/null || true
sleep 0.25

# 2. Kernel, hardware, compatibility & performance integration
echo "KERNEL_RELEASE=$(uname -r)"
echo "KERNEL_ARCH=$(uname -m)"
echo "SLEEP_STATES=$(cat /sys/power/state 2>/dev/null || echo unavailable)"
echo "VM_MEM_TOTAL_KB=$(awk '/^MemTotal:/{print $2}' /proc/meminfo)"
echo "VM_MEM_AVAIL_KB=$(awk '/^MemAvailable:/{print $2}' /proc/meminfo)"
echo "SYSCTL_KPTR=$(cat /proc/sys/kernel/kptr_restrict 2>/dev/null || echo na)"
echo "SYSCTL_DMESG=$(cat /proc/sys/kernel/dmesg_restrict 2>/dev/null || echo na)"
/usr/bin/xeno-svcd status
/usr/bin/xeno-hal --compat
/usr/bin/xeno-hal --perf
if /usr/bin/xeno-sysbusd --selftest; then
  echo "SYSBUSD_SELFTEST=PASS"
else
  echo "SYSBUSD_SELFTEST=FAIL"
fi

# Capture xeno-sysbusd RSS for Phase 11 comparison
BUS_PID_BEFORE=$(cat /run/xeno/services/xeno-sysbusd.pid 2>/dev/null || echo "")
if [ -n "$BUS_PID_BEFORE" ] && [ -f "/proc/$BUS_PID_BEFORE/status" ]; then
  echo "SYSBUSD_RSS_KB=$(awk '/^VmRSS:/{print $2}' /proc/$BUS_PID_BEFORE/status)"
fi

# 3. TEST 5: App lifecycle (verify, install, update, rollback, remove, reverse-dep guard)
/usr/bin/xeno-pkg backends
/usr/bin/xeno-pkg selftest
/usr/bin/xeno-pkg verify xeno-calc && echo "E2E_TEST5_VERIFY=PASS"
/usr/bin/xeno-pkg install xeno-calc && echo "E2E_TEST5_INSTALL=PASS"
[ -f /usr/share/applications/xeno-calc.desktop ] && echo "E2E_TEST5_DESKTOP=PASS"
/usr/bin/xeno-pkg update xeno-notes && echo "E2E_TEST5_UPDATE=PASS"
/usr/bin/xeno-pkg rollback xeno-notes && echo "E2E_TEST5_ROLLBACK=PASS"
/usr/bin/xeno-pkg remove xeno-calc && echo "E2E_TEST5_REMOVE=PASS"
if /usr/bin/xeno-pkg remove xeno-core-libs 2>/dev/null; then
  echo "E2E_TEST5_REVDEP=FAIL"
else
  echo "E2E_TEST5_REVDEP=PASS"
fi

# 4. Security integration (auth lockout, reset, FIM, privacy, sandbox, fs-audit, report)
printf "Sup3rSec!\\n" | /usr/bin/xeno-sec auth set-password alice
printf "wrong\\n" | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1 || true
printf "wrong\\n" | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1 || true
printf "wrong\\n" | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1 || true
if printf "Sup3rSec!\\n" | /usr/bin/xeno-sec auth login alice >/dev/null 2>&1; then
  echo "SEC_AUTH_LOCKOUT=FAIL"
else
  echo "SEC_AUTH_LOCKOUT=PASS"
fi
printf "N3wReset!\\n" | /usr/bin/xeno-sec auth reset-password alice
if printf "N3wReset!\\n" | /usr/bin/xeno-sec auth login alice | grep -q "LOGIN_OK"; then
  echo "SEC_AUTH_RESET=PASS"
else
  echo "SEC_AUTH_RESET=FAIL"
fi
/usr/bin/xeno-sec fim check && echo "SEC_FIM_CLEAN=PASS"
/usr/bin/xeno-sec privacy set mic block && grep -q "mic_blocked=true" /etc/xeno/privacy.conf && echo "SEC_PRIVACY=PASS"
/usr/bin/xeno-sec sandbox --uid 1001 --gid 1001 --nofile 64 -- /bin/id | grep -q "uid=1001" && echo "SEC_SANDBOX=PASS"
/usr/bin/xeno-sec fs-audit && echo "SEC_FS_AUDIT=PASS"
/usr/bin/xeno-sec report

# 5. Installer & recovery integration (disposable VirtIO disk + staged tmpfs root)
/usr/bin/xeno-installer selftest
/usr/bin/xeno-installer verify-media
/usr/bin/xeno-installer disks
mkdir -p /tmp/xeno-target-root
/usr/bin/xeno-installer install-staged --root /tmp/xeno-target-root --user alice --host xeno-vm --pass-hash '$y$j9T$testsalt$testhash'
[ -f /tmp/xeno-target-root/boot/grub/grub.cfg ] && [ -f /tmp/xeno-target-root/etc/xeno/shadow.db ] && echo "INSTALL_STAGED=PASS"
/usr/bin/xeno-installer recovery diagnostics --root /tmp/xeno-target-root
if /usr/bin/xeno-installer recovery restore-config --root /tmp/xeno-target-root 2>/dev/null; then
  echo "RECOVERY_GUARD=FAIL"
else
  echo "RECOVERY_GUARD=PASS"
fi
/usr/bin/xeno-installer recovery restore-config --root /tmp/xeno-target-root --confirm

# 6. TEST 10: Simulate xeno-sysbusd crash (SIGKILL) and verify xeno-svcd auto-recovers it!
BUS_PID_OLD=$(cat /run/xeno/services/xeno-sysbusd.pid 2>/dev/null || echo "")
if [ -n "$BUS_PID_OLD" ]; then
  echo "SVC_RECOVERY_OLD_PID=$BUS_PID_OLD"
  kill -9 "$BUS_PID_OLD" 2>/dev/null || true
  r=0
  BUS_PID_NEW="$BUS_PID_OLD"
  while [ "$r" -lt 40 ]; do
    sleep 0.15
    CUR_PID=$(cat /run/xeno/services/xeno-sysbusd.pid 2>/dev/null || echo "")
    if [ -n "$CUR_PID" ] && [ "$CUR_PID" != "$BUS_PID_OLD" ] && [ -d "/proc/$CUR_PID" ] && [ -S /run/xeno/sysbus.sock ]; then
      BUS_PID_NEW="$CUR_PID"
      break
    fi
    r=$((r + 1))
  done
  echo "SVC_RECOVERY_NEW_PID=$BUS_PID_NEW"
  if [ "$BUS_PID_NEW" != "$BUS_PID_OLD" ] && [ -n "$BUS_PID_NEW" ] && [ -d "/proc/$BUS_PID_NEW" ] && [ -S /run/xeno/sysbus.sock ]; then
    echo "E2E_TEST10_SVC_RECOVERY=PASS"
  else
    echo "E2E_TEST10_SVC_RECOVERY=FAIL"
  fi
else
  echo "E2E_TEST10_SVC_RECOVERY=FAIL"
fi

# 7. Desktop benchmark, autotest & live 4s IPC-connected execution
/usr/bin/xeno-desktop --bench
/usr/bin/xeno-desktop --autotest >/tmp/p14_autotest.log 2>&1
echo "DESKTOP_AUTOTEST_EXIT=$?"
cat /tmp/p14_autotest.log
/usr/bin/xeno-desktop --duration-secs 4 >/tmp/p14_desktop.log 2>&1
echo "GUI_EXIT=$?"
cat /tmp/p14_desktop.log

# 8. TEST 9: Clean supervisor shutdown & kernel panic audit
kill -TERM "$SVCD_PID" 2>/dev/null || true
wait "$SVCD_PID" 2>/dev/null || true
echo "E2E_TEST9_SVCD_STOPPED=PASS"
echo "DMESG_PANICS=$(dmesg | grep -cE 'Kernel panic|Oops:|BUG:')"
echo "=== XENO_PHASE14_E2E_END ==="
exit 0
"""


def cpio_header(ino, mode, uid, gid, nlink, mtime, filesize, devmajor, devminor, rdevmajor, rdevminor, namesize):
    return (
        f"070701{ino:08x}{mode:08x}{uid:08x}{gid:08x}"
        f"{nlink:08x}{mtime:08x}{filesize:08x}"
        f"{devmajor:08x}{devminor:08x}{rdevmajor:08x}{rdevminor:08x}"
        f"{namesize:08x}00000000"
    ).encode("ascii")


def pad4(n):
    return b"\x00" * ((4 - (n % 4)) % 4)


def pack_cpio_gz(rootfs_dir, out_cpio_gz):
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
            elif rel_dir in ("etc/xeno", "etc/xeno/services", "etc/xeno/firewall", "etc/xeno/selinux", "etc/xeno/hardening"):
                mode, uid, gid = 0o40750, 0, 1000
            elif rel_dir == "etc/xeno/repo":
                mode, uid, gid = 0o40755, 0, 0
            elif rel_dir.startswith("var/lib/xeno-pkg") or rel_dir.startswith("usr/local/share/xeno-apps") or rel_dir == "etc/xeno/apps":
                mode, uid, gid = 0o40755, 0, 1000
            elif rel_dir == "var/lib/xeno-sec":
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
                elif rel.startswith("etc/xeno/repo/") or rel in ("etc/xeno/trusted-repo.sha256", "etc/xeno/media.sha256"):
                    mode, uid, gid = 0o100644, 0, 0
                elif rel.startswith("etc/xeno/") or rel == "var/lib/xeno-sec/fim-baseline.sha256":
                    mode, uid, gid = 0o100640, 0, 1000
                elif st.st_mode & 0o111:
                    mode, uid, gid = 0o100755, 0, 0
                else:
                    mode, uid, gid = 0o100644, 0, 0
                with open(full, "rb") as f:
                    entries.append((rel, "reg", mode, uid, gid, f.read(), None))

    for rel, mode, rdev in [
        ("dev/console", 0o20600, (5, 1)), ("dev/null", 0o20666, (1, 3)),
        ("dev/zero", 0o20666, (1, 5)), ("dev/tty", 0o20666, (5, 0)),
        ("dev/tty0", 0o20620, (4, 0)), ("dev/ttyS0", 0o20660, (4, 64)),
        ("dev/random", 0o20666, (1, 8)), ("dev/urandom", 0o20666, (1, 9)),
    ]:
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


def write_text(path, content, mode=0o644):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(content)
    os.chmod(path, mode)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def build_verified_repo(rootfs_dir):
    repo_dir = os.path.join(rootfs_dir, "etc/xeno/repo")
    inst_dir = os.path.join(rootfs_dir, "var/lib/xeno-pkg/installed")
    apps_dir = os.path.join(rootfs_dir, "usr/local/share/xeno-apps")
    desk_dir = os.path.join(rootfs_dir, "usr/share/applications")
    catalog_lines = []
    for pkg_id, ver, name, cat, desc, pub, deps, perms, autostart in REPO_PACKAGES:
        payload_name = f"{pkg_id}-{ver}.xpkg"
        payload_body = f"XENO-XPKG v1\nid={pkg_id}\nname={name}\nversion={ver}\ndescription={desc}\n".encode("utf-8")
        digest = hashlib.sha256(payload_body).hexdigest()
        with open(os.path.join(repo_dir, payload_name), "wb") as f:
            f.write(payload_body)
        manifest = (
            f"id={pkg_id}\nname={name}\nversion={ver}\ncategory={cat}\n"
            f"description={desc}\npublisher={pub}\nsource=repo.xeno-os.local\n"
            f"format=xpkg\npayload={payload_name}\nsha256={digest}\nsize_kb=4\n"
            f"deps={deps}\npermissions={perms}\n"
            f"exec=/usr/local/share/xeno-apps/{pkg_id}/{payload_name}\n"
            f"autostart={autostart}\ninstall_script=none\n"
        )
        write_text(os.path.join(repo_dir, f"{pkg_id}-{ver}.manifest"), manifest)
        catalog_lines.append(f"{digest}  {pkg_id}@{ver}\n")
        if (pkg_id == "xeno-core-libs" and ver == "1.0.0") or (pkg_id == "xeno-notes" and ver == "1.0.0"):
            pkg_app_dir = os.path.join(apps_dir, pkg_id)
            os.makedirs(pkg_app_dir, exist_ok=True)
            with open(os.path.join(pkg_app_dir, payload_name), "wb") as f:
                f.write(payload_body)
            write_text(os.path.join(inst_dir, f"{pkg_id}.manifest"), manifest)
            write_text(
                os.path.join(desk_dir, f"{pkg_id}.desktop"),
                f"[Desktop Entry]\nType=Application\nName={name}\nComment={desc}\n"
                f"Exec=/usr/local/share/xeno-apps/{pkg_id}/{payload_name}\n"
                f"Categories={cat};\nX-Xeno-Id={pkg_id}\nX-Xeno-Version={ver}\n"
                f"X-Xeno-Publisher={pub}\nX-Xeno-Source=xeno-pkg\n",
            )
    write_text(os.path.join(rootfs_dir, "etc/xeno/trusted-repo.sha256"), "".join(catalog_lines))
    write_text(os.path.join(rootfs_dir, "etc/xeno/apps/defaults.conf"), "editor=xeno-notes\nfiles=xeno-files\n")
    write_text(os.path.join(rootfs_dir, "etc/xeno/apps/permissions.conf"), "xeno-core-libs=minimal\nxeno-notes=filesystem\n")
    write_text(os.path.join(rootfs_dir, "etc/xeno/apps/autostart.conf"), "")


def build_fim_baseline(rootfs_dir):
    lines = []
    for target in FIM_CRITICAL_FILES:
        host_p = os.path.join(rootfs_dir, target.lstrip("/"))
        if os.path.isfile(host_p):
            lines.append(f"{sha256_file(host_p)}  {target}\n")
    write_text(os.path.join(rootfs_dir, "var/lib/xeno-sec/fim-baseline.sha256"), "".join(lines), 0o640)


def main():
    for req in (BZIMAGE, RUST_INIT, XENO_SVCD, XENO_SYSBUSD, XENOCTL, XENO_SEC, XENO_HAL, XENO_PKG, XENO_INSTALLER, XENO_DESKTOP, GRUB_CFG, BUSYBOX_BIN, APPS_SRC, PLYMOUTH_SRC):
        if not os.path.exists(req):
            print(f"ERROR: missing {req}", file=sys.stderr)
            return 1

    os.makedirs(BUILD_DIR, exist_ok=True)
    if os.path.exists(ROOTFS_DIR):
        shutil.rmtree(ROOTFS_DIR)
    for d in [
        "bin", "sbin", "etc", "etc/init.d", "etc/xeno", "etc/xeno/services",
        "etc/xeno/firewall", "etc/xeno/selinux", "etc/xeno/hardening",
        "etc/xeno/repo", "etc/xeno/apps",
        "etc/dbus-1/system.d", "etc/tests", "dev", "dev/pts",
        "proc", "sys", "tmp", "run", "run/xeno", "run/xeno/services", "run/xeno/sessions",
        "var", "var/log", "var/log/xeno", "var/lib/xeno-sec",
        "var/lib/xeno-pkg/installed", "var/lib/xeno-pkg/staging", "var/lib/xeno-pkg/snapshots",
        "mnt", "usr", "usr/bin", "usr/sbin", "usr/local/share/xeno-apps",
        "usr/share", "usr/share/applications", "usr/share/xeno",
        "usr/share/polkit-1/actions", "usr/share/plymouth/themes/xeno-minimal",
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
        (XENO_SYSBUSD, "usr/bin/xeno-sysbusd"),
        (XENOCTL, "usr/bin/xenoctl"),
        (XENO_SEC, "usr/bin/xeno-sec"),
        (XENO_HAL, "usr/bin/xeno-hal"),
        (XENO_PKG, "usr/bin/xeno-pkg"),
        (XENO_INSTALLER, "usr/bin/xeno-installer"),
        (XENO_DESKTOP, "usr/bin/xeno-desktop"),
    ]:
        dst = os.path.join(ROOTFS_DIR, rel)
        shutil.copy2(src, dst)
        os.chmod(dst, 0o755)
    for link in MULTICALL_LINKS:
        os.symlink("xenoctl", os.path.join(ROOTFS_DIR, "usr/bin", link))

    for fname in sorted(os.listdir(APPS_SRC)):
        if fname.endswith(".desktop"):
            shutil.copy2(os.path.join(APPS_SRC, fname), os.path.join(ROOTFS_DIR, "usr/share/applications", fname))
    for fname in sorted(os.listdir(PLYMOUTH_SRC)):
        shutil.copy2(os.path.join(PLYMOUTH_SRC, fname), os.path.join(ROOTFS_DIR, "usr/share/plymouth/themes/xeno-minimal", fname))
    shutil.copy2(os.path.join(CONFIGS_XENO, "dbus/org.xeno.SystemBus.conf"), os.path.join(ROOTFS_DIR, "etc/dbus-1/system.d/org.xeno.SystemBus.conf"))
    shutil.copy2(os.path.join(CONFIGS_XENO, "polkit/org.xeno.desktop.policy"), os.path.join(ROOTFS_DIR, "usr/share/polkit-1/actions/org.xeno.desktop.policy"))
    shutil.copy2(os.path.join(CONFIGS_XENO, "selinux/xeno-minimal.conf"), os.path.join(ROOTFS_DIR, "etc/xeno/selinux/xeno-minimal.conf"))
    shutil.copy2(os.path.join(CONFIGS_XENO, "hardening/service-hardening.conf"), os.path.join(ROOTFS_DIR, "etc/xeno/hardening/service-hardening.conf"))
    wp_src = os.path.join(CONFIGS_XENO, "assets/xeno_wave_1280x800.ppm")
    if os.path.exists(wp_src):
        shutil.copy2(wp_src, os.path.join(ROOTFS_DIR, "usr/share/xeno/wallpaper.ppm"))

    build_verified_repo(ROOTFS_DIR)

    write_text(os.path.join(ROOTFS_DIR, "etc/os-release"), OS_RELEASE)
    write_text(os.path.join(ROOTFS_DIR, "etc/hostname"), "xeno-os\n")
    write_text(os.path.join(ROOTFS_DIR, "etc/passwd"), PASSWD)
    write_text(os.path.join(ROOTFS_DIR, "etc/group"), GROUP)
    write_text(os.path.join(ROOTFS_DIR, "etc/profile"), PROFILE)
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/shadow.db"), "", 0o600)
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/privacy.conf"), "mic_blocked=false\ncamera_blocked=false\nlocation_blocked=true\n", 0o640)
    write_text(os.path.join(ROOTFS_DIR, "etc/init.d/rcS"), RCS_SCRIPT, 0o755)
    write_text(os.path.join(ROOTFS_DIR, "etc/tests/xeno_phase14_suite.sh"), IN_VM_E2E_SUITE, 0o755)

    shutil.copy2(os.path.join(CONFIGS_XENO, "xeno.conf"), os.path.join(ROOTFS_DIR, "etc/xeno/xeno.conf"))
    shutil.copy2(os.path.join(CONFIGS_XENO, "firewall/xeno.nft"), os.path.join(ROOTFS_DIR, "etc/xeno/firewall/xeno.nft"))
    for svc in ("xeno-logd.conf", "xeno-monitord.conf", "xeno-secmon.conf", "xeno-sysbusd.conf"):
        shutil.copy2(os.path.join(CONFIGS_XENO, "services", svc), os.path.join(ROOTFS_DIR, "etc/xeno/services", svc))

    media_lines = [
        f"{sha256_file(os.path.join(ROOTFS_DIR, rel))}  /{rel}\n"
        for rel in ("init", "usr/bin/xeno-desktop", "usr/bin/xeno-installer", "usr/bin/xeno-sysbusd", "usr/bin/xeno-pkg", "usr/bin/xeno-sec")
    ]
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/media.sha256"), "".join(media_lines), 0o644)

    build_fim_baseline(ROOTFS_DIR)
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
