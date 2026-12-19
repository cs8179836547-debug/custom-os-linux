# Xeno OS — Phase 6: Custom Desktop Environment & GUI Report

**Date:** 2026-12-19
**Project:** Xeno OS (`0.6-phase6`)
**Kernel:** Official Linux `7.4.0-rc7` (`x86_64`, compiled with LLVM `21.1.8` + Rust `1.100.1`, preserved untouched)
**ISO Output:** [`xeno-os-phase6.iso`](../xeno-os-phase6.iso) (`32M`, BIOS hybrid ISO 9660)
**Initramfs Output:** [`build/xeno-phase6-initramfs.cpio.gz`](../build/xeno-phase6-initramfs.cpio.gz) (`4.2M`)

---

## 1. GUI Architecture & Technology Evaluation

| Option | Status on Host / Target | Decision |
| --- | --- | --- |
| **Qt 6 / QML** | Checked host (`which qmake6 qml6 qmlscene`, `dpkg -l`): **not installed**; current Xeno OS initramfs has no Qt, Wayland, or X11 stack. | **Deferred** (noted honestly; would require a full dynamic rootfs + Qt6 libs). |
| **Smithay + Wayland protocols** | Host lacks `wayland-server`, `wayland-client`, `xkbcommon`, `libdrm`, `gbm`, `egl` `-dev` headers; initramfs is self-contained `static-pie`. | **Deferred** (future phase once dynamic userspace/packages exist). |
| **wgpu / Vulkan** | Host lacks `vulkan` SDK/ICD headers and target QEMU lacks GPU Vulkan pass-through in sandbox. | **Deferred**. |
| **GTK4 / Cairo (Rust bindings)** | Host lacks `gtk4` and `cairo` development libraries. | **Deferred**. |
| **Pure-Rust DRM/KMS + `evdev` glass compositor (`xeno-desktop`)** | Kernel `7.4.0-rc7` already has `CONFIG_DRM=y`, `CONFIG_DRM_KMS_HELPER=y`, `CONFIG_DRM_VIRTIO_GPU=y`, `CONFIG_INPUT_EVDEV=y`, and `CONFIG_USB_HID=y`. Zero external C dependencies; embeds pre-rasterized anti-aliased **Noto Sans / DejaVu Sans Mono** fonts (`308 KB`) and loads a `1280×800` royal-blue silk-wave wallpaper (`/usr/share/xeno/wallpaper.ppm`). Compiles to a `1.7M` stripped `static-pie` binary. | **Selected for Phase 6 (Reference-Matched XENO Glass Desktop)**. |

> **Important Note:** The existing kernel `.config` does not enable `CONFIG_DRM_FBDEV_EMULATION` (`/dev/fb0` is absent). `xeno-desktop` drives `/dev/dri/card0` directly via verified Linux DRM/KMS ioctls (`SET_MASTER`, `GETRESOURCES`, `GETCONNECTOR`, `GETENCODER`, `CREATE_DUMB`, `ADDFB`, `MAP_DUMB`, `SETCRTC`, `DIRTYFB`, `DESTROY_DUMB`) and `mmap`.

---

## 2. Xeno OS Design System & Reference-Matched Layout

- **Crate:** [`userspace/xeno-desktop/`](../userspace/xeno-desktop/) (`1.7M` `ELF 64-bit LSB pie executable, x86-64, static-pie linked, stripped`)
- **Visual Direction:** Recreates the user's uploaded **XENO** desktop reference layout:
  - **Wallpaper:** Custom icon-free luminous royal-blue/cyan silk-ribbon wave on deep midnight sapphire-black (`#010511`) staged at `/usr/share/xeno/wallpaper.ppm` (source in [`configs/xeno/assets/xeno_wave_1280x800.ppm`](../configs/xeno/assets/xeno_wave_1280x800.ppm)) with procedural fallback.
  - **Typography:** Pre-rasterized anti-aliased **Noto Sans** (Regular/Bold, `12px`–`68px`) and **DejaVu Sans Mono** (`12px`) via [`scripts/gen_xeno_fonts.py`](../scripts/gen_xeno_fonts.py) → `assets/xeno_fonts.bin` (`ttf.rs`, horizontal gradient support for the centered `XENO` hero wordmark + `Dream • Create • Achieve`).
  - **Vector Icons (`icons.rs`):** Crisp anti-aliased vector shapes for Home, Apps, Folder, Globe, Gear, Power, Wi-Fi, Bluetooth, Battery, Chevron, Pulse waveform, Sun+Cloud weather, Pin, Terminal `>_`, Toggle, Shield, Radar, Speaker, Windows, and Xeno `X` ribbon mark.
  - **Top Glass Panel:** Slim `40px` frosted-glass bar with glowing bottom line, `X` + `XENO` on the left, Wi-Fi/BT/Battery icons, live clock (`SystemTime`), and notification chevron on the right.
  - **Left Floating Glass Sidebar Rail:** Rounded capsule (`Home`, `Apps`, `Files`, `Browser`, `Settings`, `Power`) with glowing active highlight pill.
  - **Right Floating Glass Clock & Weather Widget:** Live `HH:MM AM/PM` + date + Sun/Cloud `28°C Sunny • Tirupati` (explicitly marked in Settings as an offline preset placeholder).
  - **Bottom Pills:** Left glowing pulse pill (`XENO 2.0`, opens System Monitor) and right green-dot pill (`System is up to date`, toggles Notification Center).
  - **Bottom-Center Curved Glass Dock:** 10 circular icon badges (`Workspaces`, `xenoctl`, `Files`, `Browser`, elevated purple `Console >_`, `Settings`, `Monitor`, `Security`, `Sound`, `Apps`) with dome-curved glass border, smooth spring-interpolated hover/arrow magnification (`1.0×` → `1.34×`), and floating tooltip pill.
  - **Super / Windows Key Launcher (`Super_L`/`Super_R`/`Space`):** Centered frosted-glass modal with category pills (`All`, `System`, `Security`, `Monitor`, `Utils`) and `2×3` circular app cards matching the dock.
  - **Power / Session Modal (`Power` sidebar or `P`):** Exit Desktop / Cancel without affecting the host OS.

---

## 3. Implemented Applications & Metadata

Standard `.desktop` metadata files staged under `/usr/share/applications/` (source in [`configs/xeno/applications/`](../configs/xeno/applications/)):

| App | Desktop File | Category | Key Features |
| --- | --- | --- | --- |
| **File Manager** | `xeno-files.desktop` | `Utilities` | Directory browser showing real Linux octal permissions & sizes, create file/folder, rename, copy, move, search filter, delete with confirmation state (`request_delete` / `cancel_delete` / `confirm_and_delete`). |
| **System Monitor** | `xeno-monitor.desktop` | `Monitoring` | Real `/proc/stat` CPU delta graph, RAM bar (`/proc/meminfo`), root/tmp storage (`statvfs`), network interface operstate, live process list, uptime. |
| **System Settings** | `xeno-settings.desktop` | `System` | Displays real OS name, active DRM/KMS mode/CRTC/connector, live input device count, network interfaces, `/etc/passwd` account count, clickable Theme & Wallpaper cycling, and honest `Sound: No audio device attached (unsupported)`. |
| **Security Center** | `xeno-security.desktop` | `Security` | Displays live `/run/xeno/secmon.status`, `shadow.db` (`0600`) presence, and non-root `xenosvc` (`UID 1000`) service model. |
| **Browser / Net** | `xeno-browser.desktop` | `Utilities` | Displays detected network interfaces (`xeno-core::net`) and honestly states no full graphical browser engine is bundled in this minimal initramfs. |

---

## 4. Test Results

Executed via [`tests/xeno_phase6_gui_tests.sh`](../tests/xeno_phase6_gui_tests.sh) in sandboxed QEMU (`-enable-kvm -vga none -device virtio-gpu-pci -device qemu-xhci -device usb-kbd -device usb-tablet -nic none -sandbox on,...`):

- **Rust workspace unit tests:** `28/28 PASS` (`custom-init`: 6, `xeno-core`: 12, `xeno-desktop`: 3, `xeno-sec`: 3, `xeno-svcd`: 2, `xenoctl`: 2), `0` warnings.
- **Automated GUI & Live QEMU suite:** `TOTALS: PASS=18 FAIL=0 BLOCKED=0 SKIPPED=0 PARTIAL=0`
  - `DRM_CARD0=PRESENT` (`card0`, `renderD128`)
  - `EVDEV_COUNT=5` (`Power Button`, `AT Translated Set 2 keyboard`, `ImExPS/2 Generic Explorer Mouse`, `QEMU USB Keyboard`, `QEMU USB Tablet`)
  - `DESKTOP_META_COUNT=6`
  - `GUI_AUTOTEST_FM_CRUD=PASS` (create dir/file, rename, copy, move, search, cancel-delete, confirm-delete)
  - `GUI_AUTOTEST_PASS` (`PPM_SIZE=3072016` bytes)
  - `[xeno-desktop] initialized display 1280x800 (DRM/KMS crtc=40 conn=41)`
  - `DRM_LIVE_EXIT=0`, `SECMON_READY=yes`, `DMESG_PANICS=0`
  - Interactive QEMU verification (`Home`, `Super/Space Launcher`, `Files` window, `Dock Magnification` left-arrow glide, and `Theme/Wallpaper` cycle) all verified visually via pixel diffs.

### Bug Caught & Resolved During Testing
- **Late USB `evdev` enumeration on default boot:** `rcS` initially launched `xeno-desktop` before `usb-kbd` and `usb-tablet` finished enumerating (opening only `2` of `5` devices). Added periodic hotplug `EvdevReader::rescan()` in `input.rs` / `main.rs`, resolving interactive keyboard and tablet input immediately.
- **Settings/Launcher text clipping:** Removed duplicate kernel version suffix in `System Settings` OS row, widened Settings window (`440` → `560px`), shortened launcher chip labels (`Monitor`, `Utils`), and clamped recent-app footer text.

---

## 5. Screenshots (Live QEMU `virtio-gpu-pci` 1280×800)

- Home Desktop (XENO Sapphire Glass + Silk Wave + Curved Dock): [`screenshots/xeno_phase6_desktop.png`](screenshots/xeno_phase6_desktop.png)
- Super/Space Application Launcher: [`screenshots/xeno_phase6_launcher.png`](screenshots/xeno_phase6_launcher.png)
- Floating Frosted-Glass Files Window: [`screenshots/xeno_phase6_files.png`](screenshots/xeno_phase6_files.png)
- Dock Curved-Dome Hover/Keyboard Magnification (`Files`): [`screenshots/xeno_phase6_dock_hover.png`](screenshots/xeno_phase6_dock_hover.png)
- Theme & Wallpaper Cycle (`T` + `W`): [`screenshots/xeno_phase6_theme.png`](screenshots/xeno_phase6_theme.png)

---

## 6. Known Limitations (Honest Status)

- **No Qt 6 / QML or Wayland/X11:** Qt 6, QML, Wayland, GTK4, and Vulkan are not installed on the host and are outside the current static-pie initramfs stack; `xeno-desktop` uses pure-Rust DRM/KMS + `evdev` software 2D compositing (`~30 Hz`).
- **Offline Weather / Hardware Status Placeholders:** `28°C Sunny • Tirupati` matches the uploaded reference layout as a static offline preset (clearly noted in System Settings). Top-bar Wi-Fi/Bluetooth/Battery icons are visual layout indicators; QEMU has no Wi-Fi/BT/battery/audio hardware attached.
- **Browser / Console:** Browser opens an honest network status view (no browser engine bundled); Console displays system status/service output (interactive shell runs on serial/TTY).
- **Interactive File Manager:** File Manager CRUD/search/confirm-delete APIs are implemented and verified by unit/autotests; full in-window text-input boxes and modal button clicks remain future work.
- **Non-persistent rootfs:** Boots from an initramfs (`cpio.gz`); runtime file changes reset on reboot.
- **Firewall kernel support (inherited from Phase 5):** `xeno.nft` is staged at `0640`, but `CONFIG_NF_TABLES` is not enabled in the current `7.4.0-rc7` `defconfig` kernel.

---

## 7. Safety & Preservation Check

- Host Ubuntu kernel, `/boot`, GRUB, security configs, and physical disks remain untouched.
- Prior ISOs preserved byte-for-byte:
  - `custom-linux-os.iso` (`28M`, SHA-256 `ddeecc4044d4add314aac38402953319042a50b3a79de3af45f41a2d40d080ef`)
  - `xeno-os-phase3.iso` (`30M`)
  - `xeno-os-phase4.iso` (`31M`)
  - `xeno-os-phase5.iso` (`31M`)
- Linux kernel `arch/x86/boot/bzImage` preserved untouched (SHA-256 `6adcdb051136b1c18b8bea4f9fe5f5d4678a03908d1c2ba89751db01def98b4e`).
