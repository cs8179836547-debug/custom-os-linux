# Custom-Linux-OS

A custom Linux-based operating system project built around the **official Linux kernel** and **Rust** for system utilities, services, and supported kernel infrastructure.

## 1. Project Objective

Develop a custom Linux-based operating system with its own identity, architecture, configurations, custom Rust system utilities, and eventually a bootable ISO image tested in QEMU.

## 2. Technology Stack

- **Systems Language:** Rust (`rustc`, `cargo`, `rustup`)
- **Kernel:** Official Linux Kernel (with supported Rust infrastructure where practical)
- **Host Development OS:** Ubuntu (detected: Ubuntu 26.04.1 LTS; target spec: Ubuntu 24.04 LTS+)
- **Kernel & Native Build Tools:** GCC, GNU Make, Clang, LLD, LLVM, Bison, Flex, `pahole` (`dwarves`)
- **Bootloader & ISO Packaging:** GRUB (`grub-mkrescue`), `xorriso`, `mtools`
- **Virtualization / Testing:** QEMU (`qemu-system-x86_64`)
- **Version Control:** Git

## 3. Project Architecture

```text
Custom-Linux-OS/
├── kernel/            # Official Linux kernel integration, configs, & Rust kernel modules
├── bootloader/        # GRUB configuration & bootable ISO layout (never modifies host bootloader)
├── userspace/         # Custom Rust userspace utilities, init, & shell tools
├── system-services/   # System daemons & service supervision written in Rust
├── drivers/           # Device drivers & out-of-tree modules
├── filesystem/        # Root filesystem hierarchy, initramfs/cpio staging, & fs tools
├── security/          # Security policies, sandboxing, & system hardening configs
├── tools/             # Host-side build helpers & developer tooling
├── configs/           # Kernel configs, QEMU launch profiles, & build presets
├── scripts/           # Build, packaging, ISO generation, & QEMU run scripts
├── documentation/     # Architecture documentation & chronological development log
├── .gitignore
└── README.md
```

## 4. Rust Engineering Standards

- Use Cargo workspaces and crates for Rust userspace utilities and system services.
- Keep modular boundaries between `userspace/`, `system-services/`, `tools/`, and `kernel/`.
- Prefer safe Rust wherever possible.
- Restrict `unsafe` blocks strictly to low-level operations where required, and document every `unsafe` block with clear safety invariants.
- Enforce explicit, structured error handling (no silent failures).

## 5. Kernel Integration Policy

- Use the official Linux kernel source rather than writing a custom kernel from scratch.
- Distinguish clearly between Rust userspace programs, Rust kernel modules/infrastructure in Linux, and a clean-slate Rust kernel.
- Do **not** modify host Ubuntu system files or the host bootloader.

## 6. Milestone Status

- **Phase 1:** Rust & OS Development Environment Setup — **Complete** (see [documentation/DEV_LOG.md](documentation/DEV_LOG.md)).
- **Phase 2:** Linux Kernel Download and Rust Integration — **Complete** (`Linux 7.4.0-rc7`, `x86_64_defconfig` with `CONFIG_RUST=y`; see [documentation/PHASE2_RUST_KERNEL_REPORT.md](documentation/PHASE2_RUST_KERNEL_REPORT.md)).
- **Phase 3:** Linux Kernel Compilation — **Complete** (`make LLVM=1 -j12` succeeded with `0` errors; `bzImage` `15M`, `vmlinux` `58M`, `12` `.ko` modules; see [documentation/PHASE-3-BUILD-REPORT.md](documentation/PHASE-3-BUILD-REPORT.md)).
- **Phase 4:** GRUB Bootloader Integration & Kernel Boot Testing — **Complete** (`custom-linux-os.iso` `28M` generated and booted `7.4.0-rc7` in QEMU up to rootfs mount stage; see [documentation/PHASE-4-BOOT-REPORT.md](documentation/PHASE-4-BOOT-REPORT.md)).
- **Phase 4.1:** Complete OS Testing — **Complete** (`userspace/custom-init` Rust PID 1 + separate BusyBox/Rust test ISOs + `tests/run_all_tests.sh` (`44 PASS`, `0 FAIL`, `2 BLOCKED` external net in sandbox, `1 SKIPPED` 30-min soak, `1 PARTIAL` original ISO); see [documentation/FULL-OS-TEST-REPORT.md](documentation/FULL-OS-TEST-REPORT.md)).
- **Next:** Phase 5 — Integrate persistent Root Filesystem & Rust Userspace into canonical OS image (awaiting user approval).
