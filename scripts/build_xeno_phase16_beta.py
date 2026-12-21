#!/usr/bin/env python3
"""Build Xeno OS 1.5.0-beta.1 reproducible ISO, secret audit, release manifest, SHA256SUMS, and backup."""

import gzip
import hashlib
import json
import os
import shutil
import stat
import subprocess
import sys

ROOT = "/home/chandu/os/Custom-Linux-OS"
VERSION = "1.5.0-beta.1"
BUILD_ID = "xeno-beta-20261221-15"
RELEASE_DATE = "2026-12-21"
SOURCE_DATE_EPOCH = int(os.environ.get("SOURCE_DATE_EPOCH", "1766304000"))

BUILD_DIR = os.path.join(ROOT, "build")
ROOTFS_DIR = os.path.join(BUILD_DIR, "xeno-beta1-rootfs")
INITRAMFS_OUT = os.path.join(BUILD_DIR, "xeno-beta1-initramfs.cpio.gz")
ISO_STAGE = os.path.join(BUILD_DIR, "xeno-beta1-iso")
ISO_NAME = f"xeno-os-{VERSION}-x86_64.iso"
ISO_OUT = os.path.join(ROOT, ISO_NAME)

REL_DIR = os.path.join(ROOT, "releases", "beta", f"v{VERSION}")
BACKUP_DIR = os.path.join(ROOT, "releases", "backups")

BZIMAGE = os.path.join(ROOT, "kernel/linux-kernel/arch/x86/boot/bzImage")
KERNEL_RELEASE_FILE = os.path.join(ROOT, "kernel/linux-kernel/include/config/kernel.release")
RUST_INIT = os.path.join(ROOT, "target/release/custom-init")
XENO_SVCD = os.path.join(ROOT, "target/release/xeno-svcd")
XENO_SYSBUSD = os.path.join(ROOT, "target/release/xeno-sysbusd")
XENOCTL = os.path.join(ROOT, "target/release/xenoctl")
XENO_SEC = os.path.join(ROOT, "target/release/xeno-sec")
XENO_HAL = os.path.join(ROOT, "target/release/xeno-hal")
XENO_PKG = os.path.join(ROOT, "target/release/xeno-pkg")
XENO_INSTALLER = os.path.join(ROOT, "target/release/xeno-installer")
XENO_BUGREPORT = os.path.join(ROOT, "target/release/xeno-bugreport")
XENO_DESKTOP = os.path.join(ROOT, "target/release/xeno-desktop")
GRUB_CFG = os.path.join(ROOT, "bootloader/xeno-beta/boot/grub/grub.cfg")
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

OS_RELEASE = f"""NAME="Xeno OS"
ID=xeno
VERSION_ID="{VERSION}"
BUILD_ID="{BUILD_ID}"
PRETTY_NAME="Xeno OS {VERSION} (BETA - Not Stable, Linux 7.4.0-rc7)"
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
export PS1='[xeno-beta \\W]# '
"""

UI_CONF = """reduced_motion=false
text_scale_pct=100
focus_rings=true
"""

RCS_SCRIPT = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin

if [ -e /dev/dri/card0 ]; then
  echo "[rcS] Launching Xeno OS 1.5.0-beta.1 Splash & Desktop on /dev/dri/card0..."
  /usr/bin/xeno-desktop >/var/log/xeno/desktop.log 2>&1 &
else
  d=0
  while [ "$d" -lt 10 ] && [ ! -e /dev/dri/card0 ]; do
    sleep 0.1
    d=$((d + 1))
  done
  if [ -e /dev/dri/card0 ]; then
    echo "[rcS] Launching Xeno OS 1.5.0-beta.1 Splash & Desktop on /dev/dri/card0..."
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

IN_VM_BETA_SUITE = """#!/bin/sh
export PATH=/usr/bin:/bin:/sbin:/usr/sbin
echo "=== XENO_BETA1_VERIFY_START ==="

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
cat /proc/uptime > /run/xeno/boot_time.txt 2>/dev/null || true
echo "BETA_BOOT_UPTIME_SECS=$(cut -d' ' -f1 /proc/uptime 2>/dev/null || echo unknown)"
/usr/bin/xenoctl net up lo 2>/dev/null || true
sleep 0.2

grep "VERSION_ID=" /etc/os-release
echo "KERNEL_RELEASE=$(uname -r)"
/usr/bin/xeno-svcd status
/usr/bin/xeno-sysbusd --selftest && echo "SYSBUSD_SELFTEST=PASS"
/usr/bin/xeno-sec fim check && echo "FIM_CLEAN=PASS"
/usr/bin/xeno-pkg selftest
/usr/bin/xeno-pkg install xeno-calc && /usr/bin/xeno-pkg remove xeno-calc && echo "PKG_ROUNDTRIP=PASS"
/usr/bin/xeno-installer selftest
/usr/bin/xeno-installer verify-media
/usr/bin/xeno-installer disks
mkdir -p /tmp/xeno-target-root
/usr/bin/xeno-installer install-staged --root /tmp/xeno-target-root --user alice --host xeno-beta --pass-hash '$y$j9T$testsalt$testhash'
/usr/bin/xeno-installer recovery restore-config --root /tmp/xeno-target-root --confirm

# Bug reporter & privacy redaction inside Beta VM
/usr/bin/xeno-bugreport selftest
/usr/bin/xeno-bugreport redact-check
/usr/bin/xeno-bugreport create --title "Beta smoke check" --severity Low \
  --description "password=leakcheck123" --steps "1. Boot ISO" \
  --expected "Clean" --actual "Clean" --with-diagnostics --include-logs \
  --out /tmp/beta_bug.md
if grep -q "leakcheck123" /tmp/beta_bug.md; then
  echo "BUGREPORT_PRIVACY=FAIL"
else
  echo "BUGREPORT_PRIVACY=PASS"
fi

# Desktop benchmark, autotest & live 12/12 IPC session
/usr/bin/xeno-desktop --bench
/usr/bin/xeno-desktop --autotest >/tmp/b1_auto.log 2>&1
echo "DESKTOP_AUTOTEST_EXIT=$?"
/usr/bin/xeno-desktop --duration-secs 4 >/tmp/b1_desk.log 2>&1
echo "GUI_EXIT=$?"
cat /tmp/b1_desk.log

# Simulated crash auto-recovery check
BUS_OLD=$(cat /run/xeno/services/xeno-sysbusd.pid 2>/dev/null || echo "")
if [ -n "$BUS_OLD" ]; then
  kill -9 "$BUS_OLD" 2>/dev/null || true
  r=0
  BUS_NEW="$BUS_OLD"
  while [ "$r" -lt 40 ]; do
    sleep 0.15
    CUR=$(cat /run/xeno/services/xeno-sysbusd.pid 2>/dev/null || echo "")
    if [ -n "$CUR" ] && [ "$CUR" != "$BUS_OLD" ] && [ -d "/proc/$CUR" ] && [ -S /run/xeno/sysbus.sock ]; then
      BUS_NEW="$CUR"
      break
    fi
    r=$((r + 1))
  done
  if [ "$BUS_NEW" != "$BUS_OLD" ]; then
    echo "BETA_SVC_RECOVERY=PASS"
  else
    echo "BETA_SVC_RECOVERY=FAIL"
  fi
fi

kill -TERM "$SVCD_PID" 2>/dev/null || true
wait "$SVCD_PID" 2>/dev/null || true
echo "DMESG_PANICS=$(dmesg | grep -cE 'Kernel panic|Oops:|BUG:')"
echo "=== XENO_BETA1_VERIFY_END ==="
exit 0
"""

RELEASE_NOTES_TMPL = """# Xeno OS {version} — Beta Release Notes

> **Status:** **BETA — NOT STABLE.** Intended strictly for controlled evaluation inside QEMU or on dedicated disposable hardware.

- **Version:** `{version}`
- **Build ID:** `{build_id}`
- **Release Date:** `{release_date}`
- **Kernel:** Linux `{kernel}` (`x86_64`, `CONFIG_RUST=y`)
- **ISO:** `{iso_name}` (`{iso_size}`, SHA-256 `{iso_sha}`)
- **Source Commit Base:** `{git_commit}` (Phases 7–16 local workspace)
- **Reproducible Timestamp:** `SOURCE_DATE_EPOCH={sde}`

## Highlights
- Unified `乂` brand identity across Boot Splash, Top Bar, Lock Screen, and About & Updates.
- 6 semantic themes (`Hyper Charcoal`, `Hyper Light`, `High Contrast`, `Xeno Sapphire Glass`, `Xeno Cyan Dark`, `Midnight Slate`) + persisted accessibility config (`/etc/xeno/ui.conf`).
- Complete 13-category Settings application wired to real `xeno-hal`, `xeno-pkg`, `xeno-sec`, and `/etc/` interfaces.
- 12-crate `static-pie` Rust userspace including **`xeno-bugreport`** (privacy-redacting bug reporter & diagnostic collector), `xeno-installer` (11-step UI + XENO Recovery), `xeno-pkg`, `xeno-sec`, `xeno-hal`, and `xeno-sysbusd` (12/12 services, auto-restart on crash).
- Complete Beta documentation suite under `documentation/BETA/` and offline static hub `documentation/website/index.html`.
- Automated secret-leak check verified zero private keys and empty `shadow.db`.

## Build Toolchain
- `rustc`: `{rustc}`
- `cargo`: `{cargo}`
- `clang`: `{clang}`
- `ld.lld`: `{lld}`
- `make`: `{make}`
- `bindgen`: `{bindgen}`
- `grub-mkrescue`: `{grub}`
- `xorriso`: `{xorriso}`
- `busybox`: `{busybox}`

## Verification
See [`KNOWN-ISSUES.md`](KNOWN-ISSUES.md) and [`../../../documentation/PHASE-16-BETA-REPORT.md`](../../../documentation/PHASE-16-BETA-REPORT.md).
"""

KNOWN_ISSUES_MD = """# Xeno OS 1.5.0-beta.1 — Known Issues

1. **Beta / Not Stable:** Bare-metal laptop installation, multi-hour soak testing, and dual-boot UEFI NVRAM mutation have **not** yet been executed.
2. **Networking, Bluetooth & Audio in Static Initramfs:** `NetworkManager`, `BlueZ`, `PipeWire`, and `CONFIG_BT` are absent/unset; QEMU runs with `-nic none` and reports `No adapter` / `No device`.
3. **Kernel Security/Feature Gaps (`7.4.0-rc7` `defconfig`):** `CONFIG_DM_CRYPT`, `CONFIG_CRYPTO_XTS`, `CONFIG_MODULE_SIG`, `CONFIG_ZRAM`, `CONFIG_SECURITY_APPARMOR`, `CONFIG_SECURITY_LANDLOCK`, `CONFIG_SECURITY_YAMA`, `CONFIG_DRM_SIMPLEDRM`, and PSI are unset.
4. **Password Hashing:** Uses `libxcrypt` `yescrypt ($y$)` (Argon2id library absent on build host).
5. **Accessibility Gaps:** `AT-SPI2` / `Orca` screen reader is not bundled; `text_scale_pct` (`100%/115%/130%`) persists in `/etc/xeno/ui.conf` without yet resampling font bitmaps.
6. **Partial Light-Theme Coverage:** `appcenter.rs`, `perf_ui.rs`, `security_ui.rs`, and `installer_ui.rs` still use dark-glass card fills when `Hyper Light` is selected.
7. **Hardware Status:** External monitor hotplug, laptop touchpad gestures, battery drain, and live ACPI S3 suspend/resume remain untested.
8. **Repository Sync:** GitHub remote `custom-os-linux.git` is pushed through Phase 6.1 (`e23a15e`); Phases 7–16 are local only.
"""


def cmd_out(args):
    try:
        return subprocess.check_output(args, text=True, stderr=subprocess.STDOUT).strip().splitlines()[0]
    except Exception:
        return "unavailable"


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
                elif rel.startswith("etc/xeno/repo/") or rel in (
                    "etc/xeno/trusted-repo.sha256", "etc/xeno/media.sha256",
                    "etc/xeno/ui.conf", "etc/xeno/build-manifest.txt",
                ):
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

    with open(out_cpio_gz, "wb") as raw_f:
        with gzip.GzipFile(filename="", mode="wb", fileobj=raw_f, mtime=SOURCE_DATE_EPOCH) as gz:
            for rel, kind, mode, uid, gid, data, rdev in entries:
                name_bytes = rel.encode("utf-8") + b"\x00"
                nlink = 2 if kind == "dir" else 1
                rmaj, rmin = rdev if rdev else (0, 0)
                hdr = cpio_header(ino, mode, uid, gid, nlink, SOURCE_DATE_EPOCH, len(data), 0, 0, rmaj, rmin, len(name_bytes))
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


def audit_no_secrets(rootfs_dir):
    bad_ext = (".pem", ".key", ".p12", ".pfx")
    bad_names = {"id_rsa", "id_ed25519", "id_ecdsa", ".env"}
    for dirpath, _, filenames in os.walk(rootfs_dir):
        for fn in filenames:
            full = os.path.join(dirpath, fn)
            rel = os.path.relpath(full, rootfs_dir)
            if fn in bad_names or fn.endswith(bad_ext):
                raise RuntimeError(f"SECRET AUDIT FAILED: forbidden file {rel}")
            if rel == "etc/xeno/shadow.db" and os.path.getsize(full) != 0:
                raise RuntimeError("SECRET AUDIT FAILED: etc/xeno/shadow.db is not empty!")
            if os.path.isfile(full) and not os.path.islink(full) and os.path.getsize(full) < 200_000:
                with open(full, "rb") as f:
                    blob = f.read()
                if b"PRIVATE KEY-----" in blob and not rel.startswith("usr/bin/") and rel != "etc/tests/xeno_phase16_suite.sh":
                    raise RuntimeError(f"SECRET AUDIT FAILED: private key marker in {rel}")
    print("SECRET_AUDIT=PASS (zero private keys, empty shadow.db)")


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
    for req in (BZIMAGE, RUST_INIT, XENO_SVCD, XENO_SYSBUSD, XENOCTL, XENO_SEC, XENO_HAL, XENO_PKG, XENO_INSTALLER, XENO_BUGREPORT, XENO_DESKTOP, GRUB_CFG, BUSYBOX_BIN, APPS_SRC, PLYMOUTH_SRC):
        if not os.path.exists(req):
            print(f"ERROR: missing {req}", file=sys.stderr)
            return 1

    kernel_rel = open(KERNEL_RELEASE_FILE).read().strip() if os.path.exists(KERNEL_RELEASE_FILE) else "7.4.0-rc7"
    cargo_bin = os.path.expanduser("~/.cargo/bin")
    env = dict(os.environ)
    env["PATH"] = f"{cargo_bin}:{env.get('PATH', '')}"
    rustc_v = subprocess.check_output([f"{cargo_bin}/rustc", "--version"], text=True).strip()
    cargo_v = subprocess.check_output([f"{cargo_bin}/cargo", "--version"], text=True).strip()
    clang_v = cmd_out(["clang", "--version"])
    lld_v = cmd_out(["ld.lld", "--version"])
    make_v = cmd_out(["make", "--version"])
    bindgen_v = subprocess.check_output([f"{cargo_bin}/bindgen", "--version"], text=True).strip()
    grub_v = cmd_out(["grub-mkrescue", "--version"])
    xorriso_v = cmd_out(["xorriso", "-version"])
    busybox_v = cmd_out([BUSYBOX_BIN, "--help"])
    git_commit = cmd_out(["git", "-C", ROOT, "rev-parse", "--short", "HEAD"])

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
        (XENO_BUGREPORT, "usr/bin/xeno-bugreport"),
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
    write_text(os.path.join(ROOTFS_DIR, "etc/hostname"), "xeno-beta\n")
    write_text(os.path.join(ROOTFS_DIR, "etc/passwd"), PASSWD)
    write_text(os.path.join(ROOTFS_DIR, "etc/group"), GROUP)
    write_text(os.path.join(ROOTFS_DIR, "etc/profile"), PROFILE)
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/ui.conf"), UI_CONF, 0o644)
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/shadow.db"), "", 0o600)
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/privacy.conf"), "mic_blocked=false\ncamera_blocked=false\nlocation_blocked=true\n", 0o640)
    write_text(os.path.join(ROOTFS_DIR, "etc/init.d/rcS"), RCS_SCRIPT, 0o755)
    write_text(os.path.join(ROOTFS_DIR, "etc/tests/xeno_phase16_suite.sh"), IN_VM_BETA_SUITE, 0o755)
    write_text(
        os.path.join(ROOTFS_DIR, "etc/xeno/build-manifest.txt"),
        f"version={VERSION}\nbuild_id={BUILD_ID}\nstatus=BETA-NOT-STABLE\nrelease_date={RELEASE_DATE}\n"
        f"kernel={kernel_rel}\narch=x86_64\ngit_base={git_commit}\nsource_date_epoch={SOURCE_DATE_EPOCH}\n"
        f"rustc={rustc_v}\ncargo={cargo_v}\nclang={clang_v}\nlld={lld_v}\n",
        0o644,
    )

    shutil.copy2(os.path.join(CONFIGS_XENO, "xeno.conf"), os.path.join(ROOTFS_DIR, "etc/xeno/xeno.conf"))
    shutil.copy2(os.path.join(CONFIGS_XENO, "firewall/xeno.nft"), os.path.join(ROOTFS_DIR, "etc/xeno/firewall/xeno.nft"))
    for svc in ("xeno-logd.conf", "xeno-monitord.conf", "xeno-secmon.conf", "xeno-sysbusd.conf"):
        shutil.copy2(os.path.join(CONFIGS_XENO, "services", svc), os.path.join(ROOTFS_DIR, "etc/xeno/services", svc))

    media_lines = [
        f"{sha256_file(os.path.join(ROOTFS_DIR, rel))}  /{rel}\n"
        for rel in ("init", "usr/bin/xeno-desktop", "usr/bin/xeno-installer", "usr/bin/xeno-bugreport", "usr/bin/xeno-sysbusd", "usr/bin/xeno-pkg", "usr/bin/xeno-sec")
    ]
    write_text(os.path.join(ROOTFS_DIR, "etc/xeno/media.sha256"), "".join(media_lines), 0o644)

    build_fim_baseline(ROOTFS_DIR)
    audit_no_secrets(ROOTFS_DIR)
    pack_cpio_gz(ROOTFS_DIR, INITRAMFS_OUT)

    if os.path.exists(ISO_STAGE):
        shutil.rmtree(ISO_STAGE)
    os.makedirs(os.path.join(ISO_STAGE, "boot/grub"), exist_ok=True)
    shutil.copy2(BZIMAGE, os.path.join(ISO_STAGE, "boot/vmlinuz-xeno"))
    shutil.copy2(INITRAMFS_OUT, os.path.join(ISO_STAGE, "boot/initramfs-xeno.cpio.gz"))
    shutil.copy2(GRUB_CFG, os.path.join(ISO_STAGE, "boot/grub/grub.cfg"))
    subprocess.run(["grub-mkrescue", "-o", ISO_OUT, ISO_STAGE], check=True, env=env)

    # Stage versioned Beta release + backup + SHA256SUMS + manifest + release notes
    os.makedirs(REL_DIR, exist_ok=True)
    os.makedirs(BACKUP_DIR, exist_ok=True)
    rel_iso = os.path.join(REL_DIR, ISO_NAME)
    bak_iso = os.path.join(BACKUP_DIR, ISO_NAME)
    shutil.copy2(ISO_OUT, rel_iso)
    shutil.copy2(ISO_OUT, bak_iso)

    iso_sha = sha256_file(rel_iso)
    initrd_sha = sha256_file(INITRAMFS_OUT)
    bz_sha = sha256_file(BZIMAGE)
    iso_size_mb = f"{os.path.getsize(rel_iso) / (1024 * 1024):.1f} MiB"

    manifest_obj = {
        "product": "Xeno OS",
        "channel": "beta",
        "stable": False,
        "version": VERSION,
        "build_id": BUILD_ID,
        "release_date": RELEASE_DATE,
        "source_date_epoch": SOURCE_DATE_EPOCH,
        "arch": "x86_64",
        "kernel_version": kernel_rel,
        "git_base_commit": git_commit,
        "iso_file": ISO_NAME,
        "iso_bytes": os.path.getsize(rel_iso),
        "iso_sha256": iso_sha,
        "initramfs_sha256": initrd_sha,
        "bzimage_sha256": bz_sha,
        "toolchains": {
            "rustc": rustc_v, "cargo": cargo_v, "clang": clang_v,
            "lld": lld_v, "make": make_v, "bindgen": bindgen_v,
            "grub_mkrescue": grub_v, "xorriso": xorriso_v, "busybox": busybox_v,
        },
        "crates": [
            "xeno-core", "xeno-hal", "xeno-ipc", "xeno-pkg", "xeno-installer",
            "custom-init", "xenoctl", "xeno-desktop", "xeno-svcd",
            "xeno-sysbusd", "xeno-sec", "xeno-bugreport",
        ],
    }
    write_text(os.path.join(REL_DIR, "BUILD-MANIFEST.json"), json.dumps(manifest_obj, indent=2) + "\n")
    write_text(
        os.path.join(REL_DIR, "RELEASE-NOTES.md"),
        RELEASE_NOTES_TMPL.format(
            version=VERSION, build_id=BUILD_ID, release_date=RELEASE_DATE,
            kernel=kernel_rel, iso_name=ISO_NAME, iso_size=iso_size_mb, iso_sha=iso_sha,
            git_commit=git_commit, sde=SOURCE_DATE_EPOCH, rustc=rustc_v, cargo=cargo_v,
            clang=clang_v, lld=lld_v, make=make_v, bindgen=bindgen_v,
            grub=grub_v, xorriso=xorriso_v, busybox=busybox_v,
        ),
    )
    write_text(os.path.join(REL_DIR, "KNOWN-ISSUES.md"), KNOWN_ISSUES_MD)

    sums = [
        f"{iso_sha}  {ISO_NAME}\n",
        f"{sha256_file(os.path.join(REL_DIR, 'BUILD-MANIFEST.json'))}  BUILD-MANIFEST.json\n",
        f"{sha256_file(os.path.join(REL_DIR, 'RELEASE-NOTES.md'))}  RELEASE-NOTES.md\n",
        f"{sha256_file(os.path.join(REL_DIR, 'KNOWN-ISSUES.md'))}  KNOWN-ISSUES.md\n",
    ]
    write_text(os.path.join(REL_DIR, "SHA256SUMS"), "".join(sums))
    print(f"Built Beta release: {rel_iso} ({iso_size_mb}, SHA-256={iso_sha})")
    print(f"Backup written to:  {bak_iso}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
