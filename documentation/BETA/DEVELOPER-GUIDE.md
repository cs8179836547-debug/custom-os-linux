# Xeno OS 1.5.0-beta.1 — Developer Guide

## 1. Layered Architecture
1. **Linux Kernel (`7.4.0-rc7`, `x86_64`, `CONFIG_RUST=y`)** — LLVM/Clang compiled official stable kernel.
2. **Hardware Drivers** — in-tree Linux drivers (`virtio-pci`, `ata_piix`, `xhci_hcd`, `amdgpu`, `nvme`, `rtw89_8852be`, etc.).
3. **Hardware Abstraction Layer (`userspace/xeno-hal`)** — typed `Capability<T>` probes (`compute`, `power`, `display`, `audio`, `wireless`, `input`, `usb`, `sensors`, `perf`, `compat`).
4. **System Services (`system-services/xeno-svcd`)** — supervises `xeno-logd`, `xeno-monitord`, `xeno-secmon`, and `xeno-sysbusd` (`user=xenosvc`, `UID 1000`, `restart=always`).
5. **IPC Bus (`userspace/xeno-ipc` + `system-services/xeno-sysbusd`)** — `/run/xeno/sysbus.sock` (`0660`), `SO_PEERCRED` least-privilege gating, 12 desktop services.
6. **Display & Compositor (`userspace/xeno-desktop`)** — pure-Rust DRM/KMS dumb buffers, `evdev` input with hotplug `rescan()`, 1/4-res frosted-glass compositor, animated `乂` boot splash.
7. **Core Utilities & Installer** — `xeno-core`, `custom-init` (PID 1), `xenoctl` (11 multicall symlinks), `xeno-sec`, `xeno-pkg`, `xeno-installer`, `xeno-bugreport`.

## 2. Source Code Structure (12-Crate Cargo Workspace)
```text
Custom-Linux-OS/
├── bootloader/xeno-beta/         # Beta GRUB2 configuration
├── configs/xeno/                 # Policies, services, .desktop, assets, repo schemas
├── documentation/BETA/           # User, Developer, Hardware, Security & Testing guides
├── documentation/website/        # Offline static release & docs portal
├── kernel/linux-kernel/          # Official Linux 7.4.0-rc7 (untouched)
├── releases/beta/v1.5.0-beta.1/  # Versioned Beta ISO, SHA256SUMS, manifest, notes
├── releases/backups/             # Verified backup copy of release ISO
├── releases/stable/              # Reserved (empty until Beta exit criteria pass)
├── scripts/                      # Build scripts (build_xeno_phase16_beta.py, etc.)
├── security/xeno-sec/            # Auth (yescrypt), sandbox, FIM, privacy, secmon
├── system-services/              # xeno-svcd, xeno-sysbusd
├── tests/                        # Automated QEMU/host test suites
├── tools/                        # xeno-bugreport, xeno-app-template
└── userspace/                    # custom-init, xeno-core, xeno-hal, xeno-ipc, xeno-pkg,
                                  # xeno-installer, xenoctl, xeno-desktop
```

## 3. Exact Build Environment
Recorded in `releases/beta/v1.5.0-beta.1/BUILD-MANIFEST.json`:
- `rustc 1.100.1 (2026-11-25)` / `cargo 1.100.1 (2026-11-05)`
- `Ubuntu clang / LLD 21.1.8`
- `GNU Make 4.4.1`, `bindgen 0.73.2`
- `grub-mkrescue (GRUB) 2.14-2ubuntu2.1`, `xorriso 1.5.6`
- `BusyBox v1.37.0`
- `Linux kernel 7.4.0-rc7` (`x86_64`, `CONFIG_RUST=y`)

## 4. Reproducible Build Instructions
Always invoke `cargo` **from inside** `Custom-Linux-OS/` so `.cargo/config.toml` applies `-C target-feature=+crt-static` (`static-pie`):
```bash
source "$HOME/.cargo/env"
cd /home/chandu/os/Custom-Linux-OS
cargo test --workspace
cargo build --release --workspace
SOURCE_DATE_EPOCH=1766304000 python3 scripts/build_xeno_phase16_beta.py
```
Verify release checksums:
```bash
cd releases/beta/v1.5.0-beta.1 && sha256sum -c SHA256SUMS
```

## 5. Key Internal APIs
- **`xeno-hal`**: `HardwareSnapshot::probe_all()`, `perf::probe_perf()`, `compat::probe_compat()` — read-only sysfs probes with explicit `Capability::{Available, Unavailable, PermissionDenied}`.
- **`xeno-ipc`**: newline-delimited validated requests over Unix domain socket `/run/xeno/sysbus.sock`, gated by `SO_PEERCRED` peer UID for privileged mutations.
- **`xeno-pkg`**: `verify`, `install`, `update`, `rollback`, `remove`, `storage`, `backends`, `selftest`.
- **`xeno-installer`**: `disks`, `plan`, `install-staged`, `verify-media`, `recovery {diagnostics, check-boot, repair-plan, restore-config --confirm}`.
- **`xeno-bugreport`**: `diagnose [--include-logs]`, `create`, `redact-check`, `selftest`.
- **App SDK**: see [`../SDK/XENO-APP-SDK.md`](../SDK/XENO-APP-SDK.md) and standalone template [`../../tools/xeno-app-template/`](../../tools/xeno-app-template/).

## 6. Running Automated Tests
```bash
bash tests/xeno_phase16_beta_tests.sh
```
Tests run strictly inside hardened UEFI OVMF QEMU (`-sandbox on,...`, `-nic none`, disposable virtual disks) and never modify the host OS, bootloader, or disks.
