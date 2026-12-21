# Xeno OS — Phase 17: 1.0 Release Candidate & Stable Release Gate Report

**Date:** 2026-12-21  
**Version:** `1.0.0-rc1` (**HOLD at RC1 — NOT yet promoted to `releases/stable/`**)  
**Build ID:** `xeno-1.0-rc1-20261221`  
**Kernel:** Official Linux `7.4.0-rc7` (`x86_64`, `CONFIG_RUST=y`, preserved untouched)  
**Reproducible Initramfs SHA-256:** `c57131e5bcf83b780c33aa5b8ce97d2e2b24c1b93d27031b9a74fc681754e7a9` (`INITRAMFS_REPRODUCIBLE=PASS` via dual-pack check)  
**Release Candidate ISO:** [`releases/rc/v1.0.0-rc1/xeno-os-1.0.0-rc1-x86_64.iso`](../releases/rc/v1.0.0-rc1/xeno-os-1.0.0-rc1-x86_64.iso) (`36.0 MiB`, `18452` sectors)  
**ISO SHA-256:** `2aec232ba20ddb4be027f3fca9d3912417d1e6bf8ab6e33ca0f8663203f3c595`  
**Backup ISO:** [`releases/backups/xeno-os-1.0.0-rc1-x86_64.iso`](../releases/backups/xeno-os-1.0.0-rc1-x86_64.iso) (byte-for-byte verified)  
**Validation Suite:** [`tests/xeno_phase17_rc_tests.sh`](../tests/xeno_phase17_rc_tests.sh) — **`TOTALS: PASS=29 FAIL=0 BLOCKED=0 SKIPPED=1 PARTIAL=0`**  
**Workspace Unit Tests:** `cargo test --workspace` — **`57/57 PASS`** across all **12 crates** (`0` compiler warnings)

---

## 1. Source Code, Dependency & License Audit

- **Compiler warnings:** `cargo check --workspace` completed in `0.91s` with **`0` warnings** across all **12 crates**.
- **External dependencies:** **`0` crates.io dependencies** (only Rust `std`, internal workspace crates, and static `libxcrypt` in `xeno-sec`).
- **Licensing added & bundled into `/usr/share/doc/xeno/`:** [`LICENSE`](../LICENSE) (MIT for original Xeno OS code) and [`THIRD-PARTY-LICENSES.md`](../THIRD-PARTY-LICENSES.md) (Linux GPL-2.0, GRUB 2 GPL-3.0+, BusyBox GPL-2.0, libxcrypt LGPL-2.1+, Noto Sans / DejaVu, LLVM/Clang, bindgen).
- **Secret-leak audit:** `SECRET_AUDIT=PASS` (zero private keys/certs, empty `etc/xeno/shadow.db`).
- **Stale dev directory noted:** `userspace/custom-init/target/` remains from pre-workspace Phase 4.1 (untouched here to avoid destructive deletes without user approval).

---

## 2. Final Desktop Polish (`1.0.0-rc1`)

- **Full Light/Dark/High-Contrast Parity:** Converted `appcenter.rs`, `perf_ui.rs`, `security_ui.rs`, and `installer_ui.rs` to semantic `Theme` tokens so **every** desktop view and app adapts seamlessly across **Hyper Charcoal**, **Hyper Light**, and **High Contrast**.
- **Branding & Readability:** Updated `XENO_VERSION` to `"1.0.0-rc1"`, bottom-left pill to `"XENO OS 1.0"`, and widened the `About & Updates` CPU readout (`40` → `52` chars). Unified `乂` emblem across Boot Splash, Top Bar, Lock Screen, and About & Updates.

---

## 3. Security, Update & Installer Validation

- **Security:** `FIM_CLEAN=PASS (7/7)`, `SANDBOX_UID=PASS (1001)`, `MEDIA_VERIFY=PASS`, `BUGREPORT_SELFTEST=PASS`, `REDACT_CHECK=PASS`, `SECRET_AUDIT=PASS`, `LICENSES_BUNDLED=PASS`.
- **Update & Rollback Integrity:** `PKG_ROUNDTRIP=PASS` (`xeno-calc`), `PKG_UPDATE_ROLLBACK=PASS` (`xeno-notes`), **`PKG_TAMPER_REJECT=PASS`** (corrupted `.xpkg` rejected before install!).
- **Installer & Recovery:** `nvme0n1` hard-blocked, disposable `2 GiB` GPT disk (`vda1` `EF00` + `vda2` `8300`) detected, disposable `ext4` rootfs passed `fsck.ext4 -n`, `RECOVERY_RESTORE=PASS`.
- **Release Signing:** No production private key is stored in the repository; `SHA256SUMS` covers all 5 release files (`sha256sum -c` passed). Offline GPG signing steps are documented in [`RELEASE-GATE-1.0.md`](RELEASE-GATE-1.0.md).

---

## 4. Performance Comparison Across Releases (In-VM `1280×800`, 2 KVM Cores)

| Metric | Phase 11 | Phase 14 | Phase 15 RC | Phase 16 Beta 1 | **Phase 17 `1.0.0-rc1`** |
| --- | ---: | ---: | ---: | ---: | ---: |
| **Boot Uptime (to 4 daemons)** | `0.63 s` | `0.60 s` | `0.59 s` | `0.59 s` | **`0.57 s`** |
| **Home Frame Time (`--bench`)** | `0.95 ms` | `0.85 ms` | `0.97 ms` | `0.88 ms` | **`0.92 ms` (`1086.3 FPS`)** |
| **Frosted-Glass Window (`--bench`)** | `5.34 ms` | `5.10 ms` | `5.25 ms` | `5.22 ms` | **`5.08 ms` (`197.0 FPS`)** |
| **Guest RAM Used (`Total - Avail`)** | `72.4 MiB` | `77.0 MiB` | — | — | **`76.9 MiB`** (`1936548 / 2015288 kB` free) |
| **Workspace Tests / Warnings** | `48/48` | `51/51` | `54/54` (`0`*) | `57/57` (`0`*) | **`57/57` (`0` all crates)** |
| **Kernel Panics / Crash Recovery** | `0` / — | `0` / `PASS` | `0` / `PASS` | `0` / `PASS` | **`0` / `PASS`** |

*\*`xeno-desktop` warnings only.*

---

## 5. Final Release Gate Verdict

**Decision: HOLD at `1.0.0-rc1` (NO-GO for `releases/stable/`).**  
Full checklist: [`documentation/RELEASE-GATE-1.0.md`](RELEASE-GATE-1.0.md).  
Remaining blockers before promoting to `releases/stable/`:
1. Bare-metal laptop installation, dual-boot UEFI NVRAM, and first-boot tests.
2. Real Wi-Fi (`NetworkManager`), Bluetooth (`BlueZ` + `CONFIG_BT`), and Audio (`PipeWire`).
3. Kernel hardening & encryption rebuild (`CONFIG_DM_CRYPT`, `CONFIG_CRYPTO_XTS`, `CONFIG_MODULE_SIG`, `CONFIG_ZRAM`, `CONFIG_SECURITY_LANDLOCK`, `CONFIG_SECURITY_YAMA`).
4. External display hotplug, battery drain, ACPI S3 suspend/resume, and multi-hour soak tests.
5. Detached GPG signature generated with a protected offline release key.

---

## 6. Live UEFI Screenshots (`1280×800`)

- `1.0.0-rc1` Desktop (`Hyper Charcoal`): [`xeno_phase17_rc1_desktop.png`](screenshots/xeno_phase17_rc1_desktop.png)
- App Center (`Hyper Light` parity): [`xeno_phase17_light_appcenter.png`](screenshots/xeno_phase17_light_appcenter.png)
- Security Center (`Hyper Light` parity): [`xeno_phase17_light_security.png`](screenshots/xeno_phase17_light_security.png)
- System Monitor (`Hyper Light` parity): [`xeno_phase17_light_monitor.png`](screenshots/xeno_phase17_light_monitor.png)
- Installer (`Hyper Light` parity): [`xeno_phase17_light_installer.png`](screenshots/xeno_phase17_light_installer.png)
- Lock Screen (`1.0.0-rc1`): [`xeno_phase17_rc1_lock.png`](screenshots/xeno_phase17_rc1_lock.png)
