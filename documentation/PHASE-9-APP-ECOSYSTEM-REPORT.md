# Xeno OS — Phase 9: Application Ecosystem & Package Management

**Date:** 2026-12-21  
**Project:** Xeno OS (`0.9-phase9`)  
**Kernel:** Official Linux `7.4.0-rc7` (`x86_64`, `CONFIG_RUST=y`, preserved untouched)  
**ISO Output:** [`xeno-os-phase9.iso`](../xeno-os-phase9.iso) (`35M`, `17814` sectors, BIOS + UEFI hybrid ISO 9660)  
**Workspace:** **10 Rust crates** (`static-pie` release profile)

---

## 1. Architecture & Components

- **New Package Manager Crate ([`userspace/xeno-pkg/`](../userspace/xeno-pkg/))** — Pure safe Rust (zero `unsafe`, zero external crate deps), exposing both a library and `/usr/bin/xeno-pkg` CLI (`1.4M`, `static-pie`).
  - **Backend Detection (`backends.rs`):** Detects real host/VM tooling without modifying host package databases (`dpkg` + `dpkg-query`, `apt-get`, `flatpak`, `gpg`, `sha256sum`, `bwrap`, `unshare`, `/dev/fuse`). Also validates AppImage Type-2 headers (`\x7fELF` + `AI\x02`).
    - On Ubuntu host: `xpkg=ready deb=true flatpak=false appimage_fuse=true gpg=true sha256=true bwrap=true` (`HOST_DPKG_PACKAGES=1621`).
    - Inside Xeno OS static-pie initramfs: `xpkg=ready deb=false flatpak=false appimage_fuse=false gpg=false sha256=true bwrap=false`.
  - **Security Verification (`verify.rs`):** Invokes standard system `sha256sum` (no custom cryptography) against `/etc/xeno/trusted-repo.sha256`, enforces `ALLOWED_SOURCES` (`repo.xeno-os.local`, `local-bundle`), runs `gpg --verify` when `gpg` and detached `.asc` signatures exist, and **blocks untrusted `install_script` entries**.
  - **Transactional Store (`store.rs`):** Recursive dependency resolution (detecting missing deps and cycles), reverse-dependency removal guard, `.txn-in-progress` journal recovery, atomic staging → commit, snapshot preservation for **rollback**, `.desktop` launcher integration & uninstall cleanup, default apps (`defaults.conf`), per-app permissions (`permissions.conf`), autostart (`autostart.conf`), storage reporting, and bubblewrap (`bwrap`) sandbox launch builder.
- **11-Service System Bus (`xeno-ipc` + `xeno-sysbusd`):**
  - Added `"packages"` namespace (`status`, `updates`, `install`, `update`, `remove`, `rollback`).
  - PolicyKit-equivalent `SO_PEERCRED` check blocks unprivileged `packages.install`, `packages.update`, `packages.remove`, and `packages.rollback`.
  - Verified non-root daemon execution (`xenosvc`, `UID 1000`, `11/11` services).
- **XENO App Center ([`userspace/xeno-desktop/src/appcenter.rs`](../userspace/xeno-desktop/src/appcenter.rs)):**
  - Minimal `HyperCharcoal` frosted-glass UI accessible via dock slot `9` or hotkey `A` (no neon colours).
  - Tabs: **Discover** | **Installed** | **Updates (`1`)** | **History**.
  - Category chips (`All`, `Productivity`, `Utilities`, `Development`, `Network`, `System`), app details with minimalist wireframe UI preview card, SHA-256 verification badge, dependencies, permissions, and working **`Install` / `Update` / `Uninstall` / `Rollback`** buttons wired directly to `PackageStore`.
  - Updated bottom-left status pill label to **`XENO OS 9`**.
- **Developer Support (SDK):**
  - [`documentation/SDK/XENO-APP-SDK.md`](SDK/XENO-APP-SDK.md)
  - Standalone starter template: [`tools/xeno-app-template/`](../tools/xeno-app-template/) (verified `cargo test` passes standalone).
- **Boot Splash (Carried Forward):** Features the animated **`乂`** two-half connecting boot splash (`1.95s` ease-in-out glide + `0.50s` settle + `0.55s` crossfade).

---

## 2. Verified Local Repository (Real SHA-256 Checksums)

Generated at build time in [`scripts/build_xeno_phase9.py`](../scripts/build_xeno_phase9.py) with Python `hashlib.sha256` into `/etc/xeno/repo/` and `/etc/xeno/trusted-repo.sha256`:

- Pre-installed: `xeno-core-libs 1.0.0`, `xeno-notes 1.0.0` (with real `1.1.0` update staged in repo).
- Available in repo: `xeno-calc 1.0.0`, `xeno-editor 1.2.0`, `xeno-archive 1.0.1`, `xeno-netdiag 1.0.0`, `xeno-tasks 1.0.0`, `xeno-sdk-demo 1.0.0`.

---

## 3. Test Results

- **Workspace unit tests (`cargo test --workspace`):** **`45/45 PASS`** across 10 crates (`xeno-pkg`: 4/4 covering install/update/rollback/remove, reverse-dep block, tampered SHA-256 rejection, untrusted source rejection, untrusted script blocking, missing dep, cycle detection, interrupted txn recovery, AppImage header check).
- **SDK starter template (`tools/xeno-app-template`):** `cargo test` **`1/1 PASS`**.
- **Automated suite ([`tests/xeno_phase9_tests.sh`](../tests/xeno_phase9_tests.sh), hardened UEFI OVMF):** **`TOTALS: PASS=19 FAIL=0 BLOCKED=0 SKIPPED=1 PARTIAL=0`**.
  - `SYSBUSD_POLICY_DENY_PKG_INSTALL=PASS`
  - `SYSBUSD_SELFTEST=PASS (11/11 services)`
  - `PKG_VERIFY_CALC=PASS`, `PKG_INSTALL_CALC=PASS`, `DESKTOP_INTEGRATION=PASS`
  - `PKG_UPDATE_NOTES=PASS` (`1.0.0 -> 1.1.0`), `PKG_ROLLBACK_NOTES=PASS` (`1.1.0 -> 1.0.0`)
  - `PKG_REMOVE_CALC=PASS`, `UNINSTALL_CLEANUP=PASS`, `RDEP_BLOCK=PASS`
  - `[xeno-desktop] sysbus connected=true services=11/11`, `GUI_EXIT=0`, `DMESG_PANICS=0`.

### Bugs Caught & Fixed During Verification
1. `tools/xeno-app-template/Cargo.toml` failed standalone Cargo resolution until adding an empty `[workspace]` table.
2. BusyBox ships a minimal `/bin/dpkg` symlink, causing `deb_supported()` to show `deb=true` inside the minimal initramfs; tightened check to require both `dpkg` and `dpkg-query` so VM accurately reports `deb=false`.
3. Updated `bootloader/xeno-phase9/boot/grub/grub.cfg` to pass `custom_test=/etc/tests/xeno_phase9_suite.sh` (matching `custom-init`).
4. Updated `configs/xeno/services/xeno-sysbusd.conf` description to `11 Desktop Services`.

### Live UEFI Screenshots (`1280×800`)
- App Center: [`screenshots/xeno_phase9_appcenter.png`](screenshots/xeno_phase9_appcenter.png)
- App Center + Quick Settings (`Bus 11/11`): [`screenshots/xeno_phase9_quick_bus11.png`](screenshots/xeno_phase9_quick_bus11.png)

---

## 4. Known Limitations & Safety

- Flatpak is not installed on the host or initramfs (`flatpak=false`).
- Inside the minimal `static-pie` initramfs, `.deb` (`apt`/`dpkg-query`), `gpg`, and `bwrap` are absent; full `.deb` and bubblewrap sandboxing require a dynamic rootfs build. Remote HTTPS signed repositories are not exercised offline in QEMU (`-nic none`).
- Host Ubuntu files, bootloader, kernel `bzImage`, and all prior ISOs (`custom-linux-os.iso`, `xeno-os-phase3.iso`–`xeno-os-phase8.iso`) remain untouched.
