# Xeno OS 1.0 — Official Stable Release Gate (GO / NO-GO)

**Date:** 2026-12-21  
**Evaluated Build:** `1.0.0-rc1` (`releases/rc/v1.0.0-rc1/xeno-os-1.0.0-rc1-x86_64.iso`)  
**Decision:** **NO-GO for `releases/stable/` (HOLD at `1.0.0-rc1`)**

Per the project's strict rule (*"Never claim a feature works without testing; publish only verified release artifacts"*), `releases/stable/` remains intentionally **empty** until every mandatory gate below turns `PASS`.

## Release Gate Checklist

| # | Gate Requirement | Status | Evidence / Blocker |
| --- | --- | :---: | --- |
| 1 | Clean 12-crate workspace build & tests (`0` warnings) | **PASS** | `cargo check --workspace` (`0` warnings), `57/57` unit tests, zero external crates.io deps |
| 2 | License, attribution & secret-leak audit | **PASS** | `LICENSE`, `THIRD-PARTY-LICENSES.md`, `SECRET_AUDIT=PASS` |
| 3 | Reproducible initramfs (`SOURCE_DATE_EPOCH`) | **PASS** | Dual-pack SHA-256 identity checked during Phase 17 build |
| 4 | UEFI OVMF boot, `乂` splash, desktop & clean shutdown | **PASS** | `KERNEL_RELEASE=7.4.0-rc7`, `DMESG_PANICS=0`, clean `reboot: Power down` |
| 5 | Full Light / Dark / High-Contrast theme parity | **PASS** | All shell chrome & secondary apps converted to `Theme` tokens |
| 6 | Service supervision & crash auto-recovery | **PASS** | `12/12` IPC services, `SIGKILL` `xeno-sysbusd` auto-restarted cleanly |
| 7 | Package verification, tamper rejection, update & rollback | **PASS** | `xeno-pkg` rejects tampered payloads, installs/updates/rolls back/removes cleanly |
| 8 | Security controls (auth lockout, FIM, privacy, sandbox) | **PASS** | `yescrypt ($y$)` lockout/reset, FIM `7/7`, privacy policy, `UID 1001` sandbox |
| 9 | Bug reporter privacy redaction | **PASS** | `xeno-bugreport` strips passwords, hashes, tokens, private keys |
| 10 | Installer safety guard & disposable `2 GiB` GPT `ext4` | **PASS** | `nvme0n1` hard-blocked, `mkfs.ext4` + `fsck.ext4 -n` clean, Recovery confirmed |
| 11 | Bare-metal install, dual-boot & first-boot on physical SSD/NVMe | **PENDING** | Only QEMU disposable virtual disk & staged tmpfs tested |
| 12 | Real Wi-Fi, Bluetooth & Audio (`NM`, `BlueZ`, `PipeWire`, `CONFIG_BT`) | **PENDING** | Absent/unset in static initramfs & kernel `7.4.0-rc7` `defconfig` |
| 13 | Kernel hardening & LUKS2 (`DM_CRYPT`, `MODULE_SIG`, `ZRAM`, `LANDLOCK`, `YAMA`) | **PENDING** | Unset in current `defconfig` kernel build |
| 14 | External display hotplug, battery drain, ACPI S3 & multi-hour soak | **PENDING** | Requires physical laptop tester hardware |
| 15 | Protected GPG/HSM release signing key | **PENDING** | No production private key stored in repo (SHA-256 checksums published instead) |

## Signing Procedure (Once a Protected Offline GPG Key Is Available)
```bash
cd releases/rc/v1.0.0-rc1
gpg --local-user <RELEASE_KEY_FINGERPRINT> --armor --detach-sign SHA256SUMS
gpg --verify SHA256SUMS.asc SHA256SUMS
```
Never store private signing keys inside the Git repository or build scripts.
