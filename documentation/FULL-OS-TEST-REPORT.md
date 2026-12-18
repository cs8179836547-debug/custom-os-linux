# Full Operating System Test Report (Phase 4.1)

**Date:** 2026-12-18  
**Project Directory:** `/home/chandu/os/Custom-Linux-OS`  
**Automated Runner Summary:** `PASS=44 | FAIL=0 | BLOCKED=2 | SKIPPED=1 | PARTIAL=1` (`./tests/run_all_tests.sh`, `exit code 0`)

---

## Project Inventory Summary

### Original Project Artifacts (Preserved Untouched)
- **Kernel Image:** `kernel/linux-kernel/arch/x86/boot/bzImage` (`15M`, Linux `7.4.0-rc7`)
- **Uncompressed ELF:** `kernel/linux-kernel/vmlinux` (`58M`, `ELF64 x86-64`)
- **Kernel Config:** `kernel/linux-kernel/.config` (`CONFIG_RUST=y`, `CONFIG_BLK_DEV_INITRD=y`, `CONFIG_EXT4_FS=y`, `CONFIG_VIRTIO=y`, `CONFIG_DEVTMPFS=y`)
- **Kernel Modules:** `12` `.ko` modules built inside `kernel/linux-kernel/`
- **GRUB Configuration:** `bootloader/boot-image/boot/grub/grub.cfg`
- **Original ISO:** `custom-linux-os.iso` (`28M`, SHA-256 `ddeecc4044d4add314aac38402953319042a50b3a79de3af45f41a2d40d080ef` — preserved unmodified)
- **Missing in Original ISO:** Root filesystem, `/init`, and userspace shell

### Phase 4.1 Test & Userspace Additions (Separate Test Images)
- **Rust PID 1 Init Crate:** `userspace/custom-init/` (`target/release/custom-init`, `2.9M`, `x86-64` `static-pie linked`)
- **Test Image Builder:** `scripts/build_test_images.py`
- **Separate BusyBox Test Image:** `build/test-busybox-initramfs.cpio.gz` (`1.1M`) and `build/test-busybox-os.iso` (`29M`)
- **Separate Rust PID 1 Test Image:** `build/test-rust-initramfs.cpio.gz` (`2.1M`) and `build/test-rust-init-os.iso` (`30M`)
- **Virtual Test Disk:** `build/test-disk.img` (`64M`, `ext4` formatted)
- **Automated Test Framework:** `tests/` (`kernel_tests.sh`, `boot_tests.sh`, `rust_init_tests.sh`, `hardware_tests.sh`, `filesystem_tests.sh`, `network_tests.sh`, `stability_tests.sh`, `vm_run.py`, `run_all_tests.sh`)

---

## 1. Kernel Build Verification — **PASS** (`12/12`)
- `bzImage` (`15M`) verified as valid x86 boot executable (`7.4.0-rc7`).
- `vmlinux` (`58M`) verified as `ELF64` `x86-64` executable with linked Rust `core` symbols (`_RNv...`).
- `make LLVM=1 rustavailable` passed.
- `.config` verified: `CONFIG_RUST=y`, `CONFIG_HAVE_RUST=y`, `CONFIG_RUST_IS_AVAILABLE=y`, `CONFIG_BLK_DEV_INITRD=y`, `CONFIG_EXT4_FS=y`, `CONFIG_VIRTIO=y`, `CONFIG_DEVTMPFS=y`, `CONFIG_DEVTMPFS_MOUNT=y`, `CONFIG_VIRTIO_BLK=y`, `CONFIG_VIRTIO_NET=y`, `CONFIG_E1000=y`, `CONFIG_SERIAL_8250=y`.
- `12` `.ko` kernel modules verified.

## 2. GRUB Boot Verification — **PASS**
- `grub-script-check` passed on `bootloader/boot-image/boot/grub/grub.cfg`.
- `xorriso -indev custom-linux-os.iso` verified BIOS/UEFI ISO structure (`28M`, `/boot/vmlinuz-custom`, `/boot/grub/`).
- GRUB2 `2.14` menu loaded cleanly in QEMU.

## 3. QEMU Boot Verification — **PARTIAL** (Original ISO) / **PASS** (Test ISOs)
- **Original `custom-linux-os.iso`** (`-enable-kvm -m 4096 -smp 2 -cdrom custom-linux-os.iso -boot d -serial stdio -no-reboot -no-shutdown`):
  - GRUB appeared: **PASS**
  - Kernel loaded & initialized: **PASS** (`388` serial lines, `1.45s`)
  - Rootfs mounted / `/init` started / shell appeared: **FAIL** (`Kernel panic - not syncing: VFS: Unable to mount root fs on unknown-block(0,0)` — expected because `custom-linux-os.iso` contains no initramfs or root disk).
- **Separate Test ISOs (`test-busybox-os.iso` & `test-rust-init-os.iso`):** **PASS** — booted under KVM without panics.

## 4. Root Filesystem Verification — **PASS** (Separate Test Initramfs)
- Built `build/test-busybox-initramfs.cpio.gz` and `build/test-busybox-os.iso` with static BusyBox `v1.37.0`, `/bin`, `/sbin`, `/etc`, `/proc`, `/sys`, `/dev`, `/tmp`, `/run`, `/mnt`, `/root`, `/dev/console` (`5,1`), `/dev/null` (`1,3`), `/dev/tty` (`5,0`), `/dev/ttyS0` (`4,64`), executable `/init`, and `/bin/sh`.
- Verified `BUSYBOX_AUTOTEST_PASS`: `/proc`, `/sys`, `/tmp` mounted, file R/W worked, clean `poweroff -f`.

## 5. Rust Init Verification — **PASS** (`7/7`)
- `cargo test` inside `userspace/custom-init`: `4 passed; 0 failed`.
- `cargo build --release`: `2.9M` executable `x86-64` `static-pie linked` binary.
- Non-PID-1 invocation safely refused privileged mounts and exited `0`.
- Inside QEMU (`test-rust-init-os.iso`):
  - `custom-init` started as **PID 1** (`/proc/1/comm` = `init`).
  - Mounted `proc`, `sysfs`, `devtmpfs`, `tmpfs` (`/tmp`, `/run`), and `devpts` (`/dev/pts`); set hostname to `custom-linux-os`.
  - Launched interactive `/bin/sh` (`pid=66`), executed shell commands (`INTERACTIVE_SHELL_OK`).
  - Reaped exited child processes (`PROC_ZOMBIES=0`).
  - Handled `kill -TERM 1` (`SA_RESTART` cleared via `siginterrupt`), terminated child shell, synced, and triggered `ACPI S5` `reboot: Power down`.

## 6. Hardware Compatibility — **PASS** (`7/7` core devices; **PARTIAL** for audio/wireless firmware)
Verified inside QEMU (`-enable-kvm -m 4096 -smp 2`, Virtio-blk, Virtio-net):
- **CPU:** `2` vCPUs (`AMD QEMU Virtual CPU version 2.5+`, `12776.00 BogoMIPS`) — **PASS**
- **Memory:** `4016204 kB` detected (`-m 4096`) — **PASS**
- **PCI Bus:** `7` PCI devices enumerated (`0000:00:00.0` .. `0000:00:04.0`) — **PASS**
- **Virtual Disk:** `/dev/vda` (`131072` sectors = `64 MiB`, `virtio_blk`) — **PASS**
- **Network Adapter:** `eth0` (`virtio_net`) — **PASS**
- **Consoles:** `/dev/ttyS0` (`16550A` serial) & `/dev/tty0` (`VGA+ 80x25`) — **PASS**
- **Keyboard & Input:** `AT Translated Set 2 keyboard`, `ImExPS/2 Generic Explorer Mouse`, `Power Button` (`i8042`) — **PASS**
- **Unsupported / Unconfigured Devices:** No QEMU sound hardware attached (`No soundcards found`) and no `/lib/firmware/regulatory.db` (`cfg80211` error `-2`).

## 7. Filesystem Functionality — **PASS** (`6/6`)
- Mounted `ext4` `/dev/vda` on `/mnt`, created directory `/mnt/os_test_dir`, wrote and read `test.txt` (`rust-linux-fs-ok`), verified `chmod 0640` (`-rw-r-----`), verified `df -h /mnt` (`56.0M`), deleted directory, and unmounted cleanly.
- Verified `tmpfs` R/W on `/tmp` and `df -h /tmp` (`1.9G`).
- *Note:* `df` on `/` (`rootfs`) prints `df: /: can't find mount point` because initial `rootfs` is `ramfs`, which does not report filesystem capacity stats.

## 8. Networking Functionality — **PARTIAL** (`4 PASS`, `2 BLOCKED`)
- **Interface Detection (`lo`, `eth0`):** **PASS**
- **Loopback (`127.0.0.1`) Ping:** **PASS**
- **DHCP (`udhcpc -i eth0`):** **PASS** — acquired `10.0.2.15/24`, default route via `10.0.2.2`, DNS `10.0.2.3`.
- **QEMU SLIRP Gateway (`10.0.2.2`) Ping:** **PASS**
- **DNS Resolution (`nslookup example.com`):** **BLOCKED** — timed out (`connection timed out; no servers could be reached`) because the host execution sandbox blocks external network access.
- **External Connectivity (`ping 1.1.1.1`):** **BLOCKED** — external internet unreachable from the host execution sandbox.

## 9. Memory & Stability Results — **PASS** (Short Stress & Multi-Boot) / **SKIPPED** (30-Min Soak)
- **Memory Allocation (`64 MiB` `dd` on `tmpfs`):** **PASS** (`67108864` bytes written & freed)
- **CPU & Process Fork/Termination (20 concurrent workers):** **PASS** (all reaped cleanly, `0` zombies)
- **Kernel Error/Panic Scan (`dmesg`):** **PASS** (`0` panics, `0` oopses, `0` BUGs)
- **Repeated Boot Cycles:** **PASS** (`3/3` consecutive boots + interactive shell + clean `SIGTERM` shutdowns)
- **30-Minute Continuous Stability Soak:** **SKIPPED** — not executed in interactive run (`set RUN_30MIN_STABILITY=1 ./tests/stability_tests.sh` to execute the `1800s` soak).

## 10. Non-Passing / Blocked / Skipped Items & Reasons

| Check | Status | Exact Reason |
| --- | --- | --- |
| Original `custom-linux-os.iso` rootfs/shell | **PARTIAL** | Kernel boots cleanly, then hits `VFS: Unable to mount root fs on unknown-block(0,0)` because original ISO intentionally has no initramfs/rootfs yet. |
| Audio & wireless `regulatory.db` | **PARTIAL** | No soundcard attached in QEMU (`No soundcards found`); no `/lib/firmware/regulatory.db` in test initramfs (`error -2`). |
| `nslookup example.com` | **BLOCKED** | Host sandbox blocks external UDP/TCP traffic (`no servers could be reached`). |
| `ping 1.1.1.1` | **BLOCKED** | Host sandbox blocks external ICMP traffic. |
| 30-minute continuous stability soak | **SKIPPED** | Not run automatically (`RUN_30MIN_STABILITY=0`); ready to run via `RUN_30MIN_STABILITY=1 ./tests/stability_tests.sh`. |

---

## Final Assessment (Section 12 Acceptance Criteria)

- **Original deliverable (`custom-linux-os.iso`):** **Bootable Kernel Prototype** — GRUB2 loads and boots `Linux 7.4.0-rc7` (`CONFIG_RUST=y`), but lacks an integrated root filesystem and `/init`.
- **With Phase 4.1 test userspace (`build/test-rust-init-os.iso` + `userspace/custom-init`):** **Functional Minimal OS Prototype** — GRUB loads, kernel boots without panic, rootfs mounts, Rust `custom-init` runs as PID 1, BusyBox `/bin/sh` is operational, `ext4` + `tmpfs` + Virtio hardware + local DHCP networking work, and 3x boot cycles pass with 0 panics.
- **Not yet declared 100% production-complete** under Section 12 until:
  1. `custom-init` and rootfs are promoted from `build/test-rust-init-os.iso` into the canonical OS image (Phase 5).
  2. External DNS and internet connectivity are verified outside the offline sandbox.
  3. The 30-minute continuous stability soak (`RUN_30MIN_STABILITY=1 ./tests/stability_tests.sh`) is executed.
