# kernel/

Official Linux kernel source integration, kernel `.config` baselines, and supported Rust-for-Linux kernel module experiments.

- **Cloned Source:** `linux-kernel/` (`https://git.kernel.org/pub/scm/linux/kernel/git/stable/linux.git`, `v7.4-rc7`, ignored by `.gitignore`)
- **Configuration Status:** `x86_64_defconfig` generated with `CONFIG_RUST=y`, backed up to `../configs/x86_64_phase2.config`, and validated via `make LLVM=1 olddefconfig`.
- **Compilation Status:** Compiled with `make LLVM=1 -j12` (`arch/x86/boot/bzImage` `15M`, `vmlinux` `58M`, `12` `.ko` modules).
- **Note:** Do not install custom kernels into host `/boot` or modify host GRUB.
