# Xeno OS 1.5.0-beta.1 — Beta Release Notes

> **Status:** **BETA — NOT STABLE.** Intended strictly for controlled evaluation inside QEMU or on dedicated disposable hardware.

- **Version:** `1.5.0-beta.1`
- **Build ID:** `xeno-beta-20261221-15`
- **Release Date:** `2026-12-21`
- **Kernel:** Linux `7.4.0-rc7` (`x86_64`, `CONFIG_RUST=y`)
- **ISO:** `xeno-os-1.5.0-beta.1-x86_64.iso` (`36.0 MiB`, SHA-256 `dc509d270ab9e67cbbcf04a41f29fecea6ce6c907e499fb0d785baa6466e96a7`)
- **Source Commit Base:** `e23a15e` (Phases 7–16 local workspace)
- **Reproducible Timestamp:** `SOURCE_DATE_EPOCH=1766304000`

## Highlights
- Unified `乂` brand identity across Boot Splash, Top Bar, Lock Screen, and About & Updates.
- 6 semantic themes (`Hyper Charcoal`, `Hyper Light`, `High Contrast`, `Xeno Sapphire Glass`, `Xeno Cyan Dark`, `Midnight Slate`) + persisted accessibility config (`/etc/xeno/ui.conf`).
- Complete 13-category Settings application wired to real `xeno-hal`, `xeno-pkg`, `xeno-sec`, and `/etc/` interfaces.
- 12-crate `static-pie` Rust userspace including **`xeno-bugreport`** (privacy-redacting bug reporter & diagnostic collector), `xeno-installer` (11-step UI + XENO Recovery), `xeno-pkg`, `xeno-sec`, `xeno-hal`, and `xeno-sysbusd` (12/12 services, auto-restart on crash).
- Complete Beta documentation suite under `documentation/BETA/` and offline static hub `documentation/website/index.html`.
- Automated secret-leak check verified zero private keys and empty `shadow.db`.

## Build Toolchain
- `rustc`: `rustc 1.100.1 (20ddd0171 2026-11-25)`
- `cargo`: `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- `clang`: `Ubuntu clang version 21.1.8 (6ubuntu1)`
- `ld.lld`: `Ubuntu LLD 21.1.8 (compatible with GNU linkers)`
- `make`: `GNU Make 4.4.1`
- `bindgen`: `bindgen 0.73.2`
- `grub-mkrescue`: `grub-mkrescue (GRUB) 2.14-2ubuntu2.1`
- `xorriso`: `xorriso 1.5.6 : RockRidge filesystem manipulator, libburnia project.`
- `busybox`: `BusyBox v1.37.0 (Ubuntu 1:1.37.0-7ubuntu1) multi-call binary.`

## Verification
See [`KNOWN-ISSUES.md`](KNOWN-ISSUES.md) and [`../../../documentation/PHASE-16-BETA-REPORT.md`](../../../documentation/PHASE-16-BETA-REPORT.md).
