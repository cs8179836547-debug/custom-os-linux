# Third-Party Software Licenses & Attribution

Xeno OS compiles its 12-crate Rust userspace (`xeno-core`, `xeno-hal`, `xeno-ipc`, `xeno-pkg`, `xeno-installer`, `xeno-bugreport`, `custom-init`, `xenoctl`, `xeno-desktop`, `xeno-svcd`, `xeno-sysbusd`, `xeno-sec`) with **zero external crates.io dependencies** — only Rust `std` and local workspace path crates (plus static `libxcrypt` in `xeno-sec`).

| Component | Version | License | Role in Xeno OS |
| --- | --- | --- | --- |
| **Linux Kernel** | `7.4.0-rc7` (`x86_64`) | GPL-2.0-only (with syscall exception) | Foundation OS kernel (`CONFIG_RUST=y`, unmodified upstream) |
| **GRUB 2** | `2.14-2ubuntu2.1` | GPL-3.0-or-later | BIOS/UEFI bootloader & ISO generation (`grub-mkrescue`) |
| **BusyBox** | `1.37.0` | GPL-2.0-only | Minimal POSIX shell & initramfs base utilities |
| **libxcrypt** | Ubuntu system static lib | LGPL-2.1-or-later | `yescrypt ($y$)` password hashing in `xeno-sec` |
| **Rust `std` / `rustc`** | `1.100.1` | MIT OR Apache-2.0 | Compiler & standard library |
| **Noto Sans** *(pre-rasterized)* | Pre-rendered atlas | SIL Open Font License 1.1 | Proportional UI typography in `xeno_fonts.bin` |
| **DejaVu Sans Mono** *(pre-rasterized)* | Pre-rendered atlas | Bitstream Vera / DejaVu License | Monospace terminal/table typography in `xeno_fonts.bin` |
| **xorriso** *(build-time)* | `1.5.6` | GPL-3.0-or-later | ISO 9660 hybrid image mastering |
| **LLVM / Clang / LLD** *(build-time)* | `21.1.8` | Apache-2.0 WITH LLVM-exception | Kernel compilation & linking |
| **bindgen-cli** *(build-time)* | `0.73.2` | BSD-3-Clause | Kernel Rust FFI binding generation |

*No private signing keys, proprietary blobs, or unattributed third-party binaries are bundled in Xeno OS release artifacts.*
