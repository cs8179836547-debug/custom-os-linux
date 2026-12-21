# Xeno OS — Phase 13: Operating System Installer & Recovery System

**Date:** 2026-12-21  
**Project:** Xeno OS (`1.3-phase13`)  
**Kernel:** Official Linux `7.4.0-rc7` (`x86_64`, `CONFIG_RUST=y`, preserved untouched)  
**ISO Output:** [`xeno-os-phase13.iso`](../xeno-os-phase13.iso) (`36M`, `18168` sectors, BIOS + UEFI hybrid ISO 9660)  
**Workspace:** **11 Rust crates** (`static-pie` release profile)

---

## 1. Architecture & Components

- **New Crate ([`userspace/xeno-installer/`](../userspace/xeno-installer/))** — Pure safe Rust (zero `unsafe`, zero external deps), exposing library + `/usr/bin/xeno-installer` (`1.3M`, `static-pie`).
  - **Disk Scanner (`disks.rs`):** Scans `/sys/block/*` (NVMe, SATA, VirtIO, Optical, USB), lists partitions, reads size/model/removable flags, and **blocks any disk hosting `/`, `/etc`, `/usr`, `/var`, `/boot`, `/boot/efi`, or `/home*`**.
  - **Partition Planner (`plan.rs`):** Builds & validates automatic GPT plans (`512 MiB` ESP `EF00` `vfat` + optional `swap` + optional `/home` + `ext4` root `8300`). Enforces minimum disk size (`1024 MiB`), refuses optical media and mounted host disks, refuses `btrfs` if `mkfs.btrfs` is absent, refuses `LUKS2` if `cryptsetup` is absent, and requires exact wipe token `ERASE-<disk>`.
  - **Staged Installation Engine (`engine.rs`):** Validates `x86_64`/UEFI/RAM/media SHA-256 (`/etc/xeno/media.sha256`), performs read-only existing OS EFI detection, refuses `/` target and plaintext passwords, writes `os-release`, `hostname`, `locale.conf`, `fstab`, `passwd`/`group`, mode `0600` `shadow.db` (`yescrypt`), GRUB config preserving a **Recovery Mode** entry, config backup, state journal, and `/var/log/xeno/installer.log`.
  - **Recovery Engine (`recovery.rs`):** Boot artifact probe, media SHA-256 check, safe 5-step repair plan, and confirmation-gated `restore-config --confirm`.
- **Graphical Installer & Recovery UI ([`userspace/xeno-desktop/src/installer_ui.rs`](../userspace/xeno-desktop/src/installer_ui.rs)):**
  - Minimal `HyperCharcoal` frosted-glass wizard (**hotkey `I`** for **11-screen Installer**, **hotkey `R`** for **XENO Recovery**), `.desktop` entry at [`configs/xeno/applications/xeno-installer.desktop`](../configs/xeno/applications/xeno-installer.desktop).
  - Updated bottom-left pill to **`XENO OS 13`**.
- **Bootable Media & Integrity Manifest:**
  - [`bootloader/xeno-phase13/boot/grub/grub.cfg`](../bootloader/xeno-phase13/boot/grub/grub.cfg) adds a dedicated **`XENO Recovery Environment`** entry.
  - Build script [`scripts/build_xeno_phase13.py`](../scripts/build_xeno_phase13.py) embeds real SHA-256 checksums for `/init`, `xeno-desktop`, `xeno-installer`, `xeno-sysbusd`, `xeno-pkg`, and `xeno-sec` inside `/etc/xeno/media.sha256`.

---

## 2. Safety Bug Caught & Fixed During Testing

During the first test run, `xeno-installer plan nvme0n1` did **not** block the host disk inside the bind-mounted sandbox because `/` was `tmpfs` while `/etc`, `/usr`, `/var`, and `/home/...` were mounted from `/dev/nvme0n1p2`.  
**Fix:** Updated `protected_mount_sources()` in `userspace/xeno-installer/src/disks.rs` to protect **any** disk backing `/`, `/etc`, `/usr`, `/var`, `/boot`, `/boot/efi`, or `/home*`. Re-verified: `nvme0n1` is now hard-blocked!

---

## 3. Verification Results (Disposable Virtual Disk Only)

- **Workspace unit tests (`cargo test --workspace`):** **`51/51 PASS`** across 11 crates (`xeno-installer`: `2/2`).
- **[`tests/xeno_phase13_tests.sh`](../tests/xeno_phase13_tests.sh) (hardened UEFI OVMF + disposable `2 GiB` GPT disk `/tmp/xeno_p13_gpt.img`):** **`TOTALS: PASS=17 FAIL=0 BLOCKED=0 SKIPPED=1 PARTIAL=0`**.
  - Host safety guard blocked `nvme0n1` (`PASS`).
  - Disposable `128 MiB` `ext4` image formatted via `mkfs.ext4 -d` and passed **`fsck.ext4 -n`** (`PASS`).
  - Disposable `2 GiB` GPT disk (`ESP EF00` + `Root 8300`) detected inside VM as `vda [VirtIO] 2048 MiB parts=vda1,vda2` (`PASS`).
  - `MEDIA_VERIFY=PASS`, `INSTALL_STAGED=PASS`, `STAGED_GRUB=PASS`, `STAGED_LOG=PASS`, `STAGED_SHADOW=PASS`.
  - `RECOVERY_CONFIRM_GUARD=PASS`, `RECOVERY_RESTORE=PASS`.
  - `sysbus connected=true services=12/12`, `GUI_EXIT=0`, `DMESG_PANICS=0`.
- **Skipped (honestly documented):** Full bare-metal install/reboot, dual-boot NVRAM mutation, `btrfs` (`mkfs.btrfs` absent), and `LUKS2` (`cryptsetup` absent).

### Live UEFI Screenshots (`1280×800`)
- XENO Installer (Step 1/11): [`screenshots/xeno_phase13_installer.png`](screenshots/xeno_phase13_installer.png)
- XENO Recovery + Quick Settings (`Bus 12/12`): [`screenshots/xeno_phase13_recovery_bus12.png`](screenshots/xeno_phase13_recovery_bus12.png)

---

## 4. Safety Note
Zero real disks, host partitions, UEFI NVRAM entries, or prior ISOs (`custom-linux-os.iso`, `xeno-os-phase3.iso`–`xeno-os-phase12.iso`) were modified. All disposable test images were created and cleaned up inside `/tmp/`.
