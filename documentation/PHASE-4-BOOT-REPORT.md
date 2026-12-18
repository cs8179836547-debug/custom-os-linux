# Phase 4 Technical Report: GRUB Bootloader Integration & Kernel Boot Testing

**Date:** 2026-12-18  
**Project Directory:** `/home/chandu/os/Custom-Linux-OS`

---

## 1. Kernel Image Information

- **Source Kernel Image:** `/home/chandu/os/Custom-Linux-OS/kernel/linux-kernel/arch/x86/boot/bzImage` (`15M`)
- **Uncompressed ELF:** `/home/chandu/os/Custom-Linux-OS/kernel/linux-kernel/vmlinux` (`58M`)
- **Staged Boot Kernel:** `/home/chandu/os/Custom-Linux-OS/bootloader/boot-image/boot/vmlinuz-custom` (`15M`)
- **Kernel Version Banner:** `Linux version 7.4.0-rc7 (chandu@sandbox) (Ubuntu clang version 21.1.8 (6ubuntu1), Ubuntu LLD 21.1.8) #1 SMP PREEMPT_DYNAMIC Fri Dec 18 14:39:06 IST 2026`
- **Target Architecture:** `x86_64`

---

## 2. GRUB Configuration

File: `/home/chandu/os/Custom-Linux-OS/bootloader/boot-image/boot/grub/grub.cfg`

```grub
set timeout=5
set default=0

menuentry "Custom Linux OS" {
    linux /boot/vmlinuz-custom console=tty0
}

menuentry "Custom Linux OS (Serial + VGA)" {
    linux /boot/vmlinuz-custom console=tty0 console=ttyS0,115200n8
}
```

*(Entry 0 implements the baseline VGA `console=tty0` boot entry; Entry 1 additionally mirrors kernel console output to `ttyS0` at `115200n8` for `-serial stdio` capture.)*

---

## 3. ISO Generation Status

- **Tooling:** `grub-mkrescue (GRUB) 2.14-2ubuntu2.1` + `xorriso 1.5.6` (`/usr/lib/grub/i386-pc/boot_hybrid.img` BIOS boot image)
- **Command:** `grub-mkrescue -o /home/chandu/os/Custom-Linux-OS/custom-linux-os.iso /home/chandu/os/Custom-Linux-OS/bootloader/boot-image`
- **Status:** **Success** (`exit code 0`, `14008` sectors written, `645` files added)
- **Output ISO:** `/home/chandu/os/Custom-Linux-OS/custom-linux-os.iso` (`28M`, `ISO 9660 CD-ROM filesystem data (DOS/MBR boot sector) 'ISOIMAGE' (bootable)`)

---

## 4. QEMU Configuration

- **Emulator:** `QEMU emulator version 10.2.1 (Debian 1:10.2.1+ds-1ubuntu3.4)`
- **Command Tested:**
  ```bash
  qemu-system-x86_64 \
    -m 2048 \
    -cdrom /home/chandu/os/Custom-Linux-OS/custom-linux-os.iso \
    -boot d \
    -serial stdio
  ```
- **Test Passes:**
  - **Pass 0 (Default Entry — `console=tty0`):** Booted past GRUB's 5-second timeout; VGA framebuffer screenshots captured at the GRUB menu and after kernel boot.
  - **Pass 1 (Serial+VGA Entry — `console=tty0 console=ttyS0,115200n8`):** Selected Entry 1 from GRUB; captured full 363-line serial boot log ([qemu-serial-boot.log](qemu-serial-boot.log)) and VGA screenshot.

---

## 5. Boot Errors & Diagnostics

1. **Expected End-of-Boot VFS Panic (No Rootfs / Initramfs Yet):**
   - Observed:
     ```text
     VFS: Cannot open root device "" or unknown-block(0,0): error -19
     Kernel panic - not syncing: VFS: Unable to mount root fs on unknown-block(0,0)
     ```
   - **Diagnosis:** Expected in Phase 4 because no `initramfs` (`initrd`) or root disk image has been created or passed yet. Reaching `prepare_namespace()` -> `mount_root_generic()` confirms GRUB2 successfully loaded `vmlinuz-custom` and the Linux `7.4.0-rc7` kernel completed early boot, memory/ACPI setup, driver initialization, and filesystem driver registration (`ext3`, `ext2`, `ext4`, `vfat`, `msdos`, `iso9660`).
2. **Serial Output Behavior on Default Entry:**
   - Entry 0 uses `console=tty0` only, so `-serial stdio` receives `0` bytes while boot messages render on the VGA display (`tty0`). Entry 1 (`console=tty0 console=ttyS0,115200n8`) outputs all `363` kernel boot lines to both VGA and `-serial stdio`.
3. **Benign Non-Fatal Firmware Warning:**
   - `faux_driver regulatory: Direct firmware load for regulatory.db failed with error -2` (expected without `/lib/firmware/regulatory.db` or a root filesystem).

---

## 6. Test Results & Screenshots

- **GRUB2 Menu Verification:** **PASS** — `GNU GRUB version 2.14` rendered both menu entries cleanly ([grub_menu.png](screenshots/grub_menu.png)).
- **Kernel Boot Verification (VGA `console=tty0`):** **PASS** — Loaded `7.4.0-rc7 #1`, completed boot up to rootfs mount stage ([kernel_boot_tty0.png](screenshots/kernel_boot_tty0.png)).
- **Kernel Boot Verification (Serial `ttyS0` + VGA):** **PASS** — Captured full `363`-line `dmesg` boot sequence ([qemu-serial-boot.log](qemu-serial-boot.log), [kernel_boot_serial.png](screenshots/kernel_boot_serial.png)).

### Screenshots
- GRUB2 Menu: ![GRUB Menu](screenshots/grub_menu.png)
- Kernel Boot (`console=tty0`): ![Kernel Boot VGA](screenshots/kernel_boot_tty0.png)
- Kernel Boot (`Serial + VGA`): ![Kernel Boot Serial](screenshots/kernel_boot_serial.png)
- Hardened QEMU Boot (`-sandbox on`, `-nic none`, `readonly=on`): ![Hardened QEMU Boot](screenshots/hardened_boot.png)

### Hardened QEMU Run Verification
- **Command:** `qemu-system-x86_64 -m 2048 -drive file=.../custom-linux-os.iso,media=cdrom,readonly=on,if=ide -boot d -nic none -sandbox on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny -no-reboot -serial stdio`
- **Result:** **PASS** (`exit code 0`, `stderr: ''`, `357` serial boot lines captured, booted `7.4.0-rc7` cleanly up to the expected pre-rootfs VFS endpoint in `~1.53s`).

---

## 7. Safety Verification

- Ubuntu host bootloader and `/etc/default/grub` / `/boot/grub` were **not** modified.
- `update-grub` was **not** executed.
- Custom kernel was **not** installed into `/boot` or any physical disk.
- Stopped after QEMU verification; awaiting approval before proceeding to the next phase (initramfs / Rust userspace `init`).
