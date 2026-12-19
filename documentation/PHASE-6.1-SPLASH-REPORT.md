# Xeno OS — Phase 6.1: Custom Boot Splash Screen & Startup Experience Report

**Date:** 2026-12-19
**Project:** Xeno OS (`0.6.1-phase6.1`)
**Kernel:** Official Linux `7.4.0-rc7` (`x86_64`, `CONFIG_EFI=y`, `CONFIG_EFI_STUB=y`, `CONFIG_DRM_VIRTIO_GPU=y`, preserved untouched)
**ISO Output:** [`xeno-os-phase6.1.iso`](../xeno-os-phase6.1.iso) (`33M`, BIOS + UEFI hybrid ISO 9660)
**Initramfs Output:** [`build/xeno-phase6.1-initramfs.cpio.gz`](../build/xeno-phase6.1-initramfs.cpio.gz) (`5.5M`)

---

## 1. Startup Sequence Implemented

1. **Firmware initializes** (tested under both BIOS SeaBIOS and **UEFI OVMF `OVMF_CODE_4M.fd`** in QEMU).
2. **GRUB 2 loads** ([`bootloader/xeno-phase6.1/boot/grub/grub.cfg`](../bootloader/xeno-phase6.1/boot/grub/grub.cfg)):
   - Default `"Xeno OS"`: `quiet loglevel=0 vt.global_cursor_default=0 console=tty0 console=ttyS0,115200n8` (suppresses verbose boot logs on `tty0` for normal users).
   - Preserved `"Xeno OS (Diagnostic / Recovery Mode)"`: `console=tty0 console=ttyS0,115200n8 loglevel=4 single xeno_recovery=1`.
   - Automated test entry `"Xeno OS (Phase 6.1 Splash Autotest)"`.
3. **Linux kernel starts** silently and runs Rust PID 1 (`custom-init`).
4. **`/etc/init.d/rcS` starts `xeno-desktop` FIRST** in parallel with `xeno-svcd daemon` so the splash renders immediately without artificial delay.
5. **Minimal charcoal XENO OS boot splash appears** directly on `/dev/dri/card0` (`splash.rs`).
6. **System services initialize** (`xeno-logd`, `xeno-monitord`, `xeno-secmon` as UID `1000` `xenosvc`).
7. **Smooth zero-flicker crossfade** (`0.38s` smoothstep on the **same DRM master scanout handle**) transitions straight into the **XENO Desktop UI**.

---

## 2. Splash Visual Design & Architecture

- **Module:** [`userspace/xeno-desktop/src/splash.rs`](../userspace/xeno-desktop/src/splash.rs)
- **Palette (Minimalism + Premium + Smoothness):**
  - Background: Dark Charcoal (`#121214`)
  - Emblem / Wordmark: Soft White (`#f4f4f5`) + Warm Grey (`#a1a1aa`)
  - Hairline Track / Indicator: `#27272a` track with `#d4d4d8` sliding segment (`2px` tall)
  - Status Text: Muted Silver (`#71717a`)
  - Explicitly avoids neon colors, glow, cyberpunk styling, flashing, and excessive gradients.
- **No Fake Progress Percentages:** Shows only genuine live startup milestones derived from `/run/xeno/services/*.pid`:
  - `0/3`: `"Starting system services"`
  - `1–2/3`: `"Initializing logging and monitoring"`
  - `3/3`: `"Preparing desktop"` → immediate crossfade (`"Starting desktop"`).
- **Why DRM/KMS Splash vs. `plymouthd`:**
  - Host `plymouthd` is dynamically linked against `systemd`/`udev`/`pango`/`cairo`/`libpng`, which are absent in Xeno OS's self-contained `static-pie` initramfs. Rendering the splash inside `xeno-desktop` avoids black-screen VT switching and keeps the same DRM master handle across the transition.
  - A matching Plymouth script theme is also staged at [`configs/xeno/plymouth/xeno-minimal/`](../configs/xeno/plymouth/xeno-minimal/) (`/usr/share/plymouth/themes/xeno-minimal/`) for future dynamic/systemd builds.

---

## 3. Boot Performance & Test Results

Executed via [`tests/xeno_phase6_1_splash_tests.sh`](../tests/xeno_phase6_1_splash_tests.sh) in hardened QEMU (`-enable-kvm -sandbox on,... -nic none -drive readonly=on`):

- **Rust workspace unit tests:** `30/30 PASS` (`custom-init`: 6, `xeno-core`: 12, `xeno-desktop`: 5 incl. 2 splash unit tests, `xeno-sec`: 3, `xeno-svcd`: 2, `xenoctl`: 2).
- **Automated suite:** `TOTALS: PASS=13 FAIL=0 BLOCKED=0 SKIPPED=1 PARTIAL=0`
  - **Splash → Desktop transition time (measured in QEMU BIOS):** **`754 ms`** (`services=3`, `GUI_EXIT=0`, `DMESG_PANICS=0`).
  - **QEMU UEFI (OVMF) boot:** Booted `xeno-os-phase6.1.iso` cleanly, displayed minimal charcoal splash, and crossfaded into the `1280×800` desktop.
  - **Alternate resolution (`1024×768`):** Splash and desktop scaled cleanly with centered layout.
  - **Headless fallback (no GPU attached):** Cleanly printed `No /dev/dri/card0 found; falling back cleanly to text shell.` with no hang or panic.
  - **Desktop rendering benchmark (from Phase 6 optimization):** `0.78 ms/frame` Home (`1278.6 FPS` headroom), `3.08 ms/frame` with open window (`324.4 FPS` headroom).
  - **Physical laptop boot:** **`SKIPPED`** — not executed inside this sandbox. Real laptop compatibility is **not** claimed from QEMU tests alone.

---

## 4. Screenshots

- Live **UEFI (OVMF)** Minimal Charcoal Splash (`1280×800`): [`screenshots/xeno_phase6_1_uefi_splash.png`](screenshots/xeno_phase6_1_uefi_splash.png)
- Live **UEFI (OVMF)** Desktop After Crossfade (`1280×800`): [`screenshots/xeno_phase6_1_uefi_desktop.png`](screenshots/xeno_phase6_1_uefi_desktop.png)
- Alternate Resolution (`1024×768`): [`screenshots/xeno_phase6_1_1024x768.png`](screenshots/xeno_phase6_1_1024x768.png)

---

## 5. Known Limitations & Hardware Notes

- **Physical laptop early-boot splash:** `CONFIG_DRM_SIMPLEDRM` is currently **not enabled** in the `7.4.0-rc7` `defconfig` kernel. Real laptops without an already-bound native DRM driver (`i915`, `amdgpu`, `virtio-gpu`) would need `CONFIG_DRM_SIMPLEDRM=y` for guaranteed early UEFI framebuffer splash.
- **Plymouth runtime:** The `xeno-minimal` Plymouth theme files are staged at `/usr/share/plymouth/themes/xeno-minimal/`, but `plymouthd` itself is not run inside the static-pie initramfs.
- **Shutdown splash:** Not yet implemented (current shutdown powers off via `custom-init` directly).
- **Safety:** Host Ubuntu bootloader, `/boot`, GRUB, physical disks, kernel `bzImage`, and all prior ISOs (`custom-linux-os.iso`, `xeno-os-phase3.iso`–`xeno-os-phase6.iso`) were preserved untouched.
