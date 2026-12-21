# Xeno OS 1.5.0-beta.1 — Beta Testing Programme & Exit Criteria

## 1. Ten Beta Test Categories
| # | Category | Automated QEMU Status | Tester Hardware Needed |
| --- | --- | :---: | --- |
| 1 | Installation & GPT/ext4 | Staged + disposable `2 GiB` GPT (`PASS`) | Dedicated test laptop SSD/NVMe |
| 2 | Boot Performance | `0.59s` to 4 daemons (`PASS`) | Bare-metal UEFI cold boot |
| 3 | Desktop Experience | 13-cat Settings, 6 themes, 1366×768–4K (`PASS`) | External monitors, HiDPI scaling |
| 4 | Hardware Compatibility | QEMU `virtio-pci` (`0` missing) | Intel/AMD/NVIDIA laptops |
| 5 | Network Connectivity | `-nic none` (`SKIPPED`) | Ethernet & Wi-Fi (post-NM integration) |
| 6 | Audio & Bluetooth | Absent (`SKIPPED`) | Speakers, headset, BT (`CONFIG_BT`) |
| 7 | Application Installation | `xeno-pkg` verify/install/update/rollback (`PASS`) | Real `.deb` / Flatpak host builds |
| 8 | Security & Privacy | Auth lockout, FIM `7/7`, sandbox, redaction (`PASS`) | External audit + LUKS2 kernel |
| 9 | Battery & Power | `AC / No battery`, `SLEEP_STATES` logged (`SKIPPED`) | Laptop battery drain & S3 resume |
| 10 | System Stability | `SIGKILL` recovery (`PASS`), `0` panics | Multi-hour desktop soak test |

## 2. Severity Levels
- **Critical (P0):** Boot failure, kernel panic, data loss, host-disk safety bypass, or credential leak.
- **High (P1):** Major app/service crash without recovery, broken installer/recovery path, unusable UI.
- **Medium (P2):** Theme/layout defect, missing non-critical capability fallback, degraded frame pacing.
- **Low (P3):** Cosmetic polish, text truncation, documentation typo.

## 3. Feedback & Fix Loop
1. Tester generates a redacted report using `xeno-bugreport create --with-diagnostics --out bug.md` (or [`BUG-REPORT-TEMPLATE.md`](BUG-REPORT-TEMPLATE.md)).
2. Maintainer reviews and reproduces inside isolated QEMU using disposable disks.
3. Prioritize P0/P1 → patch → run `cargo test --workspace` + `tests/xeno_phase16_beta_tests.sh`.
4. Publish incremented beta (`v1.5.0-beta.2`, etc.) with updated `SHA256SUMS` and `KNOWN-ISSUES.md`.

## 4. Beta Exit Criteria (Gate Before Stable `v1.5.0`)
- [x] Bootable Beta ISO built with `SHA256SUMS`, `BUILD-MANIFEST.json`, and backup copy
- [x] Zero kernel panics/oopses and clean `SIGKILL` service auto-recovery verified in UEFI QEMU
- [x] Host-disk safety guard, media integrity, and recovery confirmation guard verified
- [x] User, Developer, Hardware, Security guides and `xeno-bugreport` completed
- [ ] Bare-metal laptop installation, boot, and recovery tested on dedicated target disk
- [ ] Wi-Fi (`NetworkManager`), Bluetooth (`BlueZ` + `CONFIG_BT`), and Audio (`PipeWire`) validated on real hardware
- [ ] Full `Hyper Light` surface palette applied to `appcenter.rs`, `perf_ui.rs`, `security_ui.rs`, `installer_ui.rs`
- [ ] Dynamic font resampling wired for `115%`/`130%` text scaling
- [ ] Multi-hour soak test, ACPI S3 suspend/resume, and external monitor hotplug completed

**Current Release Decision:** Remain in **BETA (`v1.5.0-beta.1`)**. Do **not** promote to `releases/stable/`.
