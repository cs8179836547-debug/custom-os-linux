# Xeno OS — Phase 3 Bootloader Integration & Boot Report

**Date:** 2026-12-19  
**Project Directory:** `/home/chandu/os/Custom-Linux-OS`

---

## 1. Bootloader Configuration (GRUB 2)

- **GRUB Config File:** `/home/chandu/os/Custom-Linux-OS/bootloader/xeno-phase3/boot/grub/grub.cfg`
- **Syntax Check (`grub-script-check`):** Passed (`exit code 0`)
- **Host Safety:** Ubuntu host GRUB (`/boot/grub`, `/etc/default/grub`, `update-grub`) was **not** modified.

Configured boot menu (`timeout=5`, `default=0`):
1. **`Xeno OS`:** `linux /boot/vmlinuz-xeno console=tty0 console=ttyS0,115200n8 loglevel=4` + `initrd /boot/initramfs-xeno.cpio.gz`
2. **`Xeno OS (Debug Console)`:** `linux /boot/vmlinuz-xeno console=tty0 console=ttyS0,115200n8 debug` + `initrd /boot/initramfs-xeno.cpio.gz`
3. **`Xeno OS (Recovery Mode)`:** `linux /boot/vmlinuz-xeno console=tty0 console=ttyS0,115200n8 single xeno_recovery=1` + `initrd /boot/initramfs-xeno.cpio.gz`

---

## 2. Kernel Integration

- **Source Image:** `kernel/linux-kernel/arch/x86/boot/bzImage` (`15M`, Linux `7.4.0-rc7`, `x86_64`)
- **Staged Boot Kernel:** `/boot/vmlinuz-xeno` inside the ISO
- **Verified Kernel Features:** `CONFIG_RUST=y`, `CONFIG_BLK_DEV_INITRD=y`, `CONFIG_DEVTMPFS=y`, `CONFIG_DEVTMPFS_MOUNT=y`, `CONFIG_PROC_FS=y`, `CONFIG_SYSFS=y`, `CONFIG_TMPFS=y`, `CONFIG_SERIAL_8250=y`

---

## 3. Initial Root Filesystem (`initramfs`) Structure

- **Generator Script:** `/home/chandu/os/Custom-Linux-OS/scripts/build_xeno_phase3.py`
- **Output Archive:** `/home/chandu/os/Custom-Linux-OS/build/xeno-phase3-initramfs.cpio.gz` (`2.1M`)
- **Directories Included (`9+` core hierarchy):** `/bin`, `/sbin`, `/etc`, `/etc/init.d`, `/dev`, `/dev/pts`, `/proc`, `/sys`, `/tmp`, `/run`, `/mnt`, `/usr`, `/usr/bin`, `/usr/sbin`, `/root`
- **Device Nodes in CPIO:** `/dev/console` (`5,1`), `/dev/null` (`1,3`), `/dev/zero` (`1,5`), `/dev/tty` (`5,0`), `/dev/tty0` (`4,0`), `/dev/ttyS0` (`4,64`), `/dev/random` (`1,8`), `/dev/urandom` (`1,9`)
- **Utilities & Startup Files:**
  - Statically linked `/bin/busybox` (`v1.37.0`) + applet symlinks (`/bin/sh`, `ls`, `mount`, `cat`, `ip`, `ps`, `free`, etc.)
  - `/etc/os-release` (`NAME="Xeno OS"`, `VERSION_ID="0.3-phase3"`)
  - `/etc/hostname` (`xeno-os`)
  - `/etc/passwd`, `/etc/group`, `/etc/profile` (`PS1='[xeno-os \W]# '`)
  - `/etc/init.d/rcS` (executable startup script printing Xeno OS banner and bringing up `lo`)

---

## 4. Rust Init Implementation (`PID 1`)

- **Crate:** `/home/chandu/os/Custom-Linux-OS/userspace/custom-init/` (`src/main.rs`)
- **Target & Binary:** `x86_64-unknown-linux-gnu` with `-C target-feature=+crt-static` (`static-pie linked`, executable `/init`)
- **Unit Tests (`cargo test`):** `6 passed; 0 failed`
- **Verified PID 1 Behavior:**
  - Confirms `pid == 1` (refuses privileged setup when invoked on host as non-PID 1).
  - Mounts `proc` (`/proc`), `sysfs` (`/sys`), `devtmpfs` (`/dev`), `tmpfs` (`/tmp`, `/run`), and `devpts` (`/dev/pts`).
  - Resolves hostname from `/etc/hostname` (`xeno-os`).
  - Detects `xeno_recovery=1` to skip `/etc/init.d/rcS` in Recovery Mode; executes `/etc/init.d/rcS` otherwise.
  - Launches and supervises interactive `/bin/sh -l`, reaps child processes (`waitpid`), and handles `SIGTERM`/`SIGINT`/`SIGUSR1`/`SIGUSR2` (`siginterrupt` clearing `SA_RESTART`) for clean `sync()` + `reboot(LINUX_REBOOT_CMD_POWER_OFF)`.

---

## 5. ISO Generation Status

- **Command:** `grub-mkrescue -o /home/chandu/os/Custom-Linux-OS/xeno-os-phase3.iso /home/chandu/os/Custom-Linux-OS/build/xeno-phase3-iso`
- **Output ISO:** `/home/chandu/os/Custom-Linux-OS/xeno-os-phase3.iso` (`30M`, `15043` sectors, BIOS hybrid `boot_hybrid.img` + EFI layout, `ISO 9660` bootable)
- **Status:** **Success** (`exit code 0`; original `custom-linux-os.iso` preserved unmodified)

---

## 6. QEMU Test Results

| Test Case | QEMU Flags | Stage Verification (Stages 1–8) | Log & Screenshots |
| --- | --- | --- | --- |
| **Standard TCG (No KVM)** | `-m 4096 -smp 2 -cdrom xeno-os-phase3.iso -boot d -serial stdio -no-reboot` | **PASS** — GRUB appeared, kernel `7.4.0-rc7` loaded & initialized, initramfs loaded, rootfs mounted (`DIRS=9`), Rust `PID 1` started, `MOUNTS=6`, `rcS` ran, interactive `/bin/sh` printed `XENO_TCG_OK`, `kill -TERM 1` powered off cleanly (`2.50s`) | [xeno-phase3-tcg-boot.log](xeno-phase3-tcg-boot.log), [xeno_phase3_grub.png](screenshots/xeno_phase3_grub.png) |
| **KVM Hardware Accel** | `-enable-kvm -m 4096 -smp 2 -cdrom xeno-os-phase3.iso -boot d -serial stdio -no-reboot` | **PASS** — All 8 stages passed under KVM; `NAME="Xeno OS"`, `HOSTNAME=xeno-os`, `PID1=init`, `XENO_KVM_OK`, clean `ACPI S5` poweroff (`1.78s`) | [xeno-phase3-kvm-boot.log](xeno-phase3-kvm-boot.log), [xeno_phase3_shell.png](screenshots/xeno_phase3_shell.png) |
| **Recovery Mode Entry** | `-enable-kvm` + GRUB Entry 2 (`single xeno_recovery=1`) | **PASS** — `[custom-init] RECOVERY MODE active (skipping /etc/init.d/rcS)`, mounted 6 filesystems, launched recovery `/bin/sh`, printed `XENO_RECOVERY_OK`, clean poweroff (`2.06s`) | [xeno-phase3-recovery-boot.log](xeno-phase3-recovery-boot.log) |

### Screenshots
- Xeno OS GRUB 2 Menu: ![Xeno OS GRUB Menu](screenshots/xeno_phase3_grub.png)
- Xeno OS Live Shell (`KVM`): ![Xeno OS Interactive Shell](screenshots/xeno_phase3_shell.png)

---

## 7. Errors & Resolutions

- **Boot Errors:** `0` fatal boot errors or kernel panics.
- **Benign Informational Messages Observed:**
  - `/bin/sh: can't access tty; job control turned off` — expected when `/bin/sh` runs directly on `/dev/console` serial stdio without `cttyhack`/getty job-control tty allocation.
  - `faux_driver regulatory: Direct firmware load for regulatory.db failed with error -2` & `No soundcards found.` (visible in verbose Recovery/kernel boot) — expected without wireless firmware or QEMU audio devices attached.
