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

- **Current Phase:** Phase 1 — Rust & OS Development Environment Setup (in progress; see [documentation/DEV_LOG.md](documentation/DEV_LOG.md)).
