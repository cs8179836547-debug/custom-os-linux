# Xeno OS 1.5.0-beta.1 — Hardware Compatibility Guide

> Only hardware actually probed or booted is listed as **Verified**. Untested devices are explicitly marked **Untested / Deferred**.

## 1. Verified Environments
| Environment | CPU / Arch | GPU / Driver | Storage | USB / Input | Result |
| --- | --- | --- | --- | --- | :---: |
| **QEMU UEFI OVMF (`virtio-gpu-pci`)** | `AuthenticAMD` (2 KVM cores, `svm`) | `virtio-pci` (`OK`) | `ata_piix` (`sr0`/`sr1`), `virtio-pci` (`2 GiB` GPT `vda`) | `xhci_hcd`, `usb-kbd`, `usb-tablet` | **Verified** (`0` missing drivers) |
| **Host Read-Only Probe (Phase 12)** | `AMD Ryzen 5 220` (12 logical cores) | `amdgpu` (`OK`) | `nvme` (`488386 MiB`) | `xhci_hcd`×4, `LID0`, `asus::kbd_backlight` | **Read-only probed** (`0` missing drivers) |

## 2. Driver Requirements & Kernel Gaps (`7.4.0-rc7` `defconfig`)
- **Available in current kernel:** `CONFIG_EFI_STUB`, `CONFIG_RANDOMIZE_BASE`, `CONFIG_SECCOMP`, `CONFIG_STACKPROTECTOR_STRONG`, `CONFIG_SECURITY_SELINUX`, `CONFIG_BLK_DEV_INITRD`, `CONFIG_EXT4_FS`, `CONFIG_VIRTIO*`.
- **Not yet enabled in current kernel:** `CONFIG_BT` (Bluetooth), `CONFIG_DM_CRYPT` + `CONFIG_CRYPTO_XTS` (LUKS2), `CONFIG_ZRAM`, `CONFIG_MODULE_SIG`, `CONFIG_SECURITY_APPARMOR`, `CONFIG_SECURITY_LANDLOCK`, `CONFIG_SECURITY_YAMA`, `CONFIG_DRM_SIMPLEDRM`, PSI (`/proc/pressure/memory`).

## 3. Unsupported or Untested Hardware in Beta 1
- **Bare-metal laptop boot (Intel/AMD/NVIDIA):** **Untested** — QEMU UEFI does not certify physical firmware compatibility.
- **Wi-Fi association & Bluetooth pairing:** **Unsupported in static initramfs** (`NetworkManager`, `BlueZ`, `wpa_supplicant` not bundled; `CONFIG_BT` unset).
- **Audio input/output:** **Unsupported in static initramfs** (`PipeWire` absent; no virtual audio device in automated QEMU).
- **External monitors / multi-display hotplug / touchscreens / touchpad gestures:** **Untested**.
- **Battery drain & live ACPI S3 suspend/resume:** **Untested** (`SLEEP_STATES=freeze mem disk` exposed in guest).

## 4. Troubleshooting
- **Black screen or no `/dev/dri/card0`:** `xeno-desktop` waits briefly for DRM/KMS and cleanly falls back to the serial/text shell without crashing boot.
- **Slow display or missing GPU metrics:** `virtio-gpu` software rendering does not expose `gpu_busy_percent`, `cpufreq`, or thermal zones; Xeno OS displays `Not exposed by driver` rather than fake numbers.
- **USB keyboard/mouse late detection:** `EvdevReader::rescan()` polls once per second for newly enumerated input devices.
- **Collect driver diagnostics:** Run `xeno-bugreport diagnose --out /tmp/hw-diag.txt` and inspect `[PCI Drivers]`.
