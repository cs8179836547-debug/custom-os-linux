# Xeno OS — Phase 8: Core Desktop Architecture & System Integration

**Date:** 2026-12-21
**Project:** Xeno OS (`0.8-phase8`)
**Kernel:** Official Linux `7.4.0-rc7` (`x86_64`, `CONFIG_RUST=y`, `865` Rust symbols, preserved untouched)
**ISO Output:** [`xeno-os-phase8.iso`](../xeno-os-phase8.iso) (`~34M`, BIOS + UEFI hybrid ISO 9660)

---

## 1. Eight-Layer Architecture Diagram

```mermaid
flowchart TD
    L8["8. Applications Layer (Files, Settings, Monitor, Security, Browser/Net, Console)"]
    L7["7. Desktop Shell Layer (HyperCharcoal UI, Quick Settings, Dock, Launcher, Lock Screen)"]
    L6["6. Compositor Layer (xeno-desktop DRM/KMS + evdev; Smithay/Wayland future path)"]
    L5["5. IPC / D-Bus & Policy Layer (xeno-ipc Unix socket + SO_PEERCRED; D-Bus & PolicyKit XML staged)"]
    L4["4. System Services Layer (xeno-svcd supervising logd, monitord, secmon, xeno-sysbusd - 10 handlers)"]
    L3["3. Hardware Abstraction Layer (xeno-hal typed Capability<T>, zero fake data)"]
    L2["2. Hardware Driver Layer (virtio-gpu-pci, i915, evdev, usb-hid, xhci, acpi, backlight, thermal, ALSA)"]
    L1["1. Linux Kernel Layer (7.4.0-rc7 x86_64, LLVM 21.1.8, CONFIG_RUST=y)"]

    L8 --> L7
    L7 --> L6
    L7 -. "Async non-blocking mpsc (500ms timeout)" .-> L5
    L6 --> L2
    L5 --> L4
    L4 --> L3
    L3 --> L2
    L2 --> L1
```

---

## 2. Project Folder Structure (New & Preserved Modules)

```text
Custom-Linux-OS/
├── Cargo.toml                     # 9-crate Rust workspace (static-pie release profile)
├── userspace/
│   ├── xeno-core/                 # Shared config, fs, log, mem, net, proc, security, storage, sysinfo
│   ├── xeno-hal/                  # Layer 3: Hardware Abstraction Layer + CLI probe (/usr/bin/xeno-hal)
│   ├── xeno-ipc/                  # Layer 5: Validated IPC protocol, SO_PEERCRED, PolicyKit-style auth
│   ├── xeno-desktop/              # Layers 6–8: DRM/KMS compositor, HyperCharcoal shell, async bus client
│   ├── custom-init/               # Rust PID 1 (/init)
│   └── xenoctl/                   # Unified CLI + 11 multicall utilities
├── system-services/
│   ├── xeno-svcd/                 # Service supervisor (non-root xenosvc UID 1000)
│   └── xeno-sysbusd/              # Layer 4: 10 desktop integration services over /run/xeno/sysbus.sock
├── security/
│   └── xeno-sec/                  # Authentication (yescrypt), users, sandbox, fs-audit, firewall policy
├── configs/xeno/
│   ├── services/                  # xeno-logd, xeno-monitord, xeno-secmon, xeno-sysbusd (.conf)
│   ├── dbus/org.xeno.SystemBus.conf
│   ├── polkit/org.xeno.desktop.policy
│   ├── plymouth/xeno-minimal/
│   └── applications/              # 6 .desktop metadata entries
├── bootloader/xeno-phase8/        # Quiet GRUB 2 config + autotest + Diagnostic/Recovery
├── scripts/build_xeno_phase8.py   # Isolated ISO builder (preserves all prior ISOs)
├── tests/xeno_phase8_tests.sh     # Automated architecture, IPC, security & UEFI verification
└── documentation/                 # Phase 1–8 technical reports & captured QEMU screenshots
```

---

## 3. Ten Independent System Services (`xeno-sysbusd`)

Supervised by `xeno-svcd` as non-root `xenosvc` (`UID 1000`) listening on `/run/xeno/sysbus.sock` (mode `0660`). All calls are strictly validated (`VALID_SERVICES`, lowercase method allowlist, `MAX_MESSAGE_BYTES = 4096`, `500 ms` timeout) and gated via kernel `SO_PEERCRED` credentials:

| Service | Methods | Privilege Policy | Backend |
| --- | --- | --- | --- |
| `display` | `status`, `set_brightness` | `set_brightness` requires UID `0`/`1000` or GID `1000` | `xeno-hal::display` (DRM + sysfs backlight) |
| `audio` | `status` | Read-only (all users) | `xeno-hal::audio` (`/proc/asound/cards` + PipeWire probe) |
| `network` | `status` | Read-only (all users) | `xeno-hal::wireless` (`/sys/class/net` + NM probe) |
| `bluetooth` | `status` | Read-only (all users) | `xeno-hal::wireless` (`/sys/class/bluetooth` + BlueZ probe) |
| `power` | `status`, `sleep` | `sleep` requires UID `0`/`1000` or GID `1000` | `xeno-hal::power` (`power_supply` + `/sys/power/state`) |
| `usb` | `status` | Read-only (all users) | `xeno-hal::usb` (`/sys/bus/usb/devices`) |
| `input` | `status` | Read-only (all users) | `xeno-hal::input` (classifies Keyboard/Mouse/Touchpad/Touchscreen) |
| `monitor` | `status` | Read-only (all users) | `xeno-hal::compute` + `sensors` + `hw_changes` delta counter |
| `notify` | `push`, `list`, `status`, `clear` | Session bus queue | Bounded 20-entry `VecDeque` |
| `session` | `status`, `lock`, `unlock` | Session state | Synchronized asynchronously with `xeno-desktop` |

### Staged Real Linux D-Bus & PolicyKit Files
- [`configs/xeno/dbus/org.xeno.SystemBus.conf`](../configs/xeno/dbus/org.xeno.SystemBus.conf) → `/etc/dbus-1/system.d/`
- [`configs/xeno/polkit/org.xeno.desktop.policy`](../configs/xeno/polkit/org.xeno.desktop.policy) → `/usr/share/polkit-1/actions/`

> **Honesty Note:** The minimal `static-pie` initramfs does **not** execute `dbus-daemon`, `polkitd`, `NetworkManager`, `BlueZ`, `PipeWire`, `UPower`, or `udevd`. `xeno-ipc` + `xeno-sysbusd` provide real working service separation and `SO_PEERCRED` least-privilege gating inside the VM today, while the XML policy files are staged for future dynamic/systemd builds.

---

## 4. Test Results

- **Workspace unit tests (`cargo test --workspace`):** **`40/40 PASS`** across 9 crates (`custom-init`: 6, `xeno-core`: 12, `xeno-desktop`: 5, `xeno-hal`: 6, `xeno-ipc`: 3, `xeno-sec`: 3, `xeno-svcd`: 2, `xeno-sysbusd`: 1, `xenoctl`: 2).
- **Standalone live `xeno-sysbusd` IPC test (host hardware):** All 10 services returned real laptop hardware (`AMD Ryzen 5 220`, `BAT0 83% Charging`, `amdgpu_bl1 30%`, `wlp1s0 up`, `hci0`, `Touchpad=true`, `10 USB`, `2 ALSA cards`), rejected `evil|exec|rm` (`ERR|BAD_REQUEST`), tested `notify.push`/`list`, and shut down cleanly on `SIGTERM` (`rc=0`, socket removed).
- **In-VM automated test (`tests/xeno_phase8_tests.sh`, BIOS + UEFI OVMF):** **`TOTALS: PASS=12 FAIL=0 BLOCKED=0 SKIPPED=1 PARTIAL=0`**.
  - Verified `xeno-sysbusd` runs as non-root **`UID 1000` (`xenosvc`)** with socket **`/run/xeno/sysbus.sock` (`srw-rw----`, `0660`)**.
  - Verified `SYSBUSD_POLICY_DENY_SLEEP=PASS` and `SYSBUSD_SELFTEST=PASS (10/10 services)`.
  - Verified live GUI async connection: **`sysbus connected=true services=10/10`** (`Bus 10/10` shown in green inside Quick Settings).
  - Verified `DMESG_PANICS=0`.
- **Bug caught & resolved during testing:** `xeno-core`'s anti-shell-injection validator rejected `&` in `configs/xeno/services/xeno-sysbusd.conf`; updated description to `and`.

### Live UEFI Screenshot (`1280×800`)
- Quick Settings showing **`Bus 10/10`** (green, live async IPC): [`screenshots/xeno_phase8_quick_bus.png`](screenshots/xeno_phase8_quick_bus.png)

---

## 5. Build & Execution Instructions

```bash
# Build all 9 Rust crates (static-pie) and run unit tests
cargo test --workspace && cargo build --release --workspace

# Build Phase 8 bootable BIOS + UEFI hybrid ISO
python3 scripts/build_xeno_phase8.py

# Run automated Phase 8 test suite
bash tests/xeno_phase8_tests.sh

# Boot interactively under UEFI (OVMF) in hardened QEMU
cp /usr/share/OVMF/OVMF_VARS_4M.fd /tmp/xeno_ovmf_vars.fd
qemu-system-x86_64 -enable-kvm -m 2048 -smp 2 \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=/tmp/xeno_ovmf_vars.fd \
  -vga none -device virtio-gpu-pci \
  -device qemu-xhci -device usb-kbd -device usb-tablet \
  -drive file=/home/chandu/os/Custom-Linux-OS/xeno-os-phase8.iso,media=cdrom,readonly=on,if=ide \
  -boot d -nic none \
  -sandbox on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny \
  -no-reboot
```

---

## 6. Known Limitations & Safety

- **Desktop GUI privilege note:** `xeno-sysbusd`, `xeno-logd`, `xeno-monitord`, and `xeno-secmon` all run non-root as `xenosvc` (`UID 1000`). Running `xeno-desktop` itself non-root requires `seatd`/`logind` + `video`/`input` device ACLs (not yet present in the minimal initramfs).
- **Dynamic daemons & Wayland:** `NetworkManager`, `BlueZ`, `PipeWire`, `UPower`, `polkitd`, `dbus-daemon`, and Smithay/Wayland are deferred to a future dynamic rootfs phase.
- **Safety:** Host Ubuntu files, bootloader, kernel `bzImage`, and all prior ISOs (`custom-linux-os.iso`, `xeno-os-phase3.iso`–`xeno-os-phase7.iso`) remain untouched.
