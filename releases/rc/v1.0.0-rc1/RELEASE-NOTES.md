# Xeno OS 1.0.0-rc1 — Release Candidate Notes

> **Release Gate Status:** **RC1 — NOT YET PROMOTED TO `releases/stable/`.** See [`../../../documentation/RELEASE-GATE-1.0.md`](../../../documentation/RELEASE-GATE-1.0.md) for the transparent GO/NO-GO checklist (bare-metal install, Wi-Fi/BT/Audio, kernel `DM_CRYPT`/`MODULE_SIG`/`BT`, multi-hour soak, and offline GPG signing remain pending).

- **Version:** `1.0.0-rc1`
- **Build ID:** `xeno-1.0-rc1-20261221`
- **Release Date:** `2026-12-21`
- **Kernel:** Linux `7.4.0-rc7` (`x86_64`, `CONFIG_RUST=y`)
- **ISO:** `xeno-os-1.0.0-rc1-x86_64.iso` (`36.0 MiB`, SHA-256 `2aec232ba20ddb4be027f3fca9d3912417d1e6bf8ab6e33ca0f8663203f3c595`)
- **Reproducible Initramfs SHA-256:** `c57131e5bcf83b780c33aa5b8ce97d2e2b24c1b93d27031b9a74fc681754e7a9` (`REPRODUCIBLE=PASS`)
- **Source Commit Base:** `e23a15e` (Phases 7–17 local workspace)

## Highlights in `1.0.0-rc1`
- Full theme-token parity across **every** desktop shell view and app (`appcenter.rs`, `perf_ui.rs`, `security_ui.rs`, `installer_ui.rs`, `hw_compat_ui.rs`, `apps.rs`, `phase7_ui.rs`, `wm.rs`) in **Hyper Charcoal**, **Hyper Light**, and **High Contrast**.
- Unified `乂` emblem, `XENO OS 1.0` status branding, widened `About & Updates` CPU readout (`52` chars).
- **Zero compiler warnings** across the entire 12-crate Cargo workspace (`0` external crates.io dependencies).
- Bundled `LICENSE` and `THIRD-PARTY-LICENSES.md` inside `/usr/share/doc/xeno/`.
- Verified package tamper rejection (`PKG_TAMPER_REJECT=PASS`), update/rollback, crash auto-recovery, host-disk safety guard, and `xeno-bugreport` secret redaction.

## Exact Build Toolchain
- `rustc`: `rustc 1.100.1 (20ddd0171 2026-11-25)` | `cargo`: `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- `clang`: `Ubuntu clang version 21.1.8 (6ubuntu1)` | `ld.lld`: `Ubuntu LLD 21.1.8 (compatible with GNU linkers)`
- `make`: `GNU Make 4.4.1` | `bindgen`: `bindgen 0.73.2`
- `grub-mkrescue`: `grub-mkrescue (GRUB) 2.14-2ubuntu2.1` | `xorriso`: `xorriso 1.5.6 : RockRidge filesystem manipulator, libburnia project.` | `busybox`: `BusyBox v1.37.0 (Ubuntu 1:1.37.0-7ubuntu1) multi-call binary.`
