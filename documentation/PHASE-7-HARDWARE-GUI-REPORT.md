# Xeno OS — Phase 7: Premium Desktop GUI & Hardware Integration Report

**Date:** 2026-12-21
**Project:** Xeno OS (`0.7-phase7`)
**Kernel:** Official Linux `7.4.0-rc7` (`x86_64`, LLVM `21.1.8` + Rust `1.100.1`, preserved untouched)
**ISO Output:** [`xeno-os-phase7.iso`](../xeno-os-phase7.iso) (`~33M`, BIOS + UEFI hybrid ISO 9660)
**Initramfs Output:** [`build/xeno-phase7-initramfs.cpio.gz`](../build/xeno-phase7-initramfs.cpio.gz)

---

## 1. Design Language & Desktop Experience

- **Theme (`ThemeKind::HyperCharcoal` + `WallpaperKind::HyperMinimal`):** Clean, minimal, Xiaomi HyperOS-inspired palette — charcoal (`#111318`), slate (`#1a1d24`), crisp soft white (`#f4f4f6`), soft grey (`#9ca3af`), and subtle blue accent (`#3b82f6`). Zero neon colors, cyberpunk effects, or excessive glowing. Existing Phase 6 / 6.1 themes (`XenoSapphire`, `XenoCyan`, `MidnightSlate`) remain selectable via `T` or Settings.
- **UI Modules:**
  - [`userspace/xeno-desktop/src/phase7_ui.rs`](../userspace/xeno-desktop/src/phase7_ui.rs):
    - **Quick Settings Control Centre (`Q` or bottom-right pill):** Real `xeno-hal` tiles for Wi-Fi, Bluetooth, Power/Battery, Audio, sysfs Backlight slider (active only when writable), Thermals, Sleep states, Daemon count (`X/6`), plus `Lock`, `Sleep`, and `Settings` actions.
    - **Hardware-Backed Settings (`S`):** 12 live rows displaying Theme, Wallpaper, CPU, Display, Brightness, Battery, Audio, Wi-Fi, Bluetooth, Input/USB, Thermals, and System Daemons.
    - **Lock Screen (`L`):** Charcoal minimal lock overlay with live clock, date, session user (`xeno`), and Unlock pill (`Enter` or click).
  - **Honest Top Status Bar:** Displays `AC` instead of a fake battery bar when no battery is present, and dims Wi-Fi / Bluetooth icons when adapters are absent.
  - **Preserved Features:** Phase 6.1 minimal charcoal boot splash (`754ms` crossfade), bilinear frosted liquid-glass windows (`Files`, `Apps`, `Settings`, `Monitor`, `Security`, `Console`, `Browser / Net`), 60 FPS spring-animated curved dock & sidebar, and Power/Session modal.

---

## 2. Modular Hardware Abstraction Layer (`userspace/xeno-hal/`)

Strictly separated from UI rendering via typed `Capability<T>` (`Available`, `Unavailable`, `PermissionDenied`) so absent hardware is **never** faked:

| Module | Kernel / Linux Interface | Validated Capability |
| --- | --- | --- |
| `compute.rs` | `/proc/stat`, `/proc/cpuinfo`, `/proc/meminfo` | Real CPU model, cores, delta %, RAM used/total/available |
| `power.rs` | `/sys/class/power_supply/*`, `/sys/power/state` | Battery %, charging, AC online, sleep states (`freeze`/`mem`/`disk`), permission-checked `request_sleep` |
| `display.rs` | `/sys/class/backlight/*`, `/sys/class/drm/card*-*` | Real brightness read/write with permission check, connector status & modes |
| `audio.rs` | `/proc/asound/cards`, PipeWire socket probe | Real ALSA card count & PipeWire daemon presence (zero fake volume) |
| `wireless.rs` | `/sys/class/net/*/wireless`, `/sys/class/bluetooth/`, NM/BlueZ sockets | Wi-Fi interface/operstate & Bluetooth controller presence |
| `input.rs` | `/sys/class/input/input*/name` | Classifies Keyboard, Mouse, Touchpad, Touchscreen, Tablet, Power Button |
| `usb.rs` | `/sys/bus/usb/devices/*` | Real USB vendor/product IDs and names |
| `sensors.rs` | `/sys/class/thermal/thermal_zone*`, `/sys/class/hwmon/hwmon*` | Millidegree parsing with outlier filtering (`-40°C..150°C`) |
| `services.rs` | Runtime sockets & paths | Probes `D-Bus`, `NetworkManager`, `BlueZ`, `PipeWire`, `UPower`, `udevd` |

Standalone CLI probe staged at `/usr/bin/xeno-hal`.

---

## 3. Real Hardware Validation: Host vs. QEMU Guest

| Subsystem | Host Ubuntu Laptop (Live Probe) | QEMU Guest (`xeno-os-phase7.iso`) |
| --- | --- | --- |
| **CPU** | `AMD Ryzen 5 220 w/ Radeon 740M Graphics (12 cores)` | `QEMU Virtual CPU version 2.5+ (2 cores)` |
| **RAM** | `5246 / 14726 MiB (35.6%)` | `69 / 1973 MiB (3.5%)` |
| **Battery** | `AVAILABLE BAT0 54% (Charging, ac=true)` | `Unavailable: No battery detected` |
| **Sleep States** | `none` (sandboxed) | `freeze,mem,disk` |
| **Backlight** | `AVAILABLE amdgpu_bl1 30% (writable=false)` | `Unavailable: No backlight device` |
| **DRM** | `card1-eDP-1` (`1920x1200` .. `1280x800`) | `card0-Virtual-1` (`1280x800` KMS active) |
| **Audio** | `AVAILABLE cards=2 pipewire=false` | `Unavailable: No audio cards or PipeWire` |
| **Wi-Fi** | `AVAILABLE wlp1s0 (up, nm=false)` | `Unavailable: No Wi-Fi adapter` |
| **Bluetooth** | `AVAILABLE ["hci0"] (bluez=false)` | `Unavailable: No Bluetooth adapter` |
| **Input** | `11` devices (Keyboard, Mouse, **Touchpad**, Power Button) | `5` devices (AT Kbd, PS/2 Mouse, USB Kbd, USB Tablet, Power Button) |
| **USB** | `10` devices (Bluetooth Radio, ASUS FHD webcam, xHCI) | `4` devices (QEMU USB Kbd/Tablet, xHCI) |
| **Thermals** | `acpitz=63.0°C` | `0` sensors exposed |
| **Daemons** | `0/6` visible inside sandbox | `0/6` (static-pie initramfs without D-Bus/systemd) |

---

## 4. Performance & Test Results

- **Benchmark (`./target/release/xeno-desktop --bench`, `1280×800`):**
  - Home Desktop: **`0.79 ms/frame`** (`1269.3 FPS` headroom)
  - Open Frosted-Glass Window (`Files`): **`6.38 ms/frame`** (`156.9 FPS` headroom)
- **Workspace unit tests (`cargo test --workspace`):** **`36/36 PASS`** (`custom-init`: 6, `xeno-core`: 12, `xeno-desktop`: 5, `xeno-hal`: 6, `xeno-sec`: 3, `xeno-svcd`: 2, `xenoctl`: 2).
- **Automated suite (`tests/xeno_phase7_tests.sh`, BIOS + UEFI OVMF):** **`TOTALS: PASS=18 FAIL=0 BLOCKED=0 SKIPPED=1 PARTIAL=0`**.
  - Verified splash → desktop transition in **`754 ms`** (`services=3`, `DMESG_PANICS=0`).
  - Verified pixel changes across **Desktop**, **Quick Settings**, **Settings**, **Lock Screen**, and **Files**.

---

## 5. Screenshots (Live QEMU UEFI OVMF `1280×800`)

- HyperCharcoal Home Desktop: [`screenshots/xeno_phase7_desktop.png`](screenshots/xeno_phase7_desktop.png)
- Quick Settings Control Centre (`Q`): [`screenshots/xeno_phase7_quick_settings.png`](screenshots/xeno_phase7_quick_settings.png)
- Hardware-Backed Settings (`S`): [`screenshots/xeno_phase7_settings.png`](screenshots/xeno_phase7_settings.png)
- Charcoal Lock Screen (`L`): [`screenshots/xeno_phase7_lock_screen.png`](screenshots/xeno_phase7_lock_screen.png)
- Frosted-Glass Files Window (`F`): [`screenshots/xeno_phase7_files.png`](screenshots/xeno_phase7_files.png)

---

## 6. Dependencies, Honest Limitations & Next Steps

- **Optional Daemons Not Bundled in Initramfs:** `D-Bus`, `NetworkManager`, `BlueZ`, `PipeWire`, `UPower`, `udevd`, and Wayland compositors require a dynamic rootfs (e.g., Ubuntu base / systemd) with shared libraries. `xeno-hal` probes their sockets cleanly and reports absence honestly rather than simulating controls.
- **Kernel Config Gaps:** `CONFIG_BT` and `CONFIG_DRM_SIMPLEDRM` are not currently enabled in `7.4.0-rc7` `defconfig`.
- **Skipped Real-Hardware Tests:** Physical laptop boot, live Wi-Fi/BT pairing, PipeWire audio playback/volume, and real suspend/resume were **not** executed in this sandbox.
- **Safety:** Host Ubuntu files, bootloader, kernel `bzImage`, and all prior ISOs (`custom-linux-os.iso`, `xeno-os-phase3.iso`–`xeno-os-phase6.1.iso`) were preserved untouched.
