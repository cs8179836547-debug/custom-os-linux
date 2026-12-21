# Xeno OS 1.5.0-beta.1 — Known Issues

1. **Beta / Not Stable:** Bare-metal laptop installation, multi-hour soak testing, and dual-boot UEFI NVRAM mutation have **not** yet been executed.
2. **Networking, Bluetooth & Audio in Static Initramfs:** `NetworkManager`, `BlueZ`, `PipeWire`, and `CONFIG_BT` are absent/unset; QEMU runs with `-nic none` and reports `No adapter` / `No device`.
3. **Kernel Security/Feature Gaps (`7.4.0-rc7` `defconfig`):** `CONFIG_DM_CRYPT`, `CONFIG_CRYPTO_XTS`, `CONFIG_MODULE_SIG`, `CONFIG_ZRAM`, `CONFIG_SECURITY_APPARMOR`, `CONFIG_SECURITY_LANDLOCK`, `CONFIG_SECURITY_YAMA`, `CONFIG_DRM_SIMPLEDRM`, and PSI are unset.
4. **Password Hashing:** Uses `libxcrypt` `yescrypt ($y$)` (Argon2id library absent on build host).
5. **Accessibility Gaps:** `AT-SPI2` / `Orca` screen reader is not bundled; `text_scale_pct` (`100%/115%/130%`) persists in `/etc/xeno/ui.conf` without yet resampling font bitmaps.
6. **Partial Light-Theme Coverage:** `appcenter.rs`, `perf_ui.rs`, `security_ui.rs`, and `installer_ui.rs` still use dark-glass card fills when `Hyper Light` is selected.
7. **Hardware Status:** External monitor hotplug, laptop touchpad gestures, battery drain, and live ACPI S3 suspend/resume remain untested.
8. **Repository Sync:** GitHub remote `custom-os-linux.git` is pushed through Phase 6.1 (`e23a15e`); Phases 7–16 are local only.
