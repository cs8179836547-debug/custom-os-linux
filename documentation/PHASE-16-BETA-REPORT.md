# Xeno OS — Phase 16: Beta Release & Developer Documentation Report

**Date:** 2026-12-21  
**Version:** `1.5.0-beta.1` (**BETA — NOT STABLE**)  
**Build ID:** `xeno-beta-20261221-15`  
**Kernel:** Official Linux `7.4.0-rc7` (`x86_64`, `CONFIG_RUST=y`, preserved untouched)  
**Reproducible Timestamp:** `SOURCE_DATE_EPOCH=1766304000`  
**Primary Release ISO:** [`releases/beta/v1.5.0-beta.1/xeno-os-1.5.0-beta.1-x86_64.iso`](../releases/beta/v1.5.0-beta.1/xeno-os-1.5.0-beta.1-x86_64.iso) (`36.0 MiB`, `18451` sectors)  
**ISO SHA-256:** `dc509d270ab9e67cbbcf04a41f29fecea6ce6c907e499fb0d785baa6466e96a7`  
**Backup ISO:** [`releases/backups/xeno-os-1.5.0-beta.1-x86_64.iso`](../releases/backups/xeno-os-1.5.0-beta.1-x86_64.iso) (byte-for-byte verified)  
**Validation Suite:** [`tests/xeno_phase16_beta_tests.sh`](../tests/xeno_phase16_beta_tests.sh) — **`TOTALS: PASS=26 FAIL=0 BLOCKED=0 SKIPPED=1 PARTIAL=0`**  
**Workspace Unit Tests:** `cargo test --workspace` — **`57/57 PASS`** across all **12 crates**

---

## 1. Beta Release Artifacts & Channel Separation

- **Beta Channel (`releases/beta/v1.5.0-beta.1/`):**
  - `xeno-os-1.5.0-beta.1-x86_64.iso` (`36.0 MiB`)
  - [`SHA256SUMS`](../releases/beta/v1.5.0-beta.1/SHA256SUMS) — all 4 files passed `sha256sum -c`
  - [`BUILD-MANIFEST.json`](../releases/beta/v1.5.0-beta.1/BUILD-MANIFEST.json) — exact toolchain, kernel, git base (`e23a15e`), `SOURCE_DATE_EPOCH`, crate list, and checksums
  - [`RELEASE-NOTES.md`](../releases/beta/v1.5.0-beta.1/RELEASE-NOTES.md)
  - [`KNOWN-ISSUES.md`](../releases/beta/v1.5.0-beta.1/KNOWN-ISSUES.md)
- **Stable Channel (`releases/stable/`):** Strictly empty placeholder ([`README.md`](../releases/stable/README.md)) until all Beta exit criteria pass.
- **Secret-Leak Audit:** Passed automatically during build (`SECRET_AUDIT=PASS` — zero `.pem`/`.key`/`id_rsa`/`.env` files, zero private key headers, empty `etc/xeno/shadow.db`).

---

## 2. Bug Reporter & Privacy-Safe Diagnostics (`tools/xeno-bugreport`)

- Added 12th workspace crate **`xeno-bugreport`** (`/usr/bin/xeno-bugreport`, `static-pie`, **zero `unsafe`**, **zero external dependencies**, **0 warnings**).
- Subcommands: `diagnose [--include-logs] [--out PATH]`, `create --title ... --severity Critical|High|Medium|Low ... [--with-diagnostics]`, `redact-check`, `selftest`.
- **Privacy enforcement verified both on host and inside UEFI QEMU:**
  - Never reads `/etc/shadow`, `/etc/xeno/shadow.db`, `/home`, or SSH key paths.
  - Redacts `password=`, `pass_hash=`, `token=`, `secret=`, `api_key=`, `$y$`/`$6$`/`$argon2`, and `BEGIN ... PRIVATE KEY` blocks.
  - Emits mandatory `REVIEW BEFORE SHARING` banner (`BUGREPORT_PRIVACY=PASS`).

---

## 3. Documentation Suite & Release Portal

- **User Guide:** [`documentation/BETA/USER-GUIDE.md`](BETA/USER-GUIDE.md)
- **Developer Guide:** [`documentation/BETA/DEVELOPER-GUIDE.md`](BETA/DEVELOPER-GUIDE.md)
- **Hardware Guide:** [`documentation/BETA/HARDWARE-GUIDE.md`](BETA/HARDWARE-GUIDE.md)
- **Security Guide:** [`documentation/BETA/SECURITY-GUIDE.md`](BETA/SECURITY-GUIDE.md)
- **Beta Testing Programme & Exit Criteria:** [`documentation/BETA/BETA-TESTING-PROGRAMME.md`](BETA/BETA-TESTING-PROGRAMME.md)
- **Bug Report Template:** [`documentation/BETA/BUG-REPORT-TEMPLATE.md`](BETA/BUG-REPORT-TEMPLATE.md)
- **Offline Release & Docs Portal:** [`documentation/website/index.html`](website/index.html)

---

## 4. Verification Summary (Exact Release ISO in Hardened UEFI OVMF)

- **Boot & Version:** `VERSION_ID="1.5.0-beta.1"`, `KERNEL_RELEASE=7.4.0-rc7`, `BETA_BOOT_UPTIME_SECS=0.59`, `DMESG_PANICS=0`, `[ 8.531522] reboot: Power down`.
- **Services & Recovery:** `SYSBUSD_SELFTEST=PASS` (`12/12`), `sysbus connected=true services=12/12`, `BETA_SVC_RECOVERY=PASS` (`SIGKILL` auto-restart), `RECOVERY_RESTORE=PASS`.
- **Security & Integrity:** `FIM_CLEAN=PASS (7/7)`, `MEDIA_VERIFY=PASS`, `nvme0n1` blocked, `SECRET_AUDIT=PASS`, `SHA256SUMS: OK`, backup byte-for-byte match.
- **Packages & Installer:** `PKG_ROUNDTRIP=PASS` (`xeno-calc` install/remove), `INSTALLER_SELFTEST=PASS`, disposable `2 GiB` GPT `vda` (`vda1,vda2`) detected.
- **Desktop & Performance:** `BENCH_HOME_MS_PER_FRAME=0.88 (1132.5 FPS)`, `BENCH_WINDOW_MS_PER_FRAME=5.22 (191.4 FPS)`, `DESKTOP_AUTOTEST_EXIT=0`, `GUI_EXIT=0`.
- **Live UEFI Screenshot:** [`screenshots/xeno_phase16_beta_desktop.png`](screenshots/xeno_phase16_beta_desktop.png)
- **Skipped honestly:** Bare-metal laptop boot/install, Wi-Fi/Bluetooth/Audio, live ACPI S3 suspend/resume, and multi-hour soak tests require physical tester hardware.

---

## 5. Beta Exit Criteria Verdict

**Keep in `releases/beta/`.** Do **not** promote to `releases/stable/` until bare-metal install/boot/recovery, Wi-Fi/BT/Audio, full `Hyper Light` surface tokens on secondary apps, dynamic text-scaling atlas resampling, and multi-hour stability testing are completed.
